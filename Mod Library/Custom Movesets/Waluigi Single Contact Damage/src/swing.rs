use super::*;
#[derive(Clone,Copy)]
struct Swing { active:bool, guarantee:bool, hit:bool }
const EMPTY_SWING:Swing=Swing{active:false,guarantee:false,hit:false};
static mut SWINGS:[Swing;8]=[EMPTY_SWING;8];
pub unsafe fn reset(i:usize){SWINGS[i]=EMPTY_SWING;}
pub unsafe fn active(i:usize)->bool{SWINGS[i].active}
pub unsafe fn begin(f:&mut L2CFighterCommon,guarantee:bool){
 let b=f.module_accessor;let i=match index(b){Some(i)=>i,None=>return};
 SWINGS[i]=Swing{active:true,guarantee,hit:false};
 BALLS[i].detached=true; // Keep existing ball on swing exit.
 if BALLS[i].handle!=0{EffectModule::kill(b,BALLS[i].handle,true,true);BALLS[i].handle=0;}
 ball_weapon::prepare_swing(i,guarantee,MotionModule::frame(b));
 physics(b,StatusModule::situation_kind(b));
 MotionModule::change_motion(b,Hash40::new("waluigi_ball_swing"),0.0,1.0,false,0.0,false,false);
}
pub unsafe fn tick(f:&mut L2CFighterCommon)->L2CValue{
 let b=f.module_accessor;let i=match index(b){Some(i)=>i,None=>return 0.into()};
 let frame=MotionModule::frame(b);
 let situation=StatusModule::situation_kind(b);
 if situation!=BALLS[i].situation{physics(b,situation);}
 if !SWINGS[i].hit && frame>=8.0{
  SWINGS[i].hit=true;
  // Reuse the exact effect and placement used by installed Waluigi's forward smash.
  let mut args:Vec<L2CValue>=vec![Hash40::new("dolly_attack_arc6").into(),Hash40::new("dolly_attack_arc6").into(),Hash40::new("top").into(),2.0f32.into(),12.0f32.into(),11.0f32.into(),(-9.0f32).into(),(-46.0f32).into(),32.0f32.into(),0.8f32.into(),true.into(),(*EF_FLIP_YZ).into(),1.0f32.into()];
  f.clear_lua_stack();for a in args.iter_mut(){f.push_lua_stack(a);}app::sv_animcmd::EFFECT_FOLLOW_FLIP_ALPHA(f.lua_state_agent);f.clear_lua_stack();
  EffectModule::set_rate_last(b,1.2);EffectModule::set_rgb(b,EffectModule::get_last_handle(b) as u32,1.0,250.0/255.0,74.0/255.0);
  let mut contact=Vector3f{x:0.0,y:0.0,z:0.0};
  let offset=Vector3f{x:0.0,y:10.0,z:13.0};
  ModelModule::joint_global_position_with_offset(b,Hash40::new("top"),&offset,&mut contact,true);
  ball_weapon::strike(b,i,contact,SWINGS[i].guarantee);
 }
 if MotionModule::is_end(b){
  let next=if situation==*SITUATION_KIND_GROUND{*FIGHTER_STATUS_KIND_WAIT}else{*FIGHTER_STATUS_KIND_FALL};
  f.change_status(next.into(),false.into());return 1.into();
 }
 0.into()
}
