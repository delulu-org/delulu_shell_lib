#![cfg(target_os = "android")]

use std::path::PathBuf;
use std::sync::OnceLock;

use jni::objects::{JClass, JString};
use jni::sys::jstring;
use jni::JNIEnv;
use serde_json::{json, Value};

use crate::bridge::CoreBridge;
use crate::deeplink;
use crate::engine;
use crate::runtime::mobile::{MobileInProcessRunner, MobileRuntimeConfig};
use crate::runtime::RuntimeSessionStore;

struct MobileRuntime {
    rt: tokio::runtime::Runtime,
    session_store: RuntimeSessionStore,
    bridge: CoreBridge,
}

static RUNTIME: OnceLock<MobileRuntime> = OnceLock::new();

fn str_arg<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args.get(key)
        .and_then(|v| v.as_str())
        .ok_or_else(|| format!("Missing string argument '{}'", key))
}

fn opt_str_arg(args: &Value, key: &str) -> Option<String> {
    args.get(key).and_then(|v| v.as_str()).map(|s| s.to_string())
}

async fn dispatch(rt: &MobileRuntime, cmd: &str, args: Value) -> Result<Value, String> {
    let b = &rt.bridge;
    match cmd {
        "get_core_session" => serde_json::to_value(rt.session_store.get().await).map_err(|e| e.to_string()),
        "parse_deep_link" => serde_json::to_value(deeplink::DeepLinkPayload::parse(str_arg(&args, "url")?))
            .map_err(|e| e.to_string()),
        "trigger_deep_link" => serde_json::to_value(deeplink::ingest_incoming_url(str_arg(&args, "url")?, None))
            .map_err(|e| e.to_string()),
        "take_pending_auth_callback" => serde_json::to_value(deeplink::take_pending_auth())
            .map_err(|e| e.to_string()),
        "take_pending_addon_install" => serde_json::to_value(deeplink::take_pending_addon_install())
            .map_err(|e| e.to_string()),

        // Account & Cloud Auth
        "account_get" => b.get_account().await,
        "account_create_local" => b.create_local_account(opt_str_arg(&args, "display_name")).await,
        "auth_logout" => b.logout_account().await,
        "auth_cloud_signup" => b.cloud_signup(str_arg(&args, "email")?, str_arg(&args, "password")?).await,
        "auth_cloud_login" => b.cloud_login(str_arg(&args, "email")?, str_arg(&args, "password")?).await,
        "auth_cloud_oauth_url" => b.cloud_oauth_url(str_arg(&args, "provider")?).await,
        "auth_cloud_callback" => {
            b.cloud_callback(
                opt_str_arg(&args, "url"),
                opt_str_arg(&args, "code"),
                opt_str_arg(&args, "state"),
                opt_str_arg(&args, "token_hash"),
                opt_str_arg(&args, "auth_type").or_else(|| opt_str_arg(&args, "type")),
            )
            .await
        }

        // Profiles
        "profiles_list" => b.list_profiles().await,
        "profiles_create" => {
            b.create_profile(
                str_arg(&args, "name")?,
                opt_str_arg(&args, "avatar_seed"),
                opt_str_arg(&args, "pin"),
            )
            .await
        }
        "profiles_setup" => {
            b.setup_local_onboarding(
                str_arg(&args, "name")?,
                opt_str_arg(&args, "avatar_seed"),
                opt_str_arg(&args, "pin"),
            )
            .await
        }
        "profiles_select" => b.select_profile(str_arg(&args, "profile_id")?, opt_str_arg(&args, "pin")).await,
        "profiles_update" => {
            b.update_profile(
                str_arg(&args, "profile_id")?,
                opt_str_arg(&args, "name"),
                opt_str_arg(&args, "avatar_seed"),
                opt_str_arg(&args, "pin"),
            )
            .await
        }
        "profiles_delete" => b.delete_profile(str_arg(&args, "profile_id")?, opt_str_arg(&args, "pin")).await,
        "profiles_set_pin" => {
            b.set_pin(
                str_arg(&args, "profile_id")?,
                opt_str_arg(&args, "pin"),
                opt_str_arg(&args, "current_pin"),
            )
            .await
        }
        "profiles_release" => b.release_profile(str_arg(&args, "profile_id")?).await,

        // Preferences & Playback / Library
        "preferences_get" => b.get_preferences().await,
        "preferences_update" => b.update_preferences(args.get("updates").cloned().unwrap_or(Value::Null)).await,
        "continue_watching_get" => b.get_continue_watching().await,
        "watched_get_history" => b.get_watched_history().await,
        "meta_status_get" => b.get_meta_status(str_arg(&args, "media_type")?, str_arg(&args, "tmdb_id")?).await,

        // Catalog & Addons (UID + Pagination + Updates)
        "catalog_get" => {
            let limit = args.get("limit").and_then(|v| v.as_u64()).map(|n| n as u32);
            let offset = args.get("offset").and_then(|v| v.as_u64()).map(|n| n as u32);
            b.get_catalog(
                opt_str_arg(&args, "addon_type").as_deref(),
                opt_str_arg(&args, "q").as_deref(),
                limit,
                offset,
            )
            .await
        }
        "catalog_refresh" => b.refresh_catalog().await,
        "catalog_sources_list" => b.list_catalog_sources().await,
        "catalog_source_add" => b.add_catalog_source(str_arg(&args, "url")?).await,
        "catalog_source_remove" => b.remove_catalog_source(str_arg(&args, "url")?).await,
        "addons_list" => {
            let limit = args.get("limit").and_then(|v| v.as_u64()).map(|n| n as u32);
            let offset = args.get("offset").and_then(|v| v.as_u64()).map(|n| n as u32);
            b.list_installed_addons(
                opt_str_arg(&args, "addon_type").as_deref(),
                opt_str_arg(&args, "q").as_deref(),
                limit,
                offset,
            )
            .await
        }
        "addons_custom_install" => {
            let force = args.get("force").and_then(|v| v.as_bool());
            b.custom_install_addon(str_arg(&args, "manifest_url")?, force).await
        }
        "addons_update_state_by_uid" => {
            let enabled = args.get("is_enabled").and_then(|v| v.as_bool()).ok_or("Missing is_enabled")?;
            b.update_addon_state_by_uid(str_arg(&args, "uid")?, enabled).await
        }
        "addons_uninstall_by_uid" => b.uninstall_addon_by_uid(str_arg(&args, "uid")?).await,
        "addons_get_health_by_uid" => b.get_addon_health_by_uid(str_arg(&args, "uid")?).await,
        "addons_set_api_key_by_uid" => {
            b.set_addon_api_key_by_uid(str_arg(&args, "uid")?, str_arg(&args, "api_key")?).await
        }
        "addons_delete_api_key_by_uid" => b.delete_addon_api_key_by_uid(str_arg(&args, "uid")?).await,
        "addons_verify_api_key_by_uid" => {
            b.verify_addon_api_key_by_uid(str_arg(&args, "uid")?, str_arg(&args, "api_key")?).await
        }
        "addons_check_updates" => b.check_addon_updates().await,
        "addons_check_update_by_uid" => b.check_addon_update_by_uid(str_arg(&args, "uid")?).await,
        "addons_update_by_uid" => b.update_addon_by_uid(str_arg(&args, "uid")?).await,

        // Engine feeds
        "get_home_feed" => serde_json::to_value(engine::layouts::home::get_home_feed().await?)
            .map_err(|e| e.to_string()),
        "get_movies_feed" => {
            let page = args.get("page").and_then(|v| v.as_u64()).unwrap_or(1) as u32;
            serde_json::to_value(engine::layouts::movies::get_movies_feed(page, opt_str_arg(&args, "mood")).await?)
                .map_err(|e| e.to_string())
        }
        "get_tv_feed" => {
            let page = args.get("page").and_then(|v| v.as_u64()).unwrap_or(1) as u32;
            serde_json::to_value(engine::layouts::tv::get_tv_feed(page, opt_str_arg(&args, "mood")).await?)
                .map_err(|e| e.to_string())
        }
        "get_details_feed" => {
            let id = args.get("id").and_then(|v| v.as_u64()).ok_or("Missing id")?;
            let mt = str_arg(&args, "media_type")?;
            serde_json::to_value(engine::layouts::details::get_details_feed(mt, id).await?)
                .map_err(|e| e.to_string())
        }

        _ => Err(format!("Unknown mobile shell command: {}", cmd)),
    }
}

fn to_jstring(env: &mut JNIEnv, s: String) -> jstring {
    env.new_string(s)
        .map(|js| js.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

#[cfg(target_arch = "arm")]
unsafe extern "C" fn sigsys_futex_fallback(
    _sig: libc::c_int,
    info: *mut libc::siginfo_t,
    ucontext: *mut libc::c_void,
) {
    if !info.is_null() && !ucontext.is_null() {
        let uc = &mut *(ucontext as *mut libc::ucontext_t);
        // SYS_futex_time64 = 422 on 32-bit ARM; return -ENOSYS (-38) so std falls back to 32-bit futex.
        if uc.uc_mcontext.arm_r7 == 422 {
            uc.uc_mcontext.arm_r0 = (-38i32) as libc::c_ulong;
        }
    }
}

#[cfg(target_arch = "arm")]
fn install_futex_time64_fallback() {
    unsafe {
        let mut sa: libc::sigaction = std::mem::zeroed();
        sa.sa_sigaction = sigsys_futex_fallback as *const () as usize;
        sa.sa_flags = libc::SA_SIGINFO | libc::SA_RESTART;
        libc::sigaction(libc::SIGSYS, &sa, std::ptr::null_mut());
    }
}

#[no_mangle]
pub extern "system" fn Java_com_delulu_mobile_DeluluShellModule_nativeInit(
    mut env: JNIEnv,
    _class: JClass,
    cache_dir: JString,
    data_dir: JString,
) -> jstring {
    #[cfg(target_arch = "arm")]
    install_futex_time64_fallback();
    let cache_str: String = match env.get_string(&cache_dir) {
        Ok(s) => s.into(),
        Err(e) => return to_jstring(&mut env, json!({"ok": false, "error": e.to_string()}).to_string()),
    };
    let data_str: String = match env.get_string(&data_dir) {
        Ok(s) => s.into(),
        Err(e) => return to_jstring(&mut env, json!({"ok": false, "error": e.to_string()}).to_string()),
    };

    if RUNTIME.get().is_some() {
        return to_jstring(&mut env, json!({"ok": true}).to_string());
    }

    let rt = match tokio::runtime::Builder::new_multi_thread().enable_all().build() {
        Ok(r) => r,
        Err(e) => return to_jstring(&mut env, json!({"ok": false, "error": e.to_string()}).to_string()),
    };

    let cache_path = PathBuf::from(cache_str);
    let data_path = PathBuf::from(data_str);
    engine::disk_cache::init_cache_root(cache_path.clone());

    let session_store = RuntimeSessionStore::new();
    let bridge = CoreBridge::new(session_store.clone());

    let res = rt.block_on(async {
        let runner = MobileInProcessRunner::new(MobileRuntimeConfig {
            data_dir: data_path,
            cache_dir: cache_path,
            port: 0,
            auth_token: None,
        });
        let session = runner.start().await?;
        session_store.set(session).await;
        Ok::<(), String>(())
    });

    if let Err(e) = res {
        return to_jstring(&mut env, json!({"ok": false, "error": e}).to_string());
    }

    let _ = RUNTIME.set(MobileRuntime {
        rt,
        session_store,
        bridge,
    });
    to_jstring(&mut env, json!({"ok": true}).to_string())
}

#[no_mangle]
pub extern "system" fn Java_com_delulu_mobile_DeluluShellModule_nativeInvoke(
    mut env: JNIEnv,
    _class: JClass,
    cmd: JString,
    args_json: JString,
) -> jstring {
    let cmd_str: String = match env.get_string(&cmd) {
        Ok(s) => s.into(),
        Err(e) => return to_jstring(&mut env, json!({"ok": false, "error": e.to_string()}).to_string()),
    };
    let args_str: String = match env.get_string(&args_json) {
        Ok(s) => s.into(),
        Err(e) => return to_jstring(&mut env, json!({"ok": false, "error": e.to_string()}).to_string()),
    };

    let Some(runtime) = RUNTIME.get() else {
        return to_jstring(
            &mut env,
            json!({"ok": false, "error": "Delulu mobile runtime not initialized"}).to_string(),
        );
    };

    let args: Value = serde_json::from_str(&args_str).unwrap_or(Value::Null);
    let out = runtime.rt.block_on(dispatch(runtime, &cmd_str, args));
    let payload = match out {
        Ok(data) => json!({"ok": true, "data": data}),
        Err(error) => json!({"ok": false, "error": error}),
    };
    to_jstring(&mut env, payload.to_string())
}
