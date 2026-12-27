//! Reserve the chosen physical button ONLY while mapping a live local EIA duo.
//! No saved profile writes, global shield/jump removal, or menu input changes.
use crate::config::SwapButton;

// Native controller buttons at +8 are reordered from nn::hid. Verified against
// the 13.0.5 mapper's tbz/tbnz branches and per-button mapping-byte consumers.
// HDR dynamic/src/ext.rs documents the same layout; no HDR implementation copied.
pub fn native_mask(button: SwapButton) -> u32 {
    match button {
        SwapButton::X => 1 << 4,
        SwapButton::Y => 1 << 7,
        SwapButton::L => 1 << 8,
        SwapButton::R => 1 << 9,
        SwapButton::ZL => 1 << 10,
        SwapButton::ZR => 1 << 11,
        _ => 0, // Keep existing taunt/stick-click behavior unchanged.
    }
}

pub fn filtered(button: SwapButton, buttons: u32) -> u32 { buttons & !native_mask(button) }
pub fn restore_selected(button: SwapButton, before: u32, after: u32) -> u32 {
    filtered(button, after) | (before & native_mask(button))
}

// A hint only changes search order. Every hit must pass the full live-body
// validator again; cache no pointers, controller state or ownership decisions.
fn find_validated<T>(hint: i32, mut validate: impl FnMut(i32) -> Option<T>) -> Option<(i32, T)> {
    if (0..8).contains(&hint) {
        if let Some(value) = validate(hint) { return Some((hint, value)); }
    }
    for id in 0..8 {
        if id == hint { continue; }
        if let Some(value) = validate(id) { return Some((id, value)); }
    }
    None
}

#[cfg(not(test))]
static OWNER_HINTS: [std::sync::atomic::AtomicI32; 8] =
    [const { std::sync::atomic::AtomicI32::new(-1) }; 8];

pub const SIGNATURES: &[(usize, &[u32])] = &[
    // Called through the game's two callers, never hooked by EIA. A checked
    // Skyline detour here is allowed by native_compat; its body stays guarded.
    (0x0175_0dd0, &[0xd10203ff,0xf90023f7,0xa90557f6,0xa9064ff4]),
    (0x0175_0e08, &[0xf9400874,0xb9409e82,0x51000448]),
    // Whole function entries avoid overwriting branch targets near the BLs.
    (0x0175_4650, &[0xa9bb67fa,0xa9015ff8,0xa90257f6,0xa9034ff4,0xa9047bfd,0x910103fd]),
    (0x0175_5160, &[0x3100045f,0x54000240,0x93407c49,0xaa0103e8,0xf1001d3f,0x54000348]),
    // The caller uses the same port for input-owner lookup and mapper w1.
    (0x0175_46e4, &[0x8b1602e2,0xaa1503e0,0xaa1403e1,0x0a080124,0x97fff1b7]),
    (0x0175_5238, &[0x91006009,0xaa0903e0,0x1a9f17eb,0x92407c41,0xaa0803e2,0x0a0a0164,0x97ffeee0]),
];

#[cfg(not(test))]
unsafe fn scoped_button(port: i32, wrapper: *mut u8) -> Option<u32> {
    use crate::{read, FIGHTER_MANAGER};
    use smash::app::{self, lua_bind::*, sv_information};
    use skyline::hooks::{getRegionAddress, Region};
    if !(0..8).contains(&port) || wrapper.is_null() || FIGHTER_MANAGER.is_null()
        || !sv_information::is_ready_go() || FighterManager::is_result_mode(FIGHTER_MANAGER)
        || !crate::css_match::expansion_enabled() { return None; }
    let base = getRegionAddress(Region::Text) as *const u8;
    let inputs: *const u8 = read(base, 0x052c_50f0);
    if inputs.is_null() || read::<u8>(inputs, 0x580 + port as usize) != 0 { return None; }
    let controller: i32 = read(inputs, 0x298 + 4 * port as usize);
    if !(0..10).contains(&controller) { return None; }
    let expected: *mut u8 = read(base, 0x0533_9860 + 8 * controller as usize);
    if wrapper != expected { return None; }
    let raw: *const u8 = read(wrapper, 0x10);
    if raw.is_null() || read::<u8>(raw, 0xb8) == 0 { return None; }
    let style: u32 = read(raw, 0x9c);
    let npad: u32 = read(raw, 0xa0);
    if !crate::swap_input::supported_device(style, npad) { return None; }

    // Do not equate entry ID, CSS slot, physical controller index and Npad ID.
    // Follow each live native body's input owner, including a swapped partner.
    let hint = &OWNER_HINTS[port as usize];
    let found = find_validated(hint.load(std::sync::atomic::Ordering::Relaxed), |id| {
        let entry = FighterManager::get_fighter_entry(FIGHTER_MANAGER, app::FighterEntryID(id)) as *const u8;
        let pair = crate::entry_pair(entry)?;
        if read::<u8>(entry, 0x591f) != crate::AEGIS_FLAGS || read::<u64>(entry, 0x4150) != pair.count() as u64 { return None; }
        let member: u8 = read(entry, 0x5918);
        if member as u32 >= pair.count() { return None; }
        let info = FighterManager::get_fighter_information(FIGHTER_MANAGER, app::FighterEntryID(id));
        if info.is_null() || FighterInformation::is_operation_cpu(info) { return None; }
        let body: *const u8 = read(entry, 0x4160 + member as usize * 8);
        if body.is_null() { return None; }
        let boma: *const u8 = read(body, 0x20);
        (crate::swap_input::owner_port(boma, base as usize) == Some(port)).then_some(native_mask(pair.swap_button) | if pair.direct && pair.count()==3 {native_mask(pair.third_button)} else {0})
    });
    hint.store(found.map_or(-1, |(id, _)| id), std::sync::atomic::Ordering::Relaxed);
    found.map(|(_, mask)| mask).filter(|mask| *mask != 0)
}

#[cfg(not(test))]
unsafe fn reserve_port(inputs: *mut u8, port: i32) -> Option<Reservation> {
    use skyline::hooks::{getRegionAddress, Region};
    use crate::{read, write};
    let base = getRegionAddress(Region::Text) as *const u8;
    if inputs.is_null() || !(0..8).contains(&port)
        || inputs != read::<*mut u8>(base, 0x052c_50f0) { return None; }
    // Match both callers' connected-controller path. Their fallback wrapper
    // is not a local player's device and must never be filtered.
    let manager: *const u8 = read(base, 0x0533_98b0);
    if manager.is_null() || read::<u8>(manager, 8) == 0 { return None; }
    let controller: i32 = read(inputs, 0x298 + port as usize * 4);
    if !(0..10).contains(&controller) { return None; }
    let wrapper: *mut u8 = read(base, 0x0533_9860 + controller as usize * 8);
    let mask = scoped_button(port, wrapper)?;
    let raw: *mut u8 = read(wrapper, 0x10);
    let before: u32 = read(raw, 8);
    write(raw, 8, before & !mask);
    Some(Reservation { raw, before, mask })
}

#[cfg(not(test))]
struct Reservation { raw: *mut u8, before: u32, mask: u32 }

#[cfg(not(test))]
impl Drop for Reservation {
    fn drop(&mut self) { unsafe {
        crate::write(self.raw, 8,
            (crate::read::<u32>(self.raw, 8) & !self.mask) | (self.before & self.mask));
    } }
}

// Reserve across the ENTIRE mapper chain, including another mod's postprocess.
// The batch caller only maps eight ports and copies replay overrides; it does
// not sample SDK input. No allocation, new controller polling, or saved writes.
#[cfg(not(test))]
#[skyline::hook(offset = 0x0175_4650)]
unsafe fn map_all_ports(inputs: *mut u8) -> u32 {
    let mut held: [Option<Reservation>; 8] = std::array::from_fn(|_| None);
    for port in 0..8 { held[port] = reserve_port(inputs, port as i32); }
    let result = original!()(inputs);
    // Reverse nesting also restores correctly if native ports alias a device.
    for item in held.iter_mut().rev() { drop(item.take()); }
    result
}

#[cfg(not(test))]
#[skyline::hook(offset = 0x0175_5160)]
unsafe fn map_one_port(inputs: *mut u8, out: *mut u8, port: i32) -> u32 {
    let _held = if out.is_null() { None } else { reserve_port(inputs, port) };
    original!()(inputs, out, port)
}

#[cfg(not(test))]
pub fn install() { skyline::install_hooks!(map_all_ports, map_one_port); }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hints_are_revalidated_and_migrate_with_the_live_owner() {
        // Current owner is entry 6. A stale entry-2 hint is not authority.
        let mut visits = Vec::new();
        let found = find_validated(2, |id| {
            visits.push(id);
            (id == 6).then_some(SwapButton::R)
        });
        assert_eq!(found, Some((6, SwapButton::R)));
        assert_eq!(visits.iter().filter(|&&id| id == 2).count(), 1);
        visits.clear();
        let found = find_validated(6, |id| {
            visits.push(id);
            (id == 6).then_some(SwapButton::Y)
        });
        assert_eq!(found, Some((6, SwapButton::Y))); // reads current binding
        assert_eq!(visits, [6]); // one full validation after warm-up
        assert_eq!(find_validated::<SwapButton>(6, |_| None), None); // removed/CPU
        assert_eq!(find_validated(-1, |id| (id == 0).then_some(1)), Some((0, 1)));
    }
    #[test]
    fn four_players_keep_separate_hints_without_equating_ports_and_entries() {
        let owners = [7, 2, 5, 0];
        let mut hints = [-1; 4];
        for _ in 0..2 {
            for port in 0..4 {
                let mut calls = 0;
                let found = find_validated(hints[port], |id| {
                    calls += 1;
                    (id == owners[port]).then_some(port)
                }).unwrap();
                if hints[port] >= 0 { assert_eq!(calls, 1); }
                hints[port] = found.0;
                assert_eq!(found, (owners[port], port));
            }
        }
        // Reusing an entry ID after a match must not preserve its old owner.
        assert_eq!(find_validated(hints[0], |id| (id == 3).then_some(0)), Some((3, 0)));
        for hint in [-5, 8, i32::MAX] {
            let mut count = 0;
            assert_eq!(find_validated::<u8>(hint, |_| { count += 1; None }), None);
            assert_eq!(count, 8);
        }
    }
    #[test]
    fn reserve_one_source_not_every_button_with_the_same_action() {
        let shoulders = native_mask(SwapButton::L) | native_mask(SwapButton::R);
        assert_eq!(filtered(SwapButton::R, shoulders), native_mask(SwapButton::L));
        let jumps = native_mask(SwapButton::X) | native_mask(SwapButton::Y);
        assert_eq!(filtered(SwapButton::Y, jumps), native_mask(SwapButton::X));
        for b in SwapButton::ALL {
            let f = filtered(b, u32::MAX);
            assert_eq!(f ^ u32::MAX, native_mask(b));
            assert_eq!(restore_selected(b, u32::MAX, f), u32::MAX);
            assert_eq!(filtered(b, 0), 0);
        }
    }
    #[test]
    fn restore_does_not_undo_unrelated_native_changes() {
        let before = native_mask(SwapButton::R) | 0x20;
        assert_eq!(restore_selected(SwapButton::R, before, 0x40), native_mask(SwapButton::R) | 0x40);
        for b in [SwapButton::UpTaunt, SwapButton::DownTaunt, SwapButton::LeftStick, SwapButton::RightStick] {
            assert_eq!(filtered(b, u32::MAX), u32::MAX);
        }
    }
    #[test]
    fn physical_bits_are_not_mistaken_for_native_bits() {
        for (b, hid, native) in [(SwapButton::L,0x40,0x100),(SwapButton::R,0x80,0x200),
            (SwapButton::ZL,0x100,0x400),(SwapButton::ZR,0x200,0x800),
            (SwapButton::Y,8,0x80),(SwapButton::X,4,0x10)] {
            assert_eq!(crate::swap_input::click_mask(b), hid);
            assert_eq!(native_mask(b), native);
        }
    }
    #[test]
    fn every_binding_roundtrips_cycles_and_triggers_once() {
        use crate::swap_input::{ClickGate,click_mask};
        let mut cycle = SwapButton::UpTaunt;
        for b in SwapButton::ALL {
            assert_eq!(cycle, b);
            assert_eq!(SwapButton::parse(b.as_str()).unwrap(), b);
            if native_mask(b) != 0 {
                assert_eq!(SwapButton::parse(&b.as_str().to_uppercase()).unwrap(), b);
            }
            cycle = cycle.next();
            if click_mask(b) == 0 { continue; }
            let mut gates = [ClickGate::new(); 4];
            for p in 0..4 {
                assert!(!gates[p].sample(p+1,b,Some((p+5,0))));
                assert!(gates[p].sample(p+1,b,Some((p+5,click_mask(b)))));
                for _ in 0..60 { assert!(!gates[p].sample(p+1,b,Some((p+5,click_mask(b))))); }
                assert!(!gates[p].sample(p+1,b,Some((p+5,0))));
                assert!(gates[p].sample(p+1,b,Some((p+5,click_mask(b)))));
            }
        }
        assert_eq!(cycle, SwapButton::UpTaunt);
    }
}
