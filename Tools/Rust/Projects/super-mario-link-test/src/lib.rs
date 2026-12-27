//! Independent Aegis-native prototype. No companion-spawner dependency.
//! Offsets and ABI are for SSBU 13.0.5 only; verify before installing ANY hooks.
#[macro_use]
mod diagnostics;
mod exit_trace;
mod article_costume;
mod shared_resource;
mod config;
mod options;
mod live_settings;
mod native_settings;
mod native_ui;
mod hud_costume;
mod policy;
mod menu_protocol;
mod css_frontend;
mod css_display;
mod css_layout;
mod css_layout_runtime;
mod css_state;
mod css_labels;
mod css_ready;
mod css_match;
mod css_loading;
mod css_preferences;
mod native_compat;
mod lineup;
mod menu_settings;
mod swap_input;
mod final_smash_guard;
mod swap_button_filter;
mod swap_feedback;
mod grab_swap;
mod egg_swap;
mod retained_state;
mod recovery_budget;
mod state_handoff;
mod result_costume;

use config::{PairConfig, CONFIG_PATH};

use policy::*;
use skyline::hooks::{getRegionAddress, InlineCtx, Region};
use smash::{
    app::{self, lua_bind::*, sv_information},
    lib::lua_const::*,
    lua2cpp::L2CFighterCommon,
};
use smashline::{Agent, Main};
use std::{
    fs::OpenOptions,
    io::Write,
    sync::atomic::{AtomicU32, Ordering},
};

#[cfg(feature = "verbose-trace")]
use std::sync::atomic::AtomicU64;

extern "C" {
    #[link_name = "_ZN3lib9SingletonIN3app14FighterManagerEE9instance_E"]
    static FIGHTER_MANAGER: *mut app::FighterManager;
}

const TRACE: &str = "sd:/ultimate/super-mario-elephant-forms.txt";
fn lineup() -> &'static css_state::MatchLineup { css_match::active() }
static REQUESTS: [AtomicU32; 8] = [const { AtomicU32::new(0) }; 8];
static COOLDOWNS: [AtomicU32; 8] = [const { AtomicU32::new(0) }; 8];
#[cfg(feature = "verbose-trace")]
static OBSERVED: [AtomicU32; 8] = [const { AtomicU32::new(u32::MAX) }; 8];
// 0 = none; 1/2/3 = the requested member + 1. Only our own accepted requests may
// supply the native transformation-complete acknowledgement.
static PENDING: [AtomicU32; 8] = [const { AtomicU32::new(0) }; 8];
#[cfg(feature = "verbose-trace")]
static TRANSITION_SEEN: [AtomicU32; 8] = [const { AtomicU32::new(u32::MAX) }; 8];
#[cfg(feature = "verbose-trace")]
static TRANSITION_TICKS: [AtomicU32; 8] = [const { AtomicU32::new(0) }; 8];
#[cfg(feature = "verbose-trace")]
static BLOCKED_SWAP_REPORTS: [AtomicU32; 8] = [const { AtomicU32::new(0) }; 8];
#[cfg(feature = "verbose-trace")]
static HUD_COLOR_REPORTS: AtomicU32 = AtomicU32::new(0);
#[cfg(feature = "verbose-trace")]
static HUD_REQUEST_SEEN: [AtomicU64; 8] = [const { AtomicU64::new(u64::MAX) }; 8];
#[cfg(feature = "verbose-trace")]
static HUD_DRAW_SEEN: [AtomicU64; 8] = [const { AtomicU64::new(u64::MAX) }; 8];
#[cfg(feature = "verbose-trace")]
static HUD_PATHS: AtomicU32 = AtomicU32::new(0);

// Resolve the HUD's recorded FighterEntryID, NOT an assumed equality between
// screen-panel index and battle entry. The native renderer uses this exact
// snapshot pointer/index pair at 0x141a9dc..0x141a9ec. This helper is only called
// with the controller passed by native HUD methods, never a cached pointer.
unsafe fn hud_owner(controller: *const u8) -> Option<(usize, u32, Option<&'static PairConfig>, u32)> {
    if controller.is_null() {
        return None;
    }
    let index: u32 = read(controller, 0xd8);
    let snapshot: *const u8 = read(controller, 0xc8);
    if index >= 8 || snapshot.is_null() {
        return None;
    }
    let id: u32 = read(snapshot, index as usize * 0x1d8 + 0x50);
    if id >= 8 || FIGHTER_MANAGER.is_null() {
        return Some((index as usize, id, None, u32::MAX));
    }
    let entry = FighterManager::get_fighter_entry(FIGHTER_MANAGER, app::FighterEntryID(id as i32))
        as *const u8;
    let cfg = entry_pair(entry).filter(|cfg| read::<u32>(entry, 0xe0) == id && read::<u64>(entry, 0x4150) == cfg.count() as u64);
    let member = if cfg.is_some() {
        read::<u8>(entry, 0x5918) as u32
    } else {
        u32::MAX
    };
    Some((index as usize, id, cfg, member))
}

unsafe fn repair_hud_request(controller: *mut u8, _path: u32) {
    #[cfg(feature = "verbose-trace")]
    if HUD_PATHS.fetch_or(_path, Ordering::Relaxed) & _path == 0 {
        trace!(&format!("HUD_PATH request state={} reached", _path));
    }
    let Some((_index, _id, Some(cfg), _member)) = hud_owner(controller) else {
        return;
    };
    let tag: u64 = read(controller, 0x110);
    let native_color: u32 = read(controller, 0x118);
    if tag >> 56 != 0xc1 || tag & 0xff_ffff_ffff == 0 {
        return;
    }
    let corrected = hud_costume::corrected_color(cfg, true, tag, native_color);
    #[cfg(feature = "verbose-trace")]
    let key = hud_costume::report_key(tag, native_color, true, _member);
    #[cfg(feature = "verbose-trace")]
    if HUD_REQUEST_SEEN[_index].swap(key, Ordering::Relaxed) != key
        && HUD_COLOR_REPORTS.fetch_add(1, Ordering::Relaxed) < 64
    {
        trace!(&format!("HUD_REQUEST panel={} entry={} ours={} _member={} tag={:#x} native=c{:02} desired=c{:02} correction={:?}",
            _index, _id, true, _member, tag, native_color, cfg.swap_costume, corrected));
    }
    if let Some(color) = corrected {
        // Only the NEW request, before native dirty comparison / queue / wait.
        // Never edit displayed/pending identities whose resources are owned.
        write(controller, 0x118, color);
    }
}

#[skyline::hook(offset = 0x0141_9744, inline)]
unsafe fn battle_hud_request_costume(ctx: &mut InlineCtx) {
    repair_hud_request(ctx.registers[0].x() as *mut u8, 1);
}

#[skyline::hook(offset = 0x0141_9ac0, inline)]
unsafe fn battle_hud_pending_request_costume(ctx: &mut InlineCtx) {
    repair_hud_request(ctx.registers[0].x() as *mut u8, 2);
}

// Observe the actual chara_4 draw, including unchanged/rejected requests. The
// failed v0.2.7 logged only successful corrections, concealing all other paths.
// This hook changes no registers, descriptors, resource handles or gameplay.
#[cfg(feature = "verbose-trace")]
#[skyline::hook(offset = 0x0141_aa70, inline)]
unsafe fn battle_hud_draw_report(ctx: &mut InlineCtx) {
    if HUD_PATHS.fetch_or(4, Ordering::Relaxed) & 4 == 0 {
        trace!("HUD_PATH portrait draw reached");
    }
    let descriptor = ctx.registers[2].x() as *const u8;
    if descriptor.is_null() {
        return;
    }
    let Some((index, id, Some(cfg), member)) = hud_owner(ctx.registers[19].x() as *const u8) else {
        return;
    };
    let tag: u64 = read(descriptor, 0);
    let color: u32 = read(descriptor, 8);
    let key = hud_costume::report_key(tag, color, true, member);
    if HUD_DRAW_SEEN[index].swap(key, Ordering::Relaxed) != key
        && HUD_COLOR_REPORTS.fetch_add(1, Ordering::Relaxed) < 64
    {
        trace!(&format!("HUD_DRAW panel={} entry={} ours={} member={} tag={:#x} costume=c{:02} configured_swap=c{:02}",
            index, id, true, member, tag, color, cfg.swap_costume));
    }
}

fn trace(message: &str) {
    skyline::println!("[aegis_native] {}", message);
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(TRACE) {
        let _ = writeln!(file, "{}", message);
    }
}

unsafe fn read<T: Copy>(address: *const u8, offset: usize) -> T {
    std::ptr::read_unaligned(address.add(offset).cast::<T>())
}

unsafe fn write<T>(address: *mut u8, offset: usize, value: T) {
    std::ptr::write_unaligned(address.add(offset).cast::<T>(), value);
}

unsafe fn custom_entry(entry: *const u8) -> bool {
    entry_pair(entry).is_some()
}

unsafe fn entry_pair(entry: *const u8) -> Option<&'static PairConfig> {
    if entry.is_null() { return None; }
    lineup().for_entry(read(entry, 0x18), read(entry, 0x14), read(entry, 0x28))
}

// Every native caller gets the same ordered package, including CSS resource
// preparation and match descriptor construction. The return value populates
// descriptor +0x14, while the native caller retains +0x28 == 1.
#[skyline::hook(offset = 0x0065_dbc0)]
unsafe fn member_list(kind: u32, out: *mut u32) -> u32 {
    if !out.is_null() && css_match::expansion_enabled() && !css_loading::suppress_members() {
        if let Some(cfg) = lineup().for_main(kind) {
            std::ptr::copy_nonoverlapping(cfg.members.as_ptr(), out, cfg.members.len());
            return cfg.count();
        }
    }
    original!()(kind, out)
}

// This is the late initializer that clears and recomputes +0x591f. A hook on
// the earlier 0x654870 constructor is insufficient: its flags are overwritten.
#[skyline::hook(offset = 0x0065_4dc0)]
unsafe fn initialize_entry(entry: *mut u8) {
    let custom = custom_entry(entry);
    original!()(entry);
    if custom {
        write(entry, 0x591f, AEGIS_FLAGS);
        let id: u32 = read(entry, 0xe0);
        exit_trace::event(&format!("entry-initialized entry={} main_color=c{:02}", id, read::<u8>(entry, 0x41)));
        if id < 8 {
            state_handoff::reset(id as usize, entry as usize);
            #[cfg(feature = "verbose-trace")]
            REQUESTS[id as usize].store(0, Ordering::Relaxed);
            COOLDOWNS[id as usize].store(0, Ordering::Relaxed);
            #[cfg(feature = "verbose-trace")]
            OBSERVED[id as usize].store(u32::MAX, Ordering::Relaxed);
            PENDING[id as usize].store(0, Ordering::Relaxed);
            #[cfg(feature = "verbose-trace")]
            TRANSITION_SEEN[id as usize].store(u32::MAX, Ordering::Relaxed);
            #[cfg(feature = "verbose-trace")]
            TRANSITION_TICKS[id as usize].store(0, Ordering::Relaxed);
        }
        trace!(&format!(
            "INIT entry={} ptr={:#x} variants=2 active_count=1 flags=0x64",
            id, entry as usize
        ));
    }
}

unsafe fn custom_loader(loader: *const u8) -> bool {
    loader_pair(loader).is_some()
}

unsafe fn loader_pair(loader: *const u8) -> Option<&'static PairConfig> {
    if loader.is_null() { return None; }
    lineup().for_loader(read(loader, 0x58), read(loader, 0x50))
}

// All native article resource users (params, model/motion and cleanup) consume
// the costume cached at weapon+0x9a. Without this correction partner c06 files
// are queued but articles look up the main's c00 key; 0x17def60 then dispatches
// through the missing model-resource object during 0x339fee0 initialization.
//
// At this STORE: x19=Weapon, w8=color, w21=ORIGINAL encoded entry argument.
// Preserve explicit-color/special-owner paths. The native owner-kind table is
// bounds-checked and digest-verified BEFORE hooks install. Never treat weapon
// kind as fighter kind, assume the active form owns it, or mutate shared color.
#[skyline::hook(offset = 0x033a_0604, inline)]
unsafe fn partner_article_cached_costume(ctx: &mut InlineCtx) {
    let encoded_entry = ctx.registers[21].w();
    let weapon = ctx.registers[19].x() as *const u8;
    if encoded_entry >= 8 || weapon.is_null() {
        return;
    }
    let weapon_kind: u32 = read(weapon, 0xc);
    if weapon_kind >= article_costume::WEAPON_KIND_COUNT
        || read::<u32>(weapon, 0x10) != encoded_entry
    {
        return;
    }
    let base = getRegionAddress(Region::Text) as *const u8;
    let manager: *const u8 = read(base, article_costume::RESOURCE_MANAGER_GLOBAL);
    if manager.is_null() {
        return;
    }
    // Same chain as native 0x33a0598..0x339fff8 and Smashline's
    // get_costume_from_entry_id: manager->loader[entry] at +0xe8.
    let loader: *const u8 = read(manager, 0xe8 + encoded_entry as usize * 8);
    let Some(cfg) = loader_pair(loader) else { return; };
    let owner: u32 = read(
        base,
        article_costume::WEAPON_OWNER_TABLE + weapon_kind as usize * 4,
    );
    if let Some(color) = shared_resource::color(true, owner) {
        let old_color = ctx.registers[8].w();
        ctx.registers[8].set_w(color);
        trace!(&format!("SHARED article entry={} weapon={:#x} native=c{:02} helper=c{:02}",
            encoded_entry, weapon_kind, old_color, color));
        return;
    }
    if let Some(color) = article_costume::partner_article_color(
        cfg,
        encoded_entry,
        true,
        Some(owner),
    ) {
        let old_color = ctx.registers[8].w();
        ctx.registers[8].set_w(color);
        trace!(&format!(
            "COSTUME article entry={} weapon={:#x} resource_owner={:#x} native=c{:02} partner=c{:02}",
            encoded_entry, weapon_kind, owner, old_color, color
        ));
    }
}

// Native 0x17e64d0 queues resources separately for each actual kind (w19),
// but derives color w27 from the primary loader's +0x64. Change only that
// per-call register, after native ROB/Mii normalization; never mutate the
// loader shared by its asynchronous resource jobs or the selected CSS color.
#[skyline::hook(offset = 0x017e_6554, inline)]
unsafe fn preload_partner_costume(ctx: &mut InlineCtx) {
    let loader = ctx.registers[20].x() as *const u8;
    let kind = ctx.registers[19].w();
    let Some(cfg) = loader_pair(loader) else { return; };
    if let Some(color) = cfg.alternate_color(kind) {
        ctx.registers[27].set_w(color);
        trace!(&format!(
            "COSTUME preload kind={:#x} main_css=c{:02} partner=c{:02}",
            kind,
            read::<u32>(loader, 0x64),
            cfg.swap_costume
        ));
    }
}

// Queuing and retrieving are separate: 0x17e88d0 reconstructs a resource path
// from loader+0x64 even after 0x17e64d0 queued a different partner costume.
// At this merge point x1 is still the loader, w20 is the requested kind,
// w3 is the resource type and w4 is the normalized color. Override w4 only;
// native dispatch still handles common/no-color paths. EIA's shared Element
// helper uses c00 independently of the real fighters' selected costumes.
#[skyline::hook(offset = 0x017e_8910, inline)]
unsafe fn resolve_partner_costume(ctx: &mut InlineCtx) {
    let loader = ctx.registers[1].x() as *const u8;
    let kind = ctx.registers[20].w();
    let Some(cfg) = loader_pair(loader) else { return; };
    if let Some(color) = shared_resource::color(true, kind) {
        ctx.registers[4].set_w(color);
        trace!(&format!("SHARED lookup resource={:#x} main_css=c{:02} helper=c{:02}",
            ctx.registers[3].w(), read::<u32>(loader, 0x64), color));
        return;
    }
    if let Some(color) = cfg.alternate_color(kind) {
        ctx.registers[4].set_w(color);
        trace!(&format!(
            "COSTUME lookup kind={:#x} resource={:#x} main_css=c{:02} partner=c{:02}",
            kind,
            ctx.registers[3].w(),
            read::<u32>(loader, 0x64),
            cfg.swap_costume
        ));
    }
}

// Several native consumers bypass 0x17e88d0 and read loader+0x64 again.
// Redirect their LOCAL color operand, never the asynchronous shared loader.
// Kind/register provenance differs by site; each wrapper below has its own
// instruction guards. Main, unrelated entries and shared Element stay native.
unsafe fn partner_local_costume(
    ctx: &mut InlineCtx,
    loader: *const u8,
    kind: u32,
    color_register: usize,
    site: &str,
) {
    let Some(cfg) = loader_pair(loader) else { return; };
    if let Some(color) = cfg.alternate_color(kind) {
        ctx.registers[color_register].set_w(color);
        trace!(&format!(
            "COSTUME local {} kind={:#x} main_css=c{:02} partner=c{:02}",
            site,
            kind,
            read::<u32>(loader, 0x64),
            cfg.swap_costume
        ));
    }
}

// The model.numdlb resolver is SEPARATE from the general resource getter.
// Correct its incoming costume before its special color-1 branch, and its
// normal path after it independently reloads loader+0x64. Both sites retain
// x1=loader, w2=actual kind, w3=color; no model/file handle is replaced.
#[skyline::hook(offset = 0x017e_99ec, inline)]
unsafe fn partner_model_input_costume(ctx: &mut InlineCtx) {
    let loader = ctx.registers[1].x() as *const u8;
    let kind = ctx.registers[2].w();
    partner_local_costume(ctx, loader, kind, 3, "model-input");
}

#[skyline::hook(offset = 0x017e_9b00, inline)]
unsafe fn partner_model_path_costume(ctx: &mut InlineCtx) {
    let loader = ctx.registers[1].x() as *const u8;
    let kind = ctx.registers[2].w();
    partner_local_costume(ctx, loader, kind, 3, "model-path");
}

// Common body setup formats fighter/{kind}/motion/body/cXX/motion_list.bin
// itself. x20=loader; x8 retains the actual kind loaded from body+0xc.
// The normalized color is w4, NOT the body kind or resource handle.
#[skyline::hook(offset = 0x0060_c144, inline)]
unsafe fn partner_motion_list_costume(ctx: &mut InlineCtx) {
    let loader = ctx.registers[20].x() as *const u8;
    let kind = ctx.registers[8].w();
    partner_local_costume(ctx, loader, kind, 4, "motion-list");
}

// Two further body resource requests call the formatter directly (types 0x24
// and 0x10). At both sites w1 is the actual body kind; x20 is still its loader.
#[skyline::hook(offset = 0x0060_d6a8, inline)]
unsafe fn partner_body_resource_24_costume(ctx: &mut InlineCtx) {
    let loader = ctx.registers[20].x() as *const u8;
    let kind = ctx.registers[1].w();
    partner_local_costume(ctx, loader, kind, 3, "body-resource-24");
}

#[skyline::hook(offset = 0x0060_d9bc, inline)]
unsafe fn partner_body_resource_10_costume(ctx: &mut InlineCtx) {
    let loader = ctx.registers[20].x() as *const u8;
    let kind = ctx.registers[1].w();
    partner_local_costume(ctx, loader, kind, 3, "body-resource-10");
}

// Sound module caches color at +0x7ec independently of resolved sound files.
// This object is NOT a Fighter body: its kind is at +0x10, entry ID at +0x14.
#[skyline::hook(offset = 0x006e_6d28, inline)]
unsafe fn partner_sound_init_costume(ctx: &mut InlineCtx) {
    let loader = ctx.registers[20].x() as *const u8;
    let module = ctx.registers[19].x() as *const u8;
    if !module.is_null() {
        let kind: u32 = read(module, 0x10);
        partner_local_costume(ctx, loader, kind, 8, "sound-init");
    }
}

#[skyline::hook(offset = 0x006e_65c8, inline)]
unsafe fn partner_sound_refresh_costume(ctx: &mut InlineCtx) {
    // At the cache STORE, x1=x21=loader and w2 was loaded from module+0x10.
    let loader = ctx.registers[1].x() as *const u8;
    let kind = ctx.registers[2].w();
    partner_local_costume(ctx, loader, kind, 8, "sound-refresh");
}

// Acquisition at 0x607e1c was corrected already; release must use the SAME
// costume key. x27=loader, w20=actual body kind, w2=color for 0x17ef130.
// Do not change descriptor x22 or reference counts directly.
#[skyline::hook(offset = 0x0061_1b94, inline)]
unsafe fn partner_parameter_release_costume(ctx: &mut InlineCtx) {
    let loader = ctx.registers[27].x() as *const u8;
    let kind = ctx.registers[20].w();
    partner_local_costume(ctx, loader, kind, 2, "parameter-release");
}

// Read-only construction boundary: distinguish a failed body from a failed
// shared changer in the trace, without replacing or skipping either call.
#[cfg(feature = "verbose-trace")]
#[skyline::hook(offset = 0x0065_8b4c, inline)]
unsafe fn report_created_body(ctx: &mut InlineCtx) {
    let entry = ctx.registers[19].x() as *const u8;
    let member = ctx.registers[20].x() as usize;
    let Some(cfg) = entry_pair(entry) else { return; };
    if member < cfg.count() as usize {
        trace!(&format!(
            "BODY created entry={} member={} kind={:#x} ptr={:#x}",
            read::<u32>(entry, 0xe0),
            member,
            cfg.members[member],
            ctx.registers[0].x()
        ));
    }
}

// Fighter setup acquires per-costume parameter data and binds its resource
// object in two separate calls. Both must agree with the early queue above.
// x24 stays the resource loader, but the kind lives in DIFFERENT registers.
// The Aegis branch overwrites w25 with a resource handle at 0x607bd0;
// later 0x607e9c overwrites it again with the member index (0/1).
// Neither value is a fighter kind. Never use w25 to gate these hooks.
unsafe fn partner_setup_costume(ctx: &mut InlineCtx, kind: u32, register: usize) {
    let loader = ctx.registers[24].x() as *const u8;
    let Some(cfg) = loader_pair(loader) else { return; };
    if let Some(color) = cfg.alternate_color(kind) {
        ctx.registers[register].set_w(color);
        trace!(&format!(
            "COSTUME setup arg=w{} kind={:#x} main_css=c{:02} partner=c{:02}",
            register,
            kind,
            read::<u32>(loader, 0x64),
            cfg.swap_costume
        ));
    }
}

#[skyline::hook(offset = 0x0060_7e1c, inline)]
unsafe fn partner_parameter_costume(ctx: &mut InlineCtx) {
    // w22 is the parameter kind; native code copies it to argument w1.
    let kind = ctx.registers[22].w();
    partner_setup_costume(ctx, kind, 2);
}

#[skyline::hook(offset = 0x0060_7f24, inline)]
unsafe fn partner_resource_costume(ctx: &mut InlineCtx) {
    // w2 was loaded from loader.members[member_index] at 0x607eb8.
    // Preserve w25: the native callee needs it as an INDEX in argument w5.
    let kind = ctx.registers[2].w();
    partner_setup_costume(ctx, kind, 3);
}

// Native common body initialization copies info+0x51 into WorkModule COLOR.
// Use this body's configured color, including initialization of an inactive
// member. Regular standalone selection of the partner must remain untouched.
#[skyline::hook(offset = 0x0062_28a0, inline)]
unsafe fn member_work_costume(ctx: &mut InlineCtx) {
    let body = ctx.registers[19].x() as *const u8;
    if body.is_null() || FIGHTER_MANAGER.is_null() {
        return;
    }
    let id: i32 = read(body, 0x10);
    if !(0..8).contains(&id) {
        return;
    }
    let entry =
        FighterManager::get_fighter_entry(FIGHTER_MANAGER, app::FighterEntryID(id)) as *const u8;
    let Some(cfg) = entry_pair(entry) else { return; };
    if ctx.registers[25].x() != entry.add(0xf0) as u64 {
        return;
    }
    let kind: u32 = read(body, 0xc);
    if !pair_member_kind(cfg, kind) {
        return;
    }
    let selected = read::<u8>(entry, 0x41) as u32;
    let color = cfg.costume_for(kind, selected);
    ctx.registers[1].set_w(color);
    trace!(&format!(
        "COSTUME work entry={} kind={:#x} main_css=c{:02} body=c{:02}",
        id, kind, selected, color
    ));
}

// Information color is active-form presentation; entry+0x41 is the immutable
// match/CSS selection. Updating the former before activation keeps native HUD
// and result consumers aligned without changing the main's respawn costume.
unsafe fn select_active_costume(entry: *mut u8) {
    let Some(cfg) = entry_pair(entry) else { return; };
    let member = read::<u8>(entry, 0x5918) as usize;
    if member >= cfg.count() as usize || read::<u64>(entry, 0x4150) != cfg.count() as u64 {
        return;
    }
    let body: *const u8 = read(entry, 0x4160 + member * 8);
    let data: *mut u8 = read(entry, 0xf8);
    if body.is_null() || data.is_null() || read::<u32>(body, 0xc) != cfg.members[member] {
        return;
    }
    let selected = read::<u8>(entry, 0x41) as u32;
    let color = cfg.costume_for(cfg.members[member], selected) as u8;
    write(data, 0x51, color);
    trace!(&format!(
        "COSTUME active entry={} member={} main_css=c{:02} active=c{:02}",
        read::<u32>(entry, 0xe0),
        member,
        selected,
        color
    ));
}

// v0.1.0 only queued the second fighter. The native changer additionally needs
// fighter/element/cXX and its module/parameter resources. Opt our exact package
// into the WHOLE native Aegis resource branch, including its final shared data,
// before it tail-calls the normal member loader for Demon. +0x80 is tested for
// -1 by that branch; preserve its incoming value after the synchronous call.

#[skyline::hook(offset = 0x017e_5bc0)]
unsafe fn prepare_resources(loader: *mut u8) {
    let custom = custom_loader(loader);
    let shared_gate = if custom {
        let saved = read::<u32>(loader, 0x80);
        write(loader, 0x80, ELEMENT);
        trace!(&format!(
            "RESOURCES full Aegis branch loader={:#x} costume={} shared_gate={:#x}",
            loader as usize,
            read::<u32>(loader, 0x64),
            saved
        ));
        saved
    } else {
        u32::MAX
    };
    original!()(loader);
    if custom {
        // Native Aegis preparation queues member[0], Element, then member[1].
        // Its tail at 17e64e4 never reads member[2]. Queue the third through the
        // SAME per-kind loader before returning to the native readiness check.
        // Do not rewrite either member or costume on the asynchronous loader.
        if let Some(cfg) = loader_pair(loader).filter(|p| p.count() == 3) {
            let preload: unsafe extern "C" fn(*mut u8, u32) =
                std::mem::transmute(getRegionAddress(Region::Text) as usize + 0x017e_64d0);
            preload(loader, cfg.members[2]);
        }
        write(loader, 0x80, shared_gate);
        trace!("RESOURCES native Element shared + configured partner preparation returned");
    }
}

// This is the Element-only branch, immediately before formatting
// fighter/element/c%02d. x19 remains the loader and w3 is a LOCAL color.
// Do not rewrite loader+0x64: main and partner resource jobs share that loader.
#[skyline::hook(offset = 0x017e_6008, inline)]
unsafe fn shared_element_preload_costume(ctx: &mut InlineCtx) {
    let loader = ctx.registers[19].x() as *const u8;
    if custom_loader(loader) {
        let old_color = ctx.registers[3].w();
        ctx.registers[3].set_w(shared_resource::COLOR);
        trace!(&format!("SHARED preload main_css=c{:02} helper=c00", old_color));
    }
}

// Read-only diagnostics at the parameter-constructor call that failed in tests
// 2/3. Log only EIA's two shared Element article kinds, never bypass the call.
#[cfg(feature = "verbose-trace")]
#[skyline::hook(offset = 0x033b_6f14, inline)]
unsafe fn report_shared_article_params(ctx: &mut InlineCtx) {
    let weapon = ctx.registers[20].x() as *const u8;
    if weapon.is_null() { return; }
    let kind: u32 = read(weapon, 0xc);
    if kind != 0x1cf && kind != 0x1d0 { return; }
    let id: u32 = read(weapon, 0x10);
    if id >= 8 { return; }
    let base = getRegionAddress(Region::Text) as *const u8;
    let manager: *const u8 = read(base, article_costume::RESOURCE_MANAGER_GLOBAL);
    if manager.is_null() { return; }
    let loader: *const u8 = read(manager, 0xe8 + id as usize * 8);
    if !custom_loader(loader) { return; }
    trace!(&format!("SHARED params entry={} weapon={:#x} param={:#x} power_up={:#x} fighter_ref={:#x} common_ref={:#x}",
        id, kind, ctx.registers[3].x(), ctx.registers[4].x(),
        read::<u64>(ctx.registers[1].x() as *const u8, 0),
        read::<u64>(ctx.registers[2].x() as *const u8, 0)));
}

// x8 is ONLY the switch index (first kind minus 0x24), not fighter identity.
// Keep the actual members, selected kind and costume unmodified.
#[skyline::hook(offset = 0x017e_5bf0, inline)]
unsafe fn package_resource_dispatch(ctx: &mut InlineCtx) {
    if custom_loader(ctx.registers[19].x() as *const u8) {
        ctx.registers[8].set_x((EFLAME - 0x24) as u64);
    }
}

// Resource availability is not sufficient: native fighter setup skips the
// Element parameter-acquisition block for all non-Aegis kinds. That left
// FighterParamAccessor2 +0x1970/+0x1978 null and crashed at 0x33bad90 while
// constructing WEAPON_KIND_ELEMENT_CHANGER. Extend this ONE comparison to our
// pair. Preserve w25/w28 (the real kind) and use native 0x721a30 refcounting;
// native teardown's 0x20 flag path already releases the matching acquisition.
#[skyline::hook(offset = 0x0060_7b98, inline)]
unsafe fn acquire_shared_element_params(ctx: &mut InlineCtx) {
    let entry = ctx.registers[21].x() as *const u8;
    let kind = ctx.registers[25].x() as u32;
    let Some(cfg) = entry_pair(entry) else { return; };
    if pair_member_kind(cfg, kind) {
        ctx.registers[8].set_x((EFLAME | 1) as u64);
        trace!(&format!(
            "PARAMS native Element acquisition entry={} kind={:#x}",
            read::<u32>(entry, 0xe0),
            kind
        ));
    }
}

// The game normally chooses a global Aegis or Trainer array here. Substitute
// our immutable table only for the exact Edge/Demon entry. These four sites
// cover allocate, configure, active-resource lookup and destruction. No native
// global table is modified, so vanilla Aegis/Trainer remain available.
unsafe fn use_pair_table(ctx: &mut InlineCtx, table_register: usize) {
    let entry = ctx.registers[19].x() as *const u8;
    if let Some(cfg) = entry_pair(entry) {
        ctx.registers[table_register].set_x(cfg.members.as_ptr() as u64);
    }
}

#[skyline::hook(offset = 0x0065_5484, inline)]
unsafe fn resource_allocate_table(ctx: &mut InlineCtx) {
    use_pair_table(ctx, 23);
}
#[skyline::hook(offset = 0x0064_f9e8, inline)]
unsafe fn resource_configure_table(ctx: &mut InlineCtx) {
    use_pair_table(ctx, 21);
}
#[skyline::hook(offset = 0x0064_fbcc, inline)]
unsafe fn resource_select_table(ctx: &mut InlineCtx) {
    use_pair_table(ctx, 9);
}
#[skyline::hook(offset = 0x0065_16e4, inline)]
unsafe fn resource_destroy_table(ctx: &mut InlineCtx) {
    use_pair_table(ctx, 20);
}

#[cfg(feature = "verbose-trace")]
#[skyline::hook(offset = 0x0065_8af0)]
unsafe fn construct_bodies(entry: *mut u8) {
    let report = custom_entry(entry) && read::<u64>(entry, 0x4150) == 0;
    if report {
        trace!("CONSTRUCT native two-form initialization begin");
    }
    original!()(entry);
    if report {
        trace!(&format!("CONSTRUCT returned bodies={} current={} flags={:#x} pointers=[{:#x},{:#x}] resources=[{:#x},{:#x}]",
            read::<u64>(entry,0x4150), read::<u8>(entry,0x5918), read::<u8>(entry,0x591f),
            read::<usize>(entry,0x4160),read::<usize>(entry,0x4168),
            read::<usize>(entry,0x4188),read::<usize>(entry,0x4190)));
    }
}

unsafe fn transition_state(entry: *const u8) -> SwapTransition {
    let count=entry_pair(entry).map_or(0, |p|p.count());
    let current=read::<u8>(entry,0x5918);
    let previous=read::<u8>(entry,0x5910);
    SwapTransition {
        state: read(entry, 0x5920),
        phase: read(entry, 0x591c),
        reason: read(entry, 0x591b),
        current: if (current as u32) < count {current} else {0xff},
        previous: if (previous as u32) < count {previous} else {0xff},
        request: read(entry, 0x591a),
        transfer_saved: read::<u8>(entry, 0x5934) != 0,
        retiring: read::<u8>(entry, 0x5936) != 0,
        ready_go: !FIGHTER_MANAGER.is_null() && sv_information::is_ready_go(),
        result_mode: FIGHTER_MANAGER.is_null() || FighterManager::is_result_mode(FIGHTER_MANAGER),
    }
}

// Native request capture 0x649980 already saves the exact outgoing position,
// facing and situation in entry+0x41f0 (+0, +0x10, +0x2b0 respectively).
// However, generic activation 0x656ee0 builds a fresh stack descriptor from the
// ORIGINAL match spawn stored in FighterInformation, and requests WAIT (0).
// Pyra/Mythra-specific continuation is not present on Edge/Demon.
//
// Immediately before MOV x1,sp, native sp = x29 - 0x80; x20 is entry,
// w23 is current member and w19 is the initial status passed later at 0x6573e8.
// IMPORTANT: installed Skyline's inline handler saves only x0..x30 in 0x100
// bytes, leaving +0xf8 untouched. InlineCtx.sp is NOT valid with that runtime.
// v0.1.3 wrote through that stale value. Use preserved x29 and verify the native
// descriptor vtable/tag before changing anything; no Skyline upgrade required.
// Substitute just position/facing and choose WAIT/FALL before native activation.
// Never modify the stored match spawn, patch another fighter or teleport a body
// after activation. The game still initializes its posture/ground state itself.
#[skyline::hook(offset = 0x0065_6f90, inline)]
unsafe fn preserve_swap_pose(ctx: &mut InlineCtx) {
    let entry = ctx.registers[20].x() as *const u8;
    if !custom_entry(entry) || read::<u8>(entry, 0x591f) != AEGIS_FLAGS {
        return;
    }
    let id: u32 = read(entry, 0xe0);
    if id >= 8 {
        return;
    }
    let t = transition_state(entry);
    if !can_apply_swap_pose(PENDING[id as usize].load(Ordering::Relaxed), t)
        || ctx.registers[23].x() as u32 != t.current as u32
        || ctx.registers[19].x() as u32 != *FIGHTER_STATUS_KIND_WAIT as u32
    {
        return;
    }
    let pose = SwapPose {
        position: read(entry, 0x41f0),
        facing: read(entry, 0x4200),
        situation: read(entry, 0x44a0),
    };
    if !pose.valid() {
        trace!(&format!(
            "POSE skipped invalid native snapshot entry={}",
            id
        ));
        return;
    }
    let Some(address) = activation_descriptor_from_frame(ctx.registers[29].x()) else {
        trace!(&format!("POSE skipped invalid native frame entry={}", id));
        return;
    };
    let descriptor = address as *mut u8;
    let expected_vtable = getRegionAddress(Region::Text) as usize + 0x04f6_33e8;
    let vtable: usize = read(descriptor, 0);
    let tag: u16 = read(descriptor, 8);
    if vtable != expected_vtable || tag != 0x1000 {
        trace!(&format!(
            "POSE skipped descriptor mismatch entry={} frame={:#x} descriptor={:#x} vtable={:#x} expected={:#x} tag={:#x}",
            id, ctx.registers[29].x(), address, vtable, expected_vtable, tag
        ));
        return;
    }
    let old_position: [f32; 3] = read(descriptor, 0x10);
    write(descriptor, 0x10, pose.position);
    write(descriptor, 0x20, pose.facing);
    // Native reason-7 setup saves outgoing accumulated damage at snapshot+0x80
    // immediately before activation (0x65661c..0x656644). The fresh descriptor
    // instead uses match-start damage from info+0xc8. Pass the saved damage into
    // native initialization, including stamina (HP = native max minus damage).
    // Do not assign max HP, alter match rules, heal, or modify the respawn seed.
    let swap_damage: f32 = read(entry, 0x4270);
    if valid_swap_damage(swap_damage) {
        write(descriptor, 0x24, swap_damage);
    }
    let status = if pose.grounded() {
        *FIGHTER_STATUS_KIND_WAIT
    } else {
        *FIGHTER_STATUS_KIND_FALL
    };
    ctx.registers[19].set_x(status as u64);
    trace!(&format!(
        "POSE entry={} member={} descriptor={:#x} frame-verified native spawn={:?} -> swap={:?} lr={} situation={} initial_status={:#x}",
        id, t.current, address, old_position, pose.position, pose.facing, pose.situation, status
    ));
}

// The real FS meter is FighterInformation's backing data+0x1a4, NOT the
// similarly named WorkModule float. Native 0x6581f0 preserves it around outgoing
// deactivation, but subsequent body initialization can clear it again. Query
// the same native meter-enabled method (+0x10) before reading that field.
unsafe fn charge_information(entry: *const u8) -> Option<*mut u8> {
    let info = entry.add(0xf0);
    let vtable: *const u8 = read(info, 0);
    let data: *mut u8 = read(info, 8);
    if vtable.is_null() || data.is_null() {
        return None;
    }
    type MeterEnabled = unsafe extern "C" fn(*const u8) -> u64;
    let enabled: MeterEnabled = std::mem::transmute(read::<usize>(vtable, 0x10));
    (enabled(info) & 1 != 0).then_some(data)
}

// Immediately before native outgoing snapshot/deactivation, after the request
// has passed native state==6 and request!=0xff checks. x19 is FighterEntry,
// x0 is its active body. Do not capture at button press (one frame too early).
#[skyline::hook(offset = 0x0065_8324, inline)]
unsafe fn retain_outgoing_state(ctx: &mut InlineCtx) {
    let entry = ctx.registers[19].x() as *mut u8;
    let Some(cfg) = entry_pair(entry) else { return; };
    let id: u32 = read(entry, 0xe0);
    let member: u8 = read(entry, 0x5918);
    let request: u8 = read(entry, 0x591a);
    if id >= 8 || member as u32 >= cfg.count() || request as u32 >= cfg.count() || request == member
        || PENDING[id as usize].load(Ordering::Relaxed) != request as u32 + 1
        || read::<u8>(entry, 0x591f) != AEGIS_FLAGS
        || read::<u64>(entry, 0x4150) != cfg.count() as u64 { return; }
    let body: *mut u8 = read(entry, 0x4160 + member as usize * 8);
    if body.is_null() || body as u64 != ctx.registers[0].x()
        || read::<u32>(body, 0xc) != cfg.members[member as usize] { return; }
    let boma: *mut app::BattleObjectModuleAccessor = read(body, 0x20);
    if !boma.is_null() {
        state_handoff::capture(id as usize, member as usize, entry, cfg.members[member as usize], boma);
    }
}

// One stack-local handoff around native activation; no persistent mirror or
// per-frame writes, so later hits, FS consumption, expiry, KO and rebirth own
// their normal state. Unrelated activation paths call the original unchanged.
#[skyline::hook(offset = 0x0065_6ee0)]
unsafe fn activate_with_swap_vitals(entry: *mut u8, initial_status: i32) {
    let Some(cfg) = entry_pair(entry) else {
        original!()(entry, initial_status);
        return;
    };
    if read::<u8>(entry, 0x591f) != AEGIS_FLAGS {
        original!()(entry, initial_status);
        return;
    }
    let id: u32 = read(entry, 0xe0);
    if id >= 8 {
        original!()(entry, initial_status);
        return;
    }
    select_active_costume(entry);
    let pending = PENDING[id as usize].load(Ordering::Relaxed);
    let before = transition_state(entry);
    if initial_status != *FIGHTER_STATUS_KIND_WAIT
        || !can_apply_swap_pose(pending, before)
        || read::<u64>(entry, 0x4150) != cfg.count() as u64
    {
        original!()(entry, initial_status);
        return;
    }
    let body: *mut u8 = read(entry, 0x4160 + before.current as usize * 8);
    if body.is_null() || read::<u32>(body, 0xc) != cfg.members[before.current as usize] {
        original!()(entry, initial_status);
        return;
    }
    let expected_damage: f32 = read(entry, 0x4270);
    let gauge = charge_information(entry).and_then(|data| {
        let saved = SwapGauge {
            value: read(data, 0x1a4),
            // Native snapshot: +0x2e2 FINAL_AVAILABLE, +0x2e8 FINAL_CHARGE,
            // +0x2ec elapsed ready-meter time. Captured before deactivation.
            ready_charge: read::<u8>(entry, 0x44d2) == 1 && read::<u8>(entry, 0x44d8) == 1,
            elapsed: read(entry, 0x44dc),
        };
        if !saved.valid() {
            trace!(&format!(
                "VITALS invalid meter snapshot entry={} {:?}",
                id, saved
            ));
        }
        saved.valid().then_some(saved)
    });

    original!()(entry, initial_status);

    let after = transition_state(entry);
    if !can_finish_swap_vitals(pending, after)
        || PENDING[id as usize].load(Ordering::Relaxed) != pending
        || after.current != before.current
        || read::<*mut u8>(entry, 0x4160 + after.current as usize * 8) != body
    {
        trace!(&format!("VITALS skipped lifecycle change entry={}", id));
        return;
    }
    let boma: *mut app::BattleObjectModuleAccessor = read(body, 0x20);
    if boma.is_null() {
        return;
    }
    state_handoff::restore(id as usize, after.current as usize, entry,
        cfg.members[after.current as usize], boma);
    if let Some(saved) = gauge {
        if let Some(data) = charge_information(entry) {
            let reset_value: f32 = read(data, 0x1a4);
            type SetGauge = unsafe extern "C" fn(*mut u8, f32);
            let set_gauge: SetGauge =
                std::mem::transmute(getRegionAddress(Region::Text) as usize + 0x0062_9fb0);
            // Native setter supplies its normal meter-enabled guard and cap.
            set_gauge(body, saved.value);
            if saved.ready_charge {
                // Exactly the native Aegis common-restore call at 0x649114:
                // CHARGE=2, no item=-1, transfer=true. It binds readiness/aura
                // to the native active body without issuing a new award scene.
                type RestoreCharge = unsafe extern "C" fn(*mut u8, i32, i32, u64) -> u64;
                let restore_charge: RestoreCharge =
                    std::mem::transmute(getRegionAddress(Region::Text) as usize + 0x0065_acd0);
                restore_charge(entry, 2, -1, 1);
                if WorkModule::is_flag(boma, *FIGHTER_INSTANCE_WORK_ID_FLAG_FINAL_AVAILABLE)
                    && WorkModule::is_flag(boma, *FIGHTER_INSTANCE_WORK_ID_FLAG_FINAL_CHARGE)
                {
                    // Native restore also writes saved +0x2ec to info+0x1a8.
                    // Keep elapsed time instead of refreshing meter duration.
                    write(data, 0x1a8, saved.elapsed);
                }
            }
            trace!(&format!(
                "VITALS meter entry={} member={} saved={} reset={} restored={} ready_saved={} ready_now={} charge_now={} elapsed_saved={} elapsed_now={}",
                id, after.current, saved.value, reset_value, read::<f32>(data, 0x1a4),
                saved.ready_charge,
                WorkModule::is_flag(boma, *FIGHTER_INSTANCE_WORK_ID_FLAG_FINAL_AVAILABLE),
                WorkModule::is_flag(boma, *FIGHTER_INSTANCE_WORK_ID_FLAG_FINAL_CHARGE),
                saved.elapsed, read::<f32>(data, 0x1a8)
            ));
        }
    }
    let info = entry.add(0xf0) as *mut app::FighterInformation;
    trace!(&format!(
        "VITALS damage entry={} member={} saved={} active={} hp_max={} hp_now={}",
        id,
        after.current,
        expected_damage,
        DamageModule::damage(boma, 0),
        FighterInformation::hit_point_max(info, false),
        FighterInformation::hit_point(info)
    ));
}

// 0x6581f0 consumes the request, snapshots/deactivates the outgoing body, changes
// current member and selects its resources. For independent forms it then sets
// state=3, phase=12, reason=7 and clears +0x5933. Native 0x6556b0 cannot advance
// until that acknowledgement arrives. Our direct taunt request has no Pyra/
// Mythra transformation script to finish that handshake.
//
// Supply ONLY that acknowledgement, only after native code accepted our request.
// The original routine retains its resource-job and slow/pause readiness guards,
// advances phase 13, then calls native 0x655f60/0x656ee0 for body/control restore.
// Do not call those routines recursively, fabricate visibility, or force state 6.
#[skyline::hook(offset = 0x0065_56b0)]
unsafe fn progress_transition(entry: *mut u8, update_flags: u32) {
    if !custom_entry(entry) || read::<u8>(entry, 0x591f) != AEGIS_FLAGS {
        original!()(entry, update_flags);
        return;
    }
    let id: u32 = read(entry, 0xe0);
    if id >= 8 || PENDING[id as usize].load(Ordering::Relaxed) == 0 {
        original!()(entry, update_flags);
        return;
    }
    let slot = id as usize;
    let pending = PENDING[slot].load(Ordering::Relaxed);
    let t = transition_state(entry);
    if can_release_swap(pending, t)
        && entry_pair(entry).map_or(false, |p| read::<u64>(entry,0x4150)==p.count() as u64)
        && read::<usize>(entry, 0x4160 + t.current as usize * 8) != 0
        && read::<usize>(entry, 0x4160 + t.previous as usize * 8) != 0
        && read::<u8>(entry, 0x5933) == 0
    {
        write(entry, 0x5933, 1u8);
        trace!(&format!(
            "ACK entry={} {}->{} native accepted; phase=12 release; serial={}",
            id,
            t.previous,
            t.current,
            REQUESTS[slot].load(Ordering::Relaxed)
        ));
    }
    original!()(entry, update_flags);

    let state: u8 = read(entry, 0x5920);
    let member: u8 = read(entry, 0x5918);
    #[cfg(feature = "verbose-trace")]
    {
        let phase: u8 = read(entry, 0x591c);
        let gate: u8 = read(entry, 0x5933);
        let key =
            state as u32 | ((phase as u32) << 8) | ((member as u32) << 16) | ((gate as u32) << 24);
        let ticks = TRANSITION_TICKS[slot].fetch_add(1, Ordering::Relaxed) + 1;
        if TRANSITION_SEEN[slot].swap(key, Ordering::Relaxed) != key || ticks == 30 || ticks == 180 {
            trace!(&format!(
                "TRANSITION entry={} tick={} state={} phase={} member={} gate={} flags={:#x}",
                id, ticks, state, phase, member, gate, update_flags
            ));
        }
    }
    let finished = transition_state(entry);
    if swap_feedback::completed(pending, member, state, finished.ready_go, finished.retiring, finished.result_mode)
        && member == finished.current {
        PENDING[slot].store(0, Ordering::Relaxed);
        let body: *const u8 = read(entry, 0x4160 + member as usize * 8);
        if !body.is_null() {
            let boma: *mut app::BattleObjectModuleAccessor = read(body, 0x20);
            if !boma.is_null() {
                let (effect, sound) = swap_feedback::play(boma);
                trace!(&format!("SWAP_FEEDBACK entry={} member={} effect={} sound={} serial={}",
                    id, member, effect, sound, REQUESTS[slot].load(Ordering::Relaxed)));
                trace!(&format!(
                    "POSITION active entry={} member={} pos=[{},{},{}] situation={} status={:#x}",
                    id,
                    member,
                    PostureModule::pos_x(boma),
                    PostureModule::pos_y(boma),
                    PostureModule::pos_z(boma),
                    StatusModule::situation_kind(boma),
                    StatusModule::status_kind(boma)
                ));
            }
        }
        trace!(&format!(
            "COMPLETE entry={} native active member={}",
            id, member
        ));
    } else if finished.retiring || finished.result_mode || !finished.ready_go {
        PENDING[slot].store(0, Ordering::Relaxed);
        trace!(&format!(
            "CANCEL pending acknowledgement entry={} lifecycle exit",
            id
        ));
    }
}

// The result record retains CSS identity at +0x58 and finishing fighter kind
// at +0x60. Native 0x3264330 only recognizes built-in transforming UI identities,
// so Edge's result resources and banner otherwise keep Sephiroth's artwork.
// Extend only the targeted result consumers, not that global UI predicate.
// Native code then resolves +0x60 through the actual database and uses +0x63
// costume, queues chara_2/chara_3/series_1 resources, and formats the winner name.
// No battle entry, saved result record, body, controller or stock data is changed.
unsafe fn use_result_member_identity(
    ctx: &mut InlineCtx,
    records: *const u8,
    index: u64,
    tag: u64,
    site: &str,
) {
    if records.is_null() || index >= 8 || ctx.registers[0].w() & 1 != 0 {
        return;
    }
    let record = records.add(index as usize * RESULT_RECORD_STRIDE);
    let selected: u64 = read(record, 0x58);
    let Some(cfg) = lineup().for_result(selected).filter(|_| css_match::expansion_enabled()) else { return; };
    let kind: i8 = read(record, 0x60);
    let adapted =
        needs_result_member_identity(cfg, ctx.registers[0].w(), index, tag, selected, kind);
    if adapted {
        ctx.registers[0].set_w(1);
    }
    if tag >> 56 == 0xc1 && tag & 0xff_ffff_ffff == cfg.main_ui_hash {
        trace!(&format!(
            "RESULT_IDENTITY {} player={} selection={:#x} finishing_kind={:#x} costume={} member_branch={}",
            site, index, selected, kind, read::<i8>(record, 0x63), adapted
        ));
    }
}

// BEFORE TBZ w0: x24 = native result records, x26 = record index, x27 = tag.
// x20 is the native stride. This preloads the chosen fighter's graphics before
// the results screen binds them; no late resource loads or manual texture swap.
#[skyline::hook(offset = 0x01d6_16e0, inline)]
unsafe fn result_resource_identity(ctx: &mut InlineCtx) {
    if ctx.registers[20].x() != RESULT_RECORD_STRIDE as u64 {
        return;
    }
    use_result_member_identity(
        ctx,
        ctx.registers[24].x() as *const u8,
        ctx.registers[26].x(),
        ctx.registers[27].x(),
        "resources",
    );
}

// BEFORE the equivalent winner-name TBZ: x20 = records, x21 = index, x23 = tag.
#[skyline::hook(offset = 0x01d6_966c, inline)]
unsafe fn result_winner_identity(ctx: &mut InlineCtx) {
    use_result_member_identity(
        ctx,
        ctx.registers[20].x() as *const u8,
        ctx.registers[21].x(),
        ctx.registers[23].x(),
        "winner-name",
    );
}

// Native winner voice preparation (0x1467ae0), BEFORE its member-identity TBZ.
// x20=result records, x27=winner index, x22=original CSS tag. The native team
// announcement path bypasses this site. Opt in only our main finishing as swap.
// Native code resolves record+0x60, keeps finishing costume+0x63 in w25, then
// 0x3266280 selects characall_label[_article]_c%02d and 0x2407280 queues it.
// No global audio hook, fixed sound hash, sound-bank edit or result-record write.
#[skyline::hook(offset = 0x0146_7bf0, inline)]
unsafe fn result_announcer_identity(ctx: &mut InlineCtx) {
    use_result_member_identity(
        ctx,
        ctx.registers[20].x() as *const u8,
        ctx.registers[27].x(),
        ctx.registers[22].x(),
        "announcer",
    );
}

// The large victory-splash logo has its OWN loader at 0x1d58390. It caches
// series at scene->state+8 and uses resource type 0x12, not the results panels'
// type 0x11. Correct its character argument BEFORE native series selection and
// preloading, so the later 0x1d586e0 picture binding gets the matching resource.
// At this site: x20=records, x21=winner index, x9=record, x8=UI root,
// x1=CSS tag. The displaced LDR sets x0=root->chara_db for 0x32639d0.
#[skyline::hook(offset = 0x01d5_86a0, inline)]
unsafe fn victory_logo_identity(ctx: &mut InlineCtx) {
    let records = ctx.registers[20].x();
    let index = ctx.registers[21].x();
    let record_address = ctx.registers[9].x();
    let ui_root_address = ctx.registers[8].x();
    if !victory_record_matches(records, index, record_address)
        || ui_root_address == 0
        || ui_root_address & 7 != 0
    {
        return;
    }
    let record = record_address as *const u8;
    let selected = ctx.registers[1].x();
    let Some(cfg) = lineup().for_result(read(record, 0x58)).filter(|_| css_match::expansion_enabled()) else { return; };
    let kind: i8 = read(record, 0x60);
    if !needs_result_member_identity(cfg, 0, index, selected, read(record, 0x58), kind) {
        return;
    }

    let ui_root = ui_root_address as *const u8;
    if read::<u64>(ui_root, 0x168) == 0 {
        return;
    }
    // Resolver ABI verified at the existing native result callers: pass the
    // wrapper at UI root+0x160, NOT the database pointer stored at +0x168.
    type UiTagFromKind = unsafe extern "C" fn(*const u8, i32) -> u64;
    let from_kind: UiTagFromKind =
        std::mem::transmute(getRegionAddress(Region::Text) as usize + 0x0326_3e20);
    let resolved = from_kind(ui_root.add(0x160), kind as i32);
    let applied = is_resolved_swap_tag(cfg, resolved);
    if applied {
        ctx.registers[1].set_x(resolved);
    }
    trace!(&format!(
        "VICTORY_LOGO player={} selection={:#x} finishing_kind={:#x} resolved={:#x} applied={}",
        index, selected, kind, resolved, applied
    ));
}

unsafe fn forbidden_status(status: i32) -> bool {
    status == *FIGHTER_STATUS_KIND_DEAD
        || status == *FIGHTER_STATUS_KIND_REBIRTH
        || status == *FIGHTER_STATUS_KIND_ENTRY
        || status == *FIGHTER_STATUS_KIND_STANDBY
        || status == *FIGHTER_STATUS_KIND_WIN
        || status == *FIGHTER_STATUS_KIND_LOSE
        || status == *FIGHTER_STATUS_KIND_FINAL
        || status == *FIGHTER_STATUS_KIND_CAPTURE_PULLED
        || status == *FIGHTER_STATUS_KIND_CAPTURE_WAIT
        || status == *FIGHTER_STATUS_KIND_CAPTURE_DAMAGE
        || status == *FIGHTER_STATUS_KIND_THROWN
}

// Din's Fire's owner-driven article lifecycle cannot safely cross a body
// deactivation. Refuse the edge through startup/control/end and while either
// projectile article is alive. The user must press again after it finishes.
unsafe fn unsafe_article_swap(b: *mut app::BattleObjectModuleAccessor, status: i32) -> bool {
    if app::utility::get_kind(&mut *b) != *FIGHTER_KIND_ZELDA { return false; }
    status == *FIGHTER_STATUS_KIND_SPECIAL_S
        || status == *FIGHTER_ZELDA_STATUS_KIND_SPECIAL_S_LOOP
        || status == *FIGHTER_ZELDA_STATUS_KIND_SPECIAL_S_END
        || ArticleModule::is_exist(b, *FIGHTER_ZELDA_GENERATE_ARTICLE_DEIN)
        || ArticleModule::is_exist(b, *FIGHTER_ZELDA_GENERATE_ARTICLE_DEIN_S)
}

unsafe extern "C" fn fighter_frame(fighter: &mut L2CFighterCommon) {
    if FIGHTER_MANAGER.is_null() || !sv_information::is_ready_go() {
        swap_input::reset();
        swap_feedback::reset_inputs();
        return;
    }
    let boma = fighter.module_accessor;
    // Transformation input belongs only to Super Mario and the reserved Elephant form.
    // Keep the verified native resource/lifecycle implementation intact.
    let color = WorkModule::get_int(boma, *FIGHTER_INSTANCE_WORK_ID_INT_COLOR);
    let kind = app::utility::get_kind(&mut *boma);
    if !((kind == *FIGHTER_KIND_MARIO && (40..=47).contains(&color))
        || (kind == *FIGHTER_KIND_LUIGI && color == 120)) { return; }
    let id = WorkModule::get_int(boma, *FIGHTER_INSTANCE_WORK_ID_INT_ENTRY_ID);
    if !(0..8).contains(&id) {
        return;
    }
    // The exported manager wraps its implementation pointer; +0x20 is not an
    // entry array on the wrapper itself. Use the game's accessor, as in the
    // proven swap, rather than skipping that indirection.
    let entry =
        FighterManager::get_fighter_entry(FIGHTER_MANAGER, app::FighterEntryID(id)) as *mut u8;
    let Some(cfg) = entry_pair(entry) else { return; };
    if read::<u8>(entry, 0x591f) != AEGIS_FLAGS {
        return;
    }
    let index: u8 = read(entry, 0x5918);
    if index as u32 >= cfg.count() { return; }
    if read::<u64>(entry, 0x4150) != cfg.count() as u64 {
        return;
    }
    let body: *const u8 = read(entry, 0x4160 + index as usize * 8);
    if body.is_null() || read::<usize>(body, 0x20) != boma as usize {
        return;
    }
    let state: u8 = read(entry, 0x5920);
    #[cfg(feature = "verbose-trace")]
    let old = OBSERVED[id as usize].swap(index as u32, Ordering::Relaxed);
    if state == 6 && PENDING[id as usize].load(Ordering::Relaxed) == 0 {
        body::check_active(boma,id as usize,color); state_handoff::observe(id as usize, entry, boma);
    }
    #[cfg(feature = "verbose-trace")]
    if old != index as u32 {
        trace!(&format!(
            "ACTIVE entry={} member={} kind={:#x} state={} requests={}",
            id,
            index,
            cfg.members[index as usize],
            state,
            REQUESTS[id as usize].load(Ordering::Relaxed)
        ));
    }
    // Sample BOTH assigned bindings before every safety return. Independent
    // channels prevent holding one button from rearming the other on each frame.
    let mut edges=[false;2];
    for channel in 0..if cfg.direct && cfg.count()==3 {2} else {1} {
        let button=if channel==0 {cfg.swap_button} else {cfg.third_button};
        let physical_trigger = swap_input::triggered(boma, id as usize, entry, button, channel);
        let taunt_button=match button {
            config::SwapButton::UpTaunt=>Some(*CONTROL_PAD_BUTTON_APPEAL_HI),
            config::SwapButton::DownTaunt=>Some(*CONTROL_PAD_BUTTON_APPEAL_LW), _=>None,
        };
        let taunt_trigger = swap_feedback::taunt_pressed(boma, id as usize, entry, taunt_button, channel);
        edges[channel]=if taunt_button.is_some() {taunt_trigger} else {physical_trigger};
    }
    let confirm=wheel::dress(boma,id as usize,color);
    if cappy::consume_swap(boma,edges[0]) {return;}
    edges[0]=confirm;
    // Simultaneous direct presses are consumed without choosing an arbitrary target.
    let target=cfg.target(index,edges[0],edges[1]);
    let swap_trigger=target.is_some();
    let cooldown = &COOLDOWNS[id as usize];
    if cooldown.load(Ordering::Relaxed) > 0 {
        cooldown.fetch_sub(1, Ordering::Relaxed);
        return;
    }
    // Both input gates and recovery observation already ran above. With no
    // fresh press there is no request to validate; keep idle frames cheap.
    if !swap_trigger { return; }
    let next=target.unwrap();
    let status = StatusModule::status_kind(boma);
    let stopped = StopModule::is_stop(boma);
    let hitstop = StopModule::is_hit(boma) || StopModule::is_damage(boma);
    let reaction_frames = WorkModule::get_float(boma, *FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_REACTION_FRAME);
    if state != 6
        || read::<u8>(entry, 0x591a) != 0xff
        || swap_feedback::combat_locked(stopped, hitstop, swap_feedback::damage_status(status), reaction_frames)
        || StatusModule::is_changing(boma)
        || final_smash_guard::blocked(boma, status)
        || forbidden_status(status)
        || unsafe_article_swap(boma, status)
        || egg_swap::blocked(boma, status)
        || CaptureModule::is_capture(boma)
    {
        #[cfg(feature = "verbose-trace")]
        if swap_trigger && BLOCKED_SWAP_REPORTS[id as usize].fetch_add(1, Ordering::Relaxed) < 64 {
            trace!(&format!("SWAP_BLOCKED entry={} status={:#x} stopped={} hitstop={} reaction={} state={} button={}",
                id, status, stopped, hitstop, reaction_frames, state, cfg.swap_button.as_str()));
        }
        return;
    }
    if swap_trigger {
        if !grab_swap::prepare(boma, status, id) { return; }
        // Exact request contract from native element_changer callback 0x33f4180.
        // Its surrounding article-specific calls are deliberately not invoked
        // on Edge/Demon. Let the regular FighterEntry update consume the request,
        // then progress_transition acknowledges our accepted transaction.
        PENDING[id as usize].store(next as u32 + 1, Ordering::Relaxed);
        #[cfg(feature = "verbose-trace")]
        TRANSITION_SEEN[id as usize].store(u32::MAX, Ordering::Relaxed);
        #[cfg(feature = "verbose-trace")]
        TRANSITION_TICKS[id as usize].store(0, Ordering::Relaxed);
        write(entry, 0x5932, 0u8);
        wheel::accepted(id as usize, color);
        write(entry, 0x591a, next);
        cooldown.store(30, Ordering::Relaxed);
        #[cfg(feature = "verbose-trace")]
        let serial = REQUESTS[id as usize].fetch_add(1, Ordering::Relaxed) + 1;
        #[cfg(not(feature = "verbose-trace"))]
        let serial = 0;
        trace!(&format!(
            "REQUEST {} entry={} {}->{} status={:#x} button={}",
            serial,
            id,
            index,
            next,
            StatusModule::status_kind(boma),
            cfg.swap_button.as_str()
        ));
    }
}

// Function prologues and the exact table-consumer instructions. All are
// checked together BEFORE mutating code. A mismatched build installs nothing.
const SIGNATURES: &[(usize, &[u32])] = &[
    // 3.0 state handoff: native accepted-request capture and buff rebuilders.
    (0x0065_8324, &[0x97ffc597, 0x394002a8, 0xf8687a80, 0x97ffbb2c]),
    (0x008d_c160, &[0xd10303ff, 0x6d0523e9, 0xa9066ffc, 0xa90767fa, 0xa9085ff8, 0xa90957f6]),
    (0x0093_1ac0, &[0xd10283ff, 0xa9046ffc, 0xa90567fa, 0xa9065ff8, 0xa90757f6, 0xa9084ff4]),
    (0x00b3_08d0, &[0xd101c3ff, 0xf90013f9, 0xa9035ff8, 0xa90457f6, 0xa9054ff4, 0xa9067bfd]),
    // Exact Element group formatter and read-only article diagnostic.
    // No bounds-check bypass or exception suppression.
    (0x017e_6008, &[0xf0015ea1, 0x91384421, 0xd0016142, 0x913ed442,
        0x910063e0, 0x790233ff, 0x390063ff, 0x910063f4, 0x97f264c2]),
    (0x033b_6f14, &[0x9400109b, 0xb4000077, 0xaa1703e0, 0x94182dd4]),
    // v0.2.8: both native request-state entry points, before their first
    // requested-tag load. x0 is still the native HUD controller argument.
    (
        0x0141_9730,
        &[
            0xf81c0ff7, 0xa90157f6, 0xa9024ff4, 0xa9037bfd, 0x9100c3fd, 0xf9408808,
        ],
    ),
    (
        0x0141_9aa0,
        &[
            0xd10343ff, 0xa9076ffc, 0xa90867fa, 0xa9095ff8, 0xa90a57f6, 0xa90b4ff4, 0xa90c7bfd,
            0x910303fd, 0xf9408808,
        ],
    ),
    (
        0x0141_a9dc,
        &[0xf9406668, 0xb980da74, 0x52803b09, 0x9b092288, 0xb9406108],
    ),
    // HUD source, exact packed identity copy, costume-dirty comparison,
    // native readiness/queue, and chara_4 renderer argument provenance.
    (
        0x0141_b5ec,
        &[0xf9401414, 0xf9480a98, 0xb9400308, 0x7100051f],
    ),
    (
        0x0141_b6a0,
        &[
            0x8b150308, 0xf9403509, 0xf846e10a, 0xf817e2ea, 0xf81782e9, 0xf9404109, 0x39422108,
            0x381902e8, 0xf81882e9, 0x381982f9,
        ],
    ),
    (
        0x0141_97cc,
        &[0xb9416a68, 0xb9411a69, 0x6b09011f, 0x54000501],
    ),
    (
        0x0141_9880,
        &[
            0xaa1403e2, 0xf9400500, 0x97ffe4ea, 0x36000060, 0x2a1f03f7, 0x14000013, 0xf9405e68,
            0xb940da61, 0xaa1403e2, 0xf9400500, 0x97ffe2f6,
        ],
    ),
    (
        0x0141_aa5c,
        &[
            0xf9406260, 0xb940da61, 0x91058274, 0x320003e3, 0xaa1403e2, 0x941d8950,
        ],
    ),
    (
        0x01b7_cffc,
        &[
            0xb9400857, 0xaa0003f4, 0xf9403c00, 0xf9404299, 0x2a0303f5, 0xaa0203f3, 0x321e03e3,
            0xaa1603e1, 0x2a1703e2, 0x93407f1a, 0x945b08c3,
        ],
    ),
    // v0.2.4 article cache, source entry/loader, owner table and downstream key.
    (
        0x033a_0510,
        &[0xb9401275, 0x39026a7f, 0x37f80335, 0x12002aa8],
    ),
    (
        0x033a_0598,
        &[0x9000fc29, 0xf9434129, 0x8b28cd28, 0xf9407508],
    ),
    (
        0x033a_05f8,
        &[0xb9406508, 0x14000002, 0x320003e8, 0x39026a68],
    ),
    (
        0x033a_0604,
        &[0x39026a68, 0x720306bf, 0x540003c0, 0xd34b56a8],
    ),
    (
        0x033a_0868,
        &[0xb9400e62, 0x39426a63, 0x9100c3e0, 0x39402f25],
    ),
    (
        0x033a_0950,
        &[0x53071ae9, 0x9101e2b8, 0xaa160129, 0xaa1803e0],
    ),
    // Owner-table provenance only. The NEXT word, 0x33acf78, belongs to
    // Smashline's game_animcmd_owner inline hook and is already a branch at
    // runtime. We neither patch nor call it; check its original CMP offline.
    // Keep the three table-address/load instructions and full table digest.
    (0x033a_d51c, &[0xb0008d88, 0x911f9108, 0xd503201f]),
    // v0.2.3 direct consumers: exact operands AND kind/loader provenance.
    (0x017e_99ec, &[0xb9405828, 0x7100047f, 0x54000181]),
    (0x017e_9af4, &[0xb9406423, 0x14000002, 0x320003e3]),
    (0x017e_9b00, &[0x51012048, 0x7100091f, 0x54000128]),
    (
        0x0060_b97c,
        &[0xb9400e62, 0x39410783, 0x9121a3e0, 0xaa1403e1, 0x9447780d],
    ),
    (0x0060_c0e4, &[0xb9405a89, 0xb9800e68, 0x7100b53f]),
    (0x0060_c138, &[0xb9406684, 0x14000002, 0x320003e4]),
    (
        0x0060_c144,
        &[0x528dec49, 0x72af2c89, 0xb90023e9, 0x321e03e9],
    ),
    (0x0060_d648, &[0xb9405a88, 0xb9400e61, 0x7100b51f]),
    (0x0060_d69c, &[0xb9406683, 0x14000002, 0x320003e3]),
    (
        0x0060_d6a8,
        &[0x3941f684, 0x52800482, 0x910083e0, 0x910083f5, 0x9447475a],
    ),
    (0x0060_d95c, &[0xb9405a88, 0xb9400e61, 0x7100b51f]),
    (0x0060_d9b0, &[0xb9406683, 0x14000002, 0x320003e3]),
    (
        0x0060_d9bc,
        &[0x3941f684, 0x910083e0, 0x321c03e2, 0x910083f5, 0x94474695],
    ),
    (0x006e_6d1c, &[0xb9406688, 0x14000002, 0x320003e8]),
    (
        0x006e_6d28,
        &[0xb907ee68, 0xb9401268, 0x7101311f, 0x54000220],
    ),
    (
        0x006e_65b8,
        &[
            0xb9401262, 0x52800323, 0xd100a3a0, 0xaa1503e1, 0xb907ee68, 0x944408b1,
        ],
    ),
    (0x0061_1a5c, &[0xb9400e74, 0x8b080d28, 0xf940751b]),
    (0x0061_1b18, &[0xb9406762, 0x1400001e]),
    (
        0x0061_1b94,
        &[
            0xf94006c3, 0x7100039f, 0x1a9f07e6, 0x32000be4, 0xaa1703e0, 0x2a1403e1, 0x2a1503e5,
            0x94477550,
        ],
    ),
    // Resource lookup color merge and provenance, v0.2.2.
    (0x017e_88ac, &[0xb9405828, 0x2a0203f4, 0xaa0003f3]),
    (0x017e_8904, &[0xb9406424, 0x14000002, 0x320003e4]),
    (0x017e_8910, &[0x51001868, 0x7100851f, 0x54007388]),
    (0x017e_9430, &[0x2a1403e1, 0x2a0403e3, 0x97ffd85e]),
    (
        0x0065_8b3c,
        &[0xb8747aa1, 0xb940e262, 0x2a1f03e0, 0x97f5554e],
    ),
    (0x0065_8b4c, &[0xf960ae68, 0xf960aa69, 0x91000694]),
    // Independent costume queue, per-body parameter/resource arguments, and
    // common WorkModule color initialization. Exact 13.0.5 words and ABI.
    (
        0x017e_6554,
        &[0x3941f689, 0x3941fe88, 0x290123e9, 0x51012268],
    ),
    (
        0x0060_7e1c,
        &[0xf9400763, 0x710002ff, 0x1a9f07e6, 0x32000be4],
    ),
    (
        0x0060_7f24,
        &[0xb9405704, 0xaa1a03e0, 0x2a1903e5, 0x9447a6cc],
    ),
    (
        0x0062_28a0,
        &[0xf94002e8, 0xf9405108, 0x1100ff82, 0xaa1703e0, 0xd63f0100],
    ),
    (0x0062_2898, &[0xf9400728, 0x39414501]),
    (0x020c_9dc0, &[0xf9400408, 0x39414500, 0xd65f03c0]),
    (0x0065_4ed4, &[0x39410669, 0xf9407e6b, 0x39014569]),
    // Register provenance, not just hook-site instructions (v0.2.1).
    (0x0060_7bd0, &[0xaa0003f9]), // x25 becomes a resource handle
    (0x0060_7c18, &[0x2a1c03f6]), // w22 recovers the real parameter kind
    (0x0060_7e30, &[0x2a1603e1]), // w22 -> parameter kind argument
    (0x0060_7e9c, &[0x39800119]), // x25 becomes the signed member index
    (0x0060_7eb4, &[0x8b190a88, 0xb9400502]), // w2 = loader member kind
    (
        0x0065_dbc0,
        &[0x92800008, 0xf8004028, 0x51009008, 0x7101411f],
    ),
    (
        0x0065_4dc0,
        &[0xd10103ff, 0xf9000bf5, 0xa9024ff4, 0xa9037bfd],
    ),
    (
        0x017e_5bc0,
        &[0xd105c3ff, 0xf90093fc, 0xa9135ff8, 0xa91457f6],
    ),
    (
        0x017e_64d0,
        &[0xa9ba6ffc, 0xa90167fa, 0xa9025ff8, 0xa90357f6],
    ),
    (
        0x0065_8af0,
        &[0xd10183ff, 0xa9025ff8, 0xa90357f6, 0xa9044ff4],
    ),
    (
        0x0065_56b0,
        &[0xd10283ff, 0xa9046ffc, 0xa90567fa, 0xa9065ff8],
    ),
    (0x0065_5484, &[0xb94002f4]),
    (0x0064_f9e8, &[0xb94002a8]),
    (0x0064_fbcc, &[0xb940012a]),
    (0x0065_16e4, &[0xb9400288]),
    (0x017e_5bf0, &[0x7100dd1f]),
    (0x0060_7b98, &[0x71016d1f]),
    // Frame-pointer relation, descriptor identity/setup/call and capture fields.
    (0x0065_6ef4, &[0xa9087bfd, 0x910203fd]),
    (
        0x0065_6f40,
        &[0xb0024868, 0x910fa108, 0xf90003e8, 0x321403e8, 0x790013e8],
    ),
    (
        0x0065_6f78,
        &[
            0x290423e9, 0xf960b308, 0xb9400900, 0x97f55577, 0xf9400008, 0xf9401908, 0x910003e1,
            0xd63f0100,
        ],
    ),
    (0x0064_99e8, &[0xbd001260]),
    (0x0064_9a14, &[0x3d800260]),
    (0x0064_9a40, &[0xb902b260]),
    // Result record source, native member-identity predicates and kind lookups.
    (
        0x01d6_1694,
        &[0x9b146348, 0x8b1902f6, 0xf9402d1b, 0xf81e02db],
    ),
    (
        0x01d6_16d4,
        &[
            0xf9400fe0, 0xaa1b03e1, 0x94540c81, 0x36000b40, 0x9b146348, 0x39c18101, 0xf9400fe0,
            0x945409cc,
        ],
    ),
    (
        0x01d6_92e4,
        &[
            0xb9801515, 0x310006bf, 0x540026e0, 0x52870c08, 0x9b0852a8, 0x39418909, 0x7100093f,
            0x54002640, 0x9102c3e1, 0xaa1803e0, 0x9101611a,
        ],
    ),
    (
        0x01d6_9660,
        &[
            0xaa1603e0, 0xaa1703e1, 0x9453ec9e, 0x36000420, 0x52870c08, 0x9b0852a8, 0x39c18101,
            0xaa1603e0, 0x9453e9e8,
        ],
    ),
    // Winner voice: result root, single-winner path, register/record provenance,
    // member resolver branch, finishing costume and native voice-label consumer.
    (
        0x0146_7b04,
        &[0x97fff7cb, 0x39401408, 0xaa0003f4, 0x340001a8, 0xb9404e88],
    ),
    (
        0x0146_7b44,
        &[
            0x9001f65a, 0xf9439b48, 0xb9804a9b, 0xf9400518, 0x52870c08, 0x9b085377, 0x91058315,
            0xaa1503e0, 0xf8458ef6, 0xaa1603e1, 0x39402ef9, 0x9477f8c0,
        ],
    ),
    (
        0x0146_7be4,
        &[
            0xaa1503e0, 0xaa1603e1, 0x9477f33d, 0x36000560, 0x52870c08, 0x9b085368, 0x39c18101,
            0xaa1503e0, 0x9477f087, 0xf9439b48, 0xf9400515, 0xaa0003f6, 0xaa1603e1, 0x910582b4,
            0xaa1403e0, 0x9477f35c,
        ],
    ),
    (
        0x0146_7c9c,
        &[
            0xf940b700, 0x13001f23, 0x320003e1, 0xaa1603e2, 0x9477fae1, 0xaa0003e1, 0xf900be60,
            0x910023e0, 0x943e7e85, 0xb9400be8, 0xb9013a68,
        ],
    ),
    // Separate victory-splash winner/series selection and native resolver ABI.
    (
        0x01d5_8684,
        &[
            0xf001aea8, 0xf9439908, 0xf9400508, 0x52870c0a, 0x93407d35, 0x9b2a5129, 0xf9402d21,
            0xf940b500, 0x94542e37, 0xf9404268, 0xf9000500,
        ],
    ),
    (
        0x0326_3e20,
        &[0xf81b0ff9, 0xa9015ff8, 0xa90257f6, 0xa9034ff4],
    ),
    // Native type-0x12 logo preload and matching picture-resource binding.
    (
        0x01d5_83f0,
        &[
            0xf9404268, 0xf9400500, 0x52800241, 0x94538259, 0xf2409c1f, 0xf90007e0, 0x540000c0,
            0xf9400280,
        ],
    ),
    (
        0x01d5_871c,
        &[
            0xa947a280, 0xf9400501, 0x52800242, 0x94539bb6, 0xf85d83b3, 0xaa0003e1, 0xaa1303e0,
            0x94688112,
        ],
    ),
    // Native activation and its accumulated-damage input (not max HP).
    (
        0x0065_6ee0,
        &[
            0xd10243ff, 0xa90467fa, 0xa9055ff8, 0xa90657f6, 0xa9074ff4, 0xa9087bfd,
        ],
    ),
    (
        0x0065_661c,
        &[
            0xaa1303e0, 0xf84f0c08, 0xf9401108, 0xd63f0100, 0x52883e08, 0x8b080274, 0x52884e08,
            0xaa1303e0, 0x2a1f03e1, 0xbc286a60, 0x94000227,
        ],
    ),
    (
        0x0065_6f70,
        &[0xb949e109, 0xb940c908, 0x290423e9, 0xf960b308],
    ),
    // Native meter-enabled predicate and partial gauge preservation around
    // outgoing deactivation. Activation is a separate, later reset boundary.
    (
        0x0065_8328,
        &[
            0x394002a8, 0xf8687a80, 0x97ffbb2c, 0xf9400008, 0xf9400908, 0xaa0003f4, 0xd63f0100,
            0x36000080, 0xf9400688, 0xbd41a508,
        ],
    ),
    (
        0x0065_837c,
        &[
            0xf9400288, 0xf9400908, 0xaa1403e0, 0xd63f0100, 0x36000060, 0xf9400688, 0xbd01a508,
        ],
    ),
    (
        0x0062_9fb0,
        &[
            0xfc1e0fe8, 0xf90007f3, 0xa9017bfd, 0x910043fd, 0x2941a009, 0x4ea01c08,
        ],
    ),
    (
        0x0062_a040,
        &[
            0xf9400268, 0xf9400908, 0xaa1303e0, 0xd63f0100, 0x360000c0, 0xb001f248, 0xbd491d00,
            0xf9400668, 0x1e205900, 0xbd01a500,
        ],
    ),
    // Native ready-charge restoration and its elapsed-time write.
    (
        0x0064_90a8,
        &[
            0xf9400008, 0xf9400908, 0xd63f0100, 0x36000820, 0x394ba288, 0x340007e8,
        ],
    ),
    (
        0x0064_9114,
        &[0x12800002, 0x321f03e1, 0x320003e3, 0x940046ec],
    ),
    (
        0x0064_9198,
        &[
            0xf94002c8, 0xf9400908, 0xb942ee93, 0xaa1603e0, 0xd63f0100, 0x36000060, 0xf94006c8,
            0xb901a913,
        ],
    ),
    (
        0x0065_acd0,
        &[
            0xd10283ff, 0xa9046ffc, 0xa90567fa, 0xa9065ff8, 0xa90757f6, 0xa9084ff4,
        ],
    ),
];

#[skyline::main(name = "super_mario")]
pub fn main() { install_forms(); body::install(); elephant_attacks::install(); cappy::install(); wheel::install(); }
mod body;
mod cappy;
mod wheel;
fn install_forms() {
    // Emit the build identity before any guard can abort startup.
    trace("BUILD Ultimate+ Super Mario / Elephant forms Lab v0.2 global-frame; EIA-derived native switching; 13.0.5; Smashline2; no CSS/menu hooks");
    #[cfg(feature = "ready-trace")]
    trace("DIAGNOSTICS ready-trace-r1; CSS transition snapshots enabled; detailed battle tracing remains disabled");
    let pair = PairConfig::parse(r#"main="mario"
swap="luigi"
swap_costume="c120"
swap_button="down_taunt"
"#).expect("fixed Mario/Luigi pair");
    unsafe {
        let fixed = css_match::prepare(css_state::MatchLineup { pairs: vec![(0,pair)] }).expect("fixed pair allocation");
        css_match::publish_after_loader_reset(fixed);
        css_match::set_expansion_enabled(true);
    }
    trace("LAB Super Mario c40-c47 / Elephant Luigi c120; down taunt; no EIA CSS frontend or menu hooks installed");
    unsafe {
        let base = getRegionAddress(Region::Text) as *const u8;
        let owner_table = std::slice::from_raw_parts(
            base.add(article_costume::WEAPON_OWNER_TABLE),
            article_costume::WEAPON_KIND_COUNT as usize * 4,
        );
        if article_costume::fnv64(owner_table) != article_costume::OWNER_TABLE_FNV64 {
            trace("DISABLED native weapon owner table mismatch; no hooks installed");
            return;
        }
        let mut mismatches=0;
        for &(offset, words) in SIGNATURES.iter()
            .chain(swap_input::SIGNATURES.iter())
            .chain(final_smash_guard::SIGNATURES.iter())
            .chain(swap_button_filter::SIGNATURES.iter())
            .chain(native_compat::SIGNATURES.iter())
            .chain(result_costume::SIGNATURES.iter()) {
            match native_compat::check(offset,words,base as u64,|at|read(base,at)) {
                native_compat::Check::Pristine => {},
                native_compat::Check::ExistingHelperHook {target} => {
                    trace(&format!("COMPAT existing helper hook at {:#x} -> {:#x}; native body verified; preserving other plugin's hook",offset,target));
                }
                native_compat::Check::Mismatch {offset,expected,actual} => {
                    mismatches+=1;
                    trace(&format!("DISABLED signature mismatch at {:#x}: expected={:#x} actual={:#x}; no hooks installed",offset,expected,actual));
                }
            }
        }
        if mismatches!=0 {
            trace(&format!("DISABLED {} incompatible native signature groups; no hooks installed",mismatches));
            return;
        }
        skyline::install_hooks!(
            battle_hud_request_costume,
            battle_hud_pending_request_costume,
            partner_article_cached_costume,
            partner_model_input_costume,
            partner_model_path_costume,
            partner_motion_list_costume,
            partner_body_resource_24_costume,
            partner_body_resource_10_costume,
            partner_sound_init_costume,
            partner_sound_refresh_costume,
            partner_parameter_release_costume,
            resolve_partner_costume,
            preload_partner_costume,
            partner_parameter_costume,
            partner_resource_costume,
            member_work_costume,
            member_list,
            initialize_entry,
            prepare_resources,
            shared_element_preload_costume,
            package_resource_dispatch,
            acquire_shared_element_params,
            resource_allocate_table,
            resource_configure_table,
            resource_select_table,
            resource_destroy_table,
            progress_transition,
            preserve_swap_pose,
            activate_with_swap_vitals,
            retain_outgoing_state,
            result_resource_identity,
            result_winner_identity,
            result_announcer_identity,
            victory_logo_identity
        );
        #[cfg(feature = "verbose-trace")]
        skyline::install_hooks!(battle_hud_draw_report, report_created_body,
            report_shared_article_params, construct_bodies);
        // Register once, not on each menu change. The callback's existing
        // exact-entry/body checks ignore every fighter outside the active pair.
        // Costume-specific Smashline agents can replace the base Mario callback table.
        // A global fighter callback still reaches those agents; fighter_frame's
        // kind/costume and exact-entry/body checks restrict all actual behavior.
        Agent::new("fighter").on_line(Main, fighter_frame).install();
        // Fixed pair is prepared before CSS load; no dynamic frontend.
        swap_button_filter::install();
        trace("COMPAT input-callers-r1: mapper entry preserved; local physical buttons reserved around full mapping chain");
        result_costume::install();
        exit_trace::install();

        trace("FIXED TEST native switching hooks installed; CSS unchanged");
    }
}



