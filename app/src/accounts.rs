//! The accounts are of the servers: each one has its own. The core knows one account at a time, so
//! the key of the session in every server used is kept in the vault of the system, and a key is
//! never sent to a server that did not give it.

use crate::{
    Access, AppModel, MainWindow, account_move,
    i18n::{tr, tr_with},
    models::settings as server_settings,
    server_certificates::{self, CertificateChanged},
};
use core_env::{DesktopEnv, servers};
use credential_store::{CredentialError, CredentialRef, SecretKind, SecretValue};
use serde_json::{Value, json};
use server_connector::AppServerConnector;
use slint::ComponentHandle;
use std::{
    fmt,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};
use stremio_core::{
    models::ctx::CtxError,
    runtime::{
        Runtime, RuntimeAction,
        msg::{Action, ActionCtx, Event},
    },
    types::api::AuthRequest,
};
use tokio::{
    sync::{Mutex, Notify},
    time::sleep,
};
use url::Url;

type AppRuntime = Arc<Runtime<DesktopEnv, AppModel>>;

/// The server whose account the core has.
const OWNER_SETTING: &str = "accounts_owner";
/// Where the key of the main account was, as plain text and for all the servers.
const OLD_MASTER_KEY_SETTING: &str = "account_profiles_master_key";
const ANSWER_TIMEOUT: Duration = Duration::from_secs(20);
const LIBRARY_TIMEOUT: Duration = Duration::from_secs(2);
const LEAVE_TIMEOUT: Duration = Duration::from_secs(10);
const RETRY_EVERY: Duration = Duration::from_secs(8);

static ACCOUNTS: OnceLock<Accounts> = OnceLock::new();

#[derive(Clone, Debug, PartialEq)]
pub enum AskError {
    /// What the server says when it refuses something.
    Refused(String),
    Unreachable,
    /// A server from before the accounts.
    NoAccounts,
}

impl fmt::Display for AskError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&match self {
            Self::Refused(message) => tr(message),
            Self::Unreachable => tr("The server did not answer"),
            Self::NoAccounts => tr("This server has no accounts: update it first"),
        })
    }
}

impl std::error::Error for AskError {}

fn client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        servers::client_builder()
            .no_proxy()
            .connect_timeout(Duration::from_secs(8))
            .build()
            .unwrap_or_default()
    })
}

/// A request about accounts that does not go through the core.
pub async fn ask(server: &Url, method: &str, body: Value, timeout: Duration) -> Result<Value, AskError> {
    let address = server.join(&format!("api/{method}")).map_err(|_| AskError::Unreachable)?;
    let answer = client().post(address).timeout(timeout).json(&body).send().await.map_err(|error| {
        tracing::warn!(error = %error.without_url(), method, "the server did not answer");
        AskError::Unreachable
    })?;
    let mut answer: Value = answer.json().await.map_err(|_| AskError::NoAccounts)?;
    if let Some(result) = answer.get_mut("result") {
        return Ok(result.take());
    }
    let message = answer["error"]["message"].as_str().unwrap_or("Unexpected answer from the server");
    Err(AskError::Refused(message.to_owned()))
}

/// The same, to the server whose account is in use.
pub async fn ask_current(method: &str, body: Value) -> Result<Value, AskError> {
    let server = servers::accounts_server().ok_or(AskError::Unreachable)?;
    ask(&server, method, body, ANSWER_TIMEOUT).await
}

fn host(url: &Url) -> String {
    servers::host_of(url.as_str()).unwrap_or_default()
}

/// How a server is called on the screens.
pub fn server_name(url: &Url) -> String {
    if crate::local_server::is_local(url) { tr("this device") } else { host(url) }
}

async fn scope() -> String {
    match crate::profiles::active_profile_id().await {
        Ok(profile) => profile.as_str().to_owned(),
        Err(_) => "default".to_owned(),
    }
}

async fn owner() -> Option<String> {
    let name = format!("{OWNER_SETTING}:{}", scope().await);
    crate::db::get_setting(&name).await.ok().flatten().filter(|owner| !owner.is_empty())
}

async fn set_owner(host: &str) -> anyhow::Result<()> {
    crate::db::set_setting(&format!("{OWNER_SETTING}:{}", scope().await), host).await
}

#[derive(Clone, Copy)]
enum Key {
    /// Of the account or profile in use.
    Session,
    /// Of the main account, to manage its profiles and to go back to it.
    Main,
}

async fn reference(key: Key, host: &str) -> Result<CredentialRef, CredentialError> {
    let kind = match key {
        Key::Session => "session",
        Key::Main => "main",
    };
    let host: String = host.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-') { c } else { '_' }).collect();
    CredentialRef::new(format!("server/{kind}/{}/{host}", scope().await))
}

async fn read_key(key: Key, host: &str) -> Option<String> {
    let reference = reference(key, host).await.ok()?;
    match core_env::credentials().get(&reference).await {
        Ok(secret) => String::from_utf8(secret.into_bytes()).ok(),
        Err(CredentialError::Missing) => None,
        Err(error) => {
            tracing::warn!(%error, "could not read the session of a server");
            None
        }
    }
}

async fn write_key(key: Key, host: &str, value: Option<&str>) {
    let Ok(reference) = reference(key, host).await else { return };
    let result = match value {
        Some(value) => core_env::credentials().put(&reference, SecretKind::StremioAuth, SecretValue::new(value)).await,
        None => core_env::credentials().delete(&reference).await,
    };
    if let Err(error) = result
        && error != CredentialError::Missing
    {
        tracing::warn!(%error, "could not keep the session of a server");
    }
}

/// The key that this computer keeps for the server at `url`.
pub async fn saved_key(url: &Url) -> Option<String> {
    read_key(Key::Session, &host(url)).await
}

pub async fn main_key() -> Option<String> {
    read_key(Key::Main, &host(&servers::accounts_server()?)).await
}

pub async fn set_main_key(key: &str) {
    if let Some(server) = servers::accounts_server() {
        write_key(Key::Main, &host(&server), Some(key)).await;
    }
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Connecting,
    Ready,
    Failed,
}

struct Accounts {
    runtime: AppRuntime,
    ui: slint::Weak<MainWindow>,
    connector: Arc<AppServerConnector>,
    /// One server at a time.
    gate: Mutex<()>,
    turn: AtomicU64,
    is_ready: AtomicBool,
    waits_for_certificate: AtomicBool,
    checks_certificate: AtomicBool,
    login_failed: AtomicBool,
    /// The library of the server was read.
    library_read: Notify,
}

pub fn install(ui: &MainWindow, runtime: &AppRuntime, connector: Arc<AppServerConnector>) {
    let installed = ACCOUNTS.set(Accounts {
        runtime: runtime.clone(),
        ui: ui.as_weak(),
        connector,
        gate: Mutex::new(()),
        turn: AtomicU64::new(0),
        is_ready: AtomicBool::new(false),
        waits_for_certificate: AtomicBool::new(false),
        checks_certificate: AtomicBool::new(false),
        login_failed: AtomicBool::new(false),
        library_read: Notify::new(),
    });
    if installed.is_err() {
        return;
    }
    let access = ui.global::<Access>();
    access.on_name_of(|address| Url::parse(&address).map_or_else(|_| address.clone(), |url| server_name(&url).into()));
    access.on_retry(|| {
        tokio::spawn(connect_again());
    });
    access.on_accept_certificate(|| {
        tokio::spawn(async {
            let Some(accounts) = ACCOUNTS.get() else { return };
            if let Some(server) = accounts.chosen_server() {
                server_certificates::forget(&server).await;
            }
            connect_again().await;
        });
    });
    access.on_ask_reset(|email| {
        let email = email.trim().to_owned();
        tokio::spawn(async move { reset_step(ask_current("requestPasswordReset", json!({ "email": email })).await, false).await });
    });
    access.on_reset(|email, code, password| {
        let body = json!({ "email": email.trim(), "code": code.trim(), "newPassword": password.as_str() });
        tokio::spawn(async move { reset_step(ask_current("resetPassword", body).await, true).await });
    });
    account_move::install(ui);
    tokio::spawn(async {
        connect_again().await;
        // A server that was off, or this computer without network.
        loop {
            sleep(RETRY_EVERY).await;
            let Some(accounts) = ACCOUNTS.get() else { return };
            if !accounts.is_ready.load(Ordering::SeqCst) && !accounts.waits_for_certificate.load(Ordering::SeqCst) {
                connect_again().await;
            }
        }
    });
}

/// Tries the chosen server once more.
pub async fn connect_again() {
    if let Some(accounts) = ACCOUNTS.get()
        && let Some(server) = accounts.chosen_server()
    {
        accounts.connect(server, false).await;
    }
}

/// Goes on to another server. The account of the one that is left stays open there for the next time.
pub async fn use_server(server: Url) {
    if let Some(accounts) = ACCOUNTS.get() {
        accounts.connect(server, true).await;
    }
}

async fn reset_step(answer: Result<Value, AskError>, is_last: bool) {
    // The server built in the app writes the code on this computer.
    let mut code = String::new();
    if let (Ok(answer), false) = (&answer, is_last)
        && servers::accounts_server().is_some_and(|server| crate::local_server::is_local(&server))
        && let Some(text) = answer["file"].as_str().and_then(|file| std::fs::read_to_string(file).ok())
    {
        text.rsplit(':').next().unwrap_or_default().trim().clone_into(&mut code);
    }
    with_access(move |access| match answer {
        Ok(_) if is_last => access.set_reset_step(2),
        Ok(answer) => {
            access.set_reset_file(answer["file"].as_str().unwrap_or_default().into());
            access.set_reset_code(code.into());
            access.set_reset_step(1);
        }
        Err(error) => access.set_reset_error(error.to_string().into()),
    });
}

pub(crate) fn with_access(change: impl FnOnce(Access<'_>) + Send + 'static) {
    let Some(accounts) = ACCOUNTS.get() else { return };
    let ui = accounts.ui.clone();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = ui.upgrade() {
            change(ui.global::<Access>());
        }
    });
}

/// The person leaves the account: the session ends in the server too.
pub fn log_out() {
    let Some(accounts) = ACCOUNTS.get() else { return };
    tokio::spawn(async move {
        let _guard = accounts.gate.lock().await;
        let Some(server) = servers::accounts_server() else { return };
        let own = accounts.auth_key();
        if let Some(main) = main_key().await
            && Some(&main) != own.as_ref()
        {
            let _ = ask(&server, "logout", json!({ "type": "Logout", "authKey": main }), Duration::from_secs(5)).await;
        }
        for key in [Key::Session, Key::Main] {
            write_key(key, &host(&server), None).await;
        }
        accounts.dispatch(ActionCtx::Logout);
        accounts.show(State::Ready, &server).await;
    });
}

/// Before the profile of this computer changes to `change`: each one has its own accounts.
pub async fn while_disconnected<T>(change: impl Future<Output = anyhow::Result<T>>) -> anyhow::Result<T> {
    let Some(accounts) = ACCOUNTS.get() else { return change.await };
    let guard = accounts.gate.lock().await;
    let was = servers::accounts_server();
    servers::use_accounts_of(None);
    match change.await {
        Ok(value) => {
            let closed = accounts.close().await;
            drop(guard);
            closed?;
            Ok(value)
        }
        Err(error) => {
            servers::use_accounts_of(was.as_ref());
            Err(error)
        }
    }
}

/// Brings what other devices watched, if the server answers soon.
pub async fn sync_library() {
    let Some(accounts) = ACCOUNTS.get().filter(|accounts| accounts.auth_key().is_some()) else { return };
    let read = accounts.library_read.notified();
    accounts.dispatch(ActionCtx::SyncLibraryWithAPI);
    let _ = tokio::time::timeout(LIBRARY_TIMEOUT, read).await;
}

/// Reads again everything the account has on the server.
pub async fn reload() {
    let Some(accounts) = ACCOUNTS.get() else { return };
    for action in [ActionCtx::PullUserFromAPI { token: None }, ActionCtx::PullAddonsFromAPI, ActionCtx::SyncLibraryWithAPI] {
        accounts.dispatch(action);
    }
    server_settings::refresh_account_profiles(accounts.runtime.clone(), accounts.ui.clone(), None);
}

/// Goes in with the account or profile that `key` opens.
pub async fn log_in_with(key: &str, id: &str) -> Result<(), AskError> {
    let accounts = ACCOUNTS.get().ok_or(AskError::Unreachable)?;
    accounts.log_in(key, Some(id)).await
}

/// Follows what the core says. Returns the message to show, if any.
pub fn on_core_event(event: &Event) -> Option<String> {
    let accounts = ACCOUNTS.get()?;
    match event {
        Event::UserAuthenticated { .. } => {
            tokio::spawn(accounts.authenticated());
            None
        }
        // With nothing to pull there is no other event.
        Event::LibrarySyncWithAPIPlanned { plan: (pull_ids, _), .. } if pull_ids.is_empty() => {
            accounts.library_read.notify_waiters();
            None
        }
        Event::LibraryItemsPulledFromAPI { .. } => {
            accounts.library_read.notify_waiters();
            None
        }
        Event::Error { error, source } => {
            if matches!(error, CtxError::Env(_)) {
                tokio::spawn(accounts.check_certificate());
            }
            if matches!(**source, Event::UserAuthenticated { .. }) {
                accounts.login_failed.store(true, Ordering::SeqCst);
            } else if is_background(source) || (matches!(error, CtxError::Env(_)) && !is_asked(source)) {
                tracing::warn!(kind = kind_of(source), "the core could not do something by itself");
                return None;
            }
            Some(message_of(error))
        }
        _ => None,
    }
}

/// The name of the event, without what it carries: that can have keys.
fn kind_of(event: &Event) -> String {
    let text = format!("{event:?}");
    text.split(|c: char| !c.is_alphanumeric()).next().unwrap_or_default().to_owned()
}

/// What the person asked for and waits for, so that a server that does not answer is told.
fn is_asked(source: &Event) -> bool {
    matches!(
        source,
        Event::UserAuthenticated { .. } | Event::UserAccountDeleted { .. } | Event::MagnetParsed { .. } | Event::TorrentParsed { .. }
    )
}

/// What the app does by itself and tries again later.
fn is_background(source: &Event) -> bool {
    matches!(
        source,
        Event::SessionDeleted { .. }
            | Event::UserPulledFromAPI { .. }
            | Event::UserPushedToAPI { .. }
            | Event::AddonsPulledFromAPI { .. }
            | Event::AddonsPushedToAPI { .. }
            | Event::LibrarySyncWithAPIPlanned { .. }
            | Event::LibraryItemsPushedToAPI { .. }
            | Event::LibraryItemsPulledFromAPI { .. }
    )
}

fn message_of(error: &CtxError) -> String {
    match error {
        CtxError::API(error) => tr(&error.message),
        CtxError::Env(_) => tr("The server did not answer"),
        CtxError::Other(error) => tr(&error.message()),
    }
}

impl Accounts {
    fn dispatch(&self, action: ActionCtx) {
        self.runtime.dispatch(RuntimeAction { field: None, action: Action::Ctx(action) });
    }

    fn chosen_server(&self) -> Option<Url> {
        Some(self.runtime.model().ok()?.ctx.profile.settings.streaming_server_url.clone())
    }

    /// A server that stopped answering while the app is open may have been installed again.
    async fn check_certificate(&self) {
        if !self.is_ready.load(Ordering::SeqCst) || self.checks_certificate.swap(true, Ordering::SeqCst) {
            return;
        }
        if let Some(server) = self.chosen_server()
            && server_certificates::secure(&server).await.is_err()
        {
            self.connect(server, false).await;
        }
        self.checks_certificate.store(false, Ordering::SeqCst);
    }

    fn auth_key(&self) -> Option<String> {
        Some(self.runtime.model().ok()?.ctx.profile.auth.as_ref()?.key.0.clone())
    }

    fn user_id(&self) -> Option<String> {
        Some(self.runtime.model().ok()?.ctx.profile.auth.as_ref()?.user.id.0.clone())
    }

    async fn authenticated(&self) {
        let (Some(server), Some(key)) = (servers::accounts_server(), self.auth_key()) else { return };
        write_key(Key::Session, &host(&server), Some(&key)).await;
        crate::callbacks::trigger_initial_load(&self.runtime);
        server_settings::refresh_account_profiles(self.runtime.clone(), self.ui.clone(), None);
        self.finish_restoring();
        account_move::check(server, key).await;
    }

    fn finish_restoring(&self) {
        with_access(|access| access.set_restoring(false));
    }

    async fn connect(&self, server: Url, is_chosen: bool) {
        let turn = self.turn.fetch_add(1, Ordering::SeqCst) + 1;
        let _guard = self.gate.lock().await;
        if turn != self.turn.load(Ordering::SeqCst) {
            return;
        }
        self.is_ready.store(false, Ordering::SeqCst);
        self.waits_for_certificate.store(false, Ordering::SeqCst);
        if let Err(error) = self.go_to(server.clone(), is_chosen).await {
            tracing::warn!(%error, "could not use the server");
            self.show(State::Failed, &server).await;
            with_access(move |access| access.set_problem(error.to_string().into()));
            self.finish_restoring();
        }
    }

    async fn go_to(&self, server: Url, is_chosen: bool) -> anyhow::Result<()> {
        let is_local = crate::local_server::is_local(&server);
        if is_chosen && let Some(previous) = self.chosen_server().filter(|previous| host(previous) != host(&server)) {
            account_move::leaving(&previous).await;
        }
        let is_own = owner().await.is_some_and(|owner| owner == host(&server));
        let has_key = is_own && self.auth_key().is_some() || saved_key(&server).await.is_some();
        with_access(move |access| access.set_restoring(has_key));
        self.show(State::Connecting, &server).await;
        if !is_own {
            // The films and the account on the screen are of the server that is left.
            self.close().await?;
        }
        if is_local {
            // It has to answer before the app asks it anything.
            crate::local_server::set_wanted(true)
                .await
                .map_err(|error| anyhow::anyhow!(tr_with("The local server did not start: %s", &[&error.to_string()])))?;
        }
        if is_chosen {
            server_settings::remember_server(&self.runtime, &self.ui, &self.connector, &server).await;
        }
        if !is_local && let Err(error) = crate::local_server::set_wanted(false).await {
            tracing::warn!(%error, "the built-in streaming server did not stop cleanly");
        }
        let address = match server_certificates::secure(&server).await {
            Ok(address) => address,
            Err(CertificateChanged) => {
                servers::use_accounts_of(None);
                self.waits_for_certificate.store(true, Ordering::SeqCst);
                with_access(|access| access.set_certificate_changed(true));
                anyhow::bail!(tr("The certificate of this server changed. If the server was installed again, accept the new certificate."));
            }
        };
        if address != server {
            server_settings::replace_server(&server, &address).await;
            server_settings::remember_server(&self.runtime, &self.ui, &self.connector, &address).await;
        }
        self.enter(address).await
    }

    async fn enter(&self, server: Url) -> anyhow::Result<()> {
        set_owner(&host(&server)).await?;
        servers::use_accounts_of(Some(&server));
        let state = ask(&server, "getState", json!({}), Duration::from_secs(8)).await?;
        if self.auth_key().is_none()
            && let Some(key) = saved_key(&server).await
        {
            match self.log_in(&key, None).await {
                Ok(()) => {}
                Err(AskError::Refused(message)) => {
                    tracing::info!(%message, "the session of this server ended");
                    write_key(Key::Session, &host(&server), None).await;
                }
                Err(error) => return Err(error.into()),
            }
        } else if let Some(key) = self.auth_key() {
            // What was read while there was no server.
            write_key(Key::Session, &host(&server), Some(&key)).await;
            crate::callbacks::trigger_initial_load(&self.runtime);
            reload().await;
            tokio::spawn(account_move::check(server.clone(), key));
        }
        self.is_ready.store(true, Ordering::SeqCst);
        let has_accounts = state["hasAccounts"].as_bool().unwrap_or(true);
        with_access(move |access| access.set_has_accounts(has_accounts));
        self.finish_restoring();
        self.show(State::Ready, &server).await;
        // What went wrong before the server was there.
        let _ = self.ui.upgrade_in_event_loop(|ui| ui.set_error_message("".into()));
        Ok(())
    }

    /// With `id`, until the account in use is that one: the server may answer with another key.
    async fn log_in(&self, key: &str, id: Option<&str>) -> Result<(), AskError> {
        // The core does not say why it could not go in.
        ask_current("getUser", json!({ "type": "GetUser", "authKey": key })).await?;
        self.login_failed.store(false, Ordering::SeqCst);
        self.dispatch(ActionCtx::Authenticate(AuthRequest::LoginWithToken { token: key.to_owned() }));
        let entered = tokio::time::timeout(ANSWER_TIMEOUT, async {
            loop {
                let user = self.user_id();
                if user.is_some() && id.is_none_or(|id| user.as_deref() == Some(id)) {
                    return true;
                }
                if self.login_failed.load(Ordering::SeqCst) {
                    return false;
                }
                sleep(Duration::from_millis(100)).await;
            }
        });
        if entered.await.unwrap_or(false) { Ok(()) } else { Err(AskError::Unreachable) }
    }

    /// Takes the account out of the core. Without a server the request to end the session goes
    /// nowhere, so the key stays good for the next time.
    async fn close(&self) -> anyhow::Result<()> {
        servers::use_accounts_of(None);
        if self.auth_key().is_some() {
            self.dispatch(ActionCtx::Logout);
            tokio::time::timeout(LEAVE_TIMEOUT, async {
                while self.auth_key().is_some() {
                    sleep(Duration::from_millis(50)).await;
                }
            })
            .await
            .map_err(|_| anyhow::anyhow!(tr("The account of the other server could not be closed")))?;
        }
        let _ = crate::db::set_setting(OLD_MASTER_KEY_SETTING, "").await;
        set_owner("").await
    }

    async fn show(&self, state: State, server: &Url) {
        let (name, is_local, is_secure) = (server_name(server), crate::local_server::is_local(server), server.scheme() == "https");
        with_access(move |access| {
            access.set_server_name(name.into());
            access.set_server_local(is_local);
            access.set_secure(is_secure);
            access.set_connecting(state == State::Connecting);
            access.set_ready(state == State::Ready);
            if state != State::Failed {
                access.set_problem("".into());
                access.set_certificate_changed(false);
            }
        });
    }
}

/// Before the core starts, which asks right away for the account it has.
pub async fn begin(server: &Url) {
    let is_own = owner().await.is_some_and(|owner| owner == host(server));
    servers::use_accounts_of(is_own.then_some(server));
}
