//! Native 13.0.5 handoff adapters for fighter resources and buffs.
//! Snapshots are taken at the accepted native request, not at button press.
use crate::retained_state::{Buff, EntryState, Saved};
use smash::{app::{self, lua_bind::*}, lib::lua_const::*, phx::Hash40};
use skyline::hooks::{getRegionAddress, Region};
use std::sync::Mutex;

static STATE: Mutex<[EntryState; 8]> = Mutex::new([EntryState::EMPTY; 8]);
#[derive(Clone, Copy)]
struct RecoveryForbid { owner: usize, member: usize, mask: u8 }
static RECOVERY_FORBIDS: Mutex<[RecoveryForbid; 8]> = Mutex::new(
    [RecoveryForbid { owner: 0, member: 0, mask: 0 }; 8]);

// Use native persistent INDIVIDUAL forbids, not a status-wide disable or a
// forced FALL_SPECIAL. That blocks new Up-B inputs while leaving movement,
// other specials, swaps and the first recovery's own follow-up statuses alone.
unsafe fn recovery_gate(id: usize, entry: usize, member: usize,
    b: *mut app::BattleObjectModuleAccessor, blocked: bool) {
    let old = RECOVERY_FORBIDS.lock().unwrap()[id];
    let mut mask = if old.owner == entry && old.member == member { old.mask } else { 0 };
    // Nothing owned and nothing to forbid: no game calls or second lock for
    // the same body. Retire an old identity even on this fast path.
    // Still recheck native forbids every frame while blocked, since native
    // status changes can clear them.
    if !blocked && mask == 0 {
        if old.owner != entry || old.member != member {
            RECOVERY_FORBIDS.lock().unwrap()[id] = RecoveryForbid { owner: entry, member, mask: 0 };
        }
        return;
    }
    let kind = app::utility::get_kind(&mut *b);
    let terms = [*FIGHTER_STATUS_TRANSITION_TERM_ID_CONT_SPECIAL_HI,
        *FIGHTER_STATUS_TRANSITION_TERM_ID_CONT_SPECIAL_HI_COMMAND,
        *FIGHTER_DIDDY_STATUS_TRANSITION_TERM_ID_CONT_SPECIAL_HI_SQUAT];
    let before = mask;
    for (i, term) in terms.iter().enumerate() {
        if i == 2 && kind != *FIGHTER_KIND_DIDDY { continue; }
        let bit = 1 << i;
        if blocked {
            if !WorkModule::is_enable_transition_term_forbid(b, *term) {
                WorkModule::enable_transition_term_forbid_indivi(b, *term);
                mask |= bit;
            }
        } else if mask & bit != 0 {
            // Release only terms this adapter applied, never clear all native
            // forbids or grant a term another mechanic had already forbidden.
            WorkModule::unable_transition_term_forbid_indivi(b, *term);
            mask &= !bit;
        }
    }
    RECOVERY_FORBIDS.lock().unwrap()[id] = RecoveryForbid { owner: entry, member, mask };
    if before != mask {
        crate::trace!(&format!("RECOVERY_GATE entry={} member={} blocked={} owned_mask={:#x}",
            id, member, blocked, mask));
    }
}

#[cfg(feature = "verbose-trace")]
pub unsafe fn score_probe(entry: *mut u8, label: &str) {
    let id: u32 = crate::read(entry, 0xe0);
    let info = entry.add(0xf0).cast();
    let deaths = [0, 1, 2].map(|n| FighterInformation::dead_count(info, n) as i32);
    let suicides = [0, 1, 2].map(|n| FighterInformation::suicide_count(info, n) as i32);
    crate::trace!(&format!("SCORE_PROBE {} entry={} member={} stocks={} deaths={:?} suicides={:?}",
        label, id, crate::read::<u8>(entry, 0x5918), FighterInformation::stock_count(info), deaths, suicides));
}

pub fn reset(id: usize, entry: usize) {
    if id < 8 {
        STATE.lock().unwrap()[id].reset(entry);
        RECOVERY_FORBIDS.lock().unwrap()[id] = RecoveryForbid { owner: entry, member: 0, mask: 0 };
    }
}

pub unsafe fn observe(id: usize, entry: *mut u8, b: *mut app::BattleObjectModuleAccessor) {
    let status = StatusModule::status_kind(b);
    let dead = status == *FIGHTER_STATUS_KIND_DEAD || status == *FIGHTER_STATUS_KIND_REBIRTH;
    // Binding declares u64, but the verified export returns its sum in w0.
    let deaths = FighterInformation::dead_count(entry.add(0xf0).cast(), -2) as i32;
    let situation = StatusModule::situation_kind(b);
    let grounded = situation == *SITUATION_KIND_GROUND || situation == *SITUATION_KIND_CLIFF;
    let jumps = WorkModule::get_int(b, *FIGHTER_INSTANCE_WORK_ID_INT_JUMP_COUNT);
    let member = crate::read::<u8>(entry, 0x5918) as usize;
    let in_up_b = crate::recovery_budget::in_up_b(app::utility::get_kind(&mut *b) as u32, status);
    let mut states = STATE.lock().unwrap();
    states[id].observe(entry as usize, deaths, dead);
    if !dead {
        states[id].jumps(grounded, jumps);
        let hit = (*FIGHTER_STATUS_KIND_DAMAGE..=*FIGHTER_STATUS_KIND_DAMAGE_FLY_REFLECT_D).contains(&status);
        states[id].recovery.observe_pair(member, grounded, in_up_b, hit);
    }
    let blocked = !dead && !grounded && states[id].recovery.blocked(member);
    drop(states);
    recovery_gate(id, entry as usize, member, b, blocked);
}

fn material_ids() -> [i32; 7] {
    [*FIGHTER_PICKEL_INSTANCE_WORK_ID_INT_MATERIAL_NUM_GRADE_1,
     *FIGHTER_PICKEL_INSTANCE_WORK_ID_INT_MATERIAL_NUM_WOOD,
     *FIGHTER_PICKEL_INSTANCE_WORK_ID_INT_MATERIAL_NUM_STONE,
     *FIGHTER_PICKEL_INSTANCE_WORK_ID_INT_MATERIAL_NUM_IRON,
     *FIGHTER_PICKEL_INSTANCE_WORK_ID_INT_MATERIAL_NUM_GOLD,
     *FIGHTER_PICKEL_INSTANCE_WORK_ID_INT_MATERIAL_NUM_RED_STONE,
     *FIGHTER_PICKEL_INSTANCE_WORK_ID_INT_MATERIAL_NUM_DIAMOND]
}

pub unsafe fn capture(id: usize, member: usize, entry: *mut u8, kind: u32,
    b: *mut app::BattleObjectModuleAccessor) {
    observe(id, entry, b);
    let (used, blocked) = {
        let mut states = STATE.lock().unwrap();
        states[id].recovery.leave(member);
        (states[id].recovery.used, states[id].recovery.blocked(member))
    };
    crate::trace!(&format!("RECOVERY_SAVE entry={} member={} used={:?} blocked={}",
        id, member, used, blocked));
    // The old native body is about to deactivate. Remove only our term bits
    // here, so no stale restriction is stranded on an inactive body.
    recovery_gate(id, entry as usize, member, b, false);
    #[cfg(feature = "verbose-trace")]
    score_probe(entry, "before-deactivate");
    let buff = match kind as i32 {
        k if k == *FIGHTER_KIND_BUDDY => Buff::Wonderwing {
            remaining: WorkModule::get_int(b, *FIGHTER_BUDDY_INSTANCE_WORK_ID_INT_SPECIAL_S_REMAIN),
        },
        k if k == *FIGHTER_KIND_ROBOT => Buff::Robot {
            beam: WorkModule::get_float(b, *FIGHTER_ROBOT_INSTANCE_WORK_ID_FLOAT_BEAM_ENERGY_VALUE),
            fuel: WorkModule::get_float(b, *FIGHTER_ROBOT_INSTANCE_WORK_ID_FLOAT_BURNER_ENERGY_VALUE),
        },
        k if k == *FIGHTER_KIND_BRAVE => Buff::Hero {
            mp: WorkModule::get_float(b, *FIGHTER_BRAVE_INSTANCE_WORK_ID_FLOAT_SP),
            recover: WorkModule::get_int(b, *FIGHTER_BRAVE_INSTANCE_WORK_ID_INT_SP_RECOVER_COUNT),
        },
        k if k == *FIGHTER_KIND_PICKEL => Buff::Materials {
            counts: material_ids().map(|work| WorkModule::get_int(b, work)),
        },
        k if k == *FIGHTER_KIND_CLOUD => Buff::Cloud {
            gauge: WorkModule::get_float(b, *FIGHTER_CLOUD_INSTANCE_WORK_ID_FLOAT_LIMIT_GAUGE),
            active: WorkModule::is_flag(b, *FIGHTER_CLOUD_INSTANCE_WORK_ID_FLAG_LIMIT_BREAK),
            frames: WorkModule::get_int(b, *FIGHTER_CLOUD_INSTANCE_WORK_ID_INT_LIMIT_BREAK_CLEAR_FRAME),
        },
        k if k == *FIGHTER_KIND_JACK => {
            let exists = ArticleModule::is_exist(b, *FIGHTER_JACK_GENERATE_ARTICLE_DOYLE);
            Buff::Joker {
                gauge: WorkModule::get_float(b, *FIGHTER_JACK_INSTANCE_WORK_ID_FLOAT_REBEL_GAUGE),
                active: exists && WorkModule::is_flag(b, *FIGHTER_JACK_INSTANCE_WORK_ID_FLAG_DOYLE_EXIST),
                life: if exists { ArticleModule::get_float(b, *FIGHTER_JACK_GENERATE_ARTICLE_DOYLE,
                    *WEAPON_JACK_DOYLE_INSTANCE_WORK_ID_FLOAT_LIFE) } else { 0.0 },
            }
        },
        k if k == *FIGHTER_KIND_GAOGAEN => Buff::Revenge {
            active: WorkModule::is_flag(b, *FIGHTER_GAOGAEN_INSTANCE_WORK_ID_FLAG_IS_REVENGE),
            rate: WorkModule::get_float(b, *FIGHTER_GAOGAEN_INSTANCE_WORK_ID_FLOAT_REVENGE_RATE),
            damage: WorkModule::get_float(b, *FIGHTER_GAOGAEN_INSTANCE_WORK_ID_FLOAT_REVENGE_TOTAL_DAMAGE),
            frames: WorkModule::get_int(b, *FIGHTER_GAOGAEN_INSTANCE_WORK_ID_INT_REVENGE_TIMER),
            hit: WorkModule::is_flag(b, *FIGHTER_GAOGAEN_INSTANCE_WORK_ID_FLAG_IS_ATTACK_HIT_REVENGE),
            continued: WorkModule::is_flag(b, *FIGHTER_GAOGAEN_INSTANCE_WORK_ID_FLAG_IS_ATTACK_HIT_REVENGE_CONTINUE),
            attack: WorkModule::get_int(b, *FIGHTER_GAOGAEN_INSTANCE_WORK_ID_INT_ATTACK_HIT_REVENGE_ATTACK_NO),
        },
        k if k == *FIGHTER_KIND_DEMON => Buff::Rage {
            active: WorkModule::is_flag(b, *FIGHTER_DEMON_INSTANCE_WORK_ID_FLAG_ENABLE_RAGE_SYSTEM),
            used: WorkModule::is_flag(b, *FIGHTER_DEMON_INSTANCE_WORK_ID_FLAG_ENABLE_RAGE_SYSTEM_DONE),
            played: WorkModule::is_flag(b, *FIGHTER_DEMON_INSTANCE_WORK_ID_FLAG_PLAY_RAGE_SYSTEM_OK),
            ending: WorkModule::is_flag(b, *FIGHTER_DEMON_INSTANCE_WORK_ID_FLAG_BEFORE_END_RAGE_SYSTEM),
            frames: WorkModule::get_int(b, *FIGHTER_DEMON_INSTANCE_WORK_ID_INT_RAGE_SYSTEM_FRAME),
            count: WorkModule::get_int(b, *FIGHTER_DEMON_INSTANCE_WORK_ID_INT_RAGE_SYSTEM_COUNT),
        },
        _ => Buff::None,
    };
    let saved = Saved { kind, buff };
    let accepted = STATE.lock().unwrap()[id].save(entry as usize, member, saved);
    crate::trace!(&format!("STATE_SAVE entry={} member={} accepted={} {:?}", id, member, accepted, saved));
}

pub unsafe fn restore(id: usize, member: usize, entry: *mut u8, kind: u32,
    b: *mut app::BattleObjectModuleAccessor) {
    // Copy values and release the lock BEFORE calling native helpers: those can
    // dispatch callbacks. Never lock across a game call or retain body pointers.
    let state = STATE.lock().unwrap()[id];
    if !state.owns(entry as usize) { return; }
    #[cfg(feature = "verbose-trace")]
    score_probe(entry, "after-activate");
    let max = WorkModule::get_int(b, *FIGHTER_INSTANCE_WORK_ID_INT_JUMP_COUNT_MAX);
    if StatusModule::situation_kind(b) == *SITUATION_KIND_AIR {
        WorkModule::set_int(b, state.incoming_jumps(max), *FIGHTER_INSTANCE_WORK_ID_INT_JUMP_COUNT);
    }
    recovery_gate(id, entry as usize, member, b,
        StatusModule::situation_kind(b) == *SITUATION_KIND_AIR && state.recovery.blocked(member));
    let Some(saved) = state.load(entry as usize, member, kind) else { return; };
    let base = getRegionAddress(Region::Text) as usize;
    match saved.buff {
        Buff::Wonderwing { remaining } => {
            WorkModule::set_int(b, remaining, *FIGHTER_BUDDY_INSTANCE_WORK_ID_INT_SPECIAL_S_REMAIN);
        },
        Buff::Robot { beam, fuel } => {
            WorkModule::set_float(b, beam, *FIGHTER_ROBOT_INSTANCE_WORK_ID_FLOAT_BEAM_ENERGY_VALUE);
            WorkModule::set_float(b, fuel, *FIGHTER_ROBOT_INSTANCE_WORK_ID_FLOAT_BURNER_ENERGY_VALUE);
        },
        Buff::Hero { mp, recover } => {
            // Native setter clamps to MAX_SP and sends the MP HUD notice.
            // The active Fighter pointer was validated by the activation hook.
            let body: *mut app::Fighter = crate::read(entry, 0x4160 + member * 8);
            app::FighterSpecializer_Brave::set_sp(body, mp, false);
            WorkModule::set_int(b, recover, *FIGHTER_BRAVE_INSTANCE_WORK_ID_INT_SP_RECOVER_COUNT);
        },
        Buff::Materials { counts } => {
            // Material kinds 0..6 and work IDs below have the same ordering.
            // Native add_material_num updates the material notification/UI too.
            // Set the saved stockpile first, then notify with a zero delta.
            // Restore the whole inventory before any helper checks the shared
            // dirt/wood/stone/iron capacity. Never mix saved and spawn values.
            for (work, count) in material_ids().into_iter().zip(counts) {
                WorkModule::set_int(b, count, work);
            }
            for material in 0..7 {
                app::FighterSpecializer_Pickel::add_material_num(b, material as i32, 0);
            }
        },
        Buff::Cloud { gauge, active, frames } => {
            // Native add-limit helper reconstructs Limit aura/custom kinetics.
            // It initializes a full timer; overwrite that with the saved timer.
            type AddLimit = unsafe extern "C" fn(*mut app::BattleObjectModuleAccessor, f32, bool);
            let add: AddLimit = std::mem::transmute(base + 0x8dc160);
            WorkModule::set_float(b, 0.0, *FIGHTER_CLOUD_INSTANCE_WORK_ID_FLOAT_LIMIT_GAUGE);
            WorkModule::off_flag(b, *FIGHTER_CLOUD_INSTANCE_WORK_ID_FLAG_LIMIT_BREAK);
            if active { add(b, 100.0, false); }
            WorkModule::set_float(b, gauge, *FIGHTER_CLOUD_INSTANCE_WORK_ID_FLOAT_LIMIT_GAUGE);
            WorkModule::set_int(b, frames, *FIGHTER_CLOUD_INSTANCE_WORK_ID_INT_LIMIT_BREAK_CLEAR_FRAME);
            // Force the native gauge-notice comparison to publish this body's
            // restored meter; do not copy the old meter effect handle.
            WorkModule::set_float(b, -1.0, *FIGHTER_CLOUD_INSTANCE_WORK_ID_FLOAT_LIMIT_GAUGE_NOTICE);
        },
        Buff::Joker { gauge, active, life } => {
            WorkModule::set_float(b, gauge, *FIGHTER_JACK_INSTANCE_WORK_ID_FLOAT_REBEL_GAUGE);
            if active && life > 0.0 {
                // Native dispatch regenerates Arsene and changes Joker's script
                // variant. DOYLE_EXIST alone would leave no live article.
                if !ArticleModule::is_exist(b, *FIGHTER_JACK_GENERATE_ARTICLE_DOYLE) {
                    WorkModule::off_flag(b, *FIGHTER_JACK_INSTANCE_WORK_ID_FLAG_DOYLE_EXIST);
                    WorkModule::off_flag(b, *FIGHTER_JACK_INSTANCE_WORK_ID_FLAG_DOYLE_END);
                    WorkModule::on_flag(b, *FIGHTER_JACK_INSTANCE_WORK_ID_FLAG_DOYLE_SUMMON);
                    app::FighterSpecializer_Jack::check_doyle_summon_dispatch(b, true, false);
                }
                if ArticleModule::is_exist(b, *FIGHTER_JACK_GENERATE_ARTICLE_DOYLE) {
                    ArticleModule::set_float(b, *FIGHTER_JACK_GENERATE_ARTICLE_DOYLE, life,
                        *WEAPON_JACK_DOYLE_INSTANCE_WORK_ID_FLOAT_LIFE);
                } else {
                    crate::trace!(&format!("STATE_RESTORE_FAILED entry={} Joker article absent", id));
                }
            }
        },
        Buff::Revenge { active, rate, damage, frames, hit, continued, attack } => {
            WorkModule::set_flag(b, active, *FIGHTER_GAOGAEN_INSTANCE_WORK_ID_FLAG_IS_REVENGE);
            WorkModule::set_float(b, rate, *FIGHTER_GAOGAEN_INSTANCE_WORK_ID_FLOAT_REVENGE_RATE);
            WorkModule::set_float(b, damage, *FIGHTER_GAOGAEN_INSTANCE_WORK_ID_FLOAT_REVENGE_TOTAL_DAMAGE);
            WorkModule::set_int(b, frames, *FIGHTER_GAOGAEN_INSTANCE_WORK_ID_INT_REVENGE_TIMER);
            WorkModule::set_flag(b, hit, *FIGHTER_GAOGAEN_INSTANCE_WORK_ID_FLAG_IS_ATTACK_HIT_REVENGE);
            WorkModule::set_flag(b, continued, *FIGHTER_GAOGAEN_INSTANCE_WORK_ID_FLAG_IS_ATTACK_HIT_REVENGE_CONTINUE);
            WorkModule::set_int(b, attack, *FIGHTER_GAOGAEN_INSTANCE_WORK_ID_INT_ATTACK_HIT_REVENGE_ATTACK_NO);
            if active {
                // Same native animation-command group as revenge activation at
                // 0xaba2f4..0xaba318. Native status logic derives attack power
                // from the restored rate; never preserve an outgoing attack.
                MotionAnimcmdModule::call_script_single(b, 3, Hash40::new_raw(0x177d111458), -1);
            }
        },
        Buff::Rage { active, used, played, ending, frames, count } => {
            type Rage = unsafe extern "C" fn(*mut app::BattleObjectModuleAccessor, bool);
            let set_rage: Rage = std::mem::transmute(base + 0x931ac0);
            set_rage(b, active);
            // DONE records the per-stock award even after Rage Drive is spent.
            // Restore AFTER the native visual helper, which initializes these.
            WorkModule::set_flag(b, used, *FIGHTER_DEMON_INSTANCE_WORK_ID_FLAG_ENABLE_RAGE_SYSTEM_DONE);
            WorkModule::set_flag(b, played, *FIGHTER_DEMON_INSTANCE_WORK_ID_FLAG_PLAY_RAGE_SYSTEM_OK);
            WorkModule::set_flag(b, ending, *FIGHTER_DEMON_INSTANCE_WORK_ID_FLAG_BEFORE_END_RAGE_SYSTEM);
            WorkModule::set_int(b, frames, *FIGHTER_DEMON_INSTANCE_WORK_ID_INT_RAGE_SYSTEM_FRAME);
            WorkModule::set_int(b, count, *FIGHTER_DEMON_INSTANCE_WORK_ID_INT_RAGE_SYSTEM_COUNT);
        },
        Buff::None => {},
    }
    crate::trace!(&format!("STATE_RESTORE entry={} member={} jumps={}/{} {:?}",
        id, member, state.incoming_jumps(max), max, saved));
}
