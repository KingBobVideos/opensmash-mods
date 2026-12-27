use super::*;
pub const CONTACT_FRAME:f32=8.0; // Blender frame 9, normal-speed swing.
#[derive(Clone,Copy)]
struct Swing { active:bool, guarantee:bool, hit:bool, launch:(f32,f32) }
const EMPTY_SWING:Swing=Swing{active:false,guarantee:false,hit:false,launch:(0.0,0.0)};
static mut SWINGS:[Swing;8]=[EMPTY_SWING;8];
pub unsafe fn reset(i:usize){SWINGS[i]=EMPTY_SWING;}
pub unsafe fn active(i:usize)->bool{SWINGS[i].active}
pub unsafe fn begin(f:&mut L2CFighterCommon,guarantee:bool){
 let b=f.module_accessor;let i=match index(b){Some(i)=>i,None=>return};
 let launch=ball_weapon::launch_velocity(b); // Lock aim at the swing input.
 // Consume the buffered input used to enter the swing, as this is a motion
 // change within the same status rather than a new status entry.
 ControlModule::clear_command(b,true);
 aim_guide::clear(b);
 SWINGS[i]=Swing{active:true,guarantee,hit:false,launch};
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
 if !SWINGS[i].hit && frame>=CONTACT_FRAME{
  SWINGS[i].hit=true;
  racket_hitbox(f);
  // Reuse the exact effect and placement used by installed Waluigi's forward smash.
  let mut args:Vec<L2CValue>=vec![Hash40::new("dolly_attack_arc6").into(),Hash40::new("dolly_attack_arc6").into(),Hash40::new("top").into(),2.0f32.into(),12.0f32.into(),11.0f32.into(),(-9.0f32).into(),(-46.0f32).into(),32.0f32.into(),0.8f32.into(),true.into(),(*EF_FLIP_YZ).into(),1.0f32.into()];
  f.clear_lua_stack();for a in args.iter_mut(){f.push_lua_stack(a);}app::sv_animcmd::EFFECT_FOLLOW_FLIP_ALPHA(f.lua_state_agent);f.clear_lua_stack();
  EffectModule::set_rate_last(b,1.2);EffectModule::set_rgb(b,EffectModule::get_last_handle(b) as u32,1.0,250.0/255.0,74.0/255.0);
  let mut contact=Vector3f{x:0.0,y:0.0,z:0.0};
  let offset=Vector3f{x:0.0,y:10.0,z:13.0};
  ModelModule::joint_global_position_with_offset(b,Hash40::new("top"),&offset,&mut contact,true);
  ball_weapon::strike(b,i,contact,SWINGS[i].guarantee,SWINGS[i].launch);
 }
 if frame>=12.0{AttackModule::clear_all(b);}
 if MotionModule::is_end(b){
  let next=if situation==*SITUATION_KIND_GROUND{*FIGHTER_STATUS_KIND_WAIT}else{*FIGHTER_STATUS_KIND_FALL};
  f.change_status(next.into(),false.into());return 1.into();
 }
 0.into()
}

unsafe fn racket_hitbox(f:&mut L2CFighterCommon){
 let mut a:[L2CValue;36]=std::array::from_fn(|_|L2CValue::new());
 a[0]=0.into();a[1]=0.into();a[2]=Hash40::new("throw").into();a[3]=6.0f32.into();
 a[4]=45.into();a[5]=65.into();a[6]=0.into();a[7]=35.into();a[8]=4.5f32.into();
 for j in 9..12{a[j]=0.0f32.into();}
 a[15]=1.0f32.into();a[16]=1.0f32.into();a[17]=(*ATTACK_SETOFF_KIND_ON).into();a[18]=(*ATTACK_LR_CHECK_F).into();
 a[19]=false.into();a[20]=0.into();a[21]=0.0f32.into();a[22]=0.into();
 for j in 23..27{a[j]=false.into();}a[27]=true.into();
 a[28]=(*COLLISION_SITUATION_MASK_GA).into();a[29]=(*COLLISION_CATEGORY_MASK_ALL).into();a[30]=(*COLLISION_PART_MASK_ALL).into();a[31]=false.into();
 a[32]=Hash40::new("collision_attr_normal").into();a[33]=(*ATTACK_SOUND_LEVEL_M).into();a[34]=(*COLLISION_SOUND_ATTR_PUNCH).into();a[35]=(*ATTACK_REGION_OBJECT).into();
 f.clear_lua_stack();for arg in a.iter_mut(){f.push_lua_stack(arg);}app::sv_animcmd::ATTACK(f.lua_state_agent);f.clear_lua_stack();
}
