//! Temporary, sparse match-boundary capture for the 3.0 No Contest report.
//! No battle-frame hooks, resource mutation, waiting or cleanup bypasses.
use std::sync::atomic::{AtomicUsize, Ordering};

static EVENTS: AtomicUsize = AtomicUsize::new(0);

pub fn event(message: &str) {
    let sequence = EVENTS.fetch_add(1, Ordering::Relaxed);
    // Bound disk traffic even if a native boundary unexpectedly repeats.
    if sequence < 1024 {
        crate::trace(&format!("EXIT_DIAG {} {}", sequence, message));
    }
}

unsafe fn entry_event(entry: *const u8, stage: &str) {
    if let Some(pair) = crate::entry_pair(entry) {
        event(&format!("{} entry={} members={:x?} count={} bodies={} current={} state={} phase={} retiring={}",
            stage, crate::read::<u32>(entry, 0xe0), pair.members, pair.count(),
            crate::read::<u64>(entry, 0x4150), crate::read::<u8>(entry, 0x5918),
            crate::read::<u8>(entry, 0x5920), crate::read::<u8>(entry, 0x591c),
            crate::read::<u8>(entry, 0x591e)));
    }
}

// 13.0.5 entry retirement: x0 is FighterEntry; no other arguments or return.
// Save only ID before calling native code. Do not read retired bodies afterward.
#[skyline::hook(offset = 0x0065_24e0)]
unsafe fn retire_entry(entry: *mut u8) {
    let id = crate::entry_pair(entry).map(|_| crate::read::<u32>(entry, 0xe0));
    if id.is_some() { entry_event(entry, "entry-retire-begin"); }
    original!()(entry);
    if let Some(id) = id { event(&format!("entry-retire-return entry={}", id)); }
}

// Native function preserves entry in x19 at each boundary. These probes only
// read the descriptor, never a body or job that may already have been freed.
macro_rules! boundary {
    ($name:ident, $offset:literal, $label:literal) => {
        #[skyline::hook(offset = $offset, inline)]
        unsafe fn $name(ctx: &mut skyline::hooks::InlineCtx) {
            entry_event(ctx.registers[19].x() as *const u8, $label);
        }
    };
}
boundary!(first_body, 0x0065_2684, "body0-cleanup");
boundary!(second_body, 0x0065_28f0, "body1-cleanup");
boundary!(third_body, 0x0065_2b6c, "body2-cleanup");
boundary!(shared_body, 0x0065_2d24, "shared-cleanup");
boundary!(body_jobs_done, 0x0065_2e9c, "body-jobs-done");
boundary!(resources, 0x0065_3130, "resource-cleanup");
boundary!(loader, 0x0065_31c0, "loader-cleanup");

pub unsafe fn install() {
    skyline::install_hooks!(retire_entry, first_body, second_body, third_body,
        shared_body, body_jobs_done, resources, loader);
    event("exit-trace-r1 installed; match-boundary diagnostics only; no crash fix claimed");
}
