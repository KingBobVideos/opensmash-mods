use smash::app::{self, lua_bind::*, BattleObjectModuleAccessor};
use smash::lib::lua_const::*;
use smash::lua2cpp::L2CFighterCommon;
use smashline::*;

unsafe extern "C" fn crouch_down_special(fighter:&mut L2CFighterCommon){
    let b=fighter.module_accessor;
    let state=StatusModule::status_kind(b);
    if StatusModule::situation_kind(b)!=*SITUATION_KIND_GROUND || StopModule::is_stop(b)
        || ![*FIGHTER_STATUS_KIND_WAIT,*FIGHTER_STATUS_KIND_SQUAT,*FIGHTER_STATUS_KIND_SQUAT_WAIT,*FIGHTER_STATUS_KIND_SQUAT_RV].contains(&state){return;}
    // A held-down B press must reach the old neutral-special (dice), even if
    // the crouch/input-command path does not expose the remapped category bit.
    if ControlModule::get_stick_y(b)<=-0.5 && ControlModule::check_button_trigger(b,*CONTROL_PAD_BUTTON_SPECIAL){
        StatusModule::change_status_request_from_script(b,*FIGHTER_STATUS_KIND_SPECIAL_N,true);
    }
}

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
    Agent::new("dolly").set_costume((120..128).collect()).on_line(Main,crouch_down_special).install();
}
