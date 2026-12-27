use smash::app::{self, lua_bind::*, BattleObjectModuleAccessor};
use smash::lib::{lua_const::*, L2CAgent, L2CValue};
use smash::lua2cpp::L2CFighterCommon;

const EXTRA_FRAMES: f32 = 5.0;
struct Sequence {
    object: u32,
    tick: u8,
    connected: bool,
    attacks: Vec<Vec<L2CValue>>,
}
// Simulation callbacks are serial; each fighter owns a separate sequence.
static mut SEQUENCES: [Option<Sequence>; 8] = [const { None }; 8];
static mut REPLAY: bool = false;
static mut INTERNAL_CLEAR: bool = false;

unsafe fn entry(boma: *mut BattleObjectModuleAccessor) -> Option<usize> {
    let id = WorkModule::get_int(boma, *FIGHTER_INSTANCE_WORK_ID_INT_ENTRY_ID);
    if (0..8).contains(&id) { Some(id as usize) } else { None }
}

fn pulse_args(source: &[L2CValue], phase: u8) -> Vec<L2CValue> {
    let mut args = source.to_vec();
    args[1] = 0.into(); // One collision group per pulse, even with multiple hitboxes.
    args[3] = (source[3].get_num() * if phase < 2 { 0.25 } else { 0.5 }).into();
    args[22] = 0.0f32.into(); // Never auto-rehit; only three explicit windows.
    if phase < 2 {
        // Meta Knight SpecialSDrill's moving sword hitbox, adapted to Dee's geometry.
        args[4] = 365.into();
        args[5] = 50.0f32.into();
        args[6] = 0.into();
        args[7] = 25.into();
        args[15] = 0.6f32.into();
        args[16] = 0.5f32.into();
        args[17] = (*ATTACK_SETOFF_KIND_OFF).into();
        args[18] = (*ATTACK_LR_CHECK_F).into();
        args[26] = false.into(); // Enable hitlag so Dee does not outrun hitstop.
        args[27] = true.into();
    }
    args
}

unsafe fn applies(boma: *mut BattleObjectModuleAccessor) -> bool {
    if boma.is_null() || app::utility::get_category(&mut *boma) != *BATTLE_OBJECT_CATEGORY_FIGHTER {
        return false;
    }
    if app::utility::get_kind(&mut *boma) != *FIGHTER_KIND_EDGE { return false; }
    let costume = WorkModule::get_int(boma, *FIGHTER_INSTANCE_WORK_ID_INT_COLOR);
    if !(120..128).contains(&costume) { return false; }
    let motion = MotionModule::motion_kind(boma);
    ["special_lw", "special_lw_hit", "special_lw_end", "special_air_lw", "special_air_lw_hit", "special_air_lw_end"]
        .iter().any(|name| motion == smash::hash40(name))
}

// Use the engine's real trampoline, not Smashline's optional original-ACMD lookup.
#[skyline::hook(replace = app::sv_animcmd::ATTACK)]
unsafe fn attack(lua_state: u64) {
    if REPLAY { original!()(lua_state); return; }
    let boma = app::sv_system::battle_object_module_accessor(lua_state);
    if !applies(boma) { original!()(lua_state); return; }
    let Some(slot) = entry(boma) else { original!()(lua_state); return; };
    let mut agent = L2CAgent::new(lua_state);
    // Same indexed stack-read pattern used by UltimateTrainingModpack's ATTACK hook.
    let source: Vec<L2CValue> = (1..=36).map(|i| agent.pop_lua_stack(i)).collect();
    agent.clear_lua_stack();
    let id = source[0].get_int();
    if id >= 8 { return; }
    let object = (*boma).battle_object_id;
    if SEQUENCES[slot].as_ref().map_or(true, |s| s.object != object) {
        SEQUENCES[slot] = Some(Sequence { object, tick: 0, connected: false, attacks: Vec::new() });
    }
    let seq = SEQUENCES[slot].as_mut().unwrap();
    // Later source commands cannot create extra hit windows.
    if seq.connected { return; }
    if let Some(existing) = seq.attacks.iter_mut().find(|a| a[0].get_int() == id) {
        *existing = source.clone();
    } else {
        seq.attacks.push(source.clone());
    }
    for mut value in pulse_args(&source, 0) { agent.push_lua_stack(&mut value); }
    original!()(lua_state);
    reaction(boma, id as i32, 0.0, false);
}

unsafe fn owns_window(boma: *mut BattleObjectModuleAccessor) -> bool {
    if INTERNAL_CLEAR || !applies(boma) { return false; }
    entry(boma).and_then(|i| SEQUENCES[i].as_ref())
        .map_or(false, |s| s.object == (*boma).battle_object_id && s.tick < 10)
}

#[skyline::hook(replace = AttackModule::clear_all)]
unsafe fn clear_all(boma: *mut BattleObjectModuleAccessor) -> u64 {
    if owns_window(boma) { 0 } else { original!()(boma) }
}

#[skyline::hook(replace = AttackModule::clear)]
unsafe fn clear(boma: *mut BattleObjectModuleAccessor, id: i32, keep: bool) -> u64 {
    if owns_window(boma) { 0 } else { original!()(boma, id, keep) }
}

unsafe fn clear_now(boma: *mut BattleObjectModuleAccessor) {
    INTERNAL_CLEAR = true;
    AttackModule::clear_all(boma);
    INTERNAL_CLEAR = false;
}

unsafe extern "C" fn frame(fighter: &mut L2CFighterCommon) {
    let boma = fighter.module_accessor;
    let Some(slot) = entry(boma) else { return; };
    if !applies(boma) {
        // Normal status exit cleans up attacks. Do not clear a different move's hitboxes.
        SEQUENCES[slot] = None;
        return;
    }
    let Some(seq) = SEQUENCES[slot].as_mut() else { return; };
    if seq.object != (*boma).battle_object_id { SEQUENCES[slot] = None; return; }
    // The approach can last longer than ten frames. Start the combo on contact,
    // never on activation; shield contact also starts the three-window budget.
    if !seq.connected {
        if AttackModule::is_infliction(boma, *COLLISION_KIND_MASK_HIT | *COLLISION_KIND_MASK_SHIELD) {
            seq.connected = true;
        }
        return;
    }
    if StopModule::is_stop(boma) { return; }
    if seq.tick >= 10 { return; }
    seq.tick += 1;
    let tick = seq.tick;
    let saved = if tick == 4 || tick == 8 { seq.attacks.clone() } else { Vec::new() };
    // Continuous coverage between pulses, as in Drill Rush. Clearing immediately
    // before each new pulse resets the hit record once, for at most three hits.
    if tick == 10 { clear_now(boma); }
    if tick == 4 || tick == 8 {
        clear_now(boma);
        let mut agent = L2CAgent::new(fighter.lua_state_agent);
        for source in saved {
            agent.clear_lua_stack();
            for mut value in pulse_args(&source, if tick == 4 { 1 } else { 2 }) {
                agent.push_lua_stack(&mut value);
            }
            REPLAY = true;
            app::sv_animcmd::ATTACK(fighter.lua_state_agent);
            REPLAY = false;
            reaction(boma, source[0].get_int() as i32, 0.0, false);
        }
        agent.clear_lua_stack();
    }
}

#[skyline::hook(replace = AttackModule::set_add_reaction_frame)]
unsafe fn reaction(boma: *mut BattleObjectModuleAccessor, id: i32, frames: f32, unk: bool) {
    original!()(boma, id, frames + if applies(boma) { EXTRA_FRAMES } else { 0.0 }, unk);
}

#[skyline::main(name = "bandana_hitstun")]
pub fn main() {
    skyline::install_hooks!(attack, reaction, clear_all, clear);
    smashline::Agent::new("edge").on_line(smashline::Main, frame).install();
}
