//! Cosmetic feedback and combat-input policy. No new hooks or resource edits.

pub fn combat_locked(stopped: bool, hitstop: bool, damage_status: bool, reaction_frames: f32) -> bool {
    stopped || hitstop || damage_status || !reaction_frames.is_finite() || reaction_frames > 0.0
}

pub fn completed(pending: u32, member: u8, state: u8, ready: bool, retiring: bool, results: bool) -> bool {
    (1..=3).contains(&pending) && member < 3 && pending == member as u32 + 1
        && state == 6 && ready && !retiring && !results
}

// A held taunt must not turn into a delayed swap after hitstop/cooldown. Track
// logical held state, not native trigger counters that can survive stop frames.
// Owner = FighterEntry, deliberately not the body that changes each swap.
#[derive(Clone, Copy)]
pub struct PressGate { owner: usize, binding: i32, released: bool }
impl PressGate {
    pub const fn new() -> Self { Self { owner: 0, binding: -1, released: false } }
    pub fn sample(&mut self, owner: usize, binding: i32, held: bool, fresh: bool) -> bool {
        if self.owner != owner || self.binding != binding {
            *self = Self { owner, binding, released: false };
        }
        let triggered = self.released && held && fresh;
        self.released = !held;
        triggered
    }
}

#[cfg(not(test))]
static TAUNT_GATES: std::sync::Mutex<[[PressGate; 2]; 8]> = std::sync::Mutex::new([[PressGate::new(); 2]; 8]);

#[cfg(not(test))]
pub fn reset_inputs() { *TAUNT_GATES.lock().unwrap() = [[PressGate::new(); 2]; 8]; }

#[cfg(not(test))]
pub unsafe fn taunt_pressed(boma: *mut smash::app::BattleObjectModuleAccessor, slot: usize,
    entry: *const u8, button: Option<i32>, channel: usize) -> bool {
    use smash::app::lua_bind::ControlModule;
    if slot>=8 || channel>=2 {return false;}
    let mut gates = TAUNT_GATES.lock().unwrap();
    let Some(button) = button else { gates[slot][channel] = PressGate::new(); return false; };
    gates[slot][channel].sample(entry as usize, button, ControlModule::check_button_on(boma, button),
        ControlModule::check_button_trigger(boma, button))
}

#[cfg(not(test))]
pub unsafe fn damage_status(status: i32) -> bool {
    use smash::lib::lua_const::*;
    [*FIGHTER_STATUS_KIND_DAMAGE, *FIGHTER_STATUS_KIND_DAMAGE_AIR,
     *FIGHTER_STATUS_KIND_DAMAGE_FLY, *FIGHTER_STATUS_KIND_DAMAGE_FLY_ROLL,
     *FIGHTER_STATUS_KIND_DAMAGE_FLY_METEOR, *FIGHTER_STATUS_KIND_DAMAGE_FLY_REFLECT_LR,
     *FIGHTER_STATUS_KIND_DAMAGE_FLY_REFLECT_U, *FIGHTER_STATUS_KIND_DAMAGE_FLY_REFLECT_D,
     *FIGHTER_STATUS_KIND_DAMAGE_FLY_REFLECT_JUMP_BOARD, *FIGHTER_STATUS_KIND_DAMAGE_FALL,
     *FIGHTER_STATUS_KIND_DOWN_DAMAGE, *FIGHTER_STATUS_KIND_GUARD_DAMAGE,
     *FIGHTER_STATUS_KIND_SAVING_DAMAGE, *FIGHTER_STATUS_KIND_SAVING_DAMAGE_AIR,
     *FIGHTER_STATUS_KIND_SAVING_DAMAGE_FLY, *FIGHTER_STATUS_KIND_STABBED_DAMAGE,
     *FIGHTER_STATUS_KIND_STABBED_RIDLEY, *FIGHTER_STATUS_KIND_BIND,
     *FIGHTER_STATUS_KIND_SHIELD_BREAK_FLY, *FIGHTER_STATUS_KIND_SHIELD_BREAK_FALL,
     *FIGHTER_STATUS_KIND_SHIELD_BREAK_DOWN, *FIGHTER_STATUS_KIND_FURAFURA,
     *FIGHTER_STATUS_KIND_FURAFURA_STAND, *FIGHTER_STATUS_KIND_FURAFURA_END,
     *FIGHTER_STATUS_KIND_BURY, *FIGHTER_STATUS_KIND_BURY_WAIT,
     *FIGHTER_STATUS_KIND_ICE, *FIGHTER_STATUS_KIND_ICE_JUMP,
     *FIGHTER_STATUS_KIND_DAMAGE_SONG_START, *FIGHTER_STATUS_KIND_DAMAGE_SONG,
     *FIGHTER_STATUS_KIND_DAMAGE_SONG_FALL, *FIGHTER_STATUS_KIND_DAMAGE_SONG_END,
     *FIGHTER_STATUS_KIND_DAMAGE_SLEEP_START, *FIGHTER_STATUS_KIND_DAMAGE_SLEEP,
     *FIGHTER_STATUS_KIND_DAMAGE_SLEEP_FALL, *FIGHTER_STATUS_KIND_DAMAGE_SLEEP_END,
     *FIGHTER_STATUS_KIND_SLEEP_START, *FIGHTER_STATUS_KIND_SLEEP,
     *FIGHTER_STATUS_KIND_SLEEP_FALL, *FIGHTER_STATUS_KIND_SLEEP_END].contains(&status)
}

#[cfg(not(test))]
pub unsafe fn play(boma: *mut smash::app::BattleObjectModuleAccessor) -> (u64, u64) {
    use smash::{app::{lua_bind::*, enSEType}, phx::{Hash40, Vector3f}};
    // Elephant arrives without the Assist Trophy burst. Keep the swap sound.
    let elephant = smash::app::utility::get_kind(&mut *boma) == *smash::lib::lua_const::FIGHTER_KIND_LUIGI
        && WorkModule::get_int(boma, *smash::lib::lua_const::FIGHTER_INSTANCE_WORK_ID_INT_COLOR) == 120;
    let effect = if elephant {
        0
    } else {
        let zero = Vector3f { x: 0.0, y: 0.0, z: 0.0 };
        let center = Vector3f { x: 0.0, y: 7.0, z: 0.0 };
        EffectModule::req_on_joint(boma, Hash40::new("sys_assist_out"),
            Hash40::new("top"), &center, &zero, 0.7, &zero, &zero, false, 0, 0, 0)
    };
    let sound = SoundModule::play_se(boma, Hash40::new("se_common_assist_escapeair"),
        true, false, false, false, enSEType(0));
    (effect, sound)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn ordinary_ground_and_air_remain_allowed() {
        assert!(!combat_locked(false, false, false, 0.0));
        assert!(!combat_locked(false, false, false, -1.0));
    }
    #[test] fn attacker_and_victim_hitstop_are_blocked_independently() {
        assert!(combat_locked(true, false, false, 0.0));
        assert!(combat_locked(false, true, false, 0.0));
    }
    #[test] fn damage_and_nonstandard_positive_reaction_are_blocked() {
        assert!(combat_locked(false, false, true, 0.0));
        assert!(combat_locked(false, false, false, 0.01));
        assert!(combat_locked(false, false, false, f32::NAN));
        assert!(combat_locked(false, false, false, f32::INFINITY));
    }
    #[test] fn rejected_taunt_cannot_replay_after_hitstop_or_cooldown() {
        let mut g = PressGate::new();
        assert!(!g.sample(1, 3, false, false));
        assert!(g.sample(1, 3, true, true)); // caller discards due to hitstop
        for _ in 0..120 { assert!(!g.sample(1, 3, true, true)); }
        assert!(!g.sample(1, 3, false, false));
        assert!(g.sample(1, 3, true, true));
    }
    #[test] fn hold_across_swap_does_not_retrigger_and_players_are_independent() {
        let mut gates = [PressGate::new(); 2];
        for (i, g) in gates.iter_mut().enumerate() { g.sample(i+1, 3, false, false); }
        assert!(gates[0].sample(1, 3, true, true));
        assert!(!gates[0].sample(1, 3, true, true));
        assert!(gates[1].sample(2, 3, true, true));
    }
    #[test] fn fresh_press_owner_and_binding_checks() {
        let mut g = PressGate::new();
        assert!(!g.sample(1, 3, true, true)); // held on join
        g.sample(1, 3, false, false);
        assert!(!g.sample(1, 3, true, false)); // not a fresh native press
        g.sample(1, 3, false, false);
        assert!(!g.sample(2, 3, true, true)); // new entry
        g.sample(2, 3, false, false);
        assert!(!g.sample(2, 4, true, true)); // new binding
    }
    #[test] fn feedback_only_on_matching_completed_live_swap() {
        for member in 0..2 {
            let pending = member as u32+1;
            assert!(completed(pending, member, 6, true, false, false));
            assert!(!completed(0, member, 6, true, false, false));
            assert!(!completed(pending, 1-member, 6, true, false, false));
            for state in [0,1,2,3,4,5,7] { assert!(!completed(pending, member, state, true, false, false)); }
            assert!(!completed(pending, member, 6, false, false, false));
            assert!(!completed(pending, member, 6, true, true, false));
            assert!(!completed(pending, member, 6, true, false, true));
        }
        assert!(completed(3, 2, 6, true, false, false));
        assert!(!completed(4, 3, 6, true, false, false));
    }
    #[test] fn consuming_pending_prevents_duplicate_feedback_on_both_players() {
        let mut pending = [2, 1];
        for _ in 0..2 { for i in 0..2 {
            let member = 1-i as u8;
            if completed(pending[i], member, 6, true, false, false) { pending[i] = 0; }
            assert!(!completed(pending[i], member, 6, true, false, false));
        } }
    }
    #[test] fn production_samples_input_before_cooldown_and_checks_before_request() {
        let src = include_str!("lib.rs");
        let frame = src.split("unsafe extern \"C\" fn fighter_frame").nth(1).unwrap();
        let input = frame.find("swap_feedback::taunt_pressed").unwrap();
        let cooldown = frame.find("if cooldown.load").unwrap();
        let combat = frame.find("swap_feedback::combat_locked").unwrap();
        let request = frame.find("write(entry, 0x591a, next)").unwrap();
        assert!(input < cooldown && cooldown < combat && combat < request);
        for check in ["StopModule::is_stop", "StopModule::is_hit", "StopModule::is_damage",
            "FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_REACTION_FRAME", "swap_feedback::damage_status"] {
            assert!(frame.find(check).unwrap() < request);
        }
    }
    #[test] fn production_feedback_is_one_shot_and_not_on_input_or_spawn() {
        let src = include_str!("lib.rs");
        assert_eq!(src.matches("swap_feedback::play(").count(), 1);
        let completion = src.split("if swap_feedback::completed(").nth(1).unwrap();
        assert!(completion.find("PENDING[slot].store(0").unwrap()
            < completion.find("swap_feedback::play(").unwrap());
        assert!(completion.find("swap_feedback::play(").unwrap()
            < completion.find("CANCEL pending acknowledgement").unwrap());
    }
}
