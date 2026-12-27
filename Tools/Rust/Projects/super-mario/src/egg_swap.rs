//! Egg Lay owns a two-fighter visual/capture transition. Do not deactivate
//! either participant until their native part of that transition has ended.
//! No forced release, opponent edits, or timer shared with other players.

// 13.0.5 status IDs, checked against this build's skyline-smash lua_const.rs.
const FIGHTER_KIND_YOSHI: i32 = 0x5;
const FIGHTER_KIND_KIRBY: i32 = 0x6;
const FIGHTER_STATUS_KIND_SPECIAL_N: i32 = 0x1dc;
const FIGHTER_YOSHI_STATUS_KIND_SPECIAL_N_1: i32 = 0x1e1;
const FIGHTER_YOSHI_STATUS_KIND_SPECIAL_N_2: i32 = 0x1e2;
const FIGHTER_KIRBY_STATUS_KIND_YOSHI_SPECIAL_N: i32 = 0x23e;
const FIGHTER_KIRBY_STATUS_KIND_YOSHI_SPECIAL_N_1: i32 = 0x23f;
const FIGHTER_KIRBY_STATUS_KIND_YOSHI_SPECIAL_N_2: i32 = 0x240;
const FIGHTER_STATUS_KIND_CAPTURE_YOSHI: i32 = 0xf3;
const FIGHTER_STATUS_KIND_YOSHI_EGG: i32 = 0xf4;
const FIGHTER_STATUS_KIND_CAPTURE_PULLED_YOSHI: i32 = 0xf5;
const FIGHTER_STATUS_KIND_CAPTURE_WAIT_YOSHI: i32 = 0xf6;
const FIGHTER_STATUS_KIND_CAPTURE_DAMAGE_YOSHI: i32 = 0xf7;

pub fn locked(kind: i32, status: i32, egg_capture_flag: bool) -> bool {
    egg_capture_flag
        || [FIGHTER_STATUS_KIND_CAPTURE_YOSHI, FIGHTER_STATUS_KIND_YOSHI_EGG,
            FIGHTER_STATUS_KIND_CAPTURE_PULLED_YOSHI, FIGHTER_STATUS_KIND_CAPTURE_WAIT_YOSHI,
            FIGHTER_STATUS_KIND_CAPTURE_DAMAGE_YOSHI].contains(&status)
        || (kind == FIGHTER_KIND_YOSHI
            && [FIGHTER_STATUS_KIND_SPECIAL_N, FIGHTER_YOSHI_STATUS_KIND_SPECIAL_N_1,
                FIGHTER_YOSHI_STATUS_KIND_SPECIAL_N_2].contains(&status))
        || (kind == FIGHTER_KIND_KIRBY
            && [FIGHTER_KIRBY_STATUS_KIND_YOSHI_SPECIAL_N, FIGHTER_KIRBY_STATUS_KIND_YOSHI_SPECIAL_N_1,
                FIGHTER_KIRBY_STATUS_KIND_YOSHI_SPECIAL_N_2].contains(&status))
}

#[cfg(not(test))]
pub unsafe fn blocked(boma: *mut smash::app::BattleObjectModuleAccessor, status: i32) -> bool {
    use smash::{app::{utility, lua_bind::WorkModule}, lib::lua_const::FIGHTER_INSTANCE_WORK_ID_FLAG_CAPTURE_YOSHI};
    locked(utility::get_kind(&mut *boma), status,
        WorkModule::is_flag(boma, *FIGHTER_INSTANCE_WORK_ID_FLAG_CAPTURE_YOSHI))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn swallower_blocked_even_between_generic_catch_flags() {
        for status in [0x1dc, 0x1e1, 0x1e2] { assert!(locked(5, status, false)); }
        for status in [0x23e, 0x23f, 0x240] { assert!(locked(6, status, false)); }
    }
    #[test]
    fn every_victim_is_protected_through_capture_egg_and_flag_cleanup() {
        for kind in 0..=0x5d {
            for status in 0xf3..=0xf7 { assert!(locked(kind, status, false)); }
            assert!(locked(kind, 0, true));
            assert!(locked(kind, 0xe, true));
            assert!(!locked(kind, 0, false));
            assert!(!locked(kind, 0xe, false));
        }
    }
    #[test]
    fn fighter_specific_ids_do_not_block_unrelated_specials() {
        for kind in 0..=0x5d {
            for status in [0x1dc, 0x1e1, 0x1e2] {
                assert_eq!(locked(kind, status, false), kind == 5);
            }
            for status in [0x23e, 0x23f, 0x240] {
                assert_eq!(locked(kind, status, false), kind == 6);
            }
        }
    }
    #[test]
    fn blocked_press_is_consumed_and_requires_release_then_press_after_egg_lay() {
        for channel in 0..2 {
            let mut gate = crate::swap_feedback::PressGate::new();
            assert!(!gate.sample(1, channel, false, false));
            assert!(gate.sample(1, channel, true, true));
            assert!(locked(5, 0x1e1, false));
            assert!(!locked(5, 0, false));
            assert!(!gate.sample(1, channel, true, true));
            assert!(!gate.sample(1, channel, false, false));
            assert!(gate.sample(1, channel, true, true));
        }
        let source = include_str!("lib.rs");
        let frame = source.split("unsafe extern \"C\" fn fighter_frame").nth(1).unwrap();
        let guard = frame.find("egg_swap::blocked(boma, status)").unwrap();
        assert!(frame.find("swap_input::triggered(").unwrap() < guard);
        assert!(frame.find("swap_feedback::taunt_pressed(").unwrap() < guard);
        assert!(guard < frame.find("grab_swap::prepare(").unwrap());
        assert!(guard < frame.find("PENDING[id as usize].store(next").unwrap());
        assert!(guard < frame.find("write(entry, 0x591a, next)").unwrap());
    }
}
