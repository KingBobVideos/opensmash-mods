//! CSS preview isolation and the native resource retirement boundary (13.0.5).
//!
//! A hover cache is keyed only by its vanilla 0x20-byte descriptor. It cannot
//! distinguish two partners of the same main. Keep those cached previews
//! vanilla, including the nested eight-player snapshot made by 0x17e4f90.
//! A new match lineup is published only after the real player loaders have
//! joined their jobs and released their resources under the OLD lineup.

use crate::{css_match, css_state::MatchLineup, read, FIGHTER_MANAGER};
use skyline::hooks::{getRegionAddress, Region};
use smash::app::lua_bind::FighterManager;
use std::sync::Mutex;

const RESOURCE_MANAGER_GLOBAL: usize = 0x0532_4680;
const PLAYER_LOADER_VTABLE: usize = 0x0509_fb10;
const PLAYER_LOADER_RESET: usize = 0x017e_44f0;
const PLAYER_LOADER_PARTIAL_RESET: usize = 0x017e_45f0;

extern "C" {
    // Same nn::os ABI used by nnsdk. A process-wide boolean would also affect
    // resource worker threads while the UI was making a preview request.
    #[link_name = "_ZN2nn2os16GetCurrentThreadEv"]
    fn current_thread() -> *mut u8;
}

static PREVIEW_THREADS: Mutex<Vec<(usize, usize)>> = Mutex::new(Vec::new());
static COMMIT_LOCK: Mutex<()> = Mutex::new(());

struct PreviewScope(usize);

impl PreviewScope {
    unsafe fn enter() -> Self {
        let id = current_thread() as usize;
        let mut threads = PREVIEW_THREADS.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, depth)) = threads.iter_mut().find(|(thread, _)| *thread == id) {
            *depth += 1;
        } else {
            threads.push((id, 1));
        }
        Self(id)
    }
}

impl Drop for PreviewScope {
    fn drop(&mut self) {
        let mut threads = PREVIEW_THREADS.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(index) = threads.iter().position(|(thread, _)| *thread == self.0) {
            threads[index].1 -= 1;
            if threads[index].1 == 0 { threads.swap_remove(index); }
        }
    }
}

/// Consult this BEFORE expanding a member_list request in lib.rs.
pub fn suppress_members() -> bool {
    let id = unsafe { current_thread() as usize };
    PREVIEW_THREADS.lock().unwrap_or_else(|e| e.into_inner())
        .iter().any(|(thread, depth)| *thread == id && *depth != 0)
}

// x0=CSS cache manager; x1=const 0x20-byte preview descriptor; void return.
// Native takes its own cache mutex and may immediately reuse an older entry.
#[skyline::hook(offset = 0x0066_ded0)]
unsafe fn preload_preview(cache: *mut u8, descriptor: *const u8) {
    let _scope = PreviewScope::enter();
    original!()(cache, descriptor);
}

unsafe fn no_live_entries() -> bool {
    FIGHTER_MANAGER.is_null() || FighterManager::entry_count(FIGHTER_MANAGER) == 0
}

/// Prepare first, then retire every main-player loader before publication.
///
/// Caller contract: run on the CSS thread at a VERIFIED ready/exit boundary,
/// BEFORE the native all-player preload batch and before any FighterEntry is
/// created. On Err, keep the user on CSS; do not advance with the old lineup.
/// Call once per accepted ready transition, not once per transition animation
/// frame. We deliberately reset even an equal lineup: the CSS-selected main
/// costume is not part of PairConfig and may have changed independently.
///
/// Do not call from an isolated 0x66dcf0 preload. Retiring the other players
/// there would leave them unloaded unless a subsequent complete batch runs.
pub unsafe fn commit(next: MatchLineup) -> Result<(), String> {
    commit_impl(next, true)
}

/// Once at a new CSS scene, including a scene where custom pairs are disabled.
/// Keep the old snapshot alive throughout retirement, then publish the empty
/// snapshot. Even failure disables further expansion, but never destroys a
/// live FighterEntry's resources or silently publishes a new ownership table.
pub unsafe fn retire_for_css_entry() -> Result<(), String> {
    crate::exit_trace::event("css-entry-retirement begin");
    css_match::set_expansion_enabled(false);
    let result = commit_impl(MatchLineup::default(), false);
    if let Err(error) = &result {
        trace!(&format!("CSS entry retirement deferred: {}", error));
    }
    crate::exit_trace::event(&format!("css-entry-retirement return {:?}", result));
    result
}

unsafe fn commit_impl(next: MatchLineup, enable: bool) -> Result<(), String> {
    crate::exit_trace::event(&format!("lineup-commit begin expansion={} teams={}", enable, next.pairs.len()));
    for (port, pair) in &next.pairs {
        crate::exit_trace::event(&format!("team P{} main={} second={} c{:02} third={:?}",
            port + 1, pair.main.name, pair.swap.name, pair.swap_costume,
            pair.third.map(|(fighter, color)| (fighter.name, color))));
    }
    let prepared = css_match::prepare(next)?;
    let _commit = COMMIT_LOCK.lock().map_err(|_| "CSS loading lock unavailable")?;
    if !no_live_entries() {
        return Err("Wait for the previous match to finish unloading".into());
    }

    let base = getRegionAddress(Region::Text) as *const u8;
    let manager: *const u8 = read(base, RESOURCE_MANAGER_GLOBAL);
    // 0x17eb040 owns eight normal fighter loaders at manager+[0..0x38],
    // then publishes them into the views at manager+[0xe8..0x120]. Include
    // both sets because an old owner can remain allocated after a view clears.
    // Do not touch the manager's unrelated stage/common/Mii resource objects.
    let mut loaders: Vec<*mut u8> = Vec::with_capacity(16);
    if !manager.is_null() {
        for slot in 0..8 {
            for offset in [slot * 8, 0xe8 + slot * 8] {
                let loader: *mut u8 = read(manager, offset);
                if loader.is_null() || loaders.contains(&loader) { continue; }
                let vtable: *const u8 = read(loader, 0);
                if vtable as usize != base as usize + PLAYER_LOADER_VTABLE
                    || read::<usize>(vtable, 0x18) != base as usize + PLAYER_LOADER_RESET
                    || read::<usize>(vtable, 0x20) != base as usize + PLAYER_LOADER_PARTIAL_RESET
                {
                    // Preflight every object before changing ANY resources.
                    return Err("This mode uses a different fighter loader; return to local Smash".into());
                }
                loaders.push(loader);
            }
        }
    }

    // Native full reset joins/cancels loader+a8, releases the resource tree,
    // clears prepared/active at +4c/+50, and retires module references. It
    // leaves the loader allocation owned by the manager. Never replace this
    // with raw flag writes or a deleting destructor.
    let reset: unsafe extern "C" fn(*mut u8) =
        std::mem::transmute(base.add(PLAYER_LOADER_RESET));
    for &loader in &loaders {
        #[cfg(feature = "ready-trace")]
        if enable { crate::ready_trace!(&format!("READY_DIAG loader-reset begin loader={:p}", loader)); }
        crate::exit_trace::event(&format!("loader-reset begin loader={:p}", loader));
        reset(loader);
        crate::exit_trace::event(&format!("loader-reset return loader={:p}", loader));
        #[cfg(feature = "ready-trace")]
        if enable { crate::ready_trace!(&format!("READY_DIAG loader-reset done loader={:p}", loader)); }
    }

    css_match::publish_after_loader_reset(prepared);
    css_match::set_expansion_enabled(enable);
    crate::exit_trace::event(&format!("lineup-published expansion={} teams={}", enable, prepared.pairs.len()));
    #[cfg(feature = "ready-trace")]
    crate::ready_trace!(&format!("READY_DIAG lineup-published pairs={} loaders={} expansion={}",
        prepared.pairs.len(), loaders.len(), enable));
    trace!(&format!("CSS {} pairs={} retired_player_loaders={} expansion={}",
        if enable { "COMMIT" } else { "ENTRY RESET" },
        prepared.pairs.len(), loaders.len(), enable));
    Ok(())
}

// Root validates the complete set before installing any EIA hooks. Cover the
// preview ABI plus reset's job handling, virtual dispatch and flag clear.
pub const SIGNATURES: &[(usize, &[u32])] = &[
    (0x0066_ded0, &[0xd10243ff, 0xa9036ffc, 0xa90467fa, 0xa9055ff8,
        0xa90657f6, 0xa9074ff4, 0xa9087bfd, 0x910203fd, 0x9100c013, 0xaa0003f4]),
    (0x017e_44f0, &[0xa9be4ff4, 0xa9017bfd, 0x910043fd, 0xf9405414,
        0xaa0003f3, 0xb40005d4]),
    (0x017e_45bc, &[0xf9400268, 0xf9401108, 0xaa1303e0, 0xd63f0100,
        0xf9425e60, 0x9112e274, 0x940000b3, 0xf902627f, 0xf9025a74]),
    (0x017e_46bc, &[0x9100a274, 0xaa1403e0, 0x948774bf, 0xf8410e60,
        0x3900427f, 0x97fff8e8, 0xaa1403e0, 0xa9007e7f, 0xf81f8273,
        0x948774bc, 0xf803c27f]),
    (0x017e_b024, &[0xf8755808, 0x2a0203f4, 0xaa0003f3, 0x92407eb7,
        0xb50004c8, 0x52809901]),
];

pub unsafe fn install() {
    skyline::install_hooks!(preload_preview);
    trace!("CSS loading ready: vanilla hover caches; checked native loader retirement");
}
