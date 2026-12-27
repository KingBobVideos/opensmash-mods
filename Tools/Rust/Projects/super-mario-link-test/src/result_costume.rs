//! Native result snapshots pair active fighter kind with CSS-main color.
//! Correct only the presentation color after its native store, while the
//! entry and active body can prove ownership. No graphics/resource replacement.
use crate::config::PairConfig;

pub fn corrected_color(pair: &PairConfig, member: u8, finishing_kind: u32,
    main_color: u32, native_color: u32) -> Option<u8> {
    let color=pair.alternate_color(finishing_kind)?;
    (member > 0 && (member as u32) < pair.count() && pair.members[member as usize] == finishing_kind
        && main_color <= 127 && native_color == main_color && native_color != color).then_some(color as u8)
}

pub const SIGNATURES: &[(usize, &[u32])] = &[
    // Manager -> implementation -> entry[index]; record stride and address.
    (0x0157_33d8, &[0x52870c1b, 0xd001ea9c, 0x9123ab9c]),
    (0x0157_3404, &[0xd001ea28, 0xf9427d08, 0xf9400108, 0x8b160d08, 0xf9401118,
        0xb40004b8, 0x3940d308, 0x8b15029a, 0x39018b48]),
    // Active kind then CSS-main costume into the snapshot.
    (0x0157_3478, &[0xf94007e8, 0xb9400d08, 0x39018348, 0x39410709,
        0x39018f49, 0xb9401308, 0x39019748]),
    (0x0157_da24, &[0xf9427f88, 0xf9400108, 0x8b150d08, 0xf9401119]),
    (0x0157_da58, &[0xf9401368, 0x9001ea49, 0x91060129, 0xa9014ff6,
        0x8b160136, 0x8b130113, 0xf942dac8, 0xf9002e68]),
    (0x0157_dad8, &[0xf94017e8, 0xb9400d08, 0x39018268, 0x3956e2c8,
        0x39018668, 0x39410728, 0x39018e68, 0x39019268, 0xb9401328]),
];

#[cfg(not(test))]
unsafe fn correct_snapshot(entry: *const u8, record: *mut u8, id: u64) {
    use crate::{read, write, FIGHTER_MANAGER};
    use smash::app::{self, lua_bind::FighterManager};
    #[cfg(feature = "ready-trace")]
    {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static SEEN: AtomicUsize = AtomicUsize::new(0);
        if SEEN.fetch_add(1, Ordering::Relaxed) < 8 {
            // Addresses only: no extra native dereferences for diagnostics.
            crate::ready_trace!(&format!("READY_DIAG result-snapshot entry={:p} record={:p} id={} expansion={}",
                entry, record, id, crate::css_match::expansion_enabled()));
        }
    }
    if entry.is_null() || record.is_null() || id >= 8 || FIGHTER_MANAGER.is_null()
        || !crate::css_match::expansion_enabled() { return; }
    if FighterManager::get_fighter_entry(FIGHTER_MANAGER, app::FighterEntryID(id as i32)) as *const u8 != entry
        || read::<u32>(entry, 0xe0) != id as u32 { return; }
    let Some(pair) = crate::entry_pair(entry) else { return; };
    if read::<u8>(entry, 0x591f) != crate::AEGIS_FLAGS || read::<u64>(entry, 0x4150) != pair.count() as u64 { return; }
    let member: u8 = read(entry, 0x5918);
    if member == 0 || member as u32 >= pair.count() { return; }
    let body: *const u8 = read(entry, 0x4160 + member as usize * 8);
    if body.is_null() || read::<u32>(body, 0xc) != pair.members[member as usize] { return; }
    if let Some(color) = corrected_color(pair, member, read::<u8>(record, 0x60) as u32,
        read::<u8>(entry, 0x41) as u32, read::<u8>(record, 0x63) as u32) {
        write(record, 0x63, color);
        crate::trace!(&format!("RESULT_COSTUME entry={} member={} color=c{:02}", id, member, color));
    }
}

#[cfg(not(test))]
#[skyline::hook(offset = 0x0157_348c, inline)]
unsafe fn update_result_snapshot(ctx: &mut skyline::hooks::InlineCtx) {
    correct_snapshot(ctx.registers[24].x() as *const u8,
        ctx.registers[26].x() as *mut u8, ctx.registers[22].x());
}

#[cfg(not(test))]
#[skyline::hook(offset = 0x0157_daf4, inline)]
unsafe fn create_result_snapshot(ctx: &mut skyline::hooks::InlineCtx) {
    // Next store uses w8 for record+0x64. Leave that register/field untouched.
    correct_snapshot(ctx.registers[25].x() as *const u8,
        ctx.registers[19].x() as *mut u8, ctx.registers[21].x());
}

#[cfg(not(test))]
pub fn install() { skyline::install_hooks!(update_result_snapshot, create_result_snapshot); }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finishing_partner_uses_its_own_costume_including_added_slots() {
        let mut pair = crate::config::default_pair();
        for main in [0, 3, 7, 8, 104, 127] {
            for partner in [0, 6, 8, 104, 127] {
                pair.swap_costume = partner;
                assert_eq!(corrected_color(&pair, 1, pair.swap.kind, main, main),
                    (main != partner as u32).then_some(partner));
            }
        }
    }
    #[test]
    fn main_unrelated_invalid_or_already_adjusted_snapshots_stay_native() {
        let mut pair = crate::config::default_pair();
        pair.swap_costume = 104;
        assert_eq!(corrected_color(&pair, 0, pair.main.kind, 6, 6), None);
        assert_eq!(corrected_color(&pair, 1, pair.main.kind, 6, 6), None);
        assert_eq!(corrected_color(&pair, 1, 0xff, 6, 6), None);
        assert_eq!(corrected_color(&pair, 2, pair.swap.kind, 6, 6), None);
        assert_eq!(corrected_color(&pair, 1, pair.swap.kind, 6, 104), None);
        assert_eq!(corrected_color(&pair, 1, pair.swap.kind, 6, 9), None);
        assert_eq!(corrected_color(&pair, 1, pair.swap.kind, 255, 255), None);
    }
}
