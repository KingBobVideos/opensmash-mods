use super::*;
use smash::lib::L2CAgent;

// Change the original velocity command, not its animation or per-frame timing.
#[skyline::hook(replace=app::sv_animcmd::SET_SPEED_EX)]
unsafe fn special_speed(lua_state:u64){
 let b=app::sv_system::battle_object_module_accessor(lua_state) as *mut BattleObjectModuleAccessor;
 if !b.is_null() && app::utility::get_category(&mut *b)==*BATTLE_OBJECT_CATEGORY_FIGHTER
 && app::utility::get_kind(&mut *b)==*FIGHTER_KIND_DOLLY
 && (120..128).contains(&WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_COLOR)) {
  let mut agent=L2CAgent::new(lua_state);
  let mut args:Vec<L2CValue>=(1..=3).map(|i|agent.pop_lua_stack(i)).collect();
  let y=args[1].get_f32();
  if args[2].get_i32()==*KINETIC_ENERGY_RESERVE_ATTRIBUTE_MAIN {
   if StatusModule::status_kind(b)==*FIGHTER_STATUS_KIND_SPECIAL_HI && (y-1.3).abs()<0.001 {
    // Target twice the previous ballistic rise: v_new = v_old * sqrt(2).
    // Native kinetics may affect the final height; verify in-game.
    args[1]=2.4819448f32.into();
   }else if MotionModule::motion_kind(b)==smash::hash40("special_air_f_end2") && (y+2.6).abs()<0.001 {
    args[1]=(-3.64f32).into();
   }
  }
  agent.clear_lua_stack();for arg in args.iter_mut(){agent.push_lua_stack(arg);}
 }
 original!()(lua_state);
}
// Original Waluigi sets ground/air rise multipliers to 0.58/0.692.
// Override only those parameters for Waluigi's extra costumes.
#[skyline::hook(replace=WorkModule::get_param_float)]
unsafe fn rise_param(b:*mut BattleObjectModuleAccessor,table:u64,key:u64)->f32{
 let value=original!()(b,table,key);
 if table==smash::hash40("param_special_hi") && !b.is_null()
 && app::utility::get_category(&mut *b)==*BATTLE_OBJECT_CATEGORY_FIGHTER
 && app::utility::get_kind(&mut *b)==*FIGHTER_KIND_DOLLY
 && (120..128).contains(&WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_COLOR)) {
  if key==smash::hash40("speed_y_mul"){return 1.16;}
  if key==smash::hash40("air_speed_y_mul"){return 1.384;}
 }
 value
}
pub fn install(){skyline::install_hooks!(special_speed,rise_param);}
