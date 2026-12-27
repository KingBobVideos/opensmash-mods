use super::*;

// Enter the existing aerial swim from the ground, including its original status
// initialization, animations, effects and follow-up dive logic.
unsafe extern "C" fn pre(f:&mut L2CFighterCommon)->L2CValue{
 let b=f.module_accessor;
 if StatusModule::situation_kind(b)==*SITUATION_KIND_GROUND{
  let mut p=*PostureModule::pos(b);p.y+=2.0;PostureModule::set_pos(b,&p);
 }
 StatusModule::set_situation_kind(b,app::SituationKind(*SITUATION_KIND_AIR),true);
 f.global_table[0x16].assign(&L2CValue::I32(*SITUATION_KIND_AIR));
 StatusModule::init_settings(b,app::SituationKind(*SITUATION_KIND_AIR),*FIGHTER_KINETIC_TYPE_UNIQ,*GROUND_CORRECT_KIND_AIR as u32,app::GroundCliffCheckKind(*GROUND_CLIFF_CHECK_KIND_ALWAYS_BOTH_SIDES),true,*FIGHTER_STATUS_WORK_KEEP_FLAG_NONE_FLAG,*FIGHTER_STATUS_WORK_KEEP_FLAG_NONE_INT,*FIGHTER_STATUS_WORK_KEEP_FLAG_NONE_FLOAT,0);
 FighterStatusModuleImpl::set_fighter_status_data(b,true,*FIGHTER_TREADED_KIND_ENABLE,true,false,false,(*FIGHTER_LOG_MASK_FLAG_ATTACK_KIND_SPECIAL_S|*FIGHTER_LOG_MASK_FLAG_ACTION_CATEGORY_ATTACK|*FIGHTER_LOG_MASK_FLAG_ACTION_TRIGGER_ON) as u64,0,*FIGHTER_POWER_UP_ATTACK_BIT_SPECIAL_S as u32,0);
 0.into()
}
unsafe extern "C" fn tick(f:&mut L2CFighterCommon){
 let b=f.module_accessor;
 if !(120..128).contains(&WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_COLOR)){return;}
 // Only the spin preparation is faster. New motions restore their own rate.
 if MotionModule::motion_kind(b)==smash::hash40("special_air_f_end"){
  MotionModule::set_rate(b,1.6);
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
 Agent::new("dolly").set_costume((120..128).collect())
 .status(Pre,*FIGHTER_STATUS_KIND_SPECIAL_S,pre)
 .status(Pre,*FIGHTER_DOLLY_STATUS_KIND_SPECIAL_S_COMMAND,pre)
 .on_line(Main,tick)
 .game_acmd("game_specialairsfend2",dive,Priority::High)
 .game_acmd("game_specialairsfend2waluigi",dive,Priority::High).install();
}
