use std::collections::HashSet;

use enclose::enclose;
use futures::{future, FutureExt, TryFutureExt};

use crate::constants::{OFFICIAL_ADDONS, PROFILE_STORAGE_KEY};
use crate::models::ctx::{CtxError, CtxStatus, OtherError};
use crate::models::streaming_server::{is_server_addon_url, is_this_device};
use crate::runtime::msg::{Action, ActionCtx, CtxAuthResponse, Event, Internal, Msg};
use crate::runtime::{Effect, EffectFuture, Effects, Env, EnvFutureExt};
use crate::types::addon::Descriptor;
use crate::types::api::{
    fetch_api, APIError, APIRequest, APIResult, CollectionResponse, SuccessResponse,
};
use crate::types::profile::{Auth, AuthKey, Password, Profile, Settings, User};
use crate::types::streams::StreamsBucket;

pub fn update_profile<E: Env + 'static>(
    profile: &mut Profile,
    streams: &mut StreamsBucket,
    status: &CtxStatus,
    msg: &Msg,
) -> Effects {
    match msg {
        Msg::Internal(Internal::Logout(_)) => {
            // The settings are of this device: they stay when the account leaves.
            let next_profile = Profile {
                settings: profile.settings.to_owned(),
                ..Default::default()
            };
            if *profile != next_profile {
                *profile = next_profile;
                Effects::msg(Msg::Internal(Internal::ProfileChanged))
            } else {
                Effects::none().unchanged()
            }
        }
        Msg::Action(Action::Ctx(ActionCtx::DeleteAccount(password))) => match profile.auth_key() {
            Some(auth_key) => Effects::one(delete_account::<E>(auth_key, password)).unchanged(),
            _ => Effects::msg(Msg::Event(Event::Error {
                error: CtxError::from(OtherError::UserNotLoggedIn),
                source: Box::new(Event::UserAccountDeleted { uid: profile.uid() }),
            }))
            .unchanged(),
        },
        Msg::Action(Action::Ctx(ActionCtx::PushUserToAPI)) => match &profile.auth {
            Some(Auth { key, user }) => {
                Effects::one(push_user_to_api::<E>(user.to_owned(), key)).unchanged()
            }
            _ => Effects::msg(Msg::Event(Event::Error {
                error: CtxError::from(OtherError::UserNotLoggedIn),
                source: Box::new(Event::UserPushedToAPI { uid: profile.uid() }),
            }))
            .unchanged(),
        },
        Msg::Action(Action::Ctx(ActionCtx::PullUserFromAPI {
            token: action_token,
        })) =>
        // the action token will take priority over the profile AuthKey
        {
            match action_token.as_ref().or(profile.auth_key()) {
                Some(auth_key) => {
                    Effects::one(pull_user_from_api::<E>(auth_key, action_token.is_some()))
                        .unchanged()
                }
                _ => Effects::msg(Msg::Event(Event::Error {
                    error: CtxError::from(OtherError::UserNotLoggedIn),
                    source: Box::new(Event::UserPulledFromAPI { uid: profile.uid() }),
                }))
                .unchanged(),
            }
        }
        Msg::Action(Action::Ctx(ActionCtx::PushAddonsToAPI)) => match profile.auth_key() {
            Some(auth_key) => {
                Effects::one(push_addons_to_api::<E>(profile, auth_key))
                    .unchanged()
            }
            _ => Effects::msg(Msg::Event(Event::Error {
                error: CtxError::from(OtherError::UserNotLoggedIn),
                source: Box::new(Event::AddonsPushedToAPI {
                    transport_urls: profile
                        .addons
                        .iter()
                        .map(|addon| &addon.transport_url)
                        .cloned()
                        .collect(),
                }),
            }))
            .unchanged(),
        },
        Msg::Action(Action::Ctx(ActionCtx::PullAddonsFromAPI)) => match profile.auth_key() {
            Some(auth_key) => Effects::one(pull_addons_from_api::<E>(auth_key)).unchanged(),
            _ => {
                let next_addons = profile
                    .addons
                    .iter()
                    .map(|profile_addon| {
                        OFFICIAL_ADDONS
                            .iter()
                            .find(|Descriptor { manifest, .. }| {
                                manifest.id == profile_addon.manifest.id
                                    && manifest.version > profile_addon.manifest.version
                            })
                            .map(|official_addon| Descriptor {
                                transport_url: official_addon.transport_url.to_owned(),
                                manifest: official_addon.manifest.to_owned(),
                                flags: profile_addon.flags.to_owned(),
                            })
                            .unwrap_or_else(|| profile_addon.to_owned())
                    })
                    .collect::<Vec<_>>();
                let prev_transport_urls = profile
                    .addons
                    .iter()
                    .map(|addon| &addon.transport_url)
                    .cloned()
                    .collect::<HashSet<_>>();
                let next_transport_urls = next_addons
                    .iter()
                    .map(|addon| &addon.transport_url)
                    .cloned()
                    .collect::<HashSet<_>>();
                let added_transport_urls = &next_transport_urls - &prev_transport_urls;
                let removed_transport_urls = &prev_transport_urls - &next_transport_urls;
                let transport_urls = added_transport_urls
                    .into_iter()
                    .chain(removed_transport_urls)
                    .collect();
                if profile.addons != next_addons {
                    profile.addons = next_addons;
                    Effects::msg(Msg::Event(Event::AddonsPulledFromAPI { transport_urls }))
                        .join(Effects::msg(Msg::Internal(Internal::ProfileChanged)))
                } else {
                    Effects::msg(Msg::Event(Event::AddonsPulledFromAPI { transport_urls }))
                        .unchanged()
                }
            }
        },
        Msg::Action(Action::Ctx(ActionCtx::InstallAddon(addon))) => {
            Effects::msg(Msg::Internal(Internal::InstallAddon(addon.to_owned()))).unchanged()
        }
        Msg::Action(Action::Ctx(ActionCtx::UninstallAddon(addon))) => {
            Effects::msg(Msg::Internal(Internal::UninstallAddon(addon.to_owned()))).unchanged()
        }
        Msg::Action(Action::Ctx(ActionCtx::UpgradeAddon(addon))) => {
            if profile.addons_locked {
                return addon_upgrade_error_effects(addon, OtherError::UserAddonsAreLocked);
            }

            if profile.addons.contains(addon) {
                return addon_upgrade_error_effects(addon, OtherError::AddonAlreadyInstalled);
            }
            if addon.manifest.behavior_hints.configuration_required {
                return addon_upgrade_error_effects(addon, OtherError::AddonConfigurationRequired);
            }
            let addon_position = match profile
                .addons
                .iter()
                .map(|addon| &addon.transport_url)
                .position(|transport_url| *transport_url == addon.transport_url)
            {
                Some(addon_position) => addon_position,
                None => return addon_upgrade_error_effects(addon, OtherError::AddonNotInstalled),
            };
            if addon.flags.protected || profile.addons[addon_position].flags.protected {
                return addon_upgrade_error_effects(addon, OtherError::AddonIsProtected);
            }
            addon.clone_into(&mut profile.addons[addon_position]);
            let push_to_api_effects = match profile.auth_key() {
                Some(auth_key) => {
                    Effects::one(push_addons_to_api::<E>(profile, auth_key))
                        .unchanged()
                }
                _ => Effects::none().unchanged(),
            };
            Effects::msg(Msg::Event(Event::AddonUpgraded {
                transport_url: addon.transport_url.to_owned(),
                id: addon.manifest.id.to_owned(),
            }))
            .join(push_to_api_effects)
            .join(Effects::msg(Msg::Internal(Internal::ProfileChanged)))
        }
        Msg::Internal(Internal::UninstallAddon(addon)) => {
            if profile.addons_locked {
                return addon_uninstall_error_effects(addon, OtherError::UserAddonsAreLocked);
            }

            let addon_position = profile
                .addons
                .iter()
                .map(|addon| &addon.transport_url)
                .position(|transport_url| *transport_url == addon.transport_url);
            if let Some(addon_position) = addon_position {
                if !profile.addons[addon_position].flags.protected && !addon.flags.protected {
                    profile.addons.remove(addon_position);

                    // Remove stream related to this addon from the streams bucket
                    streams
                        .items
                        .retain(|_key, item| item.stream_transport_url != addon.transport_url);

                    let push_to_api_effects = match profile.auth_key() {
                        Some(auth_key) => Effects::one(push_addons_to_api::<E>(profile, auth_key))
                        .unchanged(),
                        _ => Effects::none().unchanged(),
                    };
                    Effects::msg(Msg::Event(Event::AddonUninstalled {
                        transport_url: addon.transport_url.to_owned(),
                        id: addon.manifest.id.to_owned(),
                    }))
                    .join(push_to_api_effects)
                    .join(Effects::msg(Msg::Internal(Internal::ProfileChanged)))
                } else {
                    addon_uninstall_error_effects(addon, OtherError::AddonIsProtected)
                }
            } else {
                addon_uninstall_error_effects(addon, OtherError::AddonNotInstalled)
            }
        }
        Msg::Action(Action::Ctx(ActionCtx::LogoutTrakt)) => match &mut profile.auth {
            Some(Auth { user, key }) => {
                if user.trakt.is_some() {
                    user.trakt = None;
                    let push_to_api_effects =
                        Effects::one(push_user_to_api::<E>(user.to_owned(), key));

                    Effects::msg(Msg::Event(Event::TraktLoggedOut { uid: profile.uid() }))
                        .join(push_to_api_effects)
                        // first uninstall the trakt addon
                        .join(Effects::msg(Msg::Internal(Internal::UninstallTraktAddon)))
                        .join(Effects::msg(Msg::Internal(Internal::ProfileChanged)))
                } else {
                    Effects::msg(Msg::Event(Event::TraktLoggedOut { uid: profile.uid() }))
                        .unchanged()
                }
            }
            _ => Effects::msg(Msg::Event(Event::Error {
                error: CtxError::from(OtherError::UserNotLoggedIn),
                source: Box::new(Event::TraktLoggedOut { uid: profile.uid() }),
            }))
            .unchanged(),
        },
        Msg::Action(Action::Ctx(ActionCtx::UpdateSettings(settings))) => {
            if profile.settings != *settings {
                settings.clone_into(&mut profile.settings);
                profile.addons = usable_addons(settings, &profile.addons);
                Effects::msg(Msg::Event(Event::SettingsUpdated {
                    settings: settings.to_owned(),
                }))
                .join(Effects::msg(Msg::Internal(Internal::ProfileChanged)))
            } else {
                Effects::msg(Msg::Event(Event::SettingsUpdated {
                    settings: settings.to_owned(),
                }))
                .unchanged()
            }
        }
        Msg::Internal(Internal::ProfileChanged) => {
            Effects::one(push_profile_to_storage::<E>(profile)).unchanged()
        }
        Msg::Internal(Internal::StreamingServerAddonResult(transport_url, Ok(manifest))) => {
            // The one of this server changes in place when the server offers something else, as the
            // groups of the IPTV list.
            let place = profile
                .addons
                .iter()
                .position(|addon| addon.transport_url == *transport_url);
            let is_of_this_device = is_this_device(transport_url);
            if (is_of_this_device && !is_this_device(&profile.settings.streaming_server_url))
                || place.is_some_and(|place| profile.addons[place].manifest == *manifest)
                || profile.addons_locked
            {
                return Effects::none().unchanged();
            }
            let addon = Descriptor {
                manifest: manifest.to_owned(),
                transport_url: transport_url.to_owned(),
                flags: Default::default(),
            };
            if let Some(place) = place {
                profile.addons[place] = addon;
            } else {
                // The same add-on from the server used before is replaced by this server's.
                profile
                    .addons
                    .retain(|addon| addon.manifest.id != manifest.id);
                profile.addons.push(addon);
            }
            let push_to_api_effects = match profile.auth_key() {
                // Only this device reaches it, so the account does not get it.
                Some(auth_key) if !is_of_this_device => {
                    let server_addons = profile
                        .addons
                        .iter()
                        .filter(|addon| {
                            is_server_addon(addon) && !is_this_device(&addon.transport_url)
                        })
                        .cloned()
                        .collect();
                    Effects::one(push_server_addons_to_api::<E>(server_addons, auth_key))
                        .unchanged()
                }
                _ => Effects::none().unchanged(),
            };
            Effects::msg(Msg::Event(Event::AddonInstalled {
                transport_url: transport_url.to_owned(),
                id: manifest.id.to_owned(),
            }))
            .join(push_to_api_effects)
            .join(Effects::msg(Msg::Internal(Internal::ProfileChanged)))
        }
        Msg::Internal(Internal::InstallAddon(addon)) => {
            if profile.addons_locked {
                return addon_install_error_effects(addon, OtherError::UserAddonsAreLocked);
            }

            if !profile.addons.contains(addon) {
                if !addon.manifest.behavior_hints.configuration_required {
                    let addon_position = profile
                        .addons
                        .iter()
                        .map(|addon| &addon.transport_url)
                        .position(|transport_url| *transport_url == addon.transport_url);
                    if let Some(addon_position) = addon_position {
                        addon.clone_into(&mut profile.addons[addon_position]);
                    } else {
                        profile.addons.push(addon.to_owned());
                    };
                    let push_to_api_effects = match profile.auth_key() {
                        Some(auth_key) => Effects::one(push_addons_to_api::<E>(profile, auth_key))
                        .unchanged(),
                        _ => Effects::none().unchanged(),
                    };
                    Effects::msg(Msg::Event(Event::AddonInstalled {
                        transport_url: addon.transport_url.to_owned(),
                        id: addon.manifest.id.to_owned(),
                    }))
                    .join(push_to_api_effects)
                    .join(Effects::msg(Msg::Internal(Internal::ProfileChanged)))
                } else {
                    addon_install_error_effects(addon, OtherError::AddonConfigurationRequired)
                }
            } else {
                addon_install_error_effects(addon, OtherError::AddonAlreadyInstalled)
            }
        }
        Msg::Internal(Internal::CtxAuthResult(auth_request, result)) => match (status, result) {
            (
                CtxStatus::Loading(loading_auth_request),
                Ok(CtxAuthResponse {
                    auth,
                    addons_result,
                    ..
                }),
            ) if loading_auth_request == auth_request => {
                let next_profile = Profile {
                    auth: Some(auth.to_owned()),
                    addons: usable_addons(
                        &profile.settings,
                        addons_result.as_ref().unwrap_or(&OFFICIAL_ADDONS),
                    ),
                    addons_locked: addons_result.is_err(),
                    settings: profile.settings.to_owned(),
                };
                if *profile != next_profile {
                    *profile = next_profile;
                    Effects::msg(Msg::Internal(Internal::ProfileChanged))
                } else {
                    Effects::none().unchanged()
                }
            }
            _ => Effects::none().unchanged(),
        },
        Msg::Internal(Internal::AddonsAPIResult(
            APIRequest::AddonCollectionGet { auth_key, .. },
            result,
        )) if profile.auth_key() == Some(auth_key) => {
            let profile_effects = match result {
                Ok(addons) => {
                    let mut addons = usable_addons(&profile.settings, addons);
                    // The account does not have the ones of the server of this device.
                    for addon in usable_addons(&profile.settings, &profile.addons) {
                        if is_server_addon(&addon)
                            && is_this_device(&addon.transport_url)
                            && !addons.iter().any(|a| a.manifest.id == addon.manifest.id)
                        {
                            addons.push(addon);
                        }
                    }
                    let addons = &addons;
                    let prev_transport_urls = profile
                        .addons
                        .iter()
                        .map(|addon| &addon.transport_url)
                        .cloned()
                        .collect::<HashSet<_>>();
                    let next_transport_urls = addons
                        .iter()
                        .map(|addon| &addon.transport_url)
                        .cloned()
                        .collect::<HashSet<_>>();
                    let added_transport_urls = &next_transport_urls - &prev_transport_urls;
                    let removed_transport_urls = &prev_transport_urls - &next_transport_urls;
                    let transport_urls = added_transport_urls
                        .into_iter()
                        .chain(removed_transport_urls)
                        .collect();
                    let profile_changed_effects = if profile.addons != *addons {
                        addons.clone_into(&mut profile.addons);

                        Effects::msg(Msg::Internal(Internal::ProfileChanged))
                    } else {
                        Effects::none().unchanged()
                    };

                    Effects::msg(Msg::Event(Event::AddonsPulledFromAPI { transport_urls }))
                        .join(profile_changed_effects)
                }
                Err(error) => Effects::msg(Msg::Event(Event::Error {
                    error: error.to_owned(),
                    source: Box::new(Event::AddonsPulledFromAPI {
                        transport_urls: Default::default(),
                    }),
                }))
                .unchanged(),
            };

            // on successful AddonsApi result, unlock the addons if they have been locked
            // on failed AddonsApi result, lock the addons
            profile.addons_locked = result.is_err();
            let addons_locked_event = Event::UserAddonsLocked {
                addons_locked: profile.addons_locked,
            };
            let addons_locked_effects = Effects::msg(Msg::Event(addons_locked_event)).unchanged();

            addons_locked_effects.join(profile_effects)
        }
        Msg::Internal(Internal::UserAPIResult {
            request: APIRequest::GetUser { auth_key },
            result,
            overwritten,
        }) if *overwritten || profile.auth_key() == Some(auth_key) => match result {
            Ok(user) => match &mut profile.auth {
                Some(auth) if auth.user != *user => {
                    user.clone_into(&mut auth.user);
                    Effects::msg(Msg::Event(Event::UserPulledFromAPI { uid: profile.uid() }))
                        .join(Effects::msg(Msg::Internal(Internal::ProfileChanged)))
                }
                _ => {
                    let effects =
                        Effects::msg(Msg::Event(Event::UserPulledFromAPI { uid: profile.uid() }));
                    if *overwritten {
                        profile.auth = Some(Auth {
                            key: auth_key.clone(),
                            user: user.clone(),
                        });

                        effects.join(Effects::msg(Msg::Internal(Internal::ProfileChanged)))
                    } else {
                        effects.unchanged()
                    }
                }
            },
            Err(error) => {
                let session_expired_effects = match error {
                    CtxError::API(APIError { code, .. }) if *code == 1 => {
                        Effects::msg(Msg::Internal(Internal::Logout(false))).unchanged()
                    }
                    _ => Effects::none().unchanged(),
                };
                Effects::msg(Msg::Event(Event::Error {
                    error: error.to_owned(),
                    source: Box::new(Event::UserPulledFromAPI { uid: profile.uid() }),
                }))
                .unchanged()
                .join(session_expired_effects)
            }
        },
        Msg::Internal(Internal::DeleteAccountAPIResult(
            APIRequest::DeleteAccount { auth_key, .. },
            result,
        )) if profile.auth_key() == Some(auth_key) => match result {
            Ok(_) => Effects::msg(Msg::Internal(Internal::Logout(true))).unchanged(),
            Err(error) => Effects::msg(Msg::Event(Event::Error {
                error: error.to_owned(),
                source: Box::new(Event::UserAccountDeleted { uid: profile.uid() }),
            }))
            .unchanged(),
        },
        _ => Effects::none().unchanged(),
    }
}

/// Add-on that a streaming server provides.
fn is_server_addon(addon: &Descriptor) -> bool {
    is_server_addon_url(&addon.transport_url)
}

/// The account's add-ons as this device uses them: the ones of the central server are left out
/// while the server of this same device is the selected one, and the other way round. Those of
/// the central server stay in the account.
fn usable_addons(settings: &Settings, addons: &[Descriptor]) -> Vec<Descriptor> {
    let uses_this_device = is_this_device(&settings.streaming_server_url);
    addons
        .iter()
        .filter(|addon| {
            !is_server_addon(addon) || is_this_device(&addon.transport_url) == uses_this_device
        })
        .cloned()
        .collect()
}

/// Saves the add-ons in the account. Those of a server that are left out on this device, or not
/// back yet, stay as they are in the account.
fn push_addons_to_api<E: Env + 'static>(profile: &Profile, auth_key: &AuthKey) -> Effect {
    let addons = profile
        .addons
        .iter()
        .filter(|addon| !(is_server_addon(addon) && is_this_device(&addon.transport_url)))
        .cloned()
        .collect::<Vec<_>>();
    // Which ones a server has only that server knows, so the account is asked for the rest.
    let is_missing_server_addons = is_this_device(&profile.settings.streaming_server_url)
        || addons.iter().any(is_server_addon);
    let transport_urls = addons
        .iter()
        .map(|addon| &addon.transport_url)
        .cloned()
        .collect();
    let auth_key = auth_key.to_owned();
    let addons = if !is_missing_server_addons {
        future::ok(addons).boxed_env()
    } else {
        fetch_api::<E, _, _, _>(&APIRequest::AddonCollectionGet {
            auth_key: auth_key.to_owned(),
            update: true,
        })
        .map_err(CtxError::from)
        .and_then(|result| match result {
            APIResult::Ok(result) => future::ok(result),
            APIResult::Err(error) => future::err(CtxError::from(error)),
        })
        .map_ok(
            move |CollectionResponse {
                      addons: account_addons,
                      ..
                  }| {
                let mut addons = addons;
                for addon in account_addons {
                    if is_server_addon(&addon)
                        && !is_this_device(&addon.transport_url)
                        && !addons.iter().any(|a| a.manifest.id == addon.manifest.id)
                    {
                        addons.push(addon);
                    }
                }
                addons
            },
        )
        .boxed_env()
    };
    EffectFuture::Concurrent(
        addons
            .and_then(move |addons| {
                fetch_api::<E, _, _, SuccessResponse>(&APIRequest::AddonCollectionSet {
                    auth_key,
                    addons,
                })
                .map_err(CtxError::from)
                .and_then(|result| match result {
                    APIResult::Ok(result) => future::ok(result),
                    APIResult::Err(error) => future::err(CtxError::from(error)),
                })
            })
            .map(move |result| match result {
                Ok(_) => Msg::Event(Event::AddonsPushedToAPI { transport_urls }),
                Err(error) => Msg::Event(Event::Error {
                    error,
                    source: Box::new(Event::AddonsPushedToAPI { transport_urls }),
                }),
            })
            .boxed_env(),
    )
    .into()
}

/// Puts the add-ons of the streaming server in the account. The list is read from the account
/// first: the one on this device can be old, and saving it would remove add-ons.
fn push_server_addons_to_api<E: Env + 'static>(
    server_addons: Vec<Descriptor>,
    auth_key: &AuthKey,
) -> Effect {
    let auth_key = auth_key.to_owned();
    let transport_urls = server_addons
        .iter()
        .map(|addon| &addon.transport_url)
        .cloned()
        .collect::<Vec<_>>();
    EffectFuture::Concurrent(
        fetch_api::<E, _, _, CollectionResponse>(&APIRequest::AddonCollectionGet {
            auth_key: auth_key.to_owned(),
            update: true,
        })
        .map_err(CtxError::from)
        .and_then(|result| match result {
            APIResult::Ok(result) => future::ok(result),
            APIResult::Err(error) => future::err(CtxError::from(error)),
        })
        .and_then(move |CollectionResponse { mut addons, .. }| {
            addons.retain(|addon| {
                !server_addons
                    .iter()
                    .any(|server_addon| server_addon.manifest.id == addon.manifest.id)
            });
            addons.extend(server_addons);
            fetch_api::<E, _, _, SuccessResponse>(&APIRequest::AddonCollectionSet {
                auth_key,
                addons,
            })
            .map_err(CtxError::from)
            .and_then(|result| match result {
                APIResult::Ok(result) => future::ok(result),
                APIResult::Err(error) => future::err(CtxError::from(error)),
            })
        })
        .map(move |result| match result {
            Ok(_) => Msg::Event(Event::AddonsPushedToAPI { transport_urls }),
            Err(error) => Msg::Event(Event::Error {
                error,
                source: Box::new(Event::AddonsPushedToAPI { transport_urls }),
            }),
        })
        .boxed_env(),
    )
    .into()
}

fn pull_user_from_api<E: Env + 'static>(auth_key: &AuthKey, overwritten: bool) -> Effect {
    let request = APIRequest::GetUser {
        auth_key: auth_key.to_owned(),
    };
    EffectFuture::Concurrent(
        fetch_api::<E, _, _, _>(&request)
            .map_err(CtxError::from)
            .and_then(|result| match result {
                APIResult::Ok(result) => future::ok(result),
                APIResult::Err(error) => future::err(CtxError::from(error)),
            })
            .map(move |result| {
                Msg::Internal(Internal::UserAPIResult {
                    request,
                    result,
                    overwritten,
                })
            })
            .boxed_env(),
    )
    .into()
}

fn push_user_to_api<E: Env + 'static>(user: User, auth_key: &AuthKey) -> Effect {
    let uid = Some(user.id.to_owned());
    let request = APIRequest::SaveUser {
        auth_key: auth_key.to_owned(),
        user,
    };
    EffectFuture::Concurrent(
        fetch_api::<E, _, _, SuccessResponse>(&request)
            .map_err(CtxError::from)
            .and_then(|result| match result {
                APIResult::Ok(result) => future::ok(result),
                APIResult::Err(error) => future::err(CtxError::from(error)),
            })
            .map(move |result| match result {
                Ok(_) => Msg::Event(Event::UserPushedToAPI { uid }),
                Err(error) => Msg::Event(Event::Error {
                    error,
                    source: Box::new(Event::UserPushedToAPI { uid }),
                }),
            })
            .boxed_env(),
    )
    .into()
}

fn pull_addons_from_api<E: Env + 'static>(auth_key: &AuthKey) -> Effect {
    let request = APIRequest::AddonCollectionGet {
        auth_key: auth_key.to_owned(),
        update: true,
    };
    EffectFuture::Concurrent(
        fetch_api::<E, _, _, _>(&request)
            .map_err(CtxError::from)
            .and_then(|result| match result {
                APIResult::Ok(result) => future::ok(result),
                APIResult::Err(error) => future::err(CtxError::from(error)),
            })
            .map_ok(|CollectionResponse { addons, .. }| addons)
            .map(move |result| Msg::Internal(Internal::AddonsAPIResult(request, result)))
            .boxed_env(),
    )
    .into()
}

fn push_profile_to_storage<E: Env + 'static>(profile: &Profile) -> Effect {
    EffectFuture::Sequential(
        E::set_storage(PROFILE_STORAGE_KEY, Some(profile))
            .map(enclose!((profile.uid() => uid) move |result| match result {
                Ok(_) => Msg::Event(Event::ProfilePushedToStorage { uid }),
                Err(error) => Msg::Event(Event::Error {
                    error: CtxError::from(error),
                    source: Box::new(Event::ProfilePushedToStorage { uid }),
                })
            }))
            .boxed_env(),
    )
    .into()
}

fn delete_account<E: Env + 'static>(auth_key: &AuthKey, password: &Password) -> Effect {
    let request = APIRequest::DeleteAccount {
        auth_key: auth_key.to_owned(),
        password: password.to_owned(),
    };
    EffectFuture::Concurrent(
        fetch_api::<E, _, _, _>(&request)
            .map_err(CtxError::from)
            .and_then(|result| match result {
                APIResult::Ok(result) => future::ok(result),
                APIResult::Err(error) => future::err(CtxError::from(error)),
            })
            .map(move |result| Msg::Internal(Internal::DeleteAccountAPIResult(request, result)))
            .boxed_env(),
    )
    .into()
}

fn addon_upgrade_error_effects(addon: &Descriptor, error: OtherError) -> Effects {
    addon_action_error_effects(
        error,
        Event::AddonUpgraded {
            transport_url: addon.transport_url.to_owned(),
            id: addon.manifest.id.to_owned(),
        },
    )
}

fn addon_uninstall_error_effects(addon: &Descriptor, error: OtherError) -> Effects {
    addon_action_error_effects(
        error,
        Event::AddonUninstalled {
            transport_url: addon.transport_url.to_owned(),
            id: addon.manifest.id.to_owned(),
        },
    )
}

fn addon_install_error_effects(addon: &Descriptor, error: OtherError) -> Effects {
    addon_action_error_effects(
        error,
        Event::AddonInstalled {
            transport_url: addon.transport_url.to_owned(),
            id: addon.manifest.id.to_owned(),
        },
    )
}

fn addon_action_error_effects(error: OtherError, source: Event) -> Effects {
    Effects::msg(Msg::Event(Event::Error {
        error: CtxError::from(error),
        source: Box::new(source),
    }))
    .unchanged()
}
