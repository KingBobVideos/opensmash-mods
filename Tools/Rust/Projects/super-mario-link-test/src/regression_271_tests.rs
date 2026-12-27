//! Hardware-route and swap-safety regressions. No native gameplay is executed.
use crate::{config::SwapButton, swap_input::{supported_device, physical_buttons, ClickGate},
    swap_button_filter::{filtered, restore_selected}};

#[test]
fn real_handheld_constructor_pair_is_accepted_without_accepting_unknown_devices() {
    assert!(supported_device(1,8)); // actual game object, not SDK NpadIdType
    assert!(supported_device(1,0x20)); // retain explicit SDK-style identity support
    for style in 2..=7 { assert!(!supported_device(style,8)); }
    for style in [0,8,16,32,u32::MAX] { assert!(!supported_device(style,8)); }
    for device in [9,10,0x10,0x21,u32::MAX] { assert!(!supported_device(1,device)); }
    for style in 1..=7 { for device in 0..8 { assert!(supported_device(style,device)); } }
}

#[test]
fn handheld_all_bindings_survive_reservation_and_reject_held_reconnects() {
    for (button,bit) in [(SwapButton::X,4),(SwapButton::Y,7),(SwapButton::L,8),
        (SwapButton::R,9),(SwapButton::ZL,10),(SwapButton::ZR,11),
        (SwapButton::LeftStick,16),(SwapButton::RightStick,17)] {
        let mut gate=ClickGate::new();
        let held=1u32<<bit;
        // Handheld native style=1/device=8 was rejected by both 2.7 paths.
        assert!(supported_device(1,8));
        let sample=|native| Some((0x0801,physical_buttons(native)));
        assert!(!gate.sample(10,button,sample(0)));
        let reserved=filtered(button,held | (1<<5)); // unrelated attack is retained
        assert_eq!(reserved & (1<<5),1<<5);
        let restored=restore_selected(button,held | (1<<5),reserved);
        assert!(gate.sample(10,button,sample(restored)));
        assert!(!gate.sample(10,button,sample(restored)));
        assert!(!gate.sample(10,button,None));
        assert!(!gate.sample(10,button,sample(held)));
        assert!(!gate.sample(10,button,sample(0)));
        assert!(gate.sample(10,button,sample(held)));
    }
}

#[test]
fn rejected_final_press_does_not_become_a_delayed_swap() {
    // Startup, repeated attack, lingering article, cleanup, then ordinary play.
    let mut gate=ClickGate::new(); let b=SwapButton::X;
    assert!(!gate.sample(4,b,Some((8,0))));
    for final_active in [true,true,true,true,false,false] {
        let edge=gate.sample(4,b,Some((8,physical_buttons(1<<4))));
        assert!(!(edge && !final_active));
    }
    assert!(!gate.sample(4,b,Some((8,0))));
    assert!(gate.sample(4,b,Some((8,physical_buttons(1<<4)))));
}

#[test]
fn owner_final_guard_is_shared_by_all_bindings_and_precedes_request_mutations() {
    let source=include_str!("lib.rs");
    let frame=source.split("unsafe extern \"C\" fn fighter_frame").nth(1).unwrap();
    let guard=frame.find("final_smash_guard::blocked(boma, status)").unwrap();
    for edge in ["swap_input::triggered(","swap_feedback::taunt_pressed("] {
        assert!(frame.find(edge).unwrap()<guard);
    }
    for mutation in ["grab_swap::prepare(","PENDING[id as usize].store(","write(entry, 0x591a, next)"] {
        assert!(guard<frame.find(mutation).unwrap());
    }
    let safety=include_str!("final_smash_guard.rs");
    for required in ["blocked(boma: *mut app::BattleObjectModuleAccessor, status: i32)",
        "FIGHTER_INSTANCE_WORK_ID_FLAG_FINAL_STATUS)","FIGHTER_ZELDA_GENERATE_ARTICLE_TRIFORCE)"] {
        assert!(safety.contains(required));
    }
    // No match-wide predicate, opponent lookup, timer or remembered Final state.
    for forbidden in ["is_final_status_or_stage_transition()", "FighterManager::",
        "get_fighter_entry", "for id in", "static ", "COOLDOWNS", "Atomic"] {
        assert!(!safety.contains(forbidden), "owner guard contains {forbidden}");
    }
    assert!(!safety.contains("*FIGHTER_INSTANCE_WORK_ID_FLAG_FINAL_AVAILABLE"));
    assert!(!safety.contains("*FIGHTER_INSTANCE_WORK_ID_FLAG_FINAL)"));
    assert!(!safety.contains("is_final_status_or_standby()")); // includes possession, not just execution
    assert!(!safety.contains("crate::write("));
    assert!(!safety.contains("ArticleModule::remove"));
    assert!(source.contains(".chain(final_smash_guard::SIGNATURES.iter())"));
}

#[test]
fn mapper_and_gameplay_share_handheld_validation() {
    assert!(include_str!("swap_input.rs").contains("if !supported_device(report.style, npad)"));
    assert!(include_str!("swap_button_filter.rs").contains("if !crate::swap_input::supported_device(style, npad)"));
}
