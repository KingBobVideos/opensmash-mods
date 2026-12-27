use smash::app::{self, lua_bind::*, BattleObjectModuleAccessor};
use smash::lib::lua_const::*;

#[skyline::hook(replace = ControlModule::get_command_flag_cat)]
unsafe fn special_inputs(boma: *mut BattleObjectModuleAccessor, category: i32) -> i32 {
    let flags = original!()(boma, category);
    if category != 0 || boma.is_null()
        || app::utility::get_category(&mut *boma) != *BATTLE_OBJECT_CATEGORY_FIGHTER
        || app::utility::get_kind(&mut *boma) != *FIGHTER_KIND_DOLLY
        || !(120..128).contains(&WorkModule::get_int(boma, *FIGHTER_INSTANCE_WORK_ID_INT_COLOR)) {
        return flags;
    }
    let neutral = *FIGHTER_PAD_CMD_CAT1_FLAG_SPECIAL_N;
    let down = *FIGHTER_PAD_CMD_CAT1_FLAG_SPECIAL_LW;
    let mut swapped = flags & !(neutral | down);
    if flags & neutral != 0 { swapped |= down; }
    if flags & down != 0 { swapped |= neutral; }
    swapped
}

#[skyline::main(name = "waluigi_special_swap")]
pub fn main() {
    skyline::install_hooks!(special_inputs);
}
