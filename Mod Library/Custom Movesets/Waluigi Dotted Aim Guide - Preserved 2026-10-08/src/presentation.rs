use super::*;

#[derive(Copy,Clone)]
struct ServeVisual { aura:u32, previous_y:f32, sampled:bool, peaked:bool, lift:f32 }
const EMPTY_VISUAL:ServeVisual=ServeVisual{aura:0,previous_y:0.0,sampled:false,peaked:false,lift:0.0};
static mut SERVE:[ServeVisual;8]=[EMPTY_VISUAL;8];
static mut TETRIS_LIFT:[f32;8]=[0.0;8];

pub unsafe fn serve_slope(f:&mut L2CFighterCommon){
 if StatusModule::situation_kind(f.module_accessor)!=*SITUATION_KIND_GROUND{return;}
 // Standard idle left/right foot slope correction.
 f.clear_lua_stack();
 f.push_lua_stack(&mut L2CValue::I32(*MA_MSC_CMD_SLOPE_SLOPE));
 f.push_lua_stack(&mut L2CValue::I32(*SLOPE_STATUS_LR));
 app::sv_module_access::slope(f.lua_state_agent);
 f.clear_lua_stack();
}
unsafe fn camera(b:*mut BattleObjectModuleAccessor,y:f32){
 CameraModule::set_camera_range_offset(b,&Vector3f{x:0.0,y,z:0.0},0);
}
pub unsafe fn clear_serve(b:*mut BattleObjectModuleAccessor){
 if let Some(i)=index(b){
  if SERVE[i].aura!=0{EffectModule::kill(b,SERVE[i].aura,true,true);}
  if SERVE[i].lift!=0.0{camera(b,0.0);}
  SERVE[i]=EMPTY_VISUAL;
 }
}
unsafe extern "C" fn serve_frame(f:&mut L2CFighterCommon){
 let b=f.module_accessor;let i=match index(b){Some(i)=>i,None=>return};
 let motion=MotionModule::motion_kind(b);
 let serving=ours(b) && (motion==smash::hash40("waluigi_ball_toss") || motion==smash::hash40("waluigi_ball_toss_air"));
 if !serving{clear_serve(b);return;}
 let frame=MotionModule::frame(b);
 let in_flight=frame>=RELEASE && frame<CATCH && ball_weapon::active(i) && !ball_weapon::independent(i);
 let target=if in_flight{((ControlModule::get_stick_y(b)-0.15)/0.85).clamp(0.0,1.0)*12.0}else{0.0};
 let state=&mut SERVE[i];
 state.lift+=(target-state.lift)*0.15;
 if state.lift.abs()<0.01{state.lift=0.0;}
 camera(b,state.lift);
 if !in_flight{
  if state.aura!=0{EffectModule::kill(b,state.aura,true,true);state.aura=0;}
  state.sampled=false;state.peaked=false;return;
 }
 if StopModule::is_stop(b){return;}
 let pos=BALLS[i].position;
 // Detect descent in the authored toss arc; use relative height so aerial falling
 // does not trigger the apex aura while the toss itself is still rising.
 let y=pos.y-PostureModule::pos_y(b);
 if state.sampled && frame>RELEASE+5.0 && y<state.previous_y-0.005{state.peaked=true;}
 state.previous_y=y;state.sampled=true;
 if state.peaked{
  if state.aura==0 || !EffectModule::is_exist_effect(b,state.aura){
   state.aura=EffectModule::req(b,Hash40::new("sys_aura_light"),&pos,&Vector3f{x:0.0,y:0.0,z:0.0},0.45,0,-1,false,0) as u32;
   if state.aura!=0{EffectModule::set_rgb(b,state.aura,0.7,1.0,0.25);}
  }
  if state.aura!=0{EffectModule::set_pos(b,state.aura,&pos);}
 }
}
unsafe extern "C" fn tetris_frame(f:&mut L2CFighterCommon){
 let b=f.module_accessor;let i=match index(b){Some(i)=>i,None=>return};
 let motion=MotionModule::motion_kind(b);
 let active=["special_n_start","special_n_loop","special_n_end","special_n_end_hi","special_n_end_lw","special_n_end_max","special_n_end_max_hi","special_n_end_max_lw","special_air_n_start","special_air_n_loop","special_air_n_end","special_air_n_end_hi","special_air_n_end_lw","special_air_n_end_max","special_air_n_end_max_hi","special_air_n_end_max_lw"].iter().any(|s|motion==smash::hash40(s));
 if !active && TETRIS_LIFT[i]==0.0{return;}
 let target=if active{18.0}else{0.0};
 TETRIS_LIFT[i]+=(target-TETRIS_LIFT[i])*0.15;
 if TETRIS_LIFT[i].abs()<0.01{TETRIS_LIFT[i]=0.0;}
 camera(b,TETRIS_LIFT[i]);
}
unsafe fn cuphead_smash(b:*mut BattleObjectModuleAccessor)->bool{
 !b.is_null() && app::utility::get_category(&mut *b)==*BATTLE_OBJECT_CATEGORY_FIGHTER
 && app::utility::get_kind(&mut *b)==*FIGHTER_KIND_BUDDY
 && (32..40).contains(&WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_COLOR))
 && ["attack_s4_s","attack_s4_hi","attack_s4_lw"].iter().any(|s|MotionModule::motion_kind(b)==smash::hash40(s))
}
#[skyline::hook(replace=SoundModule::play_se)]
unsafe fn quieter_smash(b:*mut BattleObjectModuleAccessor,sound:Hash40,a:bool,c:bool,d:bool,e:bool,t:app::enSEType)->u64{
 let handle=original!()(b,sound,a,c,d,e,t);
 if cuphead_smash(b){SoundModule::set_se_vol(b,handle as i32,0.5,0);}
 handle
}
unsafe fn quiet_acmd(lua_state:u64,status:bool)->bool{
 let b=app::sv_system::battle_object_module_accessor(lua_state);
 if !cuphead_smash(b){return false;}
 let mut agent=smash::lib::L2CAgent::new(lua_state);
 let sound=Hash40::new_raw(agent.pop_lua_stack(1).get_u64());
 agent.clear_lua_stack();
 let handle=SoundModule::play_se(b,sound,true,false,false,status,app::enSEType(0));
 SoundModule::set_se_vol(b,handle as i32,0.5,0);
 true
}
#[skyline::hook(replace=app::sv_animcmd::PLAY_SE)]
unsafe fn quiet_play_se(lua_state:u64){if !quiet_acmd(lua_state,false){original!()(lua_state);}}
#[skyline::hook(replace=app::sv_animcmd::PLAY_STATUS)]
unsafe fn quiet_play_status(lua_state:u64){if !quiet_acmd(lua_state,true){original!()(lua_state);}}
pub fn install(){
 skyline::install_hooks!(quieter_smash,quiet_play_se,quiet_play_status);
 Agent::new("dolly").set_costume((120..128).collect()).on_line(Main,serve_frame).install();
 Agent::new("marth").set_costume((20..28).collect()).on_line(Main,tetris_frame).install();
}
