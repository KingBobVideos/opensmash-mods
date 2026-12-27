use smash::app::{self,lua_bind::*,BattleObjectModuleAccessor};
use smash::lib::{lua_const::*,L2CValue};
use smash::lua2cpp::{L2CFighterCommon,L2CAgentBase};
use smash::phx::{Hash40,Vector3f};
use smashline::*;
mod ball_weapon;
mod swing;
mod movement;
mod aim_guide;
mod side_special;
mod presentation;

const RELEASE:f32=15.0; // Blender 16
const CATCH:f32=82.0; // Blender 83
const HEIGHT:f32=25.0;
#[derive(Copy,Clone)]
struct Ball { handle:u32, born:f32, launched:bool, detached:bool, started_air:bool, offset:Vector3f, position:Vector3f, situation:i32 }
const EMPTY:Ball=Ball{handle:0,born:0.0,launched:false,detached:false,started_air:false,offset:Vector3f{x:0.0,y:0.0,z:0.0},position:Vector3f{x:0.0,y:0.0,z:0.0},situation:-1};
static mut BALLS:[Ball;8]=[EMPTY;8];
unsafe fn index(b:*mut BattleObjectModuleAccessor)->Option<usize>{
 let i=WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_ENTRY_ID);
 if (0..8).contains(&i){Some(i as usize)}else{None}
}
unsafe fn ours(b:*mut BattleObjectModuleAccessor)->bool{
 !b.is_null() && app::utility::get_category(&mut *b)==*BATTLE_OBJECT_CATEGORY_FIGHTER
 && app::utility::get_kind(&mut *b)==*FIGHTER_KIND_DOLLY
 && (120..128).contains(&WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_COLOR))
 && [Hash40::new("waluigi_ball_toss").hash,Hash40::new("waluigi_ball_toss_air").hash,Hash40::new("waluigi_ball_swing").hash].contains(&MotionModule::motion_kind(b))
}
unsafe fn cleanup(b:*mut BattleObjectModuleAccessor){
 aim_guide::clear(b);
 ball_weapon::retire_previous(b);
 if let Some(i)=index(b){if BALLS[i].handle!=0{EffectModule::kill(b,BALLS[i].handle,true,true);} BALLS[i]=EMPTY;ball_weapon::reset(i);}
}
unsafe fn physics(b:*mut BattleObjectModuleAccessor,s:i32){
 if s==*SITUATION_KIND_GROUND{
  GroundModule::correct(b,app::GroundCorrectKind(*GROUND_CORRECT_KIND_GROUND));
  KineticModule::change_kinetic(b,*FIGHTER_KINETIC_TYPE_GROUND_STOP);
 }else{
  GroundModule::correct(b,app::GroundCorrectKind(*GROUND_CORRECT_KIND_AIR));
  KineticModule::change_kinetic(b,*FIGHTER_KINETIC_TYPE_FALL);
  // Keep reduced vertical fall, with no horizontal control or carried momentum.
  KineticModule::unable_energy(b,*FIGHTER_KINETIC_ENERGY_ID_CONTROL);
  KineticModule::unable_energy(b,*FIGHTER_KINETIC_ENERGY_ID_MOTION);
  KineticModule::unable_energy(b,*FIGHTER_KINETIC_ENERGY_ID_STOP);
  let gravity=KineticModule::get_energy(b,*FIGHTER_KINETIC_ENERGY_ID_GRAVITY) as *mut app::FighterKineticEnergyGravity;
  if !gravity.is_null(){
   let accel=WorkModule::get_param_float(b,smash::hash40("air_accel_y"),0);
   let speed=WorkModule::get_param_float(b,smash::hash40("air_speed_y_stable"),0)*0.5;
   if accel>0.0 {FighterKineticEnergyGravity::set_accel(gravity,-accel*0.5);}
   if speed>0.0 {
    FighterKineticEnergyGravity::set_stable_speed(gravity,speed);
    FighterKineticEnergyGravity::set_limit_speed(gravity,speed);
   }
  }
 }
 if let Some(i)=index(b){BALLS[i].situation=s;}
}
unsafe extern "C" fn pre(f:&mut L2CFighterCommon)->L2CValue{
 StatusModule::init_settings(f.module_accessor,app::SituationKind(*SITUATION_KIND_NONE),*FIGHTER_KINETIC_TYPE_UNIQ,*GROUND_CORRECT_KIND_KEEP as u32,app::GroundCliffCheckKind(*GROUND_CLIFF_CHECK_KIND_NONE),true,*FIGHTER_STATUS_WORK_KEEP_FLAG_NONE_FLAG,*FIGHTER_STATUS_WORK_KEEP_FLAG_NONE_INT,*FIGHTER_STATUS_WORK_KEEP_FLAG_NONE_FLOAT,0);
 FighterStatusModuleImpl::set_fighter_status_data(f.module_accessor,false,*FIGHTER_TREADED_KIND_NO_REAC,false,false,false,(*FIGHTER_LOG_MASK_FLAG_ATTACK_KIND_SPECIAL_LW|*FIGHTER_LOG_MASK_FLAG_ACTION_CATEGORY_ATTACK|*FIGHTER_LOG_MASK_FLAG_ACTION_TRIGGER_ON) as u64,0,*FIGHTER_POWER_UP_ATTACK_BIT_SPECIAL_LW as u32,0);
 0.into()
}
unsafe extern "C" fn empty_status(_f:&mut L2CFighterCommon)->L2CValue{0.into()}
unsafe extern "C" fn empty_acmd(_f:&mut L2CAgentBase){}
unsafe extern "C" fn end(f:&mut L2CFighterCommon)->L2CValue{
 let b=f.module_accessor;
 presentation::clear_serve(b);
 aim_guide::clear(b);
 AttackModule::clear_all(b);
 let keep=index(b).map(|i|BALLS[i].detached).unwrap_or(false);
 if keep {
  if let Some(i)=index(b){if BALLS[i].handle!=0{EffectModule::kill(b,BALLS[i].handle,true,true);}BALLS[i]=EMPTY;}
 }else{cleanup(b);}
 if let Some(i)=index(b){swing::reset(i);}
 KineticModule::enable_energy(b,*FIGHTER_KINETIC_ENERGY_ID_CONTROL);
 KineticModule::enable_energy(b,*FIGHTER_KINETIC_ENERGY_ID_MOTION);
 KineticModule::enable_energy(b,*FIGHTER_KINETIC_ENERGY_ID_STOP);
 // Do not carry the toss's reduced gravity into other aerial states.
 let gravity=KineticModule::get_energy(b,*FIGHTER_KINETIC_ENERGY_ID_GRAVITY) as *mut app::FighterKineticEnergyGravity;
 if !gravity.is_null(){
  let accel=WorkModule::get_param_float(b,smash::hash40("air_accel_y"),0);
  let speed=WorkModule::get_param_float(b,smash::hash40("air_speed_y_stable"),0);
  if accel>0.0{FighterKineticEnergyGravity::set_accel(gravity,-accel);}
  if speed>0.0{FighterKineticEnergyGravity::set_stable_speed(gravity,speed);FighterKineticEnergyGravity::set_limit_speed(gravity,speed);}
 }
 0.into()
}
unsafe extern "C" fn start(f:&mut L2CFighterCommon)->L2CValue{
 let b=f.module_accessor;
 ColorBlendModule::off_flash(b,false);
 if let Some(i)=index(b){
  swing::reset(i);
 }
 cleanup(b);AttackModule::clear_all(b);
 if let Some(i)=index(b){ball_weapon::begin_serve(i);}
 if let Some(i)=index(b){BALLS[i].started_air=StatusModule::situation_kind(b)!=*SITUATION_KIND_GROUND;}
 physics(b,StatusModule::situation_kind(b));
 let toss_motion=if StatusModule::situation_kind(b)==*SITUATION_KIND_GROUND{"waluigi_ball_toss"}else{"waluigi_ball_toss_air"};
 MotionModule::change_motion(b,Hash40::new(toss_motion),0.0,1.0,false,0.0,false,false);
 presentation::serve_slope(f);
 f.sub_shift_status_main(L2CValue::Ptr(toss_loop as *const () as _))
}
unsafe extern "C" fn toss_loop(f:&mut L2CFighterCommon)->L2CValue{
 let b=f.module_accessor;
 if let Some(i)=index(b){
  if ball_weapon::serve_ball_lost(i) && !StopModule::is_stop(b){
   let next=if StatusModule::situation_kind(b)==*SITUATION_KIND_GROUND{*FIGHTER_STATUS_KIND_WAIT}else{*FIGHTER_STATUS_KIND_FALL};
   f.change_status(next.into(),false.into());return 1.into();
  }
 }
 if let Some(i)=index(b){if swing::active(i){return swing::tick(f);}}
 if MotionModule::is_end(b){
  let next=if StatusModule::situation_kind(b)==*SITUATION_KIND_GROUND{*FIGHTER_STATUS_KIND_WAIT}else{*FIGHTER_STATUS_KIND_FALL};
  f.change_status(next.into(),false.into());return 1.into();
 }
 let i=match index(b){Some(i)=>i,None=>return 0.into()};
 let situation=StatusModule::situation_kind(b);
 if situation!=BALLS[i].situation{
  physics(b,situation);
  presentation::serve_slope(f);
  if situation==*SITUATION_KIND_GROUND && MotionModule::motion_kind(b)==Hash40::new("waluigi_ball_toss_air").hash{
   MotionModule::change_motion_inherit_frame(b,Hash40::new("waluigi_ball_toss"),-1.0,1.0,6.0,false,false);
  }
 }
 let frame=MotionModule::frame(b);
 let mut hand=Vector3f{x:0.0,y:0.0,z:0.0};
 ModelModule::joint_global_position(b,Hash40::new("havel"),&mut hand,true);
 let root=*PostureModule::pos(b);
 if frame>=RELEASE && !BALLS[i].launched{
  BALLS[i].offset=Vector3f{x:hand.x-root.x,y:hand.y-root.y,z:hand.z-root.z};BALLS[i].launched=true;
 }
 let mut pos=hand;
 if frame>=RELEASE && frame<CATCH{
  let t=(frame-RELEASE)/(CATCH-RELEASE);let a=BALLS[i].offset;
  pos=Vector3f{x:(root.x+a.x)*(1.0-t)+hand.x*t,y:(root.y+a.y)*(1.0-t)+hand.y*t+4.0*HEIGHT*t*(1.0-t),z:(root.z+a.z)*(1.0-t)+hand.z*t};
 }
 BALLS[i].position=pos;
 let free=ball_weapon::independent(i);
 if !free && frame>=RELEASE && frame<CATCH && ball_weapon::active(i){aim_guide::update(b,i,pos);}else{aim_guide::clear(b);}
 // Spawn one independent weapon for this toss. The active hitbox stays on the weapon.
 if !free && frame<CATCH {
  ball_weapon::spawn_once(b,i);
 }
 if !free && frame>=CATCH {ball_weapon::catch(b,i);}
 if frame>=RELEASE && frame<CATCH && (ControlModule::check_button_trigger(b,*CONTROL_PAD_BUTTON_SPECIAL) || ControlModule::check_button_trigger(b,*CONTROL_PAD_BUTTON_ATTACK)) && !StopModule::is_stop(b){
  swing::begin(f,!free);return 0.into();
 }
 let stick=ControlModule::get_stick_x(b);
 if situation==*SITUATION_KIND_GROUND && frame>=RELEASE && frame<CATCH && stick.abs()>=0.6 && !StopModule::is_stop(b){
  if ball_weapon::detach(i,frame){
   BALLS[i].detached=true;
   let dodge=if stick*PostureModule::lr(b)>0.0{*FIGHTER_STATUS_KIND_ESCAPE_F}else{*FIGHTER_STATUS_KIND_ESCAPE_B};
   f.change_status(dodge.into(),true.into());return 1.into();
  }
 }
 if free{if BALLS[i].handle!=0{EffectModule::kill(b,BALLS[i].handle,true,true);BALLS[i].handle=0;}return 0.into();}
 0.into()
}
// The original Waluigi plugin offers an unconditional jump cancel during SPECIAL_LW.
// Block only those requests during our toss; damage/death transitions remain available.
#[skyline::hook(replace=StatusModule::change_status_request_from_script)]
unsafe fn prevent_old_jump(b:*mut BattleObjectModuleAccessor,status:i32,arg:bool)->u64{
 if ours(b) && (status==*FIGHTER_STATUS_KIND_JUMP_SQUAT || status==*FIGHTER_STATUS_KIND_JUMP_AERIAL){return 0;}
 original!()(b,status,arg)
}
// The tennis animations do not request fighter color flashes. Prevent legacy
// special effects from applying one while these custom motions are active.
#[skyline::hook(replace=app::sv_animcmd::FLASH)]
unsafe fn tennis_no_flash(lua_state:u64){
 let b=app::sv_system::battle_object_module_accessor(lua_state) as *mut BattleObjectModuleAccessor;
 if ours(b){
  ColorBlendModule::off_flash(b,false);
  let mut agent=smash::lib::L2CAgent::new(lua_state);agent.clear_lua_stack();
  return;
 }
 original!()(lua_state);
}
#[skyline::main(name="waluigi_ball_toss")]
pub fn main(){
 presentation::install();
 side_special::install();
 movement::install();
 ball_weapon::install();
 skyline::install_hooks!(prevent_old_jump,tennis_no_flash);
 Agent::new("dolly").set_costume((120..128).collect())
 .status(Pre,*FIGHTER_STATUS_KIND_SPECIAL_LW,pre)
 .status(Init,*FIGHTER_STATUS_KIND_SPECIAL_LW,empty_status)
 .status(Main,*FIGHTER_STATUS_KIND_SPECIAL_LW,start)
 .status(Exec,*FIGHTER_STATUS_KIND_SPECIAL_LW,empty_status)
 .status(End,*FIGHTER_STATUS_KIND_SPECIAL_LW,end)
 .status(Exit,*FIGHTER_STATUS_KIND_SPECIAL_LW,empty_status)
 .game_acmd("game_waluigiballtoss",empty_acmd,Priority::High).install();
}
