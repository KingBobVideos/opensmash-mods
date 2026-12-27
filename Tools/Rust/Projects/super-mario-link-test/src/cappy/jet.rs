use super::*;
type B=*mut BattleObjectModuleAccessor;
const FULL:i32=80;
#[derive(Clone,Copy,PartialEq)]
enum Phase{Off,Start,Hold,Light,Heavy}
use Phase::*;
static mut PHASE:[Phase;8]=[Off;8];
// A native status change takes effect on the next tick. Keep the same
// boundary here without leaving SPECIAL_N.
static mut NEXT:[Phase;8]=[Off;8];
static mut CHARGE:[i32;8]=[0;8];
pub(crate) unsafe fn reset(i:usize){CHARGE[i]=0;}
pub(crate) unsafe fn pumping(i:usize)->bool{PHASE[i]!=Off}
unsafe fn pump(b:B)->Option<B>{
 let k=*FIGHTER_MARIO_GENERATE_ARTICLE_PUMP;
 if !ArticleModule::is_exist(b,k){return None}
 let a=ArticleModule::get_article(b,k);
 if a.is_null(){return None}
 let id=Article::get_battle_object_id(a) as u32;
 if !app::sv_battle_object::is_active(id){return None}
 let w=app::sv_battle_object::module_accessor(id);
 if w.is_null()||app::utility::get_kind(&mut *w)!=*WEAPON_KIND_MARIO_PUMP{return None}
 Some(w)
}
unsafe fn motion(b:B,p:Phase)->Hash40{
 let air=StatusModule::situation_kind(b)==*SITUATION_KIND_AIR;
 let suffix=match p{Start=>"start",Hold=>"hold",Light=>"light",_=>"heavy"};
 Hash40::new(&format!("{}{}",if air{"special_air_lw_"}else{"special_lw_"},suffix))
}
unsafe fn play(b:B,i:usize,p:Phase){
 PHASE[i]=p;
 // The original pump controls its own pitch from the stick. Preserve
 // vertical momentum through the windup and allow drift during spray.
 if StatusModule::situation_kind(b)==*SITUATION_KIND_AIR{
  let kind=if p==Start{*FIGHTER_KINETIC_TYPE_AIR_STOP}else{*FIGHTER_KINETIC_TYPE_FALL};
  if KineticModule::get_kinetic_type(b)!=kind {KineticModule::change_kinetic(b,kind);}
 }
 let k=*FIGHTER_MARIO_GENERATE_ARTICLE_PUMP;
 if p==Light||p==Heavy{
  WorkModule::set_int(b,CHARGE[i],*FIGHTER_MARIO_INSTANCE_WORK_ID_INT_SPECIAL_LW_CHARGE);
  if let Some(w)=pump(b){
   WorkModule::set_float(w,CHARGE[i] as f32/FULL as f32,*WEAPON_MARIO_PUMP_INSTANCE_WORK_ID_FLOAT_CHARGE);
   ArticleModule::change_status(b,k,*WEAPON_MARIO_PUMP_STATUS_KIND_SHOOT,app::ArticleOperationTarget(*ARTICLE_OPE_TARGET_ALL));
  }
  // Ground-stop friction and initial speed measured on stock Mario.
  let kick=-PostureModule::lr(b)*CHARGE[i] as f32*0.02;
  if StatusModule::situation_kind(b)==*SITUATION_KIND_GROUND{
   let stop=KineticModule::get_energy(b,*FIGHTER_KINETIC_ENERGY_ID_STOP) as *mut app::KineticEnergyNormal;
   if !stop.is_null(){
    KineticEnergyNormal::set_speed(stop,&Vector2f{x:kick,y:0.});
    KineticEnergyNormal::set_brake(stop,&Vector2f{x:if p==Heavy{0.204}else{0.102},y:0.});
   }
  }else{
   let limit=WorkModule::get_param_float(b,smash::hash40("air_speed_x_stable"),0);
   let vx=KineticModule::get_sum_speed_x(b,*KINETIC_ENERGY_RESERVE_ATTRIBUTE_MAIN);
   let impulse=(vx+kick).clamp(-limit,limit)-vx;
   KineticModule::add_speed(b,&Vector3f{x:impulse,y:0.,z:0.});
  }
  CHARGE[i]=0;
 }
 MotionModule::change_motion(b,motion(b,p),0.,1.,false,0.,false,false);
 ArticleModule::change_motion(b,k,Hash40::new(match p{Start=>"start",Hold=>"hold",Light=>"light",_=>"heavy"}),false,0.);
 skyline::println!("[jet] phase {} stored {} length {}",p as u8,CHARGE[i],MotionModule::end_frame(b));
}
pub(super) unsafe fn begin(f:&mut L2CFighterCommon,i:usize)->L2CValue{
 let b=f.module_accessor;
 AttackModule::clear_all(b);
 throw::physics(b,false,f.lua_state_agent);
 let k=*FIGHTER_MARIO_GENERATE_ARTICLE_PUMP;
 if pump(b).is_none(){ArticleModule::generate_article(b,k,false,-1);}
 if pump(b).is_none(){idle(b);return 0.into()}
 NEXT[i]=Off;
 play(b,i,Start);
 f.sub_shift_status_main(L2CValue::Ptr(step as *const () as _))
}
unsafe extern "C" fn step(f:&mut L2CFighterCommon)->L2CValue{
 let b=f.module_accessor;
 let Some(i)=entry(b) else{return 0.into()};
 if StopModule::is_stop(b){return 0.into()}
 if NEXT[i]!=Off{
  let next=NEXT[i];NEXT[i]=Off;
  play(b,i,next);
  return 0.into()
 }
 let p=PHASE[i];
 let m=motion(b,p);
 if MotionModule::motion_kind(b)!=m.hash{
  throw::physics(b,false,f.lua_state_agent);
  MotionModule::change_motion_inherit_frame(b,m,-1.,1.,3.,false,false);
 }
 if p==Hold||p==Start{
  let ground=StatusModule::situation_kind(b)==*SITUATION_KIND_GROUND;
  let jump=ControlModule::check_button_trigger(b,*CONTROL_PAD_BUTTON_JUMP);
  if p==Start{
   if MotionModule::is_end(b){
    let next=if CHARGE[i]>=FULL{Heavy}else{Hold};
    // Stock aerial release enters the shooting phase on the last
    // startup tick, before the next gravity update.
    if !ground && next==Heavy {play(b,i,next);}else{NEXT[i]=next;}
   }
  }else if jump && (ground||WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_JUMP_COUNT)<WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_JUMP_COUNT_MAX)){
   StatusModule::change_status_request_from_script(b,if ground{*FIGHTER_STATUS_KIND_JUMP_SQUAT}else{*FIGHTER_STATUS_KIND_JUMP_AERIAL},true);
  }else if ControlModule::check_button_trigger(b,*CONTROL_PAD_BUTTON_GUARD){
   if ground{StatusModule::change_status_request_from_script(b,*FIGHTER_STATUS_KIND_GUARD_ON,true);}else{idle(b);}
  }else{
   CHARGE[i]=(CHARGE[i]+1).min(FULL);
   if ControlModule::check_button_trigger(b,*CONTROL_PAD_BUTTON_SPECIAL){
    NEXT[i]=if CHARGE[i]>=FULL/2{Heavy}else{Light};
   }else if CHARGE[i]>=FULL{
    app::FighterUtil::flash_eye_info(b);
    idle(b);
   }else if MotionModule::is_end(b){play(b,i,Hold);}
  }
 }else if MotionModule::is_end(b){idle(b);}
 0.into()
}
pub(super) unsafe fn finish(b:B,i:usize){
 PHASE[i]=Off; NEXT[i]=Off;
 ArticleModule::remove_exist(b,*FIGHTER_MARIO_GENERATE_ARTICLE_PUMP,app::ArticleOperationTarget(*ARTICLE_OPE_TARGET_ALL));
 WorkModule::set_int(b,0,*FIGHTER_MARIO_INSTANCE_WORK_ID_INT_SPECIAL_LW_CHARGE);
 skyline::println!("[jet] exit stored {}",CHARGE[i]);
}
