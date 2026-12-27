//! Cancel the offensive side of a normal grab before changing active bodies.
//! Never transfer a held victim or write the opponent's status/position.

#[derive(Debug, PartialEq, Eq)]
pub enum Decision { Block, Ordinary, CancelGrab }

pub fn decision(captured: bool, holding: bool, normal_grab: bool) -> Decision {
    if captured || (holding && !normal_grab) { Decision::Block }
    else if normal_grab { Decision::CancelGrab }
    else { Decision::Ordinary }
}

pub fn throw_recovery_allowed(captured: bool, holding: bool, linked: bool) -> bool {
    !captured && !holding && !linked
}

#[cfg(not(test))]
unsafe fn normal_grab(status: i32) -> bool {
    use smash::lib::lua_const::*;
    [*FIGHTER_STATUS_KIND_CATCH, *FIGHTER_STATUS_KIND_CATCH_DASH,
     *FIGHTER_STATUS_KIND_CATCH_TURN, *FIGHTER_STATUS_KIND_CATCH_PULL,
     *FIGHTER_STATUS_KIND_CATCH_DASH_PULL, *FIGHTER_STATUS_KIND_CATCH_WAIT,
     *FIGHTER_STATUS_KIND_CATCH_ATTACK].contains(&status)
}

#[cfg(not(test))]
pub unsafe fn prepare(boma: *mut smash::app::BattleObjectModuleAccessor, status: i32, entry_id: i32) -> bool {
    use smash::{app::lua_bind::*, lib::lua_const::*};
    let captured = CaptureModule::is_capture(boma);
    let holding = CatchModule::is_catch(boma);
    if status == *FIGHTER_STATUS_KIND_THROW {
        // Throw damage/release still belongs to the native move. Once both
        // ownership and the capture link are gone, do not wait for animation
        // recovery. Never call catch_cut here or cancel a not-yet-landed throw.
        let linked = LinkModule::is_link(boma, *LINK_NO_CAPTURE);
        let allowed = throw_recovery_allowed(captured, holding, linked);
        crate::trace!(&format!("THROW_SWAP entry={} captured={} holding={} linked={} allowed={}",
            entry_id, captured, holding, linked, allowed));
        return allowed;
    }
    match decision(captured, holding, normal_grab(status)) {
        Decision::Block => {
            crate::trace!(&format!("GRAB_SWAP_BLOCKED entry={} status={:#x} captured={} holding={}", entry_id, status, captured, holding));
            false
        }
        Decision::Ordinary => true,
        Decision::CancelGrab => {
            // Only reached after a fresh swap press passes all combat,
            // cooldown and lifecycle gates. Clear outgoing grab/pummel boxes.
            GrabModule::clear_all(boma);
            if holding {
                AttackModule::clear_all(boma);
                // Use the catcher's normal release event, not raw unlinking:
                // the victim must receive the native capture-cut notification.
                CatchModule::set_send_cut_event(boma, true);
                CatchModule::catch_cut(boma, false, false);
            }
            let released = !CatchModule::is_catch(boma)
                && !LinkModule::is_link(boma, *LINK_NO_CAPTURE);
            crate::trace!(&format!("GRAB_SWAP_RELEASE entry={} status={:#x} held={} released={}", entry_id, status, holding, released));
            // If a custom grab retains its link, do not deactivate its owner.
            released
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn normal_grab_owner_can_cancel_hold_pummel_or_whiff() {
        assert_eq!(decision(false, true, true), Decision::CancelGrab);
        assert_eq!(decision(false, false, true), Decision::CancelGrab);
    }
    #[test] fn victim_never_gets_grab_owner_permission() {
        for holding in [false,true] { for normal in [false,true] {
            assert_eq!(decision(true, holding, normal), Decision::Block);
        } }
    }
    #[test] fn unsupported_command_hold_is_not_blindly_deactivated() {
        assert_eq!(decision(false, true, false), Decision::Block);
        assert_eq!(decision(false, false, false), Decision::Ordinary);
    }
    #[test] fn release_only_after_safety_and_before_native_swap_request() {
        let src = include_str!("lib.rs");
        let frame = src.split("unsafe extern \"C\" fn fighter_frame").nth(1).unwrap();
        let release = frame.find("grab_swap::prepare(").unwrap();
        for guard in ["if cooldown.load", "swap_feedback::combat_locked", "CaptureModule::is_capture", "if swap_trigger {"] {
            assert!(frame.find(guard).unwrap() < release);
        }
        assert!(release < frame.find("PENDING[id as usize].store(next").unwrap());
        assert!(release < frame.find("write(entry, 0x591a, next)").unwrap());
    }
    #[test] fn ordinary_grab_states_unblocked_but_victim_and_lifecycle_remain_blocked() {
        let src = include_str!("lib.rs");
        let forbidden = src.split("unsafe fn forbidden_status").nth(1).unwrap()
            .split("unsafe extern \"C\" fn fighter_frame").next().unwrap();
        for status in ["CATCH", "CATCH_PULL", "CATCH_WAIT", "CATCH_ATTACK", "THROW"] {
            assert!(!forbidden.contains(&format!("*FIGHTER_STATUS_KIND_{}\n", status)));
        }
        for status in ["CAPTURE_PULLED", "CAPTURE_WAIT", "CAPTURE_DAMAGE", "THROWN", "DEAD", "FINAL"] {
            assert!(forbidden.contains(&format!("*FIGHTER_STATUS_KIND_{}", status)));
        }
    }
    #[test] fn throw_recovery_starts_only_after_release_not_during_hold_or_as_victim() {
        for captured in [false,true] { for holding in [false,true] { for linked in [false,true] {
            assert_eq!(throw_recovery_allowed(captured, holding, linked), !captured && !holding && !linked);
        } } }
    }
    #[test] fn throw_path_has_no_forced_release_no_frame_delay_and_no_catch_cut() {
        let src = include_str!("grab_swap.rs");
        let branch = src.split("if status == *FIGHTER_STATUS_KIND_THROW {").nth(1).unwrap()
            .split("match decision(").next().unwrap();
        assert!(branch.contains("LinkModule::is_link(boma, *LINK_NO_CAPTURE)"));
        assert!(!branch.contains("CatchModule::catch_cut("));
        assert!(!branch.contains("MotionModule::frame("));
        assert!(!branch.contains("change_status"));
        assert!(branch.contains("return allowed;"));
    }
}
