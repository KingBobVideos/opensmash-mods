use super::*;
use smash::lua2cpp::L2CWeaponCommon;
static mut ARTICLE:i32=-1;
#[derive(Clone,Copy,PartialEq,Debug)]
enum Phase{Thrown,Capturing,Attached,Returning}
#[derive(Clone,Copy)]
struct Cap{owner:u32,id:u32,target:u32,phase:Phase,age:u32,pos:Vector3f,dir:f32}
const ZERO:Vector3f=Vector3f{x:0.0,y:0.0,z:0.0};
const EMPTY_CAP:Cap=Cap{owner:INVALID,id:INVALID,target:INVALID,phase:Phase::Thrown,age:0,pos:ZERO,dir:1.0};
static mut CAPS:[Cap;8]=[EMPTY_CAP;8];
static mut PAYLOAD:[Option<Vec<L2CValue>>;8]=[None,None,None,None,None,None,None,None];
static mut FIRED:[bool;8]=[false;8];
pub(super) unsafe fn launch_clean(o:*mut BattleObjectModuleAccessor){
 if let Some(i)=entry(o){if FIRED[i]{return;}}else{return;}
 let mut a:Vec<L2CValue>=(0..36).map(|_|L2CValue::new()).collect();
 a[2]=Hash40::new("throw").into();a[3]=5.0f32.into();a[4]=361.into();
 a[15]=1.0f32.into();a[16]=1.0f32.into();a[18]=(*ATTACK_LR_CHECK_SPEED).into();
 a[19]=false.into();a[20]=0.into();a[21]=0.0f32.into();
 for j in 23..28{a[j]=false.into();}
 a[28]=(*COLLISION_SITUATION_MASK_GA).into();a[30]=(*COLLISION_PART_MASK_ALL).into();a[31]=false.into();
 a[32]=Hash40::new("collision_attr_normal").into();a[33]=(*ATTACK_SOUND_LEVEL_M).into();a[34]=(*COLLISION_SOUND_ATTR_PUNCH).into();a[35]=(*ATTACK_REGION_OBJECT).into();
 launch(o,a);
}
pub(super) unsafe fn begin_side(o:*mut BattleObjectModuleAccessor){if let Some(i)=entry(o){FIRED[i]=false;}}
pub(super) unsafe fn launch(o:*mut BattleObjectModuleAccessor,mut a:Vec<L2CValue>){
 let i=match entry(o){Some(i)=>i,None=>return};if FIRED[i]||ARTICLE<0||session_for((*o).battle_object_id).is_some(){return;}FIRED[i]=true;
 if ArticleModule::is_exist(o,ARTICLE){return;}
 let mut p=*PostureModule::pos(o);p.y+=10.0;ModelModule::joint_global_position(o,Hash40::new_raw(a[2].get_u64()),&mut p,true);
 if !p.x.is_finite()||!p.y.is_finite(){return;}
 CAPS[i]=Cap{owner:(*o).battle_object_id,id:INVALID,target:INVALID,phase:Phase::Thrown,age:0,pos:p,dir:PostureModule::lr(o)};
 a[0]=0.into();a[1]=0.into();a[2]=Hash40::new("top").into();for j in 5..8{a[j]=0.into();}a[8]=3.2f32.into();for j in 9..12{a[j]=0.0f32.into();}for j in 12..15{a[j]=L2CValue::new();}
 a[17]=(*ATTACK_SETOFF_KIND_OFF).into();a[22]=0.into();a[23]=false.into();a[24]=false.into();a[27]=false.into();a[29]=(*COLLISION_CATEGORY_MASK_FIGHTER).into();
 PAYLOAD[i]=Some(a);ArticleModule::generate_article(o,ARTICLE,false,-1);log(&format!("Cappy throw owner={} exists={}",CAPS[i].owner,ArticleModule::is_exist(o,ARTICLE)));
}
pub(super) unsafe fn spawn(o:*mut BattleObjectModuleAccessor){
 let i=match entry(o){Some(i)=>i,None=>return};if ARTICLE<0||ArticleModule::is_exist(o,ARTICLE){return;}
 let s=SESSIONS[i];if s.owner!=(*o).battle_object_id||s.starting{return;}
 CAPS[i]=Cap{owner:s.owner,id:INVALID,target:s.target,phase:Phase::Attached,age:0,pos:s.last,dir:PostureModule::lr(o)};PAYLOAD[i]=None;ArticleModule::generate_article(o,ARTICLE,false,-1);
}
pub(super) unsafe fn clear(o:*mut BattleObjectModuleAccessor){
 if let Some(i)=entry(o){CAPS[i]=EMPTY_CAP;PAYLOAD[i]=None;FIRED[i]=false;}
 if ARTICLE>=0&&ArticleModule::is_exist(o,ARTICLE){ArticleModule::remove_exist(o,ARTICLE,app::ArticleOperationTarget(*ARTICLE_OPE_TARGET_ALL));}
 ModelModule::set_mesh_visibility(o,Hash40::new("Mario_Hathead_VIS_O_OBJShape"),true);
}
pub(super) unsafe fn release(o:*mut BattleObjectModuleAccessor){if let Some(i)=entry(o){if CAPS[i].owner==(*o).battle_object_id&&CAPS[i].id!=INVALID{CAPS[i].phase=Phase::Returning;CAPS[i].age=0;return;}}clear(o);}
pub(super) unsafe fn owner_tick(o:*mut BattleObjectModuleAccessor){if ARTICLE>=0&&ArticleModule::is_exist(o,ARTICLE){ModelModule::set_mesh_visibility(o,Hash40::new("Mario_Hathead_VIS_O_OBJShape"),false);}}
pub(super) unsafe fn forget(id:u32){for i in 0..8{if id==INVALID||CAPS[i].owner==id{CAPS[i]=EMPTY_CAP;PAYLOAD[i]=None;FIRED[i]=false;}}}
unsafe fn fit(b:*mut BattleObjectModuleAccessor)->f32{
 let k=app::utility::get_kind(&mut *b);
 if [*FIGHTER_KIND_KIRBY,*FIGHTER_KIND_PURIN,*FIGHTER_KIND_DEDEDE].contains(&k){1.45}
 else if [*FIGHTER_KIND_KOOPA,*FIGHTER_KIND_KROOL,*FIGHTER_KIND_DONKEY].contains(&k){1.6}
 else if [*FIGHTER_KIND_MARIO,*FIGHTER_KIND_MARIOD,*FIGHTER_KIND_LUIGI,*FIGHTER_KIND_WARIO,*FIGHTER_KIND_SONIC,*FIGHTER_KIND_NESS,*FIGHTER_KIND_LUCAS,*FIGHTER_KIND_MURABITO,*FIGHTER_KIND_SHIZUE].contains(&k){1.0}else{0.72}
}
unsafe fn slot(b:*mut BattleObjectModuleAccessor)->Option<usize>{let id=(*b).battle_object_id;(0..8).find(|&i|CAPS[i].id==id&&CAPS[i].owner!=INVALID)}
unsafe fn detach(b:*mut BattleObjectModuleAccessor){LinkModule::remove_model_constraint(b,true);if LinkModule::is_link(b,*WEAPON_LINK_NO_CONSTRAINT){LinkModule::unlink(b,*WEAPON_LINK_NO_CONSTRAINT);}}
// The mesh is authored in Head-local axes. This fixed basis makes it upright
// in flight; facing changes yaw only, never inherits an animated head tilt.
unsafe fn flight_rotation(b:*mut BattleObjectModuleAccessor,dir:f32){
 PostureModule::set_rot(b,&Vector3f{x:90.0,y:if dir<0.0{180.0}else{0.0},z:90.0},0);
}
unsafe fn remove(w:&mut L2CWeaponCommon){
 if let Some(i)=slot(w.module_accessor){if let Some(o)=object(CAPS[i].owner){ModelModule::set_mesh_visibility(o,Hash40::new("Mario_Hathead_VIS_O_OBJShape"),true);}CAPS[i]=EMPTY_CAP;PAYLOAD[i]=None;}
 VisibilityModule::set_whole(w.module_accessor,false);AttackModule::clear_all(w.module_accessor);detach(w.module_accessor);
 w.clear_lua_stack();w.push_lua_stack(&mut Hash40::new_raw(0x199c462b5d).into());app::sv_battle_object::notify_event_msc_cmd(w.lua_state_agent);w.clear_lua_stack();
}
unsafe fn attach(w:&mut L2CWeaponCommon,i:usize,t:*mut BattleObjectModuleAccessor){
 let b=w.module_accessor;detach(b);AttackModule::clear_all(b);LinkModule::link(b,*WEAPON_LINK_NO_CONSTRAINT,(*t).battle_object_id);
 LinkModule::set_model_constraint_pos_ort(b,*WEAPON_LINK_NO_CONSTRAINT,Hash40::new("top"),Hash40::new("head"),(*CONSTRAINT_FLAG_POSITION|*CONSTRAINT_FLAG_ORIENTATION) as u32,true);
 PostureModule::set_scale(b,fit(t)*PostureModule::scale(t),false);CAPS[i].phase=Phase::Attached;CAPS[i].target=(*t).battle_object_id;CAPS[i].age=0;
 log(&format!("Cappy attached id={} target={}",CAPS[i].id,CAPS[i].target));
}
unsafe extern "C" fn pre(w:&mut L2CWeaponCommon)->L2CValue{StatusModule::init_settings(w.module_accessor,app::SituationKind(*SITUATION_KIND_AIR),*WEAPON_KINETIC_TYPE_NORMAL,*GROUND_CORRECT_KIND_NONE as u32,app::GroundCliffCheckKind(0),false,*WEAPON_STATUS_WORK_KEEP_FLAG_ALL_FLAG,*WEAPON_STATUS_WORK_KEEP_FLAG_ALL_INT,*WEAPON_STATUS_WORK_KEEP_FLAG_ALL_FLOAT,0);0.into()}
unsafe extern "C" fn empty(_w:&mut L2CWeaponCommon)->L2CValue{0.into()}
unsafe extern "C" fn main(w:&mut L2CWeaponCommon)->L2CValue{
 let b=w.module_accessor;let owner=WorkModule::get_int(b,*WEAPON_INSTANCE_WORK_ID_INT_LINK_OWNER) as u32;
 log(&format!("Cappy main entered id={} owner={}",(*b).battle_object_id,owner));
 let i=match (0..8).find(|&i|CAPS[i].owner==owner){Some(i)=>i,None=>{remove(w);return 0.into();}};CAPS[i].id=(*b).battle_object_id;
 detach(b);AttackModule::clear_all(b);HitModule::set_whole(b,app::HitStatus(*HIT_STATUS_OFF),0);JostleModule::set_status(b,false);GroundModule::set_collidable(b,false);KineticModule::unable_energy_all(b);
 KineticModule::clear_speed_all(b);GroundModule::correct(b,app::GroundCorrectKind(*GROUND_CORRECT_KIND_NONE));
 PostureModule::set_scale(b,1.0,false);
 PostureModule::set_pos(b,&CAPS[i].pos);PostureModule::set_lr(b,CAPS[i].dir);PostureModule::update_rot_y_lr(b);
 for name in ["PossessionCap0","PossessionCap1","PossessionCap2","PossessionCap3"]{ModelModule::set_mesh_visibility(b,Hash40::new(name),true);}
 log(&format!("Cappy initialized phase={:?} pos={:.2},{:.2},{:.2}",CAPS[i].phase,CAPS[i].pos.x,CAPS[i].pos.y,CAPS[i].pos.z));
 if CAPS[i].phase==Phase::Attached{if let Some(t)=object(CAPS[i].target){attach(w,i,t);}else{remove(w);return 0.into();}}
 else if let Some(mut args)=PAYLOAD[i].take(){
  flight_rotation(b,CAPS[i].dir);
  w.clear_lua_stack();for a in args.iter_mut(){w.push_lua_stack(a);}app::sv_animcmd::ATTACK(w.lua_state_agent);w.clear_lua_stack();
 }
 VisibilityModule::set_whole(b,true);w.fastshift(L2CValue::Ptr(step as *const () as _))
}
unsafe extern "C" fn contact(w:&mut L2CWeaponCommon,a:&L2CValue,b:&L2CValue)->L2CValue{
 let i=match slot(w.module_accessor){Some(i)=>i,None=>return 0.into()};if CAPS[i].phase!=Phase::Thrown{return 0.into();}
 for data in [a,b]{if data.val_type!=smash::lib::L2CValueType::Table{continue;}
  let kind=&data["kind_"];let target=&data["object_id_"];if kind.val_type!=smash::lib::L2CValueType::Int||target.val_type!=smash::lib::L2CValueType::Int||kind.get_i32()!=*COLLISION_KIND_HIT{continue;}
  let id=target.get_u32();let owner=CAPS[i].owner;if id==owner||session_for(id).is_some()||session_for(owner).is_some(){continue;}
  if let Some(t)=object(id){if unavailable(StatusModule::status_kind(t))||object(owner).is_none(){continue;}
   PENDING[i]=id;PENDING_OWNER[i]=owner;PENDING_AGE[i]=0;CAPS[i].target=id;CAPS[i].phase=Phase::Capturing;CAPS[i].age=0;AttackModule::clear_all(w.module_accessor);log(&format!("Cappy projectile hit owner={} target={}",owner,id));break;
  }
 }0.into()
}
unsafe extern "C" fn step(w:&mut L2CWeaponCommon)->L2CValue{
 let b=w.module_accessor;let i=match slot(b){Some(i)=>i,None=>{remove(w);return 0.into();}};let owner=match object(CAPS[i].owner){Some(o)=>o,None=>{remove(w);return 0.into();}};
 if unavailable(StatusModule::status_kind(owner)){remove(w);return 0.into();}KineticModule::unable_energy_all(b);if StopModule::is_stop(b)||StopModule::is_stop(owner){return 0.into();}CAPS[i].age+=1;
 match CAPS[i].phase{
 Phase::Thrown=>{let p=CAPS[i].pos;let ray=Vector2f{x:2.6*CAPS[i].dir,y:0.0};if CAPS[i].age>=24||GroundModule::ray_check(b,&Vector2f{x:p.x,y:p.y},&ray,true)!=0||AttackModule::is_infliction_status(b,*COLLISION_KIND_MASK_SHIELD){CAPS[i].phase=Phase::Returning;CAPS[i].age=0;AttackModule::clear_all(b);}else{CAPS[i].pos.x+=ray.x;PostureModule::set_pos(b,&CAPS[i].pos);}},
 Phase::Capturing=>{AttackModule::clear_all(b);VisibilityModule::set_whole(b,false);if let Some(si)=session_for(CAPS[i].owner){if !SESSIONS[si].starting{if let Some(t)=object(SESSIONS[si].target){attach(w,i,t);}}}else if PENDING[i]==INVALID||CAPS[i].age>130{CAPS[i].phase=Phase::Returning;CAPS[i].age=0;}},
 Phase::Attached=>{AttackModule::clear_all(b);if let Some(si)=session_for(CAPS[i].owner){if let Some(t)=object(SESSIONS[si].target){PostureModule::set_scale(b,fit(t)*PostureModule::scale(t),false);VisibilityModule::set_whole(b,VisibilityModule::is_visible(t));CAPS[i].pos=*PostureModule::pos(b);}else{remove(w);return 0.into();}}else{CAPS[i].phase=Phase::Returning;CAPS[i].age=0;}},
 Phase::Returning=>{AttackModule::clear_all(b);detach(b);VisibilityModule::set_whole(b,true);let mut goal=*PostureModule::pos(owner);ModelModule::joint_global_position(owner,Hash40::new("head"),&mut goal,true);let p=CAPS[i].pos;let dx=goal.x-p.x;let dy=goal.y-p.y;let dz=goal.z-p.z;let d=(dx*dx+dy*dy+dz*dz).sqrt();if !d.is_finite()||d<4.0||CAPS[i].age>90{remove(w);return 0.into();}CAPS[i].pos=Vector3f{x:p.x+dx/d*4.0,y:p.y+dy/d*4.0,z:p.z+dz/d*4.0};PostureModule::set_pos(b,&CAPS[i].pos);}
 }
 if CAPS[i].phase==Phase::Thrown{VisibilityModule::set_whole(b,true);}
 if CAPS[i].phase==Phase::Thrown||CAPS[i].phase==Phase::Returning{flight_rotation(b,CAPS[i].dir);}
 if CAPS[i].age==1||CAPS[i].age==12{log(&format!("Cappy state={:?} age={} id={} visible={} pos={:.2},{:.2}",CAPS[i].phase,CAPS[i].age,CAPS[i].id,VisibilityModule::is_visible(b),CAPS[i].pos.x,CAPS[i].pos.y));}0.into()
}
pub(super) fn install(){unsafe{
 // Clone a self-contained projectile descriptor, not Mario's taunt-eye
 // accessory. The same donor works for Waluigi's independently moving ball.
 ARTICLE=smashline::clone_weapon("mario","possessioncap",*WEAPON_KIND_LUIGI_FIREBALL,false).generate_id;
 Agent::new("mario_possessioncap").status(Pre,0,pre).status(Init,0,empty).status(Main,0,main).status(Exec,0,empty).status(CheckAttack,0,contact).status(End,0,empty).install();
}}

