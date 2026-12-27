use super::*;
pub(super) const OWNER:i32=0x2fa;
pub(super) const TARGET:i32=0x2fb;
const FRAMES:u32=60;

static mut FLASH_TARGETS: [u32; 8] = [INVALID; 8];
static mut DIZZY_EFFECTS: [u32; 8] = [0; 8];
pub(super) unsafe fn clear_capture_visuals(i: usize) {
    let id = FLASH_TARGETS[i];
    FLASH_TARGETS[i] = INVALID;
    if let Some(target) = object(id) {
        ColorBlendModule::off_flash(target, false);
        ColorBlendModule::cancel_main_color(target, 0);
        if DIZZY_EFFECTS[i] != 0 { EffectModule::kill(target, DIZZY_EFFECTS[i], true, true); }
    }
    DIZZY_EFFECTS[i] = 0;
}
unsafe fn move_dizzy_stars(b: *mut BattleObjectModuleAccessor, i: usize) {
    let mut position = approach_target(b);
    position.y += 5.0;
    position.x -= PostureModule::lr(b) * 2.0;
    if DIZZY_EFFECTS[i] != 0 {EffectModule::set_pos(b,DIZZY_EFFECTS[i],&position);}
}
unsafe fn trans(b:*mut BattleObjectModuleAccessor)->Vector3f{
 let mut p=*PostureModule::pos(b);
 ModelModule::joint_global_position(b,Hash40::new("trans"),&mut p,true);
 if p.x.is_finite()&&p.y.is_finite()&&p.z.is_finite(){p}else{*PostureModule::pos(b)}
}
unsafe fn approach_target(b:*mut BattleObjectModuleAccessor)->Vector3f {
 let root=*PostureModule::pos(b);
 let fallback=Vector3f{x:root.x,y:root.y+5.0*PostureModule::scale(b),z:root.z};
 let mut head=Vector3f{x:f32::NAN,y:f32::NAN,z:f32::NAN};
 ModelModule::joint_global_position(b,Hash40::new("head"),&mut head,true);
 let at_root=(head.x-root.x).abs()<0.001 && (head.y-root.y).abs()<0.001 && (head.z-root.z).abs()<0.001;
 let zero=head.x==0.0 && head.y==0.0 && head.z==0.0;
 if head.x.is_finite() && head.y.is_finite() && head.z.is_finite() && !at_root && !zero{head}else{fallback}
}
unsafe fn protect(b:*mut BattleObjectModuleAccessor){
 AttackModule::clear_all(b);KineticModule::clear_speed_all(b);KineticModule::unable_energy_all(b);
 HitModule::set_whole(b,app::HitStatus(*HIT_STATUS_OFF),0);
 JostleModule::set_status(b,false);GroundModule::set_collidable(b,false);
 GroundModule::correct(b,app::GroundCorrectKind(*GROUND_CORRECT_KIND_NONE));
}
unsafe extern "C" fn owner_start(f:&mut L2CFighterCommon)->L2CValue{
 let b=f.module_accessor;
 if let Some(i)=session_for((*b).battle_object_id){
  SESSIONS[i].owner_ready=true;let s=SESSIONS[i];
  protect(b);VisibilityModule::set_whole(b,s.visible);EffectModule::set_whole(b,s.effects);
  MotionModule::change_motion(b,Hash40::new("cappy_capture"),0.0,1.0,false,15.0,false,false);
  log!(&format!("capture motion requested=cappy_capture active={:x}",MotionModule::motion_kind(b)));
 }
 f.sub_shift_status_main(L2CValue::Ptr(owner_tick as *const () as _))
}
unsafe extern "C" fn owner_tick(f:&mut L2CFighterCommon)->L2CValue{
 let b=f.module_accessor;
 let i=match session_for((*b).battle_object_id){Some(i)=>i,None=>return hidden_tick(f)};
 let s=SESSIONS[i];if !s.starting{return 0.into();}
 protect(b);
 if let Some(t)=object(s.target){
  let destination=approach_target(t);
  let frame=s.start_ticks.min(FRAMES) as f32;
  // Cover one quarter during the windup, then close the remaining gap.
  let u=if frame<=36.0 {0.25*frame/36.0} else {0.25+0.75*(frame-36.0)/24.0};
  let p=Vector3f{x:s.origin.x+(destination.x-s.origin.x)*u,y:s.origin.y+(destination.y-s.origin.y)*u,z:s.origin.z+(destination.z-s.origin.z)*u};
  PostureModule::set_pos(b,&p);
  let dx=destination.x-s.origin.x;if dx.abs()>0.01{PostureModule::set_lr(b,dx.signum());PostureModule::update_rot_y_lr(b);}
 }
 // Capture motion plays once, then holds its final pose until startup finishes.
 if MotionModule::is_end(b){MotionModule::set_rate(b,0.0);}
 0.into()
}
unsafe fn target_physics(b:*mut BattleObjectModuleAccessor){
 let ground=StatusModule::situation_kind(b)==*SITUATION_KIND_GROUND;
 let kinetic=if ground{*FIGHTER_KINETIC_TYPE_GROUND_STOP}else{*FIGHTER_KINETIC_TYPE_FALL};
 if KineticModule::get_kinetic_type(b)!=kinetic{KineticModule::change_kinetic(b,kinetic);}
 GroundModule::correct(b,app::GroundCorrectKind(if ground{*GROUND_CORRECT_KIND_GROUND}else{*GROUND_CORRECT_KIND_AIR}));
 KineticModule::unable_energy(b,*FIGHTER_KINETIC_ENERGY_ID_CONTROL);
 KineticModule::unable_energy(b,*FIGHTER_KINETIC_ENERGY_ID_MOTION);
 if !ground{
  let gravity=KineticModule::get_energy(b,*FIGHTER_KINETIC_ENERGY_ID_GRAVITY) as *mut app::FighterKineticEnergyGravity;
  if !gravity.is_null(){FighterKineticEnergyGravity::set_speed(gravity,-0.15);}
 }
}
unsafe extern "C" fn target_start(f:&mut L2CFighterCommon)->L2CValue{
 let b=f.module_accessor;
 if let Some(i)=session_for((*b).battle_object_id){
  SESSIONS[i].target_ready=true;
  AttackModule::clear_all(b);KineticModule::clear_speed_all(b);
  // Custom stun, not native shield-break: always exactly our startup timer,
  // no shield-break recovery, mash timer, or forced launch.
  target_physics(b);
  HitModule::set_whole(b,app::HitStatus(*HIT_STATUS_NORMAL),0);
  clear_capture_visuals(i);
  FLASH_TARGETS[i]=(*b).battle_object_id;
  let mut stars=approach_target(b);stars.y+=5.0;stars.x-=PostureModule::lr(b)*2.0;
  DIZZY_EFFECTS[i]=EffectModule::req(b,Hash40::new("sys_piyopiyo"),&stars,&Vector3f{x:0.0,y:0.0,z:0.0},1.0,0,-1,false,0) as u32;
  log!(&format!("capture visuals target={} dizzy_handle={}",(*b).battle_object_id,DIZZY_EFFECTS[i]));

  let stagger=Hash40::new("furafura_start_u");
  let motion=if MotionModule::is_anim_resource(b,stagger){stagger}else{Hash40::new("furafura")};
  MotionModule::change_motion(b,motion,0.0,1.0,false,25.0,false,false);

  let effect_position=approach_target(b);
  EffectModule::req(b,Hash40::new("sys_cliff_catch"),&effect_position,&Vector3f{x:0.0,y:0.0,z:0.0},2.5,0,-1,false,0);
  ControlModule::clear_command(b,true);ControlModule::reset_trigger(b);
 }
 f.sub_shift_status_main(L2CValue::Ptr(target_tick as *const () as _))
}
unsafe extern "C" fn target_tick(f:&mut L2CFighterCommon)->L2CValue{
 let b=f.module_accessor;let id=(*b).battle_object_id;
 let i=match session_for(id){Some(i)=>i,None=>{idle(b);return 0.into();}};
 let s=SESSIONS[i];if !s.starting{return 0.into();}
 let owner=match object(s.owner){Some(b)=>b,None=>{finish(i,INVALID,true,"startup owner removed");return 0.into();}};
 // Damage status/grab transitions cancel in target_end. Damage delta also
 // catches hits that do damage without forcing a different status.
 if DamageModule::damage(b,0)>s.start_damage+0.001{finish(i,INVALID,true,"startup hit");return 0.into();}
 if !s.owner_ready||!s.target_ready{return 0.into();}
 if StopModule::is_stop(b)||StopModule::is_stop(owner){return 0.into();}
 if StatusModule::is_changing(b){return 0.into();}
 target_physics(b);ControlModule::clear_command(b,true);
 move_dizzy_stars(b,i);
 if MotionModule::is_end(b){MotionModule::change_motion(b,Hash40::new("furafura"),0.0,1.0,false,0.0,false,false);}

 SESSIONS[i].start_ticks+=1;
 if SESSIONS[i].start_ticks>=FRAMES{
  // Set active phase BEFORE requesting either transition: their End handlers
  // must distinguish successful handoff from a damaging interruption.

  clear_capture_visuals(i);
  SESSIONS[i].starting=false;SESSIONS[i].ticks=0;SESSIONS[i].last=*PostureModule::pos(b);
  let p=trans(b);PostureModule::set_pos(owner,&p);
  ControlModule::clear_command(b,true);ControlModule::reset_trigger(b);
  KineticModule::clear_speed_all(b);idle(b);
  StatusModule::change_status_request_from_script(owner,HIDDEN,false);
  log!(&format!("startup complete owner={} target={} frames=60; possession timer begins",s.owner,id));
 }
 0.into()
}
unsafe extern "C" fn target_end(f:&mut L2CFighterCommon)->L2CValue{
 if let Some(i)=session_for((*f.module_accessor).battle_object_id){clear_capture_visuals(i);}
 let id=(*f.module_accessor).battle_object_id;
 if let Some(i)=session_for(id){if SESSIONS[i].starting{finish(i,id,true,"startup target interrupted");}}
 0.into()
}
unsafe extern "C" fn owner_end(f:&mut L2CFighterCommon)->L2CValue{
 let b=f.module_accessor;let id=(*b).battle_object_id;
 // finish/reset already handled cancellation or teardown; do not touch
 // engine modules again after the session is gone.
 if session_for(id).is_none(){return 0.into();}
 if let Some(i)=session_for(id){
  if !SESSIONS[i].starting&&StatusModule::status_kind_next(b)==HIDDEN{return 0.into();}
  // Startup is not possession yet: no linked KO before frame 60.
  if SESSIONS[i].starting{finish(i,id,true,"startup owner interrupted");}
  else{finish(i,id,false,"startup handoff interrupted");}
 }
  GroundModule::set_collidable(b,true);
  GroundModule::correct(b,app::GroundCorrectKind(if StatusModule::situation_kind(b)==*SITUATION_KIND_GROUND{*GROUND_CORRECT_KIND_GROUND}else{*GROUND_CORRECT_KIND_AIR}));
  HitModule::set_whole(b,app::HitStatus(*HIT_STATUS_NORMAL),0);JostleModule::set_status(b,true);
 0.into()
}
pub(super) fn install(){
 // Common statuses need both costume branches in this Smashline build.
 for costumes in [Vec::new(),(0..256).collect()]{
  Agent::new("fighter").set_costume(costumes)

   .status(Pre,TARGET,pre).status(Init,TARGET,empty).status(Main,TARGET,target_start)
   .status(Exec,TARGET,empty).status(End,TARGET,target_end).status(Exit,TARGET,empty).install();
 }
 Agent::new("mario").set_costume((40..48).collect())
  .status(Pre,OWNER,pre).status(Init,OWNER,empty).status(Main,OWNER,owner_start)
  .status(Exec,OWNER,empty).status(End,OWNER,owner_end).status(Exit,OWNER,empty).install();
}




pub(super) unsafe fn cleanup_orphaned_visuals(b: *mut BattleObjectModuleAccessor) {
    let id = (*b).battle_object_id;
    for i in 0..8 {
        if FLASH_TARGETS[i] == id
            && (StatusModule::status_kind(b) != TARGET || !SESSIONS[i].starting)
        {
            clear_capture_visuals(i);
        }
    }
}




