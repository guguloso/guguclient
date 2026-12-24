//! Player tools (`tools:*`): Roblox's own settings file, running sessions,
//! FastFlag profiles/imports, server regions, companion apps, log cleanup,
//! desktop shortcuts and a self-check.
//!
//! Behaviour ideas come from Corestrap, Froststrap and ExploitStrap; see
//! `THIRD_PARTY_NOTICES.md` for what each one inspired.

pub mod capture_block;
pub mod channels;
pub mod companions;
pub mod doctor;
pub mod flags;
pub mod log_cleaner;
pub mod regions;
pub mod roblox_settings;
pub mod sessions;
pub mod shortcuts;

use std::sync::Arc;

use serde_json::{json, Map, Value};

use crate::ipc::Router;
use crate::state::AppState;

#[derive(Default)]
pub struct ToolsState {
    pub allowlist: flags::AllowlistCache,
    pub companions: companions::Companions,
    pub regions: regions::RegionCache,
}

/// `{ ok: true, ...extra }`.
fn ok(extra: Value) -> Value {
    let mut out = json!({ "ok": true });
    if let (Some(out), Value::Object(extra)) = (out.as_object_mut(), extra) {
        out.extend(extra);
    }
    out
}

/// `{ ok: false, code, message }`; the UI translates `code`.
fn fail(code: &str, message: impl std::fmt::Display) -> Value {
    json!({ "ok": false, "code": code, "message": message.to_string() })
}

pub fn start(state: &Arc<AppState>) {
    log_cleaner::run_on_startup(state);
    sessions::start_title_guard(state);
}

pub fn register(router: &mut Router) {
    router
        .handle("tools:getRobloxSettings", |_, _| async move { Ok(roblox_settings::snapshot()) })
        .handle("tools:setRobloxSettings", |_, args| async move {
            let patch: Map<String, Value> = args.get(0)?;
            Ok(match roblox_settings::apply(&patch) {
                Ok(()) => ok(roblox_settings::snapshot()),
                Err((code, message)) => fail(code, message),
            })
        })
        .handle("tools:lockRobloxSettings", |_, args| async move {
            let locked: bool = args.get(0)?;
            Ok(match roblox_settings::set_locked(locked) {
                Ok(()) => ok(roblox_settings::snapshot()),
                Err((code, message)) => fail(code, message),
            })
        })
        .handle("tools:restoreRobloxSettings", |_, _| async move {
            Ok(match roblox_settings::restore() {
                Ok(()) => ok(roblox_settings::snapshot()),
                Err((code, message)) => fail(code, message),
            })
        })
        .handle("tools:getSessions", |ctx, _| async move { Ok(sessions::list(&ctx.state)) })
        .handle("tools:closeSession", |ctx, args| async move {
            let pid: u32 = args.get(0)?;
            Ok(sessions::close(&ctx.state, pid))
        })
        .handle("tools:tileSessions", |_, _| async move { Ok(sessions::tile()) })
        .handle("tools:getCaptureBlock", |_, _| async move { Ok(capture_block::is_blocked()) })
        .handle("tools:setCaptureBlock", |_, args| async move {
            let blocked: bool = args.get(0)?;
            Ok(match capture_block::set_blocked(blocked) {
                Ok(()) => ok(json!({ "blocked": capture_block::is_blocked() })),
                Err(message) => fail("captureBlockFailed", message),
            })
        })
        .handle("tools:cleanLogs", |ctx, args| async move {
            let days: u64 = args.get(0)?;
            Ok(log_cleaner::clean(&ctx.state, days))
        })
        .handle("tools:pickCompanion", |_, _| async move { Ok(companions::pick().await) })
        .handle("tools:getFlagAllowlist", |ctx, args| async move {
            let refresh: Option<bool> = args.opt(0)?;
            Ok(flags::allowlist(&ctx.state, refresh.unwrap_or(false)).await)
        })
        .handle("tools:getFlagSources", |_, _| async move { Ok(flags::sources()) })
        .handle("tools:importFlags", |_, args| async move {
            let source: Option<String> = args.opt(0)?;
            Ok(match flags::import(source.as_deref()).await {
                Ok(Some(flags)) => ok(json!({ "flags": flags })),
                Ok(None) => Value::Null,
                Err(message) => fail("flagImportFailed", message),
            })
        })
        .handle("tools:getFlagProfiles", |ctx, _| async move { Ok(flags::profiles(&ctx.state)) })
        .handle("tools:saveFlagProfile", |ctx, args| async move {
            let name: String = args.get(0)?;
            let values: Map<String, Value> = args.get(1)?;
            flags::save_profile(&ctx.state, &name, values)
        })
        .handle("tools:deleteFlagProfile", |ctx, args| async move {
            let name: String = args.get(0)?;
            flags::delete_profile(&ctx.state, &name)
        })
        .handle("tools:getServerRegions", |ctx, args| async move {
            let place: u64 = args.get(0)?;
            let servers: Vec<String> = args.get(1)?;
            Ok(regions::lookup(&ctx.state, place, &servers).await)
        })
        .handle("tools:createShortcut", |ctx, args| async move {
            let target: String = args.get(0)?;
            Ok(match shortcuts::create(&ctx.state, &target).await {
                Ok(name) => ok(json!({ "name": name })),
                Err((code, message)) => fail(code, message),
            })
        })
        .handle("tools:addChannel", |ctx, args| async move {
            let name: String = args.get(0)?;
            Ok(match channels::add(&ctx.state, &name).await {
                Ok(version) => ok(json!({ "version": version })),
                Err((code, message)) => fail(code, message),
            })
        })
        .handle("tools:runDoctor", |ctx, _| async move { Ok(doctor::run(&ctx.state).await) });
}
