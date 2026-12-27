//! Native local-controller routing. No all-controller polling and no assumption
//! that fighter entry IDs equal player ports. Physical sampling stays read-only;
//! swap_button_filter separately reserves the selected button during mapping.
use crate::config::SwapButton;

// Physical nn::hid button bits, NOT the native game's reordered bitfield.
pub fn click_mask(button: SwapButton) -> u32 {
    match button {
        SwapButton::LeftStick => 1 << 4,
        SwapButton::RightStick => 1 << 5,
        SwapButton::L => 1 << 6,
        SwapButton::R => 1 << 7,
        SwapButton::ZL => 1 << 8,
        SwapButton::ZR => 1 << 9,
        SwapButton::Y => 1 << 3,
        SwapButton::X => 1 << 2,
        _ => 0,
    }
}

// Convert only supported physical inputs from the game's already-sampled
// controller word. Stick directions, taunts and action mappings are excluded.
// Reading this same source as the mapper avoids a second SDK/style lookup.
pub fn physical_buttons(native: u32) -> u32 {
    ((native >> 16) & 3) << 4 // L/R stick clicks
        | ((native >> 8) & 15) << 6 // L/R/ZL/ZR
        | ((native >> 4) & 1) << 2 // X
        | ((native >> 7) & 1) << 3 // Y
}

// A controller's identity must not depend on an active fighter or a native
// snapshot pointer. Keep the native device ID: handheld is 8, not SDK ID 0x20.
fn source_key(port: u32, controller: u32, npad: u32, style: u32) -> usize {
    ((port as usize) << 40) | ((controller as usize) << 32)
        | ((npad as usize) << 24) | style as usize
}

// Native handheld constructor 0x3742740 writes style=1 and device=8 together.
// Its updater 0x36688ac separately passes SDK ID 0x20. Do not confuse the two.
// Both the physical reader and mapper reservation must use the same rule.
pub(crate) fn supported_device(style: u32, device: u32) -> bool {
    (1..=7).contains(&style)
        && (device < 8 || (style == 1 && (device == 8 || device == 0x20)))
}

// ControlModule +0x110 is processed fighter state, NOT the input owner.
// Native 0x6b92f4 passes +0x118 to the input updater. Its owner is constructed
// at 0x6b6f10: +8 is the assigned player port, and the concrete vtable is
// installed at 0x6b6ff0. The base input implementation uses the same prefix.
// Read afresh on either member; never cache a body pointer or guess entry=port.
// Keep this exact pointer walk available to host tests as well as the game.
pub(crate) unsafe fn owner_port(boma: *const u8, text: usize) -> Option<i32> {
    unsafe fn at<T: Copy>(p: *const u8, offset: usize) -> T {
        std::ptr::read_unaligned(p.add(offset).cast::<T>())
    }
    if boma.is_null() { return None; }
    let control: *const u8 = at(boma, 0x48);
    if control.is_null() { return None; }
    let owner: *const u8 = at(control, 0x118);
    if owner.is_null() { return None; }
    let vtable: usize = at(owner, 0);
    if vtable != text + 0x04f8_5d30 && vtable != text + 0x04f6_bce0 {
        return None;
    }
    let port: i32 = at(owner, 8);
    (0..8).contains(&port).then_some(port)
}

#[derive(Clone, Copy)]
pub struct ClickGate {
    owner: usize,
    source: usize,
    mask: u32,
    released: bool,
}

impl ClickGate {
    pub const fn new() -> Self { Self { owner: 0, source: 0, mask: 0, released: false } }

    // Sample even during swap cooldown/forbidden states: a rejected click must
    // not be queued for later. A new/disconnected source needs release first.
    pub fn sample(&mut self, owner: usize, button: SwapButton, input: Option<(usize, u32)>) -> bool {
        let mask = click_mask(button);
        let Some((source, buttons)) = input.filter(|_| mask != 0) else {
            *self = Self::new();
            return false;
        };
        if self.owner != owner || self.source != source || self.mask != mask {
            *self = Self { owner, source, mask, released: false };
        }
        let down = buttons & mask != 0;
        let triggered = down && self.released;
        self.released = !down;
        triggered
    }
}

// Every chain/array bound is checked against these local SSBU 13.0.5 native
// consumers before installation. Kept separate from the unchanged 94 guards.
pub const SIGNATURES: &[(usize, &[u32])] = &[
    // Native wrapper -> raw -> connected flag -> style consumer.
    (0x0330_1bd0, &[0x900101c8,0xf9443108,0xb4000168,0xf9400908,0x3942ed09,0x34000109,0xb9409d09]),
    (0x0200_1260, &[0xf9402400,0xf9400008,0xf940bd01,0xd61f0020]),
    (0x006b_92f4, &[0xf9408e61,0x91008260,0x97f4ff91]),
    (0x006b_6f30, &[0xb00245a8,0x91338108,0xf9000008,0x93407c28,0xaa0603f3,0x2a0503f6,0x2a0403fa,0x2a0303f5,0xb9000be2,0xaa0103f8,0xaa0003f7,0xb9000818,0xf100211f]),
    (0x006b_6ff0, &[0xf0024668,0x9134c108,0xf90002e8]),
    (0x003f_7258, &[0xb9800808,0xaa0003f3,0x3100051f,0x54000620,0x7100211f,0x54000d02,0xd0027669,0xf9407929,0x8b080d28,0xf9415d15]),
    (0x0175_4690, &[0x8b140a68,0xb9829908,0x7100251f,0x54000408,0xf9445b29,0x39402129,0x34000089,0xf8687b43,0xb5000063,0x1400001a,0xaa1803e3,0xf9400869,0x3942e129]),
    (0x0175_4730, &[0x39560268,0x34000068,0xf942a268,0xf9015e68]),
    (0x0175_0e08, &[0xf9400874,0xb9409e82,0x51000448,0xaa0003f5]),
    // Legacy controller consumer anchor; +0xa0 uses native device numbering.
    (0x0366_76fc, &[0xf9400808,0xd10013a0,0xb940a108,0xb81fc3a8,0x940d7e39]),
    // Handheld style/device constructor and separate SDK read/connection flags.
    (0x03742ce4, &[0xf000d7a8,0x91002108,0xf90002c8,0xd2800028,0xf2c00108,0xf809c2c8]),
    (0x036688ac, &[0x321b03e8,0xd10093a0,0xb81dc3a8,0x940d799e,0x370800c0,0x35000ee0,0x3902e27f,0x780bf27f,0xb80bb27f,0x14000073,0x320003f4,0x910003e0,0xd10093a1,0xb9009e74,0x940d79e3,0x3902e274,0x394083e9,0x79017a7f,0x780bf27f,0x5301052a,0x12000129,0x3902ee69,0x3902fa6a]),
];

#[cfg(not(test))]
#[derive(Clone, Copy, PartialEq, Eq)]
struct Report {
    reason: &'static str,
    member: u8,
    port: i32,
    controller: i32,
    npad: u32,
    style: u32,
    native_clicks: u32,
    hid_clicks: u32,
}

#[cfg(not(test))]
#[derive(Clone, Copy)]
struct InputState {
    gate: ClickGate,
    #[cfg(feature = "verbose-trace")]
    last: Option<Report>,
    #[cfg(feature = "verbose-trace")]
    reports: u32,
}

#[cfg(not(test))]
impl InputState {
    const fn new() -> Self { Self {
        gate: ClickGate::new(),
        #[cfg(feature = "verbose-trace")]
        last: None,
        #[cfg(feature = "verbose-trace")]
        reports: 0,
    } }
}

#[cfg(not(test))]
static GATES: std::sync::Mutex<[[InputState; 2]; 8]> = std::sync::Mutex::new([[InputState::new(); 2]; 8]);

#[cfg(not(test))]
pub fn reset() { *GATES.lock().unwrap() = [[InputState::new(); 2]; 8]; }

#[cfg(not(test))]
pub unsafe fn triggered(boma: *mut smash::app::BattleObjectModuleAccessor, id: usize, entry: *const u8, button: SwapButton, channel: usize) -> bool {
    use smash::app::{self, lua_bind::*};
    use crate::{read, FIGHTER_MANAGER};
    use skyline::hooks::{getRegionAddress, Region};
    if id >= 8 || channel >= 2 { return false; }
    if click_mask(button) == 0 {
        GATES.lock().unwrap()[id][channel] = InputState::new();
        return false;
    }
    let mut report = Report { reason: "owner", member: read(entry, 0x5918), port: -1, controller: -1,
        npad: u32::MAX, style: 0, native_clicks: 0, hid_clicks: 0 };
    let mut sample = || -> Option<(usize, u32)> {
        let info = FighterManager::get_fighter_information(FIGHTER_MANAGER, app::FighterEntryID(id as i32));
        if info.is_null() || FighterInformation::is_operation_cpu(info) { return None; }
        report.reason = "owner_layout";
        let base = getRegionAddress(Region::Text) as *const u8;
        let port = owner_port(boma.cast(), base as usize)?;
        report.port = port;
        report.reason = "port";
        let inputs: *const u8 = read(base, 0x052c_50f0);
        if inputs.is_null() { return None; }
        // Remote/replay overrides are not physical local input. LAN binding
        // synchronization is a separate feature, not inferred from local HID.
        report.reason = "nonlocal_override";
        if read::<u8>(inputs, 0x580 + port as usize) != 0 { return None; }
        let controller: i32 = read(inputs, 0x298 + port as usize * 4);
        report.controller = controller;
        report.reason = "controller";
        if !(0..10).contains(&controller) { return None; }
        let subsystem: *const u8 = read(base, 0x0533_98b0);
        if subsystem.is_null() || read::<u8>(subsystem, 8) == 0 { return None; }
        let wrapper: *const u8 = read(base, 0x0533_9860 + controller as usize * 8);
        if wrapper.is_null() { return None; }
        let raw: *const u8 = read(wrapper, 0x10);
        report.reason = "native_invalid";
        if raw.is_null() || read::<u8>(raw, 0xb8) == 0 { return None; }
        report.reason = "disconnected";
        // Native controller consumers at 0x3301630 and 0x337b598 use +0xbb.
        // An allocated/valid wrapper can still belong to a disconnected pad.
        if read::<u8>(raw, 0xbb) == 0 { return None; }
        report.style = read(raw, 0x9c);
        report.reason = "native_style";
        if !(1..=7).contains(&report.style) { return None; }
        let npad: u32 = read(raw, 0xa0);
        report.npad = npad;
        report.reason = "npad";
        if !supported_device(report.style, npad) { return None; }
        // The mapper reservation restores the selected raw bit on return.
        // Read held state here, after mapping, and retain our own release gate.
        report.native_clicks = read::<u32>(raw, 8);
        report.hid_clicks = physical_buttons(report.native_clicks);
        report.reason = "ok_native";
        Some((source_key(port as u32, controller as u32, npad, report.style), report.hid_clicks))
    };
    let input = sample();
    let trigger = {
        let mut states = GATES.lock().unwrap();
        let state = &mut states[id][channel];
        let trigger = state.gate.sample(entry as usize, button, input);
        #[cfg(feature = "verbose-trace")]
        {
            let log = (state.last != Some(report) || trigger) && state.reports < 96;
            state.last = Some(report);
            if log { state.reports += 1; }
            drop(states);
            if log {
                crate::trace!(&format!("SWAP_INPUT entry={} member={} binding={} route={} port={} controller={} npad={:#x} style={:#x} native_clicks={:#x} hid_clicks={:#x} edge={}",
                    id,report.member,button.as_str(),report.reason,report.port,report.controller,report.npad,report.style,report.native_clicks,report.hid_clicks,trigger));
            }
        }
        trigger
    };
    trigger
}

#[cfg(test)]
mod tests {
    use super::*;
    struct NativeOwnerFixture {
        boma: Box<[usize; 16]>,
        control: Box<[usize; 36]>,
        processed: Box<[usize; 4]>,
        owner: Box<[usize; 4]>,
    }
    impl NativeOwnerFixture {
        fn new(port: i32, state_word: usize) -> Self {
            let mut f = Self { boma: Box::new([0;16]), control: Box::new([0;36]),
                processed: Box::new([0;4]), owner: Box::new([0;4]) };
            f.boma[0x48/8] = f.control.as_ptr() as usize;
            f.control[0x110/8] = f.processed.as_ptr() as usize;
            f.control[0x118/8] = f.owner.as_ptr() as usize;
            f.processed[1] = state_word;
            f.owner[0] = 0x04f8_5d30;
            f.owner[1] = port as u32 as usize;
            f
        }
        fn port(&self) -> Option<i32> { unsafe { owner_port(self.boma.as_ptr().cast(),0) } }
    }
    #[test]
    fn actual_owner_walk_survives_member_change_and_bogus_state_port() {
        // Preview 2 mistook these processed-state words for player ports.
        // The nonzero word is the exact invalid port from the user's trace.
        let main = NativeOwnerFixture::new(3,0);
        let partner = NativeOwnerFixture::new(3,462765952);
        for button in [SwapButton::RightStick,SwapButton::LeftStick] {
            let mut gate=ClickGate::new();
            for fighter in [&main,&partner,&main,&partner] {
                let port=fighter.port().unwrap();
                assert_eq!(port,3); // Deliberately NOT entry 0 or HID id 0.
                let key=source_key(port as u32,6,2,1);
                assert!(!gate.sample(100,button,Some((key,0))));
                assert!(gate.sample(100,button,Some((key,click_mask(button)))));
                assert!(!gate.sample(100,button,Some((key,click_mask(button)))));
            }
        }
        let p2=NativeOwnerFixture::new(7,3);
        assert_eq!(p2.port(),Some(7));
        assert_eq!(partner.port(),Some(3)); // Also works when partner starts match.
    }
    #[test]
    fn owner_walk_rejects_missing_unknown_or_out_of_range_owners() {
        for port in [-1,8,i32::MAX] { assert_eq!(NativeOwnerFixture::new(port,0).port(),None); }
        let mut f=NativeOwnerFixture::new(0,0);
        f.owner[0]=0x04f6_bce0;
        assert_eq!(f.port(),Some(0));
        f.owner[0]=0x1234;
        assert_eq!(f.port(),None);
        f.control[0x118/8]=0;
        assert_eq!(f.port(),None);
        f.boma[0x48/8]=0;
        assert_eq!(f.port(),None);
        assert_eq!(unsafe { owner_port(std::ptr::null(),0) },None);
    }
    #[test]
    fn hold_cooldown_body_change_release_and_repress() {
        let mut g = ClickGate::new(); let b = SwapButton::RightStick; let bit = click_mask(b);
        assert!(!g.sample(10,b,Some((20,bit)))); // entering while held
        assert!(!g.sample(10,b,Some((20,0))));
        assert!(g.sample(10,b,Some((20,bit))));
        for _ in 0..120 { assert!(!g.sample(10,b,Some((20,bit)))); }
        assert!(!g.sample(10,b,Some((20,0))));
        assert!(g.sample(10,b,Some((20,bit))));
    }
    #[test]
    fn independent_players_disconnect_rebind_and_movement() {
        let mut gates = [ClickGate::new(); 2];
        for g in &mut gates { assert!(!g.sample(1,SwapButton::LeftStick,Some((2,0)))); }
        assert!(gates[0].sample(1,SwapButton::LeftStick,Some((2,1<<4))));
        assert!(!gates[1].sample(1,SwapButton::LeftStick,Some((3,1<<4)))); // changed owner port
        assert!(!gates[0].sample(1,SwapButton::LeftStick,None));
        assert!(!gates[0].sample(1,SwapButton::LeftStick,Some((2,1<<4))));
        assert!(!gates[0].sample(1,SwapButton::RightStick,Some((2,1<<5))));
        assert!(!gates[0].sample(1,SwapButton::RightStick,Some((2,0))));
        assert!(!gates[0].sample(1,SwapButton::RightStick,Some((2,1<<4 | 0xff<<16))));
        assert!(gates[0].sample(1,SwapButton::RightStick,Some((2,1<<5))));
        assert!(!gates[0].sample(5,SwapButton::RightStick,Some((2,1<<5))));
    }

    #[test]
    fn sdk_clicks_repeat_with_both_members_and_ignore_all_directions() {
        assert_eq!(click_mask(SwapButton::LeftStick),0x10);
        assert_eq!(click_mask(SwapButton::RightStick),0x20);
        for b in [SwapButton::LeftStick,SwapButton::RightStick] {
            let mut gate = ClickGate::new();
            let source = source_key(0,3,2,1);
            for _member in [0,1,0,1,0,1] {
                // Body/native input snapshot addresses are NOT source keys.
                assert!(!gate.sample(50,b,Some((source,0))));
                for bit in 16..24 { assert!(!gate.sample(50,b,Some((source,1<<bit)))); }
                assert!(gate.sample(50,b,Some((source,click_mask(b)))));
                for _ in 0..90 { assert!(!gate.sample(50,b,Some((source,click_mask(b))))); }
            }
        }
    }

    #[test]
    fn sdk_route_ids_are_distinct_and_reconnect_requires_release() {
        use std::collections::HashSet;
        let mut keys = HashSet::new();
        for p in 0..8 { for c in 0..10 { for n in 0..8 { for s in 1..=7 {
            assert!(supported_device(s,n));
            assert!(keys.insert(source_key(p,c,n,s)));
        } } } }
        for n in [9,0x10,0x21,u32::MAX] { assert!(!supported_device(1,n)); }
        let mut g = ClickGate::new(); let b = SwapButton::LeftStick;
        let a = source_key(0,0,0,1); let c = source_key(0,1,1,1);
        assert!(!g.sample(1,b,Some((a,0))));
        assert!(g.sample(1,b,Some((a,0x10))));
        assert!(!g.sample(1,b,None));
        assert!(!g.sample(1,b,Some((c,0x10))));
        assert!(!g.sample(1,b,Some((c,0))));
        assert!(g.sample(1,b,Some((c,0x10))));
    }

    #[test]
    fn bindings_roundtrip_protocol_document_and_registry() {
        use crate::{menu_protocol, menu_settings, runtime::Registry};
        let all = SwapButton::ALL.map(SwapButton::as_str);
        for a in all { for b in all { for enabled in ["on","off"] {
            let url = format!("http://localhost/eia/lineup_v2/ike/marth/c01/{}/{}/kirby/demon/c06/{}",a,enabled,b);
            let s = menu_protocol::parse_lineup_response(&url).unwrap().unwrap();
            assert_eq!(s.lineup.primary.swap_button.as_str(),a);
            assert_eq!(s.remembered.as_ref().unwrap().swap_button.as_str(),b);
            assert_eq!(menu_settings::parse_document(&menu_settings::serialize(&s)).unwrap().0,s);
            let registry = Registry::with_settings(s.clone());
            let prepared = registry.prepare_settings(s.clone()).unwrap();
            unsafe { registry.publish_at_frontend(prepared); }
            assert_eq!(registry.settings(),&s);
        } } }
    }

    #[test]
    fn invalid_binding_fields_fail_closed_and_legacy_defaults_up() {
        use crate::{config::PairConfig,menu_protocol};
        let base = "main=\"ike\"\nswap=\"trail\"\nswap_costume=\"c00\"";
        assert_eq!(PairConfig::parse(base).unwrap().swap_button,SwapButton::UpTaunt);
        for bad in ["up","R3","rightstick","","none"] {
            assert!(PairConfig::parse(&format!("{}\nswap_button=\"{}\"",base,bad)).is_err());
        }
        assert!(PairConfig::parse(&format!("{}\nswap_button=\"up_taunt\"\nswap_button=\"left_stick\"",base)).is_err());
        let url="http://localhost/eia/lineup_v2/ike/marth/c01/right_stick/off/none/none/none/none";
        assert!(menu_protocol::parse_lineup_response(url).unwrap().unwrap().remembered.is_none());
        for bad in [url.replace("right_stick","R3"),url.replace("/off/","/on/"),format!("{}/extra",url),url.replace("c01/","c128/"),url.replace("/right_stick","")] {
            assert!(menu_protocol::parse_lineup_response(&bad).is_err());
        }
    }
}
