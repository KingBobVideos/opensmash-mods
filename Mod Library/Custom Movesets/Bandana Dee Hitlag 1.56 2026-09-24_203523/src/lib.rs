use smash::app::{self, lua_bind::*, BattleObjectModuleAccessor};
use smash::lib::{lua_const::*, L2CAgent, L2CValue};
use std::io::Write;
use smash::lua2cpp::L2CFighterCommon;
struct FinishState { object: u32, done: bool, source: Vec<L2CValue> }
static mut FINISH: [Option<FinishState>; 8] = [const { None }; 8];
static mut FINISH_REPLAY: bool = false;
static mut THROW_FIRED: [Option<u32>; 8] = [None; 8];
#[derive(Clone, Copy)]
struct PendingShot { owner: u32, projectile: u32, previous: u32, facing: f32, tries: u8, angle: f32 }
static mut PENDING_SHOTS: [Option<PendingShot>; 16] = [None; 16];
static mut SHOT_DAMAGE: [Option<(u32,u32)>; 16] = [None; 16];
#[derive(Clone, Copy)]
struct ThrowVolley { owner: u32, release: f32, next: usize }
static mut VOLLEYS: [Option<ThrowVolley>; 8] = [None; 8];
#[derive(Clone, Copy)]
struct StartupRate { object: u32, motion: u64, original: f32 }
static mut STARTUP_RATES: [Option<StartupRate>; 8] = [None; 8];
unsafe fn slot(boma: *mut BattleObjectModuleAccessor) -> Option<usize> {
    let i = WorkModule::get_int(boma, *FIGHTER_INSTANCE_WORK_ID_INT_ENTRY_ID);
    if (0..8).contains(&i) { Some(i as usize) } else { None }
}
fn finishing_args(args: &mut [L2CValue]) {
    // Meta Knight SpecialSEnd's launch values, with Dee's geometry retained.
    args[3] = 5.0f32.into();
    args[4] = 40.into();
    args[5] = 185.0f32.into();
    args[6] = 0.into();
    args[7] = 40.into();
    args[22] = 0.0f32.into();
}





// Original geometry, lifetime and hitlag; multihit damage, rehit and knockback tuning.
const REHIT_FRAMES: f32 = 4.0;
const DAMAGE_PER_HIT: f32 = 2.0;
static mut LOGGED: u32 = 0;
const FIELDS: [&str; 36] = ["id", "part", "bone", "damage", "angle", "kbg", "fkb", "bkb", "size", "x", "y", "z", "x2", "y2", "z2", "hitlag", "sdi", "setoff", "lr_check", "set_weight", "shield_damage", "trip", "rehit", "reflectable", "absorbable", "flinchless", "disable_hitlag", "direct", "situation", "category", "collision_part", "friendly_fire", "attribute", "sound_level", "sound_attribute", "region"];

unsafe fn applies(boma: *mut BattleObjectModuleAccessor) -> bool {
    if boma.is_null() || app::utility::get_category(&mut *boma) != *BATTLE_OBJECT_CATEGORY_FIGHTER { return false; }
    if app::utility::get_kind(&mut *boma) != *FIGHTER_KIND_EDGE { return false; }
    if !(120..128).contains(&WorkModule::get_int(boma, *FIGHTER_INSTANCE_WORK_ID_INT_COLOR)) { return false; }
    let motion = MotionModule::motion_kind(boma);
    ["special_lw", "special_lw_hit", "special_lw_end", "special_air_lw", "special_air_lw_hit", "special_air_lw_end"]
        .iter().any(|name| motion == smash::hash40(name))
}

unsafe fn record(boma: *mut BattleObjectModuleAccessor, text: &str) {
    if LOGGED >= 128 { return; }
    LOGGED += 1;
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true)
        .open("sd:/ultimate/bandana-original-down-b.txt") {
        let _ = writeln!(file, "motion=0x{:x} frame={:.2}\n{}", MotionModule::motion_kind(boma), MotionModule::frame(boma), text);
    }
}

#[skyline::hook(replace = app::sv_animcmd::ATTACK)]
unsafe fn attack(lua_state: u64) {
    if FINISH_REPLAY { original!()(lua_state); return; }
    let boma = app::sv_system::battle_object_module_accessor(lua_state);
    observe_throw_weapon(boma);
    if SHOT_DAMAGE.iter().flatten().any(|(_, id)| *id == (*boma).battle_object_id)
        && app::utility::get_category(&mut *boma) == *BATTLE_OBJECT_CATEGORY_WEAPON {
        let mut agent = L2CAgent::new(lua_state);
        let mut args: Vec<L2CValue> = (1..=36).map(|i| agent.pop_lua_stack(i)).collect();
        args[3] = 2.3f32.into();
        agent.clear_lua_stack();
        for arg in args.iter_mut() { agent.push_lua_stack(arg); }
        original!()(lua_state);
        return;
    }
    if !applies(boma) { original!()(lua_state); return; }
    settle_aerial_landing(boma);
    let mut agent = L2CAgent::new(lua_state);
    let mut args: Vec<L2CValue> = (1..=36).map(|i| agent.pop_lua_stack(i)).collect();
    // Record unmodified arguments. These are observed engine commands, not recovered Rust source.
    if LOGGED < 128 {
        let mut text = String::from("ORIGINAL ATTACK\n");
        for (name, value) in FIELDS.iter().zip(args.iter()) {
            text.push_str(&format!("  {} = {:?}\n", name, value));
        }
        record(boma, &text);
    }
    // Inspired by Meta Knight SpecialSDrill hitbox 5 (365/50/0/25).
    // No recreated hitboxes, artificial hit cap, or changes to original clears.
    args[3] = DAMAGE_PER_HIT.into();
    args[4] = 365.into();
    args[5] = 50.0f32.into();
    args[6] = 0.into();
    args[7] = 25.into();
    args[15] = (args[15].get_num() * 1.56).into(); // Hitlag, not hitstun.
    args[22] = REHIT_FRAMES.into();
    // Capture main ground/air hitboxes. Reuse the existing landing hitbox as a finisher.
    if main_finish_scope(boma) && args[0].get_int() == 0 {
        if let Some(i) = slot(boma) {
            let object = (*boma).battle_object_id;
            if FINISH[i].as_ref().map_or(true, |s| s.object != object) {
                FINISH[i] = Some(FinishState { object, done: false, source: Vec::new() });
            }
            FINISH[i].as_mut().unwrap().source = args.clone();
        }
    }
    // The original floor-ray branch starts this landing motion BEFORE setting
    // GROUND. Its frame-zero ATTACK must not depend on that later situation write.
    if MotionModule::motion_kind(boma) == smash::hash40("special_air_lw_end") {
        finishing_args(&mut args);
        args[5] = 100.0f32.into();
        args[7] = 45.into();
        if args[0].get_int() == 0 {
            AttackModule::clear_all(boma); // Fresh collision record after the aerial drill.
        }
        if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open("sd:/ultimate/bandana-finisher.txt") {
            let _ = writeln!(file, "Landing finisher: original end-motion hitbox reused, object={}", (*boma).battle_object_id);
        }
    }
    agent.clear_lua_stack();
    for value in args.iter_mut() { agent.push_lua_stack(value); }
    original!()(lua_state);
    if main_finish_scope(boma) && MotionModule::frame(boma) < 40.0 && args[0].get_int() == 0 {
        emit_body_push(lua_state, &args);
    }
}

unsafe fn emit_body_push(lua_state: u64, source: &[L2CValue]) {
    let mut args = source.to_vec();
    args[0] = 7.into(); // Separate ID and part from the damaging spear.
    args[1] = 1.into();
    args[2] = smash::phx::Hash40::new("hip").into();
    args[3] = 0.0f32.into();
    args[4] = 0.into();
    args[5] = 100.0f32.into(); // Fixed knockback is still multiplied by KBG/100.
    args[6] = 60.into();
    args[7] = 0.into();
    args[8] = 5.0f32.into();
    args[9] = 0.0f32.into(); args[10] = 0.0f32.into(); args[11] = 0.0f32.into();
    args[12] = L2CValue::new(); args[13] = L2CValue::new(); args[14] = L2CValue::new();
    args[15] = 0.0f32.into(); args[16] = 0.0f32.into();
    args[17] = (*ATTACK_SETOFF_KIND_OFF).into();
    args[18] = (*ATTACK_LR_CHECK_F).into();
    args[19] = false.into(); args[20] = 0.into(); args[21] = 0.0f32.into();
    args[22] = 1.0f32.into();
    args[23] = false.into(); args[24] = false.into();
    args[25] = true.into(); // Flinchless push, not a damaging hit.
    args[26] = true.into(); // No hitlag.
    args[27] = false.into();
    args[28] = (*COLLISION_SITUATION_MASK_GA).into();
    args[29] = (*COLLISION_CATEGORY_MASK_FIGHTER).into();
    args[30] = (*COLLISION_PART_MASK_ALL).into(); args[31] = false.into();
    args[32] = smash::phx::Hash40::new("collision_attr_normal").into();
    args[33] = (*ATTACK_SOUND_LEVEL_S).into();
    args[34] = (*COLLISION_SOUND_ATTR_NONE).into();
    args[35] = (*ATTACK_REGION_NONE).into();
    let mut agent = L2CAgent::new(lua_state);
    agent.clear_lua_stack();
    for arg in args.iter_mut() { agent.push_lua_stack(arg); }
    FINISH_REPLAY = true;
    app::sv_animcmd::ATTACK(lua_state);
    FINISH_REPLAY = false;
    agent.clear_lua_stack();
}

// Observation only: all original clear commands execute immediately and unchanged.
#[skyline::hook(replace = AttackModule::clear_all)]
unsafe fn clear_all(boma: *mut BattleObjectModuleAccessor) -> u64 {
    if applies(boma) { record(boma, "ORIGINAL clear_all()"); }
    original!()(boma)
}
#[skyline::hook(replace = AttackModule::clear)]
unsafe fn clear(boma: *mut BattleObjectModuleAccessor, id: i32, keep: bool) -> u64 {
    if applies(boma) { record(boma, &format!("ORIGINAL clear(id={}, keep={})", id, keep)); }
    original!()(boma, id, keep)
}

// Energy commands take an energy ID followed by one or two scalar components.
// Preserve the original arity (gravity has only one component).
unsafe fn scale_energy_command(lua_state: u64, label: &str) -> bool {
    let boma = app::sv_system::battle_object_module_accessor(lua_state);
    if !applies(boma) { return false; }
    let mut agent = L2CAgent::new(lua_state);
    let mut energy = agent.pop_lua_stack(1);
    let a = agent.pop_lua_stack(2);
    let b = agent.pop_lua_stack(3);
    let has_b = b.val_type != smash::lib::L2CValueType::Void;
    let motion = MotionModule::motion_kind(boma);
    let aerial = ["special_air_lw", "special_air_lw_hit", "special_air_lw_end"].iter().any(|name| motion == smash::hash40(name));
    let movement_finished = main_finish_scope(boma) && MotionModule::frame(boma) >= 40.0;
    let control = energy.get_int() as i32 == *FIGHTER_KINETIC_ENERGY_ID_CONTROL;
    let scale = if movement_finished && control { 0.0 } else if aerial { 0.65 } else { 0.6 };
    record(boma, &format!("{} energy={:?} original=({:?},{:?}) scale={}", label, energy, a, b, scale));
    agent.clear_lua_stack();
    agent.push_lua_stack(&mut energy);
    agent.push_lua_stack(&mut (a.get_num()*scale).into());
    if has_b { agent.push_lua_stack(&mut (b.get_num()*scale).into()); }
    true
}
#[skyline::hook(replace = app::sv_kinetic_energy::set_speed)]
unsafe fn kinetic_speed(lua_state: u64) {
    let boma = app::sv_system::battle_object_module_accessor(lua_state);
    // After the burst, stop forcing a constant dive speed. Gravity handles falling.
    if main_finish_scope(boma) && MotionModule::frame(boma) >= 40.0
        && StatusModule::situation_kind(boma) == *SITUATION_KIND_AIR {
        let mut agent = L2CAgent::new(lua_state);
        if agent.pop_lua_stack(1).get_int() as i32 == *FIGHTER_KINETIC_ENERGY_ID_GRAVITY {
            let gravity = KineticModule::get_energy(boma, *FIGHTER_KINETIC_ENERGY_ID_GRAVITY)
                as *mut app::FighterKineticEnergyGravity;
            let accel = WorkModule::get_param_float(boma, smash::hash40("air_accel_y"), 0);
            if !gravity.is_null() && accel.is_finite() && accel > 0.0 {
                FighterKineticEnergyGravity::set_accel(gravity, -accel);
            }
            agent.clear_lua_stack();
            return;
        }
    }
    scale_energy_command(lua_state, "KINETIC_SPEED");
    original!()(lua_state);
}
#[skyline::hook(replace = app::sv_kinetic_energy::set_accel)]
unsafe fn kinetic_accel(lua_state: u64) {
    scale_energy_command(lua_state, "KINETIC_ACCEL");
    original!()(lua_state);
}
#[skyline::main(name = "bandana_hitstun")]
pub fn main() {
    skyline::install_hooks!(attack, clear_all, clear, kinetic_speed, kinetic_accel, forward_throw_projectile, forward_throw_damage);
    smashline::Agent::new("edge").set_costume((120..128).collect()).on_line(smashline::Main, finish_frame).install();
}

unsafe fn main_finish_scope(boma: *mut BattleObjectModuleAccessor) -> bool {
    let motion = MotionModule::motion_kind(boma);
    applies(boma) && (motion == smash::hash40("special_lw") || motion == smash::hash40("special_air_lw"))
}
unsafe extern "C" fn finish_frame(fighter: &mut L2CFighterCommon) {
    let boma = fighter.module_accessor;
    down_b_startup_rate(boma);
    aim_throw_projectile(boma);
    update_throw_volley(boma);
    jump_turnaround(boma);
    settle_aerial_landing(boma);
    let Some(i) = slot(boma) else { return; };
    if MotionModule::motion_kind(boma) != smash::hash40("throw_f") { THROW_FIRED[i] = None; }
    if !main_finish_scope(boma) { FINISH[i] = None; return; }
    let move_frame = MotionModule::frame(boma);
    // Extend the grounded burst five animation frames earlier. Native movement
    // resumes at 20; the existing speed hook applies the same 60% multiplier.
    if MotionModule::motion_kind(boma) == smash::hash40("special_lw")
        && move_frame >= 15.0 && move_frame < 20.0
        && StatusModule::situation_kind(boma) == *SITUATION_KIND_GROUND
        && !StopModule::is_stop(boma) {
        KineticModule::enable_energy(boma, *FIGHTER_KINETIC_ENERGY_ID_CONTROL);
        let mut agent = L2CAgent::new(fighter.lua_state_agent);
        agent.clear_lua_stack();
        agent.push_lua_stack(&mut (*FIGHTER_KINETIC_ENERGY_ID_CONTROL).into());
        agent.push_lua_stack(&mut (4.5 * PostureModule::lr(boma)).into());
        app::sv_kinetic_energy::set_speed(fighter.lua_state_agent);
        agent.clear_lua_stack();
    }
    if move_frame < 15.0 && !StopModule::is_stop(boma)
        && ControlModule::get_stick_x(boma) * PostureModule::lr(boma) < -0.3 {
        PostureModule::reverse_lr(boma);
        PostureModule::update_rot_y_lr(boma);
    }
    if move_frame >= 40.0 { AttackModule::clear(boma, 7, false); }
    let Some(state) = FINISH[i].as_mut() else { return; };
    if state.object != (*boma).battle_object_id { FINISH[i] = None; return; }
    let frame = MotionModule::frame(boma);
    if state.done || state.source.is_empty() || frame < 42.0 || frame >= 45.0 || StopModule::is_stop(boma) { return; }
    state.done = true; // Set before engine calls; hitlag must not recreate the finisher.
    let mut args = state.source.clone();
    finishing_args(&mut args);
    if MotionModule::motion_kind(boma) == smash::hash40("special_lw") {
        args[5] = 100.0f32.into();
        args[7] = 45.into();
    }
    AttackModule::clear_all(boma); // Fresh hit record so the last drill hit cannot block it.
    let mut agent = L2CAgent::new(fighter.lua_state_agent);
    agent.clear_lua_stack();
    for arg in args.iter_mut() { agent.push_lua_stack(arg); }
    FINISH_REPLAY = true;
    app::sv_animcmd::ATTACK(fighter.lua_state_agent);
    FINISH_REPLAY = false;
    agent.clear_lua_stack();
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open("sd:/ultimate/bandana-finisher.txt") {
        let _ = writeln!(file, "Main finisher emitted: frame={} object={}", frame, (*boma).battle_object_id);
    }
    record(boma, "FINISHER: damage=5 angle=40 ground kbg=100 bkb=45; air kbg=185 bkb=40; rehit=0 clear45");
}

unsafe fn down_b_startup_rate(boma: *mut BattleObjectModuleAccessor) {
    let Some(i) = slot(boma) else { return; };
    let object = (*boma).battle_object_id;
    let motion = MotionModule::motion_kind(boma);
    let startup = applies(boma) && motion == smash::hash40("special_lw") && MotionModule::frame(boma) < 20.0;
    if let Some(old) = STARTUP_RATES[i] {
        if old.object == object && old.motion == motion {
            if !startup {
                MotionModule::set_rate(boma, old.original);
                STARTUP_RATES[i] = None;
            }
            return;
        }
        // A new motion owns its rate. Do not transfer the special's rate into it.
        STARTUP_RATES[i] = None;
    }
    if startup {
        STARTUP_RATES[i] = Some(StartupRate { object, motion, original: MotionModule::rate(boma) });
        MotionModule::set_rate(boma, 0.8);
    }
}

#[skyline::hook(replace = app::sv_animcmd::ATK_HIT_ABS)]
unsafe fn forward_throw_projectile(lua_state: u64) {
    let boma = app::sv_system::battle_object_module_accessor(lua_state) as *mut BattleObjectModuleAccessor;
    let dee_throw = !boma.is_null()
        && app::utility::get_category(&mut *boma) == *BATTLE_OBJECT_CATEGORY_FIGHTER
        && app::utility::get_kind(&mut *boma) == *FIGHTER_KIND_EDGE
        && (120..128).contains(&WorkModule::get_int(boma, *FIGHTER_INSTANCE_WORK_ID_INT_COLOR))
        && MotionModule::motion_kind(boma) == smash::hash40("throw_f");
    let release = dee_throw && L2CAgent::new(lua_state).pop_lua_stack(1).get_int() as i32
        == *FIGHTER_ATTACK_ABSOLUTE_KIND_THROW;
    original!()(lua_state); // Keep the original throw and target release.
    if !release { return; }
    let Some(i) = slot(boma) else { return; };
    let object = (*boma).battle_object_id;
    if THROW_FIRED[i] == Some(object) { return; }
    THROW_FIRED[i] = Some(object);
    VOLLEYS[i] = Some(ThrowVolley { owner: object, release: MotionModule::frame(boma), next: 0 });
}

#[skyline::hook(replace = app::sv_animcmd::ATTACK_ABS)]
unsafe fn forward_throw_damage(lua_state: u64) {
    let boma = app::sv_system::battle_object_module_accessor(lua_state);
    if app::utility::get_category(&mut *boma) != *BATTLE_OBJECT_CATEGORY_FIGHTER
        || app::utility::get_kind(&mut *boma) != *FIGHTER_KIND_EDGE
        || !(120..128).contains(&WorkModule::get_int(boma, *FIGHTER_INSTANCE_WORK_ID_INT_COLOR))
        || MotionModule::motion_kind(boma) != smash::hash40("throw_f") {
        original!()(lua_state); return;
    }
    let mut agent = L2CAgent::new(lua_state);
    let mut args: Vec<L2CValue> = (1..=16).map(|i| agent.pop_lua_stack(i)).collect();
    if args[0].get_int() as i32 == *FIGHTER_ATTACK_ABSOLUTE_KIND_THROW {
        args[2] = 6.4f32.into();
    }
    agent.clear_lua_stack();
    for arg in args.iter_mut() { agent.push_lua_stack(arg); }
    original!()(lua_state);
}

unsafe fn update_throw_volley(boma: *mut BattleObjectModuleAccessor) {
    let Some(entry) = slot(boma) else { return; };
    for j in entry*2..entry*2+2 {
        if let Some((_, id)) = SHOT_DAMAGE[j] {
            if !app::sv_battle_object::is_active(id) { SHOT_DAMAGE[j] = None; }
        }
    }
    let Some(mut volley) = VOLLEYS[entry] else { return; };
    if volley.owner != (*boma).battle_object_id || MotionModule::motion_kind(boma) != smash::hash40("throw_f") {
        VOLLEYS[entry] = None; return;
    }
    if StopModule::is_stop(boma) || MotionModule::frame(boma) < volley.release + 5.0*(volley.next as f32+1.0) { return; }
    let shot = volley.next;
    volley.next += 1;
    VOLLEYS[entry] = if volley.next < 2 { Some(volley) } else { None };
    spawn_throw_shot(boma, entry*2+shot, if shot==0 {30.0} else {15.0});
}

unsafe fn spawn_throw_shot(boma: *mut BattleObjectModuleAccessor, i: usize, angle: f32) {
    let object = (*boma).battle_object_id;
    for j in 0..16 {
        if let Some((_, id)) = SHOT_DAMAGE[j] {
            if !app::sv_battle_object::is_active(id) { SHOT_DAMAGE[j] = None; }
        }
    }
    // Original game_specialsdee sets CHARGE_KIND=1 then generates FIRE (article0).
    // Its private charge counter resets outside side-B; throw therefore takes
    // the light branch. This volley explicitly allows two generated projectiles.
    let article = *FIGHTER_EDGE_GENERATE_ARTICLE_FIRE;
    let key = *FIGHTER_EDGE_STATUS_SPECIAL_N_WORK_INT_CHARGE_KIND;
    let saved = WorkModule::get_int(boma, key);
    // Dee's original projectile script writes its object ID to this custom
    // instance work slot (original NRO0x19dfc..0x19e0c). Detached projectiles
    // do not reliably remain available through ArticleModule::get_article.
    let previous = WorkModule::get_int64(boma, 0x100000cc) as u32;
    PENDING_SHOTS[i] = Some(PendingShot { owner: object, projectile: u32::MAX,
        previous, facing: PostureModule::lr(boma), tries: 0, angle });
    WorkModule::set_int(boma, 1, key);
    ArticleModule::generate_article(boma, article, false, -1);
    WorkModule::set_int(boma, saved, key); // Do not leave special's work value in throw status.
    // Resolve on the following fighter frames, after the weapon initializes.
    transition_log(&format!("Forward throw projectile: object={} frame={} exists={}",
        object, MotionModule::frame(boma), ArticleModule::is_exist(boma, article)));
}

unsafe fn aim_throw_projectile(boma: *mut BattleObjectModuleAccessor) {
    let Some(entry) = slot(boma) else { return; };
    aim_throw_shot(boma, entry*2);
    aim_throw_shot(boma, entry*2+1);
}
unsafe fn aim_throw_shot(boma: *mut BattleObjectModuleAccessor, i: usize) {
    let Some(mut shot) = PENDING_SHOTS[i] else { return; };
    if shot.owner != (*boma).battle_object_id {
        PENDING_SHOTS[i] = None; return;
    }
    shot.tries += 1;
    if shot.tries > 20 {
        transition_log("Throw projectile aim timed out waiting for initialized owned projectile");
        PENDING_SHOTS[i] = None; return;
    }
    let recorded = WorkModule::get_int64(boma, 0x100000cc) as u32;
    let candidate = if shot.projectile != u32::MAX { shot.projectile } else { recorded };
    PENDING_SHOTS[i] = Some(shot);
    if shot.tries == 1 || shot.tries == 10 {
        projectile_log(&format!("resolve try={} owner={} previous={} recorded={} candidate={} active={}",
            shot.tries, shot.owner, shot.previous, recorded, candidate, app::sv_battle_object::is_active(candidate)));
    }
    // A newly observed weapon ATTACK is authoritative even when the engine
    // recycles the previous projectile's object ID. Only reject stale fallback IDs.
    if (shot.projectile == u32::MAX && candidate == shot.previous)
        || !app::sv_battle_object::is_active(candidate) { return; }
    shot.projectile = candidate;
    let weapon = app::sv_battle_object::module_accessor(shot.projectile);
    if weapon.is_null() || app::utility::get_category(&mut *weapon) != *BATTLE_OBJECT_CATEGORY_WEAPON
        || WorkModule::get_int(weapon, *WEAPON_INSTANCE_WORK_ID_INT_LINK_OWNER) as u32 != shot.owner {
        return;
    }
    let status = StatusModule::status_kind(weapon);
    let motion = MotionModule::motion_kind(weapon);
    if shot.tries == 1 || shot.tries == 10 {
        projectile_log(&format!("weapon id={} kind={} status={} motion={:x}", candidate, app::utility::get_kind(&mut *weapon),status,motion));
    }
    // The custom weapon can use different status IDs from native Edge FIRE.
    // Match its verified flight motions from the installed fire motion list.
    if !["special_n1", "special_n2", "special_n3"].iter().any(|n| motion == smash::hash40(n)) {
        return;
    }
    let energy = KineticModule::get_energy(weapon, *WEAPON_KINETIC_ENERGY_RESERVE_ID_NORMAL)
        as *mut app::KineticEnergyNormal;
    if energy.is_null() { return; }
    let base = energy as *mut app::KineticEnergy;
    let x = KineticEnergy::get_speed_x(base);
    let y = KineticEnergy::get_speed_y(base);
    let speed = (x*x+y*y).sqrt();
    if shot.tries == 1 || shot.tries == 10 { projectile_log(&format!("normal velocity=({}, {})",x,y)); }
    // The weapon initially reports a0.01 placeholder before its real launch.
    // Leave native acceleration/setup intact until it has actually started flying.
    if !speed.is_finite() || speed <= 0.1 || shot.tries < 3 {
        return;
    }
    PENDING_SHOTS[i] = None; // One-time adjustment, never compound the speed multiplier.
    // Use configured cruising speed rather than the first acceleration step.
    let stable = KineticEnergyNormal::get_stable_speed(energy).abs();
    let cruise = if stable.is_finite() && stable > 0.1 && stable <= 20.0 { stable.max(speed) } else { speed };
    let boosted = (cruise * 1.5).max(4.0);
    let radians = shot.angle * std::f32::consts::PI / 180.0;
    let velocity = smash::phx::Vector2f { x: shot.facing * boosted * radians.cos(), y: boosted * radians.sin() };
    let limits = smash::phx::Vector2f { x: velocity.x.abs(), y: velocity.y };
    let zero = smash::phx::Vector2f { x: 0.0, y: 0.0 };
    KineticEnergyNormal::set_accel(energy, &zero);
    KineticEnergyNormal::set_brake(energy, &zero);
    KineticEnergyNormal::set_stable_speed(energy, &limits);
    KineticEnergyNormal::set_limit_speed(energy, &limits);
    KineticEnergyNormal::set_speed(energy, &velocity);
    projectile_log(&format!("APPLIED id={} measured={} configured={} target={} new=({}, {})",candidate,speed,stable,boosted,velocity.x,velocity.y));
    transition_log(&format!("Throw projectile aimed{}deg: id={} base_speed={} velocity=({}, {})",
        shot.angle, shot.projectile, speed, velocity.x, velocity.y));
}

unsafe fn observe_throw_weapon(weapon: *mut BattleObjectModuleAccessor) {
    if app::utility::get_category(&mut *weapon) != *BATTLE_OBJECT_CATEGORY_WEAPON { return; }
    let owner = WorkModule::get_int(weapon, *WEAPON_INSTANCE_WORK_ID_INT_LINK_OWNER) as u32;
    // Fresh flight ATTACK marks a new weapon lifetime, including recycled IDs.
    let id = (*weapon).battle_object_id;
    let motion = MotionModule::motion_kind(weapon);
    let flight = ["special_n1", "special_n2", "special_n3"].iter().any(|n| motion == smash::hash40(n));
    if !flight || MotionModule::frame(weapon) >= 1.0 { return; }
    if SHOT_DAMAGE.iter().flatten().any(|(_, tracked)| *tracked == id) { return; }
    for i in 0..16 {
        let Some(mut shot) = PENDING_SHOTS[i] else { continue; };
        if shot.owner != owner || shot.projectile != u32::MAX { continue; }
        let motion = MotionModule::motion_kind(weapon);
        projectile_log(&format!("owned ATTACK id={} kind={} status={} motion={:x} owner={}",
            (*weapon).battle_object_id,app::utility::get_kind(&mut *weapon),StatusModule::status_kind(weapon),motion,owner));
        if ["special_n1", "special_n2", "special_n3"].iter().any(|n| motion == smash::hash40(n)) {
            shot.projectile = (*weapon).battle_object_id;
            PENDING_SHOTS[i] = Some(shot);
            SHOT_DAMAGE[i] = Some((owner,id));
            break;
        }
    }
}
unsafe fn projectile_log(text: &str) {
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true)
        .open("sd:/ultimate/bandana-projectile-debug.txt") { let _ = writeln!(file,"{}",text); }
}

#[derive(Clone, Copy)]
struct JumpState { object: u32, count: i32, status: i32, frame: f32 }
static mut JUMPS: [Option<JumpState>; 8] = [None; 8];
static mut TRANSITION_LOGGED: u32 = 0;
unsafe fn transition_log(text: &str) {
    if TRANSITION_LOGGED >= 48 { return; }
    TRANSITION_LOGGED += 1;
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true)
        .open("sd:/ultimate/bandana-jump-landing.txt") {
        let _ = writeln!(file, "{}", text);
    }
}
unsafe fn jump_turnaround(boma: *mut BattleObjectModuleAccessor) {
    // This callback is registered only for Edge's Bandana Dee costumes 120..127.
    let Some(i) = slot(boma) else { return; };
    if StopModule::is_stop(boma) { return; }
    let now = JumpState { object: (*boma).battle_object_id,
        count: WorkModule::get_int(boma, *FIGHTER_INSTANCE_WORK_ID_INT_JUMP_COUNT),
        status: StatusModule::status_kind(boma), frame: MotionModule::frame(boma) };
    let jumping = now.status == *FIGHTER_STATUS_KIND_JUMP_AERIAL || now.status == *FIGHTER_STATUS_KIND_FLY;
    let new_jump = JUMPS[i].map_or(false, |old| old.object == now.object
        && (now.count > old.count || now.status != old.status
            || (now.frame < 2.0 && old.frame > now.frame + 1.0)));
    JUMPS[i] = Some(now);
    if !jumping || !new_jump || StatusModule::situation_kind(boma) != *SITUATION_KIND_AIR { return; }
    let stick = ControlModule::get_stick_x(boma);
    let lr = PostureModule::lr(boma);
    if stick * lr < -0.3 {
        PostureModule::reverse_lr(boma);
        PostureModule::update_rot_y_lr(boma);
    }
    transition_log(&format!("Air jump object={} count={} status={} stick={} facing_before={} facing_after={}",
        now.object, now.count, now.status, stick, lr, PostureModule::lr(boma)));
}
unsafe fn settle_aerial_landing(boma: *mut BattleObjectModuleAccessor) {
    if !applies(boma) || MotionModule::motion_kind(boma) != smash::hash40("special_air_lw_end") { return; }
    // Original code switches to this landing animation and sets GROUND once,
    // but leaves its air ground-correction mode in place. Attach to the floor
    // for the existing recovery; its original status loop already exits to WAIT.
    // Never mark a fighter grounded without floor contact or an existing ground situation.
    let situation = StatusModule::situation_kind(boma);
    if situation != *SITUATION_KIND_GROUND
        && !GroundModule::is_touch(boma, *GROUND_TOUCH_FLAG_DOWN as u32) { return; }
    StatusModule::set_keep_situation_air(boma, false);
    GroundModule::correct(boma, app::GroundCorrectKind(*GROUND_CORRECT_KIND_GROUND));
    if situation != *SITUATION_KIND_GROUND {
        StatusModule::set_situation_kind(boma, app::SituationKind(*SITUATION_KIND_GROUND), true);
        transition_log(&format!("Aerial down-B floor contact corrected: object={} frame={}",
            (*boma).battle_object_id, MotionModule::frame(boma)));
    }
}
