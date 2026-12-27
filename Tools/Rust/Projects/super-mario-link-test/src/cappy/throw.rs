use super::*;
static mut EFFECT_CUES: [u8; 8] = [0; 8];
pub(super) unsafe fn root_effect(b: *mut BattleObjectModuleAccessor, name: &str, offset: Vector3f, scale: f32) {
    let mut position = *PostureModule::pos(b);
    ModelModule::joint_global_position_with_offset(b, Hash40::new("top"), &offset, &mut position, true);
    let rotation = Vector3f { x: 0.0, y: 0.0, z: if name == "sys_dash_smoke" { 90.0 * PostureModule::lr(b) } else { 0.0 } };
    EffectModule::req(b, Hash40::new(name), &position, &rotation, scale, 0, -1, false, 0);
}
unsafe fn effects(b: *mut BattleObjectModuleAccessor, frame: f32) {
    if StopModule::is_stop(b) { return; }
    if let Some(i) = entry(b) {
        for (threshold, bit, name, offset, scale) in [
            (30.0, 1, "sys_smash_flash", Vector3f { x: 0.0, y: 9.0, z: 7.0 }, 0.7),
            (54.0, 2, "sys_dash_smoke", Vector3f { x: 0.0, y: 0.0, z: -4.0 }, 1.0),
            (60.0, 4, "sys_jump_smoke", Vector3f { x: 0.0, y: 0.0, z: 0.0 }, 1.0),
        ] {
            if frame >= threshold && EFFECT_CUES[i] & bit == 0 {
                EFFECT_CUES[i] |= bit;
                if bit != 4 || StatusModule::situation_kind(b) == *SITUATION_KIND_AIR {
                    root_effect(b, name, offset, scale);
                }
            }
        }
    }
}

static mut STARTUP_EYES: [bool; 8] = [false; 8];
unsafe fn clear_startup_eyes(b: *mut BattleObjectModuleAccessor) {
    if let Some(i) = entry(b) {
        if STARTUP_EYES[i] {
            ArticleModule::remove_exist(b, *FIGHTER_MARIO_GENERATE_ARTICLE_CAPPY,
                app::ArticleOperationTarget(*ARTICLE_OPE_TARGET_ALL));
            STARTUP_EYES[i] = false;
        }
    }
}
unsafe extern "C" fn pre(f:&mut L2CFighterCommon)->L2CValue{
 StatusModule::init_settings(f.module_accessor,app::SituationKind(*SITUATION_KIND_NONE),*FIGHTER_KINETIC_TYPE_UNIQ,*GROUND_CORRECT_KIND_KEEP as u32,app::GroundCliffCheckKind(*GROUND_CLIFF_CHECK_KIND_NONE),true,*FIGHTER_STATUS_WORK_KEEP_FLAG_NONE_FLAG,*FIGHTER_STATUS_WORK_KEEP_FLAG_NONE_INT,*FIGHTER_STATUS_WORK_KEEP_FLAG_NONE_FLOAT,0);
 FighterStatusModuleImpl::set_fighter_status_data(f.module_accessor,false,*FIGHTER_TREADED_KIND_NO_REAC,false,false,false,0,0,0,0);0.into()
}
unsafe extern "C" fn empty(_f:&mut L2CFighterCommon)->L2CValue{0.into()}
const THROW_RATE:f32=2.5;
const THROW_BLEND:f32=6.0;
const RELEASE_FRAME:f32=60.0;
unsafe fn throw_motion(b:*mut BattleObjectModuleAccessor)->Hash40{
 if StatusModule::situation_kind(b)==*SITUATION_KIND_GROUND{Hash40::new("special_n")}else{Hash40::new("special_air_n")}
}
unsafe fn throw_gravity(b:*mut BattleObjectModuleAccessor,multiplier:f32){
 let gravity=KineticModule::get_energy(b,*FIGHTER_KINETIC_ENERGY_ID_GRAVITY) as *mut app::FighterKineticEnergyGravity;
 if gravity.is_null(){return;}
 let acceleration=WorkModule::get_param_float(b,smash::hash40("air_accel_y"),0);
 let maximum=WorkModule::get_param_float(b,smash::hash40("air_speed_y_stable"),0)*multiplier;
 FighterKineticEnergyGravity::set_accel(gravity,-acceleration*multiplier);
 FighterKineticEnergyGravity::set_stable_speed(gravity,maximum);
 FighterKineticEnergyGravity::set_limit_speed(gravity,maximum);
}
static mut AIR_WINDUP: [bool; 8] = [false; 8];
static mut RELEASED: [bool; 8] = [false; 8];
pub(super) unsafe fn physics(b:*mut BattleObjectModuleAccessor,windup:bool,lua:u64){
 let i=match entry(b){Some(i)=>i,None=>return};
 let ground=StatusModule::situation_kind(b)==*SITUATION_KIND_GROUND;
 let kinetic=if ground{*FIGHTER_KINETIC_TYPE_GROUND_STOP}else{*FIGHTER_KINETIC_TYPE_FALL};
 let horizontal=KineticModule::get_sum_speed_x(b,*KINETIC_ENERGY_RESERVE_ATTRIBUTE_MAIN);
 let vertical=KineticModule::get_sum_speed_y(b,*KINETIC_ENERGY_RESERVE_ATTRIBUTE_MAIN);
 if KineticModule::get_kinetic_type(b)!=kinetic || (!windup && AIR_WINDUP[i]) {
  KineticModule::change_kinetic(b,kinetic);
 }
 if ground { AIR_WINDUP[i]=false; }
 else if windup {
  if !AIR_WINDUP[i] {
   let gravity=KineticModule::get_energy(b,*FIGHTER_KINETIC_ENERGY_ID_GRAVITY) as *mut app::FighterKineticEnergyGravity;
   if !gravity.is_null(){FighterKineticEnergyGravity::set_speed(gravity,vertical*0.5);}
   let mut agent=smash::lib::L2CAgent::new(lua);
   agent.clear_lua_stack();
   for mut value in [(*FIGHTER_KINETIC_ENERGY_ID_STOP).into(),(*ENERGY_STOP_RESET_TYPE_AIR).into(),0.0f32.into(),0.0f32.into(),0.0f32.into(),0.0f32.into(),0.0f32.into()] {agent.push_lua_stack(&mut value);}
   app::sv_kinetic_energy::reset_energy(lua);
   agent.clear_lua_stack();
   for mut value in [(*FIGHTER_KINETIC_ENERGY_ID_STOP).into(),(horizontal*0.8).into(),0.0f32.into()] {agent.push_lua_stack(&mut value);}
   app::sv_kinetic_energy::set_speed(lua);agent.clear_lua_stack();
   AIR_WINDUP[i]=true;
  }
  KineticModule::unable_energy(b,*FIGHTER_KINETIC_ENERGY_ID_CONTROL);
  KineticModule::unable_energy(b,*FIGHTER_KINETIC_ENERGY_ID_MOTION);
  KineticModule::enable_energy(b,*FIGHTER_KINETIC_ENERGY_ID_STOP);
  throw_gravity(b,0.5);
 } else {
  AIR_WINDUP[i]=false;
  throw_gravity(b,1.0);
 }
 GroundModule::correct(b,app::GroundCorrectKind(if ground{*GROUND_CORRECT_KIND_GROUND}else{*GROUND_CORRECT_KIND_AIR}));
}
unsafe extern "C" fn main(f:&mut L2CFighterCommon)->L2CValue{
 let b=f.module_accessor;if let Some(i)=entry(b){if let Some(k)=crate::wheel::trio(b,i){return trio::begin(f,i,k)}if crate::wheel::equipped(b,i){return jet::begin(f,i)}}AttackModule::clear_all(b);flight::begin(b);if let Some(i)=entry(b){AIR_WINDUP[i]=false;RELEASED[i]=false;EFFECT_CUES[i]=0;}physics(b,true,f.lua_state_agent);
 clear_startup_eyes(b);
 if let Some(i)=entry(b){
  if !ArticleModule::is_exist(b,*FIGHTER_MARIO_GENERATE_ARTICLE_CAPPY){
   ArticleModule::generate_article(b,*FIGHTER_MARIO_GENERATE_ARTICLE_CAPPY,false,-1);
   flight::startup_cap(b); STARTUP_EYES[i]=true;
  }
 }
 SoundModule::play_se(b,Hash40::new("se_mario_appeal_s01"),true,false,false,false,app::enSEType(0));
 SoundModule::play_sequence(b,Hash40::new("seq_mario_rnd_attack"),true,false);
 MotionModule::change_motion(b,throw_motion(b),0.0,THROW_RATE,false,THROW_BLEND,false,false);
 f.sub_shift_status_main(L2CValue::Ptr(step as *const () as _))
}
unsafe extern "C" fn step(f:&mut L2CFighterCommon)->L2CValue{
 let b=f.module_accessor;physics(b,MotionModule::frame(b)<RELEASE_FRAME,f.lua_state_agent);
 let motion=throw_motion(b);
 if MotionModule::motion_kind(b)!=motion.hash{
  MotionModule::change_motion_inherit_frame(b,motion,-1.0,MotionModule::rate(b),THROW_BLEND,false,false);
 }
 let frame=MotionModule::frame(b);
 effects(b,frame);
 if frame>=50.0{clear_startup_eyes(b);}
 if (50.0..60.0).contains(&frame){flight::windup_hair(b,true);}
 if !StopModule::is_stop(b)&&frame>=RELEASE_FRAME{
  throw_gravity(b,1.0);
  if let Some(i)=entry(b){if !RELEASED[i]{
   RELEASED[i]=true;
   MotionModule::set_rate(b,1.22);
   flight::launch(b,f.lua_state_agent);
   if StatusModule::situation_kind(b)==*SITUATION_KIND_AIR{
    let gravity=KineticModule::get_energy(b,*FIGHTER_KINETIC_ENERGY_ID_GRAVITY) as *mut app::FighterKineticEnergyGravity;
    if !gravity.is_null(){FighterKineticEnergyGravity::set_speed(gravity,0.6);}
   }
  }}
 }

 if MotionModule::is_end(b){idle(b);}
 0.into()
}
unsafe extern "C" fn end(f:&mut L2CFighterCommon)->L2CValue{let b=f.module_accessor;
 if let Some(i)=entry(b){if trio::acting(i){trio::finish(b,i);return 0.into()}if jet::pumping(i){jet::finish(b,i);return 0.into()}}let next=StatusModule::status_kind_next(b);
 let completed=MotionModule::is_end(b)||next==*FIGHTER_STATUS_KIND_WAIT||next==*FIGHTER_STATUS_KIND_FALL;
 if session_for((*b).battle_object_id).is_none() && !(completed && flight::free_flight(b)){flight::finish(b);}if let Some(i)=entry(f.module_accessor){if AIR_WINDUP[i]{KineticModule::change_kinetic(f.module_accessor,*FIGHTER_KINETIC_TYPE_FALL);}AIR_WINDUP[i]=false;RELEASED[i]=false;}throw_gravity(f.module_accessor,1.0);clear_startup_eyes(f.module_accessor);flight::windup_hair(f.module_accessor,false);MotionModule::set_rate(f.module_accessor,1.0);0.into()}
unsafe extern "C" fn no_script(_f:&mut smash::lua2cpp::L2CAgentBase){}
pub(super) fn install(){
 let mut agent=Agent::new("mario");
 agent.set_costume((40..48).collect());
 for name in ["specialn","specialairn"] {
   agent.game_acmd(&*format!("game_{}",name),no_script,Priority::High)
    .effect_acmd(&*format!("effect_{}",name),no_script,Priority::High)
    .sound_acmd(&*format!("sound_{}",name),no_script,Priority::High)
    .expression_acmd(&*format!("expression_{}",name),no_script,Priority::High);
 }
 let n=*FIGHTER_STATUS_KIND_SPECIAL_N;
 agent.status(Pre,n,pre).status(Init,n,empty).status(Main,n,main)
    .status(Exec,n,empty).status(End,n,end).status(Exit,n,empty).status(CheckAttack,n,flight::contact).install();
}


