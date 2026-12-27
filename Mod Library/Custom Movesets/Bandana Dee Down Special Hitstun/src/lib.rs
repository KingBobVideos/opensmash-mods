use smash::app::{self, lua_bind::*, BattleObjectModuleAccessor};
use smash::lib::lua_const::*;

const EXTRA_FRAMES: f32 = 5.0;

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
    original!()(lua_state);
    let boma = app::sv_system::battle_object_module_accessor(lua_state);
    if applies(boma) {
        for id in 0..8 {
            if AttackModule::is_attack(boma, id, false) {
                // Setter, not a per-frame increment. Subsequent explicit script
                // reaction settings pass through the hook below and retain their bonus.
                reaction(boma, id, 0.0, false);
            }
        }
    }
}

#[skyline::hook(replace = AttackModule::set_add_reaction_frame)]
unsafe fn reaction(boma: *mut BattleObjectModuleAccessor, id: i32, frames: f32, unk: bool) {
    original!()(boma, id, frames + if applies(boma) { EXTRA_FRAMES } else { 0.0 }, unk);
}

#[skyline::main(name = "bandana_hitstun")]
pub fn main() { skyline::install_hooks!(attack, reaction); }
