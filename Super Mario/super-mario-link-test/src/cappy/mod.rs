macro_rules! log { ($s:expr) => {{log($s)}}; }
mod startup;
mod mash;


mod throw; pub(crate) mod trio;
mod flight;
mod spring;
use smash::app::{self,lua_bind::*,BattleObjectModuleAccessor};
use smash::lib::{L2CValue,lua_const::*};
use smash::lua2cpp::L2CFighterCommon;
use smash::phx::{Hash40,Vector2f,Vector3f};
use smashline::*;
const HIDDEN:i32=0x2f9;
const INVALID:u32=0x50000000;
const DURATION:u32=600;
#[derive(Clone,Copy)]
struct Session{edge_facing:f32,edge_pending:bool,over_floor:bool,starting:bool,start_ticks:u32,owner_ready:bool,target_ready:bool,entry_wait:u32,start_damage:f32,owner:u32,target:u32,ticks:u32,origin:Vector3f,last:Vector3f,visible:bool,effects:bool}
const EMPTY:Session=Session{edge_facing:0.0,edge_pending:false,over_floor:false,starting:false,start_ticks:0,owner_ready:false,target_ready:false,entry_wait:0,start_damage:0.0,owner:INVALID,target:INVALID,ticks:0,origin:Vector3f{x:0.0,y:0.0,z:0.0},last:Vector3f{x:0.0,y:0.0,z:0.0},visible:true,effects:true};
static mut SESSIONS:[Session;8]=[EMPTY;8];
static mut PENDING:[u32;8]=[INVALID;8];
static mut PENDING_OWNER:[u32;8]=[INVALID;8];
static mut PENDING_AGE:[u32;8]=[0;8];
static mut LOG_COUNT:u32=0;
fn boot_log(message: &str) { skyline::println!("[Possession] {}", message); }
static mut EXIT_JUMP:[u32;8]=[INVALID;8];
static mut EDGE_DIRECTION:[f32;8]=[0.0;8];
static mut EXIT_KO:[u32;8]=[INVALID;8];
static mut EXIT_DAMAGE:[u32;8]=[INVALID;8];
unsafe fn open_drop_below(f:&mut L2CFighterCommon)->bool{
 let b=f.module_accessor;
 if StatusModule::situation_kind(b)!=*SITUATION_KIND_AIR{return false;}
 f.clear_lua_stack();
 let bounds=app::sv_camera_manager::dead_range(f.lua_state_agent);
 // Rect stores horizontal bounds first, then its two vertical bounds.
 let bottom=bounds.z.min(bounds.w);
 let p=*PostureModule::pos(b);let height=p.y-bottom;
 if !bottom.is_finite()||!height.is_finite()||height<=0.0{return false;}
 let from=Vector2f{x:p.x,y:p.y+0.5};
 let down=Vector2f{x:0.0,y:-(height+0.5)};
 GroundModule::ray_check(b,&from,&down,true)==0
}
unsafe fn taunt_pressed(b:*mut BattleObjectModuleAccessor)->bool{
 [*CONTROL_PAD_BUTTON_APPEAL_HI,*CONTROL_PAD_BUTTON_APPEAL_LW,*CONTROL_PAD_BUTTON_APPEAL_S_L,*CONTROL_PAD_BUTTON_APPEAL_S_R].iter().any(|&k|ControlModule::check_button_trigger(b,k))
}
unsafe fn taunt_release_allowed(b:*mut BattleObjectModuleAccessor)->bool{
 let status=StatusModule::status_kind(b);
 // Character-specific special followups share the status range above SPECIAL_N.
 if status>=*FIGHTER_STATUS_KIND_SPECIAL_N{return false;}
 if status>=*FIGHTER_STATUS_KIND_ATTACK&&status<=*FIGHTER_STATUS_KIND_THROW{return false;}
 if status>=*FIGHTER_STATUS_KIND_ITEM_SWING&&status<=*FIGHTER_STATUS_KIND_ITEM_SHOOT_LANDING{return false;}
 ![*FIGHTER_STATUS_KIND_CLIFF_ATTACK,*FIGHTER_STATUS_KIND_DOWN_STAND_ATTACK,*FIGHTER_STATUS_KIND_SLIP_STAND_ATTACK,*FIGHTER_STATUS_KIND_GLIDE_ATTACK,*FIGHTER_STATUS_KIND_LADDER_ATTACK,*FIGHTER_STATUS_KIND_ITEM_THROW,*FIGHTER_STATUS_KIND_ITEM_THROW_DASH,*FIGHTER_STATUS_KIND_ITEM_THROW_HEAVY,*FIGHTER_STATUS_KIND_FALL_SPECIAL,*FIGHTER_STATUS_KIND_LANDING_FALL_SPECIAL,*FIGHTER_STATUS_KIND_LANDING_ATTACK_AIR].contains(&status)
}
unsafe fn log(s:&str){
 if LOG_COUNT<150 {LOG_COUNT+=1;skyline::println!("[Cappy] {}",s);}
}
unsafe fn object(id:u32)->Option<*mut BattleObjectModuleAccessor>{
 if id==INVALID||!app::sv_battle_object::is_active(id){return None;}
 let b=app::sv_battle_object::module_accessor(id);
 if b.is_null()||app::utility::get_category(&mut *b)!=*BATTLE_OBJECT_CATEGORY_FIGHTER{return None;}Some(b)
}
unsafe fn entry(b:*mut BattleObjectModuleAccessor)->Option<usize>{let i=WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_ENTRY_ID);if (0..8).contains(&i){Some(i as usize)}else{None}}
unsafe fn ours(b:*mut BattleObjectModuleAccessor)->bool{app::utility::get_kind(&mut *b)==*FIGHTER_KIND_MARIO&&(40..48).contains(&WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_COLOR))}
unsafe fn unavailable(s:i32)->bool{[*FIGHTER_STATUS_KIND_DEAD,*FIGHTER_STATUS_KIND_REBIRTH,*FIGHTER_STATUS_KIND_ENTRY,*FIGHTER_STATUS_KIND_WIN,*FIGHTER_STATUS_KIND_LOSE].contains(&s)}
// Rebirth protection outlives the platform status. Use the engine's
// current protection, including global timers, without guessing a duration.
unsafe fn capture_protected(t:*mut BattleObjectModuleAccessor)->bool{
 unavailable(StatusModule::status_kind(t)) ||
 HitModule::get_whole(t,0)!=*HIT_STATUS_NORMAL ||
 HitModule::get_total_status(t,0) as i32!=*HIT_STATUS_NORMAL
}
// Reserve both participants from contact through hitstop. A second
// throw cannot attach until the reservation or session ends.
unsafe fn capture_busy(id:u32)->bool{
 id==INVALID || session_for(id).is_some() ||
 (0..8).any(|i|PENDING[i]!=INVALID && (PENDING[i]==id || PENDING_OWNER[i]==id))
}
unsafe fn session_for(id:u32)->Option<usize>{if id==INVALID{return None;}(0..8).find(|&i|SESSIONS[i].owner!=INVALID&&(SESSIONS[i].owner==id||SESSIONS[i].target==id))}
unsafe fn idle(b:*mut BattleObjectModuleAccessor){let s=if StatusModule::situation_kind(b)==*SITUATION_KIND_GROUND{*FIGHTER_STATUS_KIND_WAIT}else{*FIGHTER_STATUS_KIND_FALL};StatusModule::change_status_request_from_script(b,s,false);}
unsafe fn finish(i:usize,interrupted:u32,fallen:bool,why:&str){
 startup::clear_capture_visuals(i);
 let s=SESSIONS[i];if s.owner==INVALID{return;}SESSIONS[i]=EMPTY;
 let edge=why=="crossed ledge";
 let direction=s.edge_facing;
 EDGE_DIRECTION[i]=direction;
 let jump_out=!s.starting&&!fallen&&(why=="10 seconds full control"||why=="taunt release"||edge);
 let damage_out=!s.starting&&!fallen&&why=="mashed out";
 EXIT_KO[i]=INVALID;EXIT_JUMP[i]=INVALID;EXIT_DAMAGE[i]=INVALID;
 mash::clear(i);
 if let Some(b)=object(s.owner){
  flight::dismiss(b);
  VisibilityModule::set_whole(b,s.visible);EffectModule::set_whole(b,s.effects);JostleModule::set_status(b,true);GroundModule::set_collidable(b,true);
  if !unavailable(StatusModule::status_kind(b)){
   HitModule::set_whole(b,app::HitStatus(*HIT_STATUS_NORMAL),0);
   if s.owner!=interrupted{
    let mut p=if fallen{s.origin}else{s.last};
    if jump_out||damage_out {
     if let Some(t)=object(s.target){
      let root=*PostureModule::pos(t);let mut head=root;
      ModelModule::joint_global_position(t,Hash40::new("head"),&mut head,true);
      p=Vector3f{x:root.x,y:if head.y.is_finite(){head.y+2.0}else{root.y+15.0},z:root.z};

     }else{p.y+=15.0;}
    }else if !fallen {
     // Try each side; do not place Mario through a nearby wall.
     for offset in [7.0f32,-7.0]{
      let from=Vector2f{x:p.x,y:p.y+3.0};let ray=Vector2f{x:offset,y:0.0};
      if GroundModule::ray_check(b,&from,&ray,true)==0{p.x+=offset;break;}
     }
    }
    if !jump_out&&!damage_out{p.y+=0.5;}PostureModule::set_pos(b,&p);KineticModule::clear_speed_all(b);
    // Let normal fall/landing resolve the exact floor at the destination.
    StatusModule::set_situation_kind(b,app::SituationKind(*SITUATION_KIND_AIR),true);
    GroundModule::correct(b,app::GroundCorrectKind(*GROUND_CORRECT_KIND_AIR));
    KineticModule::change_kinetic(b,*FIGHTER_KINETIC_TYPE_FALL);
    ControlModule::clear_command(b,true);ControlModule::reset_trigger(b);
    if jump_out{
     if edge{PostureModule::set_lr(b,direction);PostureModule::update_rot_y_lr(b);}
     EXIT_JUMP[i]=s.owner;
     // Use the normal first-jump status, not JUMP_AERIAL or a visual-only motion.
     WorkModule::set_int(b,0,*FIGHTER_INSTANCE_WORK_ID_INT_JUMP_COUNT);
     WorkModule::off_flag(b,*FIGHTER_STATUS_WORK_ID_FLAG_RESERVE_JUMP_MINI);
     WorkModule::off_flag(b,*FIGHTER_INSTANCE_WORK_ID_FLAG_RESERVE_JUMP_MINI_ATTACK);
     StatusModule::change_status_request_from_script(b,*FIGHTER_STATUS_KIND_JUMP,false);
    }else if damage_out{
     EXIT_DAMAGE[i]=s.owner;
     StatusModule::change_status_request_from_script(b,*FIGHTER_STATUS_KIND_DAMAGE_FALL,false);
    }else{idle(b);}
   }
  }
 }
 if let Some(b)=object(s.target){

  if why!="taunt release"{ControlModule::clear_command(b,true);ControlModule::reset_trigger(b);}
  // Never replace damage/grab/death when startup was interrupted.
  if s.starting&&s.target!=interrupted&&StatusModule::status_kind(b)==startup::TARGET{idle(b);}
 }
 log!(&format!("end owner={} target={} ticks={} reason={}",s.owner,s.target,s.ticks,why));
}
static mut INPUT_READY:bool=false;
static mut ROUTE_LOGGED:[bool;8]=[false;8];
// 13.0.5: ControlModule+0x20 is its own input history; +0x118 is the
// input source. Only substitute the source argument, never either object's
// pointer or history. Native target command buffering and moves remain intact.
unsafe fn control(b:*mut BattleObjectModuleAccessor)->*mut u8{
 if b.is_null(){return std::ptr::null_mut();}
 *((b as *const u8).add(0x48) as *const *mut u8)
}
unsafe fn input_provider(b:*mut BattleObjectModuleAccessor)->*mut u8{
 let c=control(b);if c.is_null(){return std::ptr::null_mut();}
 *(c.add(0x118) as *const *mut u8)
}
#[skyline::hook(offset=0x3f9140)]
unsafe fn route_input(state:*mut u8,source:*mut u8){
 for i in 0..8{
  let s=SESSIONS[i];if s.owner==INVALID||s.starting{continue;}
  if let (Some(t),Some(o))=(object(s.target),object(s.owner)){
   let c=control(t);
   if !c.is_null()&&state==c.add(0x20){
    let replacement=input_provider(o);
    if !replacement.is_null(){
     if !ROUTE_LOGGED[i]{ROUTE_LOGGED[i]=true;log!(&format!("native input routed owner={} target={}",s.owner,s.target));}
     // Read the victim's real provider before substituting Mario's input.
     mash::sample(i,source);
     call_original!(state,replacement);
     return;
    }
   }
  }
 }
 call_original!(state,source)
}
unsafe fn linked_ko(i:usize,dying:u32){
 let s=SESSIONS[i];if s.owner==INVALID{return;}
 // Clear the session first; the resulting status End callback must not
 // recursively restore Mario or request another KO.
 finish(i,s.owner,true,"linked KO");
 for id in [s.owner,s.target]{
  if id==dying{continue;}
  if let Some(b)=object(id){
   if !unavailable(StatusModule::status_kind(b)){
    // Hidden Mario normally falls when the session disappears. Let his own
    // status callback request death instead, so fall cannot replace the KO.
    if id==s.owner && StatusModule::status_kind(b)==HIDDEN{
     EXIT_KO[i]=id;
    }else{
     StatusModule::change_status_request_from_script(b,*FIGHTER_STATUS_KIND_DEAD,true);
    }
   }
  }
 }
}

static mut SEEN:[u32;8]=[INVALID;8];
static mut LAST_SIDE:[bool;8]=[false;8];
// Only touch a live target in its own frame callback, including after reset.
static mut DEDEDE_MASK_OWNER:[u32;8]=[INVALID;8];
unsafe fn dedede_mask_tick(b:*mut BattleObjectModuleAccessor,id:u32){
 if app::utility::get_kind(&mut *b)!=*FIGHTER_KIND_DEDEDE{return;}
 let i=match entry(b){Some(i)=>i,None=>return};
 let active=session_for(id).map(|j|SESSIONS[j].target==id).unwrap_or(false)
  &&(0..8).contains(&WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_COLOR));
 if !active&&DEDEDE_MASK_OWNER[i]!=id{return;}
 // The model assigns four submeshes the same visibility name. Release the
 // override to NONE on exit so normal animation visibility resumes.
 for name in ["alp_highShape","alp_highshape"]{
  VisibilityModule::set_mesh_visibility(b,Hash40::new(name),if active{*MESH_VISIBILITY_FALSE}else{*MESH_VISIBILITY_NONE},true);
 }
 DEDEDE_MASK_OWNER[i]=if active{id}else{INVALID};
}
static mut BOWSER_HAIR_OWNER:[u32;8]=[INVALID;8];
unsafe fn bowser_hair_tick(b:*mut BattleObjectModuleAccessor,id:u32){
 if app::utility::get_kind(&mut *b)!=*FIGHTER_KIND_KOOPA{return;}
 let slot=match entry(b){Some(slot)=>slot,None=>return};
 let possessed=session_for(id).map(|j|SESSIONS[j].target==id).unwrap_or(false)
  &&(0..8).contains(&WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_COLOR));
 if !possessed&&BOWSER_HAIR_OWNER[slot]!=id{return;}
 let size=if possessed{0.01}else{1.0};
 let scale=Vector3f{x:size,y:size,z:size};
 ModelModule::set_joint_scale(b,Hash40::new("hair"),&scale);
 // The separate mane also contains Head-weighted vertices. Let the native
 // visibility system resume control as soon as the possession ends.
 for name in ["koopa_HairA_VIS_O_OBJShape", "koopa_haira_vis_o_objshape"] {
  let mesh=Hash40::new(name);
  let visibility=if possessed { *MESH_VISIBILITY_FALSE } else { *MESH_VISIBILITY_NONE };
  VisibilityModule::set_mesh_visibility(b,mesh,visibility,true);
  ModelModule::set_mesh_visibility(b,mesh,!possessed);
 }
 BOWSER_HAIR_OWNER[slot]=if possessed{id}else{INVALID};
}
static mut ISABELLE_HAIR_OWNER:[u32;8]=[INVALID;8];
unsafe fn isabelle_hair_tick(b:*mut BattleObjectModuleAccessor,id:u32){
 if app::utility::get_kind(&mut *b)!=*FIGHTER_KIND_SHIZUE{return;}
 let slot=match entry(b){Some(slot)=>slot,None=>return};
 let active=session_for(id).map(|j|SESSIONS[j].target==id).unwrap_or(false)
  &&(0..8).contains(&WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_COLOR));
 if !active&&ISABELLE_HAIR_OWNER[slot]!=id{return;}
 let size=if active{0.01}else{1.0};
 ModelModule::set_joint_scale(b,Hash40::new("hairc1"),&Vector3f{x:size,y:size,z:size});
 ISABELLE_HAIR_OWNER[slot]=if active{id}else{INVALID};
}
static mut ADDED_MESH_OWNER:[u32;8]=[INVALID;8];
unsafe fn added_mesh_tick(b:*mut BattleObjectModuleAccessor,id:u32){
 let kind=app::utility::get_kind(&mut *b);
 let color=WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_COLOR);
 let name=if kind==*FIGHTER_KIND_EDGE&&(120..128).contains(&color){"Cappy_Dee_Hide"}
 else if kind==*FIGHTER_KIND_DOLLY&&(120..128).contains(&color){"Cappy_Waluigi_Hide"}else{return;};
 let i=match entry(b){Some(i)=>i,None=>return};
 let active=session_for(id).map(|j|SESSIONS[j].target==id).unwrap_or(false)||PENDING.iter().any(|&t|t==id);
 if !active&&ADDED_MESH_OWNER[i]!=id{return;}
 for mesh in [Hash40::new(name),Hash40::new(&name.to_lowercase())]{
  VisibilityModule::set_mesh_visibility(b,mesh,if active{*MESH_VISIBILITY_FALSE}else{*MESH_VISIBILITY_NONE},true);
  ModelModule::set_mesh_visibility(b,mesh,!active);
 }
 ADDED_MESH_OWNER[i]=if active{id}else{INVALID};
}
unsafe fn capture_accessories(b:*mut BattleObjectModuleAccessor,id:u32){
 added_mesh_tick(b,id);
 dedede_mask_tick(b,id);
 bowser_hair_tick(b,id);
 isabelle_hair_tick(b,id);
}
// Use Mario's throw attack against the captured fighter once control is restored.
static mut EDGE_TARGET:[u32;8]=[INVALID;8];
unsafe fn apply_edge_throw(f:&mut L2CFighterCommon,target:u32,direction:f32){
 let victim=match object(target){Some(t) if !unavailable(StatusModule::status_kind(t))=>t,_=>return};
 let b=f.module_accessor;
 PostureModule::set_lr(b,direction);PostureModule::update_rot_y_lr(b);
 let kind=*FIGHTER_ATTACK_ABSOLUTE_KIND_THROW;
 let mut args:[L2CValue;16]=[kind.into(),0.into(),8.0f32.into(),60.into(),35.into(),0.into(),85.into(),
  0.0f32.into(),1.0f32.into(),(*ATTACK_LR_CHECK_F).into(),0.0f32.into(),true.into(),
  Hash40::new("collision_attr_normal").into(),(*ATTACK_SOUND_LEVEL_S).into(),(*COLLISION_SOUND_ATTR_NONE).into(),(*ATTACK_REGION_THROW).into()];
 f.clear_lua_stack();for arg in &mut args{f.push_lua_stack(arg);}
 app::sv_animcmd::ATTACK_ABS(f.lua_state_agent);f.clear_lua_stack();
 let point=*PostureModule::pos(victim);
 let before=DamageModule::damage(victim,0);
 let result=AttackModule::hit_absolute(b,kind,target,&point,0,0);
 log!(&format!("native edge throw target={} facing={} result={} damage {} -> {}",target,direction,result,before,DamageModule::damage(victim,0)));
}
unsafe extern "C" fn monitor(f:&mut L2CFighterCommon){
 startup::cleanup_orphaned_visuals(f.module_accessor);
 let b=f.module_accessor;let id=(*b).battle_object_id;

 capture_accessories(b,id);
 spring::tick(b);
 flight::spring_contact(b);

 
 
 if ours(b){
  if let Some(i)=entry(b){if EXIT_KO[i]==id && StatusModule::status_kind(b)!=HIDDEN{EXIT_KO[i]=INVALID;}}
  if let Some(i)=entry(b){if EXIT_DAMAGE[i]==id&&StatusModule::status_kind(b)!=HIDDEN{
   log!(&format!("damage exit reached status={} motion={:x}",StatusModule::status_kind(b),MotionModule::motion_kind(b)));
   EXIT_DAMAGE[i]=INVALID;
  }}
  if let Some(i)=entry(b){if EXIT_JUMP[i]==id&&StatusModule::status_kind(b)!=HIDDEN{
   if StatusModule::status_kind(b)==*FIGHTER_STATUS_KIND_JUMP{
    // Leave the native JUMP initialization untouched. Adjust only this exit's
    // upward velocity after it has entered JUMP, using Mario's height ratio.
    if EDGE_DIRECTION[i]!=0.0{
     apply_edge_throw(f,EDGE_TARGET[i],EDGE_DIRECTION[i]);
     MotionModule::change_motion(b,Hash40::new("jump_b"),0.0,1.0,false,0.0,false,false);
     // Set world-space drift once, after JUMP has initialized its energies.
     KineticModule::clear_speed_all(b);
     let mut drift:[L2CValue;3]=[(*FIGHTER_KINETIC_ENERGY_ID_CONTROL).into(),(-0.7*EDGE_DIRECTION[i]).into(),0.0f32.into()];
     f.clear_lua_stack();for value in &mut drift{f.push_lua_stack(value);}
     app::sv_kinetic_energy::set_speed(f.lua_state_agent);f.clear_lua_stack();
     let gravity=KineticModule::get_energy(b,*FIGHTER_KINETIC_ENERGY_ID_GRAVITY) as *mut app::FighterKineticEnergyGravity;
     if !gravity.is_null(){FighterKineticEnergyGravity::set_speed(gravity,2.2);}
    }else{
    let full=WorkModule::get_param_float(b,Hash40::new("jump_y").hash,0);
    let mini=WorkModule::get_param_float(b,Hash40::new("mini_jump_y").hash,0);
    let ratio=if full>0.0&&mini>0.0&&mini<full{(mini/full).sqrt()}else{0.70710677};
    let vy=KineticModule::get_sum_speed_y(b,*KINETIC_ENERGY_RESERVE_ATTRIBUTE_MAIN);
    if vy.is_finite()&&vy>0.0{KineticModule::add_speed(b,&Vector3f{x:0.0,y:vy*(ratio-1.0),z:0.0});}
    log!(&format!("exit hop velocity={} ratio={}",vy,ratio));
    }
   }
   log!(&format!("jump exit reached status={} motion={:x}",StatusModule::status_kind(b),MotionModule::motion_kind(b)));EXIT_JUMP[i]=INVALID;EDGE_TARGET[i]=INVALID;
  }}
  flight::tick(b,f.lua_state_agent);
 }
 if let Some(i)=session_for(id){
  let s=SESSIONS[i];
  if object(s.owner).is_none()||object(s.target).is_none(){finish(i,id,true,"object removed");return;}
  let status=StatusModule::status_kind(b);
  if status==*FIGHTER_STATUS_KIND_DEAD||status==*FIGHTER_STATUS_KIND_REBIRTH{if s.starting{finish(i,id,true,"startup KO canceled");}else{linked_ko(i,id);}return;}
  if unavailable(status){finish(i,id,true,"match/reset");return;}
  if s.starting{
   if id==s.target&&DamageModule::damage(b,0)>s.start_damage+0.001{finish(i,id,true,"startup damaged");return;}
   if id==s.owner&&(!s.owner_ready||!s.target_ready){SESSIONS[i].entry_wait+=1;if SESSIONS[i].entry_wait>10{finish(i,INVALID,true,"startup entry failed");return;}}
  }
  if s.edge_pending{
   if id==s.owner&&!StopModule::is_stop(b){
    if let Some(target)=object(s.target){
     if !unavailable(StatusModule::status_kind(target))&&!StopModule::is_stop(target){
      finish(i,INVALID,false,"crossed ledge");
      EDGE_TARGET[i]=s.target;
     }
    }
   }
   return;
  }
  if id==s.target&&!s.starting{
   if !StopModule::is_stop(b){
    let open=open_drop_below(f);
    if open&&s.over_floor{SESSIONS[i].edge_facing=PostureModule::lr(b).signum();SESSIONS[i].edge_pending=true;return;}
    SESSIONS[i].over_floor=!open;
    SESSIONS[i].last=*PostureModule::pos(b);
   }
   // Observe routed taunt input without consuming it; deny combat/helpless states.
   if !StopModule::is_stop(b)&&taunt_release_allowed(b)&&(taunt_pressed(b)||StatusModule::status_kind(b)==*FIGHTER_STATUS_KIND_APPEAL){
    SESSIONS[i].ticks=DURATION;
    finish(i,INVALID,false,"taunt release");return;
   }
   if !StopModule::is_stop(b){SESSIONS[i].ticks+=1;}
   if !StopModule::is_stop(b)&&mash::tick(i,b,SESSIONS[i].ticks){finish(i,INVALID,false,"mashed out");return;}
   if SESSIONS[i].ticks>=DURATION{finish(i,INVALID,false,"10 seconds full control");return;}
  }
 }
 if !ours(b){return;}let i=match entry(b){Some(i)=>i,None=>return};
 if PENDING[i]==INVALID{return;}
 PENDING_AGE[i]+=1;
 if PENDING_OWNER[i]!=id||unavailable(StatusModule::status_kind(b))||PENDING_AGE[i]>120{PENDING[i]=INVALID;return;}
 let target=PENDING[i];let t=match object(target){Some(t)=>t,None=>{PENDING[i]=INVALID;return;}};
 if capture_protected(t)||session_for(id).is_some()||session_for(target).is_some(){
  PENDING[i]=INVALID;PENDING_OWNER[i]=INVALID;PENDING_AGE[i]=0;
  flight::dismiss(b);return;
 }
 if StopModule::is_stop(b)||StopModule::is_stop(t){return;}
 if input_provider(b).is_null()||input_provider(t).is_null(){PENDING[i]=INVALID;log!("input provider missing; capture skipped");return;}
 PENDING[i]=INVALID;
 ROUTE_LOGGED[i]=false;
 mash::prepare(i,t);
 SESSIONS[i]=Session{edge_facing:0.0,edge_pending:false,over_floor:StatusModule::situation_kind(t)==*SITUATION_KIND_GROUND,starting:true,start_ticks:0,owner_ready:false,target_ready:false,entry_wait:0,start_damage:DamageModule::damage(t,0),owner:id,target,ticks:0,origin:*PostureModule::pos(b),last:*PostureModule::pos(t),visible:VisibilityModule::is_visible(b),effects:EffectModule::is_whole(b)};
 capture_accessories(t,target);
 AttackModule::clear_all(b);AttackModule::clear_all(t);
 ControlModule::clear_command(t,true);ControlModule::reset_trigger(t);
 KineticModule::clear_speed_all(t);
 StatusModule::change_status_request_from_script(t,startup::TARGET,false);
 StatusModule::change_status_request_from_script(b,startup::OWNER,false);
 log!(&format!("startup begin owner={} target={} frames=60",id,target));
}
unsafe extern "C" fn pre(f:&mut L2CFighterCommon)->L2CValue{
 StatusModule::init_settings(f.module_accessor,app::SituationKind(*SITUATION_KIND_NONE),*FIGHTER_KINETIC_TYPE_UNIQ,*GROUND_CORRECT_KIND_KEEP as u32,app::GroundCliffCheckKind(*GROUND_CLIFF_CHECK_KIND_NONE),true,*FIGHTER_STATUS_WORK_KEEP_FLAG_NONE_FLAG,*FIGHTER_STATUS_WORK_KEEP_FLAG_NONE_INT,*FIGHTER_STATUS_WORK_KEEP_FLAG_NONE_FLOAT,0);
 FighterStatusModuleImpl::set_fighter_status_data(f.module_accessor,false,*FIGHTER_TREADED_KIND_NO_REAC,false,false,false,0,0,0,0);0.into()
}
unsafe extern "C" fn empty(_f:&mut L2CFighterCommon)->L2CValue{0.into()}
unsafe extern "C" fn hidden_start(f:&mut L2CFighterCommon)->L2CValue{
 let b=f.module_accessor;log!(&format!("hidden status entered owner={}",(*b).battle_object_id));
 AttackModule::clear_all(b);MotionModule::change_motion(b,Hash40::new("wait"),0.0,1.0,false,0.0,false,false);KineticModule::clear_speed_all(b);KineticModule::unable_energy_all(b);
 VisibilityModule::set_whole(b,false);EffectModule::set_whole(b,false);HitModule::set_whole(b,app::HitStatus(*HIT_STATUS_OFF),0);JostleModule::set_status(b,false);GroundModule::set_collidable(b,false);
 GroundModule::correct(b,app::GroundCorrectKind(*GROUND_CORRECT_KIND_NONE));
 flight::attached_tick(b);
 f.sub_shift_status_main(L2CValue::Ptr(hidden_tick as *const () as _))
}
unsafe extern "C" fn hidden_tick(f:&mut L2CFighterCommon)->L2CValue{
 let b=f.module_accessor;let id=(*b).battle_object_id;
 if let Some(i)=session_for(id){
  let s=SESSIONS[i];
  if let Some(t)=object(s.target){
   let mut p=*PostureModule::pos(t);
   ModelModule::joint_global_position(t,Hash40::new("trans"),&mut p,true);
   if p.x.is_finite()&&p.y.is_finite()&&p.z.is_finite(){PostureModule::set_pos(b,&p);}
   PostureModule::set_lr(b,PostureModule::lr(t));PostureModule::update_rot_y_lr(b);
  }
  KineticModule::unable_energy_all(b);
  VisibilityModule::set_whole(b,false);EffectModule::set_whole(b,false);
  HitModule::set_whole(b,app::HitStatus(*HIT_STATUS_OFF),0);
  flight::attached_tick(b);
 }else if entry(b).map(|i|EXIT_KO[i]==id).unwrap_or(false){
  StatusModule::change_status_request_from_script(b,*FIGHTER_STATUS_KIND_DEAD,true);
 }else{VisibilityModule::set_whole(b,true);EffectModule::set_whole(b,true);HitModule::set_whole(b,app::HitStatus(*HIT_STATUS_NORMAL),0);JostleModule::set_status(b,true);GroundModule::set_collidable(b,true);GroundModule::correct(b,app::GroundCorrectKind(*GROUND_CORRECT_KIND_AIR));StatusModule::set_situation_kind(b,app::SituationKind(*SITUATION_KIND_AIR),true);if entry(b).map(|i|EXIT_JUMP[i]==id).unwrap_or(false){
  StatusModule::change_status_request_from_script(b,*FIGHTER_STATUS_KIND_JUMP,false);
 }else if entry(b).map(|i|EXIT_DAMAGE[i]==id).unwrap_or(false){
  StatusModule::change_status_request_from_script(b,*FIGHTER_STATUS_KIND_DAMAGE_FALL,false);
 }else{KineticModule::change_kinetic(b,*FIGHTER_KINETIC_TYPE_FALL);idle(b);}}
 0.into()
}
unsafe extern "C" fn end(f:&mut L2CFighterCommon)->L2CValue{
 let b=f.module_accessor;let id=(*b).battle_object_id;
 if let Some(i)=session_for(id){
  let next=StatusModule::status_kind_next(b);
  if next==*FIGHTER_STATUS_KIND_DEAD{linked_ko(i,id);}
  else{finish(i,id,unavailable(next),"hidden status interrupted");}
 }
 0.into()
}
// Lifecycle callbacks can run after Work/Visibility/Hit modules are gone.
// Touch only plugin-owned state here. A surviving hidden owner recovers via
// hidden_tick; native input routing stops immediately when its session clears.
unsafe extern "C" fn reset(f:&mut L2CFighterCommon){
 let b=f.module_accessor;
 let id=if b.is_null(){INVALID}else{(*b).battle_object_id};
 flight::forget(id);spring::forget(id);

 if id==INVALID{
  EXIT_KO=[INVALID;8];
  EXIT_JUMP=[INVALID;8];
  EXIT_DAMAGE=[INVALID;8];EDGE_TARGET=[INVALID;8];
  mash::clear_all();
  SESSIONS=[EMPTY;8];PENDING=[INVALID;8];PENDING_OWNER=[INVALID;8];PENDING_AGE=[0;8];
  ROUTE_LOGGED=[false;8];SEEN=[INVALID;8];LAST_SIDE=[false;8];
  return;
 }
 if let Some(i)=session_for(id){SESSIONS[i]=EMPTY;ROUTE_LOGGED[i]=false;mash::clear(i);}
 for i in 0..8{
  if EXIT_KO[i]==id{EXIT_KO[i]=INVALID;}
  if EXIT_JUMP[i]==id{EXIT_JUMP[i]=INVALID;}
  if EDGE_TARGET[i]==id{EDGE_TARGET[i]=INVALID;}
  if EXIT_DAMAGE[i]==id{EXIT_DAMAGE[i]=INVALID;}
  if PENDING_OWNER[i]==id||PENDING[i]==id{PENDING[i]=INVALID;PENDING_OWNER[i]=INVALID;PENDING_AGE[i]=0;}
  if SEEN[i]==id{SEEN[i]=INVALID;LAST_SIDE[i]=false;}
 }
}

pub fn install(){
 startup::install();
 throw::install();trio::install();

 Agent::new("fighter").on_line(Main,monitor).on_end(reset).on_fini(reset).install();
 Agent::new("mario").set_costume((40..48).collect())

 .status(Pre,HIDDEN,pre).status(Init,HIDDEN,empty).status(Main,HIDDEN,hidden_start).status(Exec,HIDDEN,empty).status(End,HIDDEN,end).status(Exit,HIDDEN,empty).install();
 unsafe{
  // Verified against this installation's 13.0.5 executable. Fail closed on a different build.
  let base=skyline::hooks::getRegionAddress(skyline::hooks::Region::Text) as usize;
  let expected:[u8;16]=[0xff,0x43,0x01,0xd1,0xe8,0x0b,0x00,0xfd,0xf7,0x0f,0x00,0xf9,0xf6,0x57,0x02,0xa9];
  if std::slice::from_raw_parts((base+0x3f9140) as *const u8,16)==expected{
   skyline::install_hooks!(route_input);INPUT_READY=true;
   boot_log("Super Mario possession loaded; SSBU 13.0.5; detailed logging opt-in");
  }else{boot_log("Input hook signature mismatch; possession disabled");}
 }
}




pub(super) unsafe fn consume_swap(b:*mut BattleObjectModuleAccessor,pressed:bool)->bool {
 let id=(*b).battle_object_id;
 if let Some(i)=session_for(id){
  let s=SESSIONS[i];
  if pressed && s.owner==id && !s.starting {
   if let Some(t)=object(s.target){
    if !StopModule::is_stop(t)&&taunt_release_allowed(t){finish(i,INVALID,false,"taunt release");}
   }
  }
  return true;
 }
 entry(b).map_or(false,|i|PENDING[i]!=INVALID && PENDING_OWNER[i]==id)
}

pub(super) unsafe fn hat_away(b:*mut BattleObjectModuleAccessor)->bool {flight::hat_away(b)}
pub(crate) mod jet;

