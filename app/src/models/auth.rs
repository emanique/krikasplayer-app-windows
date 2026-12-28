use crate::{AppModel, MainWindow, accounts, i18n::tr};
use core_env::DesktopEnv;
use slint::ComponentHandle;
use std::sync::Arc;
use stremio_core::{
    runtime::{
        Runtime, RuntimeAction,
        msg::{Action, ActionCtx},
    },
    types::{api::AuthRequest, profile::GDPRConsent},
};

fn is_valid_email(value: &str) -> bool {
    let value = value.trim();
    let Some((local, domain)) = value.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && !domain.is_empty()
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !domain.contains('@')
        && !value.chars().any(char::is_whitespace)
}

fn authenticate(ui: &slint::Weak<MainWindow>, runtime: &Runtime<DesktopEnv, AppModel>, email: &str, request: AuthRequest) {
    let Some(ui) = ui.upgrade() else { return };
    if !is_valid_email(email) {
        ui.set_error_message(tr("Please enter a valid email address").into());
        return;
    }
    ui.set_loading(true);
    ui.set_error_message("".into());
    runtime.dispatch(RuntimeAction {
        field: None,
        action: Action::Ctx(ActionCtx::Authenticate(request)),
    });
}

pub fn setup(ui: &MainWindow, runtime: &Arc<Runtime<DesktopEnv, AppModel>>) {
    ui.on_submit_login({
        let runtime = runtime.clone();
        let ui_weak = ui.as_weak();
        move |email, password| {
            let request = AuthRequest::Login {
                email: email.trim().to_owned(),
                password: password.to_string(),
                facebook: false,
            };
            authenticate(&ui_weak, &runtime, &email, request);
        }
    });

    ui.on_submit_register({
        let runtime = runtime.clone();
        let ui_weak = ui.as_weak();
        move |email, password| {
            let request = AuthRequest::Register {
                email: email.trim().to_owned(),
                password: password.to_string(),
                // There is nothing to agree with: the account is of the person's own server.
                gdpr_consent: GDPRConsent {
                    tos: false,
                    privacy: false,
                    marketing: false,
                    from: None,
                },
            };
            authenticate(&ui_weak, &runtime, &email, request);
        }
    });

    ui.on_cancel_auth({
        let ui_weak = ui.as_weak();
        move || {
            if let Some(ui) = ui_weak.upgrade() {
                ui.set_loading(false);
            }
        }
    });

    ui.on_logout(accounts::log_out);
}

#[cfg(test)]
mod tests {
    use super::is_valid_email;

    #[test]
    fn validates_email_shape_before_authentication() {
        assert!(is_valid_email("viewer@example.com"));
        assert!(is_valid_email("viewer@localhost"));
        assert!(!is_valid_email("viewer"));
        assert!(!is_valid_email("@example.com"));
        assert!(!is_valid_email("viewer @example.com"));
    }
}
