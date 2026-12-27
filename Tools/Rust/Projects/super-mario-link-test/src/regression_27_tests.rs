//! Regression contracts for the 2.7 reports. These do not execute the game.
use crate::{retained_state::{Buff, EntryState, Saved}, config::SwapButton,
    swap_input::{physical_buttons, click_mask, ClickGate}};

#[test]
fn spent_resources_survive_repeated_swaps_without_bench_refills() {
    let cases = [
        (Buff::Wonderwing { remaining: 5 }, Buff::Wonderwing { remaining: 0 }),
        (Buff::Robot { beam: 160.0, fuel: 200.0 }, Buff::Robot { beam: 0.0, fuel: 12.5 }),
        (Buff::Hero { mp: 100.0, recover: 0 }, Buff::Hero { mp: 2.5, recover: 37 }),
        (Buff::Materials { counts: [36,18,0,3,0,2,0] }, Buff::Materials { counts: [0;7] }),
    ];
    for (kind, (initial, spent)) in cases.into_iter().enumerate() {
        let mut s = EntryState::EMPTY;
        s.observe(44, 0, false);
        assert!(s.save(44, 0, Saved {kind: kind as u32, buff: initial}));
        assert!(s.save(44, 0, Saved {kind: kind as u32, buff: spent}));
        for _ in 0..600 {
            s.observe(44, 0, false);
            assert_eq!(s.load(44, 0, kind as u32).unwrap().buff, spent);
        }
        s.observe(44, 1, true);
        assert!(s.load(44, 0, kind as u32).is_none());
    }
}

#[test]
fn all_seven_material_types_and_four_players_are_independent() {
    let mut states = [EntryState::EMPTY;8];
    for id in [0,2,5,7] {
        states[id].observe(id+100,0,false);
        for member in 0..2 {
            let counts=std::array::from_fn(|i| (i+id+member) as i32);
            assert!(states[id].save(id+100,member,Saved {kind:1,buff:Buff::Materials{counts}}));
        }
    }
    states[2].observe(102,1,true);
    for id in [0,5,7] {
        for member in 0..2 {
            assert_eq!(states[id].load(id+100,member,1).unwrap().buff,
                Buff::Materials{counts:std::array::from_fn(|i| (i+id+member) as i32)});
            assert!(states[id].load(id+101,member,1).is_none());
            assert!(states[id].load(id+100,member,2).is_none());
        }
    }
}

#[test]
fn invalid_resource_readings_never_reuse_previous_snapshots() {
    let invalid=[Buff::Wonderwing{remaining:-1},Buff::Wonderwing{remaining:6},
        Buff::Robot{beam:f32::NAN,fuel:1.0},Buff::Robot{beam:0.0,fuel:f32::INFINITY},
        Buff::Hero{mp:-1.0,recover:0},Buff::Materials{counts:[-1;7]}];
    let mut s=EntryState::EMPTY;s.reset(1);
    for buff in invalid {
        s.save(1,0,Saved{kind:1,buff:Buff::Wonderwing{remaining:5}});
        assert!(!s.save(1,0,Saved{kind:1,buff}));
        assert!(s.load(1,0,1).is_none());
    }
}

#[test]
fn native_buttons_map_exactly_and_directions_cannot_trigger_clicks() {
    for bit in 0..32 {
        let expected=match bit {4=>1<<2,7=>1<<3,8..=11=>1<<(bit-2),16..=17=>1<<(bit-12),_=>0};
        assert_eq!(physical_buttons(1<<bit),expected,"native bit {bit}");
    }
    assert_eq!(physical_buttons(u32::MAX),0x3fc);
}

#[test]
fn every_native_binding_releases_represses_and_stays_player_scoped() {
    for (button,bit) in [(SwapButton::X,4),(SwapButton::Y,7),(SwapButton::L,8),
        (SwapButton::R,9),(SwapButton::ZL,10),(SwapButton::ZR,11),
        (SwapButton::LeftStick,16),(SwapButton::RightStick,17)] {
        assert_eq!(physical_buttons(1<<bit),click_mask(button));
        let mut gates=[ClickGate::new();4];
        for player in 0..4 {
            let owner=100+player;let device=200+player;
            assert!(!gates[player].sample(owner,button,Some((device,physical_buttons(1<<bit)))));
            assert!(!gates[player].sample(owner,button,Some((device,0))));
            assert!(gates[player].sample(owner,button,Some((device,physical_buttons(1<<bit)))));
            assert!(!gates[player].sample(owner,button,Some((device,physical_buttons(1<<bit)))));
            assert!(!gates[player].sample(owner,button,None));
            assert!(!gates[player].sample(owner,button,Some((device,physical_buttons(1<<bit)))));
        }
    }
}

#[test]
fn zelda_guard_runs_after_edge_consumption_before_any_swap_request() {
    let source=include_str!("lib.rs");
    let frame=source.split("unsafe extern \"C\" fn fighter_frame").nth(1).unwrap();
    let guard=frame.find("unsafe_article_swap(boma, status)").unwrap();
    assert!(frame.find("swap_input::triggered(").unwrap()<guard);
    assert!(frame.find("swap_feedback::taunt_pressed(").unwrap()<guard);
    assert!(guard<frame.find("write(entry, 0x591a, next)").unwrap());
    let safety=source.split("unsafe fn unsafe_article_swap").nth(1).unwrap().split("unsafe extern").next().unwrap();
    for required in ["FIGHTER_KIND_ZELDA", "FIGHTER_STATUS_KIND_SPECIAL_S",
        "FIGHTER_ZELDA_STATUS_KIND_SPECIAL_S_LOOP", "FIGHTER_ZELDA_STATUS_KIND_SPECIAL_S_END",
        "FIGHTER_ZELDA_GENERATE_ARTICLE_DEIN)", "FIGHTER_ZELDA_GENERATE_ARTICLE_DEIN_S)"] {
        assert!(safety.contains(required),"{required}");
    }
}

#[test]
fn gameplay_input_uses_native_sample_and_keeps_mapper_compatibility() {
    let input=include_str!("swap_input.rs");
    assert!(!input.contains("ninput::Controller::get_from_id"));
    assert!(input.contains("physical_buttons(report.native_clicks)"));
    assert!(input.contains("read::<u8>(raw, 0xbb) == 0"));
    let filter=include_str!("swap_button_filter.rs");
    assert!(filter.contains("hook(offset = 0x0175_4650)"));
    assert!(!filter.contains("hook(offset = 0x0175_0dd0)"));
}
