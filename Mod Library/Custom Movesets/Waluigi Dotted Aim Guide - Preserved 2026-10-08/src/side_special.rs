use super::*;
static mut GROUND_SWIM:[bool;8]=[false;8];
static mut SWIM_HIT_PHASE:[u8;8]=[0;8];

unsafe fn backward_pre(f:&mut L2CFighterCommon,status:i32)->L2CValue{
 let b=f.module_accessor;
 if StatusModule::situation_kind(b)==*SITUATION_KIND_GROUND{
  // Route before Terry's backward-special main loop can take ownership.
  // Only turn when the requested stick direction is behind his facing.
  if ControlModule::get_stick_x(b)*PostureModule::lr(b)< -0.1{
   PostureModule::reverse_lr(b);PostureModule::update_rot_y_lr(b);
  }
  StatusModule::set_status_kind_interrupt(b,*FIGHTER_STATUS_KIND_SPECIAL_S);
  return 1.into();
 }
 // Terry has native Pre handlers for both backward-special statuses.
 smashline::original_status(Pre,f,status)(f)
}
unsafe extern "C" fn backward_normal_pre(f:&mut L2CFighterCommon)->L2CValue{
 backward_pre(f,*FIGHTER_DOLLY_STATUS_KIND_SPECIAL_B)
}
unsafe extern "C" fn backward_command_pre(f:&mut L2CFighterCommon)->L2CValue{
 backward_pre(f,*FIGHTER_DOLLY_STATUS_KIND_SPECIAL_B_COMMAND)
}

// Redirect at actual motion selection, after status initialization has run.
#[skyline::hook(replace=MotionModule::change_motion)]
unsafe fn swim_motion(b:*mut BattleObjectModuleAccessor,mut motion:Hash40,frame:f32,rate:f32,looped:bool,mut blend:f32,arg7:bool,arg8:bool)->u64{
 if !b.is_null() && app::utility::get_category(&mut *b)==*BATTLE_OBJECT_CATEGORY_FIGHTER
 && app::utility::get_kind(&mut *b)==*FIGHTER_KIND_DOLLY
 && (120..128).contains(&WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_COLOR))
 && (motion.hash==smash::hash40("special_f_start") || motion.hash==smash::hash40("special_b_start")) {
  if motion.hash==smash::hash40("special_b_start") && ControlModule::get_stick_x(b)*PostureModule::lr(b)< -0.1{
   PostureModule::reverse_lr(b);PostureModule::update_rot_y_lr(b);
  }
  if StatusModule::situation_kind(b)==*SITUATION_KIND_GROUND{
   let mut p=*PostureModule::pos(b);p.y+=2.0;PostureModule::set_pos(b,&p);
  }
  if let Some(i)=index(b){GROUND_SWIM[i]=true;SWIM_HIT_PHASE[i]=0;}
  StatusModule::set_situation_kind(b,app::SituationKind(*SITUATION_KIND_AIR),true);
  GroundModule::correct(b,app::GroundCorrectKind(*GROUND_CORRECT_KIND_AIR));
  KineticModule::change_kinetic(b,*FIGHTER_KINETIC_TYPE_MOTION_AIR);
  motion=Hash40::new("special_air_f_start");
 }
 if !b.is_null() && app::utility::get_category(&mut *b)==*BATTLE_OBJECT_CATEGORY_FIGHTER
 && app::utility::get_kind(&mut *b)==*FIGHTER_KIND_DOLLY
 && (120..128).contains(&WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_COLOR))
 && motion.hash==smash::hash40("special_air_f_start") {blend=6.0;}
 original!()(b,motion,frame,rate,looped,blend,arg7,arg8)
}
unsafe extern "C" fn tick(f:&mut L2CFighterCommon){
 let b=f.module_accessor;
 if !(120..128).contains(&WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_COLOR)){return;}
 let motion=MotionModule::motion_kind(b);
 if let Some(i)=index(b){
  if GROUND_SWIM[i] {
   if motion==smash::hash40("special_air_f_start") {
    if !StopModule::is_stop(b){
     if KineticModule::get_kinetic_type(b)!=*FIGHTER_KINETIC_TYPE_MOTION_AIR{
      KineticModule::change_kinetic(b,*FIGHTER_KINETIC_TYPE_MOTION_AIR);
     }
     KineticModule::unable_energy(b,*FIGHTER_KINETIC_ENERGY_ID_GRAVITY);
     GroundModule::correct(b,app::GroundCorrectKind(*GROUND_CORRECT_KIND_AIR));
     StatusModule::set_situation_kind(b,app::SituationKind(*SITUATION_KIND_AIR),true);
     let frame=MotionModule::frame(b);
     // Copy the aerial attack's two hitbox phases once each. The grounded
     // status can replace the ACMD scheduler after the motion redirect.
     if frame>=47.0 && SWIM_HIT_PHASE[i]<2{
      swim_hits(f,true);SWIM_HIT_PHASE[i]=2;
     }else if frame>=5.0 && SWIM_HIT_PHASE[i]==0{
      swim_hits(f,false);SWIM_HIT_PHASE[i]=1;
     }
     // Match the source aerial swim's timed velocity commands. Give the
     // grounded entry upward velocity immediately so it clears the floor.
     let (x,y)=if frame<20.0{(1.0f32,1.22f32)}else if frame<30.0{(1.2,0.0)}else if frame<40.0{(1.5,0.0)}else if frame<48.0{(1.9,0.0)}else if frame<55.0{(1.7,0.0)}else{(1.6,0.0)};
     let mut args=[L2CValue::F32(x),L2CValue::F32(y),L2CValue::I32(*KINETIC_ENERGY_RESERVE_ATTRIBUTE_MAIN)];
     f.clear_lua_stack();for a in args.iter_mut(){f.push_lua_stack(a);}app::sv_animcmd::SET_SPEED_EX(f.lua_state_agent);f.clear_lua_stack();
    }
   }else if motion!=smash::hash40("special_air_f_end") && motion!=smash::hash40("special_air_f_end2"){
    KineticModule::enable_energy(b,*FIGHTER_KINETIC_ENERGY_ID_GRAVITY);GROUND_SWIM[i]=false;
   }
  }
 }
 // Only the spin preparation is faster. New motions restore their own rate.
 if MotionModule::motion_kind(b)==smash::hash40("special_air_f_end"){
  MotionModule::set_rate(b,1.6);
 }
}
// Exact hitbox attributes from dolly_specialairsfstart in the original mod.
unsafe fn swim_hits(f:&mut L2CAgentBase,late:bool){
 for id in 0..2 {
  let mut a:[L2CValue;36]=std::array::from_fn(|_|L2CValue::new());
  a[0]=id.into();a[1]=0.into();a[2]=Hash40::new("throw").into();
  a[3]=(if late{4.0f32}else{6.8f32}).into();
  a[4]=(if late{91}else{61}).into();a[5]=(if late{125}else{105}).into();
  a[6]=0.into();a[7]=(if late{64+id}else{55}).into();a[8]=5.0f32.into();
  a[9]=0.0f32.into();a[10]=(if late && id==1{10.0f32}else{0.0f32}).into();
  a[11]=(if (late && id==0)||(!late && id==1){10.0f32}else{0.0f32}).into();
  a[15]=0.4f32.into();a[16]=1.0f32.into();a[17]=(*ATTACK_SETOFF_KIND_ON).into();a[18]=(*ATTACK_LR_CHECK_F).into();
  a[19]=false.into();a[20]=0.into();a[21]=0.0f32.into();a[22]=0.into();
  for j in 23..27{a[j]=false.into();}a[27]=true.into();
  a[28]=(*COLLISION_SITUATION_MASK_GA).into();a[29]=(*COLLISION_CATEGORY_MASK_ALL).into();a[30]=(*COLLISION_PART_MASK_ALL).into();a[31]=false.into();
  a[32]=Hash40::new(if late{"collision_attr_cutup"}else{"collision_attr_normal"}).into();
  a[33]=(*ATTACK_SOUND_LEVEL_S).into();a[34]=(*COLLISION_SOUND_ATTR_PUNCH).into();a[35]=(*ATTACK_REGION_ENERGY).into();
  f.clear_lua_stack();for x in a.iter_mut(){f.push_lua_stack(x);}app::sv_animcmd::ATTACK(f.lua_state_agent);f.clear_lua_stack();
 }
}
unsafe fn hit(f:&mut L2CAgentBase,id:i32,ground:bool){
 let mut a:[L2CValue;36]=std::array::from_fn(|_|L2CValue::new());
 a[0]=id.into();a[1]=0.into();a[2]=Hash40::new("head").into();a[3]=7.0f32.into();
 a[4]=(if ground{80}else{266}).into();a[5]=88.into();a[6]=0.into();a[7]=40.into();a[8]=7.0f32.into();
 for j in 9..12{a[j]=0.0f32.into();}
 a[15]=1.0f32.into();a[16]=1.0f32.into();a[17]=(*ATTACK_SETOFF_KIND_ON).into();a[18]=(*ATTACK_LR_CHECK_F).into();
 a[19]=false.into();a[20]=0.into();a[21]=0.0f32.into();a[22]=0.into();
 for j in 23..27{a[j]=false.into();}a[27]=true.into();
 a[28]=(if ground{*COLLISION_SITUATION_MASK_G}else{*COLLISION_SITUATION_MASK_A}).into();
 a[29]=(*COLLISION_CATEGORY_MASK_ALL).into();a[30]=(*COLLISION_PART_MASK_ALL).into();a[31]=false.into();
 a[32]=Hash40::new(if ground{"collision_attr_bury"}else{"collision_attr_normal"}).into();
 a[33]=(*ATTACK_SOUND_LEVEL_L).into();a[34]=(*COLLISION_SOUND_ATTR_PUNCH).into();a[35]=(*ATTACK_REGION_BODY).into();
 f.clear_lua_stack();for arg in a.iter_mut(){f.push_lua_stack(arg);}app::sv_animcmd::ATTACK(f.lua_state_agent);f.clear_lua_stack();
}
unsafe extern "C" fn dive(f:&mut L2CAgentBase){
 if app::sv_animcmd::is_excute(f.lua_state_agent){
  AttackModule::clear_all(f.module_accessor);
  WorkModule::on_flag(f.module_accessor,*FIGHTER_STATUS_SUPER_JUMP_PUNCH_FLAG_MOVE_TRANS);
 }
 app::sv_animcmd::frame(f.lua_state_agent,1.0);
 if app::sv_animcmd::is_excute(f.lua_state_agent){hit(f,0,true);hit(f,1,false);}
}
pub fn install(){
 skyline::install_hooks!(swim_motion);
 Agent::new("dolly").set_costume((120..128).collect())
 .status(Pre,*FIGHTER_DOLLY_STATUS_KIND_SPECIAL_B,backward_normal_pre)
 .status(Pre,*FIGHTER_DOLLY_STATUS_KIND_SPECIAL_B_COMMAND,backward_command_pre)
 .on_line(Main,tick)
 .game_acmd("game_specialairsfend2",dive,Priority::High)
 .game_acmd("game_specialairsfend2waluigi",dive,Priority::High).install();
}
