use crate::constants::{OFFICIAL_ADDONS, PROFILE_STORAGE_KEY};
use crate::models::ctx::Ctx;
use crate::runtime::msg::{Action, ActionCtx};
use crate::runtime::{Env, EnvFutureExt, Runtime, RuntimeAction, TryEnvFuture};
use crate::types::addon::{Descriptor, Manifest};
use crate::types::api::{APIResult, CollectionResponse};
use crate::types::events::DismissedEventsBucket;
use crate::types::library::LibraryBucket;
use crate::types::notifications::NotificationsBucket;
use crate::types::profile::{Auth, AuthKey, GDPRConsent, Profile, User};
use crate::types::search_history::SearchHistoryBucket;
use crate::types::server_urls::ServerUrlsBucket;
use crate::types::streams::StreamsBucket;
use crate::unit_tests::{
    default_fetch_handler, Request, TestEnv, FETCH_HANDLER, REQUESTS, STORAGE,
};
use futures::future;
use semver::Version;
use std::any::Any;
use stremio_derive::Model;
use url::Url;

#[test]
fn actionctx_pulladdonsfromapi() {
    #[derive(Model, Clone, Default)]
    #[model(TestEnv)]
    struct TestModel {
        ctx: Ctx,
    }
    let official_addon = OFFICIAL_ADDONS.first().unwrap();
    let _env_mutex = TestEnv::reset().expect("Should have exclusive lock to TestEnv");
    let (runtime, _rx) = Runtime::<TestEnv, _>::new(
        TestModel {
            ctx: Ctx::new(
                Profile {
                    addons: vec![Descriptor {
                        manifest: Manifest {
                            version: Version::new(0, 0, 1),
                            ..official_addon.manifest.to_owned()
                        },
                        transport_url: Url::parse("https://transport_url").unwrap(),
                        flags: official_addon.flags.to_owned(),
                    }],
                    ..Default::default()
                },
                LibraryBucket::default(),
                StreamsBucket::default(),
                ServerUrlsBucket::new::<TestEnv>(None),
                NotificationsBucket::new::<TestEnv>(None, vec![]),
                SearchHistoryBucket::default(),
                DismissedEventsBucket::default(),
            ),
        },
        vec![],
        1000,
    );
    TestEnv::run(|| {
        runtime.dispatch(RuntimeAction {
            field: None,
            action: Action::Ctx(ActionCtx::PullAddonsFromAPI),
        })
    });
    assert_eq!(
        runtime.model().unwrap().ctx.profile.addons,
        vec![official_addon.to_owned()],
        "addons updated successfully in memory"
    );
    assert!(
        STORAGE
            .read()
            .unwrap()
            .get(PROFILE_STORAGE_KEY)
            .is_some_and(|data| {
                serde_json::from_str::<Profile>(data).unwrap().addons
                    == vec![official_addon.to_owned()]
            }),
        "addons updated successfully in storage"
    );
    assert!(
        REQUESTS.read().unwrap().is_empty(),
        "No requests have been sent"
    );
}

#[test]
fn actionctx_pulladdonsfromapi_with_user() {
    #[derive(Model, Clone, Default)]
    #[model(TestEnv)]
    struct TestModel {
        ctx: Ctx,
    }
    fn fetch_handler(request: Request) -> TryEnvFuture<Box<dyn Any + Send>> {
        match request {
            Request {
                url, method, body, ..
            } if url == "https://api.strem.io/api/addonCollectionGet"
                && method == "POST"
                && body == "{\"type\":\"AddonCollectionGet\",\"authKey\":\"auth_key\",\"update\":true}" =>
            {
                future::ok(Box::new(APIResult::Ok(CollectionResponse {
                        addons: OFFICIAL_ADDONS.to_owned(),
                        last_modified: TestEnv::now(),
                    },
                )) as Box<dyn Any + Send>).boxed_env()
            }
            _ => default_fetch_handler(request),
        }
    }
    let _env_mutex = TestEnv::reset().expect("Should have exclusive lock to TestEnv");
    *FETCH_HANDLER.write().unwrap() = Box::new(fetch_handler);
    let (runtime, _rx) = Runtime::<TestEnv, _>::new(
        TestModel {
            ctx: Ctx::new(
                Profile {
                    auth: Some(Auth {
                        key: AuthKey("auth_key".to_owned()),
                        user: User {
                            id: "user_id".into(),
                            email: "user_email".to_owned(),
                            fb_id: None,
                            apple_id: None,
                            avatar: None,
                            last_modified: TestEnv::now(),
                            date_registered: TestEnv::now(),
                            trakt: None,
                            premium_expire: None,
                            gdpr_consent: GDPRConsent {
                                tos: true,
                                privacy: true,
                                marketing: true,
                                from: Some("tests".to_owned()),
                            },
                            ..Default::default()
                        },
                    }),
                    addons: vec![Descriptor {
                        manifest: Manifest {
                            id: "id".into(),
                            version: Version::new(0, 0, 1),
                            name: "name".to_owned(),
                            contact_email: None,
                            description: None,
                            logo: None,
                            background: None,
                            types: vec![],
                            resources: vec![],
                            id_prefixes: None,
                            catalogs: vec![],
                            addon_catalogs: vec![],
                            behavior_hints: Default::default(),
                        },
                        transport_url: Url::parse("https://transport_url").unwrap(),
                        flags: Default::default(),
                    }],
                    ..Default::default()
                },
                LibraryBucket::default(),
                StreamsBucket::default(),
                ServerUrlsBucket::new::<TestEnv>(None),
                NotificationsBucket::new::<TestEnv>(None, vec![]),
                SearchHistoryBucket::default(),
                DismissedEventsBucket::default(),
            ),
        },
        vec![],
        1000,
    );
    TestEnv::run(|| {
        runtime.dispatch(RuntimeAction {
            field: None,
            action: Action::Ctx(ActionCtx::PullAddonsFromAPI),
        })
    });
    assert_eq!(
        runtime.model().unwrap().ctx.profile.addons,
        OFFICIAL_ADDONS.to_owned(),
        "addons updated successfully in memory"
    );
    assert!(
        STORAGE
            .read()
            .unwrap()
            .get(PROFILE_STORAGE_KEY)
            .is_some_and(|data| {
                serde_json::from_str::<Profile>(data).unwrap().addons == OFFICIAL_ADDONS.to_owned()
            }),
        "addons updated successfully in storage"
    );
    assert_eq!(
        REQUESTS.read().unwrap().len(),
        1,
        "One request has been sent"
    );
    assert_eq!(
        REQUESTS.read().unwrap().first().unwrap().url,
        "https://api.strem.io/api/addonCollectionGet".to_owned(),
        "addonCollectionGet request has been sent"
    );
}

mod local_server {
    use super::*;
    use crate::types::api::SuccessResponse;
    use crate::types::profile::Settings;
    use crate::types::True;

    const LOCAL_SERVER: &str = "http://127.0.0.1:11470";
    const CENTRAL_SERVER: &str = "https://central.example:12470";
    const LOCAL: &str = "http://127.0.0.1:11470/myplaylist/manifest.json";
    const CENTRAL: &str = "https://central.example:12470/myplaylist/manifest.json";
    const OTHER: &str = "https://other.example/manifest.json";

    #[derive(Model, Clone, Default)]
    #[model(TestEnv)]
    struct TestModel {
        ctx: Ctx,
    }

    fn addon(id: &str, url: &str) -> Descriptor {
        Descriptor {
            manifest: Manifest {
                id: id.to_owned(),
                ..OFFICIAL_ADDONS.first().unwrap().manifest.to_owned()
            },
            transport_url: Url::parse(url).unwrap(),
            flags: Default::default(),
        }
    }

    fn fetch_handler(request: Request) -> TryEnvFuture<Box<dyn Any + Send>> {
        match request.url.as_str() {
            "https://api.strem.io/api/addonCollectionGet" => {
                future::ok(Box::new(APIResult::Ok(CollectionResponse {
                    addons: vec![addon("myplaylist", CENTRAL)],
                    last_modified: TestEnv::now(),
                })) as Box<dyn Any + Send>)
                .boxed_env()
            }
            "https://api.strem.io/api/addonCollectionSet" => {
                future::ok(Box::new(APIResult::Ok(SuccessResponse { success: True {} }))
                    as Box<dyn Any + Send>)
                .boxed_env()
            }
            _ => default_fetch_handler(request),
        }
    }

    /// Runs the action in an account whose add-ons come from the central server.
    fn addons_after(server: &str, addons: Vec<Descriptor>, action: ActionCtx) -> Vec<String> {
        *FETCH_HANDLER.write().unwrap() = Box::new(fetch_handler);
        let mut profile = Profile {
            auth: Some(Auth {
                key: AuthKey("auth_key".to_owned()),
                user: User::default(),
            }),
            addons,
            ..Default::default()
        };
        profile.settings.streaming_server_url = Url::parse(server).unwrap();
        let (runtime, _rx) = Runtime::<TestEnv, _>::new(
            TestModel {
                ctx: Ctx {
                    profile,
                    ..Default::default()
                },
            },
            vec![],
            1000,
        );
        TestEnv::run(|| {
            runtime.dispatch(RuntimeAction {
                field: None,
                action: Action::Ctx(action),
            })
        });
        let model = runtime.model().unwrap();
        model
            .ctx
            .profile
            .addons
            .iter()
            .map(|addon| addon.transport_url.to_string())
            .collect()
    }

    #[test]
    fn only_the_addons_of_the_local_server_stay_with_it() {
        let _env_mutex = TestEnv::reset().expect("Should have exclusive lock to TestEnv");
        let before = vec![addon("myplaylist", LOCAL), addon("other", OTHER)];
        assert_eq!(
            addons_after(LOCAL_SERVER, before, ActionCtx::PullAddonsFromAPI),
            vec![LOCAL]
        );
    }

    #[test]
    fn server_addons_leave_as_soon_as_the_local_server_is_selected() {
        let _env_mutex = TestEnv::reset().expect("Should have exclusive lock to TestEnv");
        let before = vec![addon("myplaylist", CENTRAL), addon("other", OTHER)];
        let settings = Settings {
            streaming_server_url: Url::parse(LOCAL_SERVER).unwrap(),
            ..Default::default()
        };
        assert_eq!(
            addons_after(CENTRAL_SERVER, before, ActionCtx::UpdateSettings(settings)),
            vec![OTHER]
        );
        assert!(
            !REQUESTS
                .read()
                .unwrap()
                .iter()
                .any(|request| request.url.ends_with("/addonCollectionSet")),
            "the account is not changed"
        );
    }

    #[test]
    fn server_addons_are_back_with_the_central_server() {
        let _env_mutex = TestEnv::reset().expect("Should have exclusive lock to TestEnv");
        assert_eq!(
            addons_after(CENTRAL_SERVER, vec![], ActionCtx::PullAddonsFromAPI),
            vec![CENTRAL]
        );
    }

    #[test]
    fn the_account_keeps_the_addons_of_the_central_server() {
        let _env_mutex = TestEnv::reset().expect("Should have exclusive lock to TestEnv");
        assert_eq!(
            addons_after(
                LOCAL_SERVER,
                vec![],
                ActionCtx::InstallAddon(addon("other", OTHER))
            ),
            vec![OTHER]
        );
        let requests = REQUESTS.read().unwrap();
        let saved = requests
            .iter()
            .find(|request| request.url.ends_with("/addonCollectionSet"))
            .expect("the add-ons are saved in the account");
        assert!(saved.body.contains(CENTRAL) && saved.body.contains(OTHER));
    }
}
