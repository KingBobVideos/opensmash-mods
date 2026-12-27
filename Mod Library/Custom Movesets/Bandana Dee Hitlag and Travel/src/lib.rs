use smash::app::{self, lua_bind::*, BattleObjectModuleAccessor};
use smash::lib::{lua_const::*, L2CAgent, L2CValue};
use std::io::Write;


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
    let boma = app::sv_system::battle_object_module_accessor(lua_state);
    if !applies(boma) { original!()(lua_state); return; }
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
    args[15] = (args[15].get_num() * 4.0).into(); // Hitlag, not hitstun.
    args[22] = REHIT_FRAMES.into();
    agent.clear_lua_stack();
    for value in args.iter_mut() { agent.push_lua_stack(value); }
    original!()(lua_state);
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
    record(boma, &format!("{} energy={:?} original=({:?},{:?}) scale=0.5", label, energy, a, b));
    agent.clear_lua_stack();
    agent.push_lua_stack(&mut energy);
    agent.push_lua_stack(&mut (a.get_num()*0.5).into());
    if has_b { agent.push_lua_stack(&mut (b.get_num()*0.5).into()); }
    true
}
#[skyline::hook(replace = app::sv_kinetic_energy::set_speed)]
unsafe fn kinetic_speed(lua_state: u64) {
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
    skyline::install_hooks!(attack, clear_all, clear, kinetic_speed, kinetic_accel);
}
