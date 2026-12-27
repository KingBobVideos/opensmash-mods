use super::*;
use smash::lua2cpp::L2CWeaponCommon;
use smash::lib::L2CAgent;
pub static mut ARTICLE:i32=-1;
static mut SPAWNED:[bool;8]=[false;8];
#[derive(Clone,Copy)]
struct Flight { detached:bool, pos:Vector3f, vy:f32, age:u32, effect:u32, born:u32 }
const FLIGHT:Flight=Flight{detached:false,pos:Vector3f{x:0.0,y:0.0,z:0.0},vy:0.0,age:0,effect:0,born:0};
static mut FLIGHTS:[Flight;8]=[FLIGHT;8];
pub unsafe fn detach(i:usize,frame:f32)->bool{
 if !SPAWNED[i]{return false;}
 let t=((frame-RELEASE)/(CATCH-RELEASE)).clamp(0.0,1.0);
 FLIGHTS[i].detached=true;FLIGHTS[i].pos=BALLS[i].position;FLIGHTS[i].vy=4.0*HEIGHT*(1.0-2.0*t)/(CATCH-RELEASE);true
}
pub unsafe fn spawn_once(b:*mut BattleObjectModuleAccessor,i:usize){
 if !SPAWNED[i] && ARTICLE>=0 {SPAWNED[i]=true;ArticleModule::generate_article(b,ARTICLE,false,-1);}
}
pub unsafe fn catch(b:*mut BattleObjectModuleAccessor,i:usize){
 if ARTICLE>=0 && ArticleModule::is_exist(b,ARTICLE){
  let article=ArticleModule::get_article(b,ARTICLE);
  if !article.is_null(){
   let id=Article::get_battle_object_id(article) as u32;
   if app::sv_battle_object::is_active(id){EffectModule::kill_kind(app::sv_battle_object::module_accessor(id),Hash40::new("sys_flash"),false,true);}
  }
  ArticleModule::remove_exist(b,ARTICLE,app::ArticleOperationTarget(*ARTICLE_OPE_TARGET_ALL));
 }
 reset(i);
}
pub unsafe fn reset(i:usize){SPAWNED[i]=false;FLIGHTS[i]=FLIGHT;}
unsafe fn owner(w:*mut BattleObjectModuleAccessor)->Option<(*mut BattleObjectModuleAccessor,usize)>{
 let id=WorkModule::get_int(w,*WEAPON_INSTANCE_WORK_ID_INT_LINK_OWNER) as u32;
 if !app::sv_battle_object::is_active(id){return None;}
 let b=app::sv_battle_object::module_accessor(id);
 if b.is_null() || app::utility::get_category(&mut *b)!=*BATTLE_OBJECT_CATEGORY_FIGHTER || app::utility::get_kind(&mut *b)!=*FIGHTER_KIND_DOLLY
 || !(120..128).contains(&WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_COLOR)){return None;}
 index(b).map(|i|(b,i))
}
unsafe extern "C" fn pre(w:&mut L2CWeaponCommon)->L2CValue{
 StatusModule::init_settings(w.module_accessor,app::SituationKind(*SITUATION_KIND_AIR),*WEAPON_KINETIC_TYPE_NORMAL,*GROUND_CORRECT_KIND_AIR as u32,app::GroundCliffCheckKind(0),false,*WEAPON_STATUS_WORK_KEEP_FLAG_ALL_FLAG,*WEAPON_STATUS_WORK_KEEP_FLAG_ALL_INT,*WEAPON_STATUS_WORK_KEEP_FLAG_ALL_FLOAT,0);
 0.into()
}
unsafe extern "C" fn empty(_w:&mut L2CWeaponCommon)->L2CValue{0.into()}
unsafe fn remove(w:&mut L2CWeaponCommon){
 EffectModule::kill_kind(w.module_accessor,Hash40::new("sys_flash"),false,true);
 AttackModule::clear_all(w.module_accessor);
 w.clear_lua_stack();w.push_lua_stack(&mut Hash40::new_raw(0x199c462b5d).into());
 app::sv_battle_object::notify_event_msc_cmd(w.lua_state_agent);w.clear_lua_stack();
}
unsafe extern "C" fn main_status(w:&mut L2CWeaponCommon)->L2CValue{
 let b=w.module_accessor;
 KineticModule::clear_speed_all(b);
 KineticModule::unable_energy_all(b);
 VisibilityModule::set_whole(b,false);
 if let Some((_,i))=owner(b){PostureModule::set_pos(b,if FLIGHTS[i].detached{&FLIGHTS[i].pos}else{&BALLS[i].position});}
 // A persistent 2% sphere, once per opponent per toss. No fire attribute or native bounce.
 let mut a:[L2CValue;36]=std::array::from_fn(|_|L2CValue::new());
 a[0]=0.into();a[1]=0.into();a[2]=Hash40::new("top").into();a[3]=2.0f32.into();
 a[4]=70.into();a[5]=30.into();a[6]=0.into();a[7]=20.into();a[8]=3.0f32.into();
 for j in 9..12{a[j]=0.0f32.into();}
 a[15]=0.5f32.into();a[16]=1.0f32.into();a[17]=(*ATTACK_SETOFF_KIND_OFF).into();a[18]=(*ATTACK_LR_CHECK_POS).into();
 a[19]=false.into();a[20]=0.into();a[21]=0.0f32.into();a[22]=0.into();
 for j in 23..28{a[j]=false.into();}
 a[28]=(*COLLISION_SITUATION_MASK_GA).into();a[29]=(*COLLISION_CATEGORY_MASK_ALL).into();a[30]=(*COLLISION_PART_MASK_ALL).into();a[31]=false.into();
 a[32]=Hash40::new("collision_attr_normal").into();a[33]=(*ATTACK_SOUND_LEVEL_S).into();a[34]=(*COLLISION_SOUND_ATTR_PUNCH).into();a[35]=(*ATTACK_REGION_OBJECT).into();
 let mut agent=L2CAgent::new(w.lua_state_agent);agent.clear_lua_stack();for arg in a.iter_mut(){agent.push_lua_stack(arg);}app::sv_animcmd::ATTACK(w.lua_state_agent);agent.clear_lua_stack();
 w.fastshift(L2CValue::Ptr(step as *const () as _))
}
unsafe extern "C" fn step(w:&mut L2CWeaponCommon)->L2CValue{
 if let Some((b,i))=owner(w.module_accessor){
  if StatusModule::status_kind(b)==*FIGHTER_STATUS_KIND_DEAD || StatusModule::status_kind(b)==*FIGHTER_STATUS_KIND_REBIRTH{remove(w);return 0.into();}
  if FLIGHTS[i].detached {
   if StopModule::is_stop(w.module_accessor){return 0.into();}
   let mut flight=FLIGHTS[i];flight.age+=1;
   if flight.age>240{remove(w);return 0.into();}
   flight.vy=(flight.vy-0.08).max(-4.5);
   let old=flight.pos;flight.pos.y+=flight.vy;
   if flight.vy<0.0{
    let origin=smash::phx::Vector2f{x:old.x,y:old.y-2.8};
    let ray=smash::phx::Vector2f{x:0.0,y:flight.vy-0.2};
    let mut hit=smash::phx::Vector2f{x:0.0,y:0.0};
    if GroundModule::ray_check_hit_pos(w.module_accessor,&origin,&ray,&mut hit,true){
     flight.pos.y=hit.y+3.0;flight.vy=-flight.vy*0.65;
     if flight.vy<0.35{remove(w);return 0.into();}
    }
   }
   PostureModule::set_pos(w.module_accessor,&flight.pos);
   show(w.module_accessor,&mut flight);
   FLIGHTS[i]=flight;return 0.into();
  }
  if ours(b) && MotionModule::frame(b)<CATCH{
   PostureModule::set_pos(w.module_accessor,&BALLS[i].position);
   if !StopModule::is_stop(w.module_accessor){FLIGHTS[i].age+=1;show(w.module_accessor,&mut FLIGHTS[i]);}
   return 0.into();
  }
 }
 remove(w);0.into()
}
unsafe fn show(b:*mut BattleObjectModuleAccessor,flight:&mut Flight){
 if flight.effect!=0 && !EffectModule::is_exist_effect(b,flight.effect){flight.effect=0;}
 if flight.effect==0{
  let zero=Vector3f{x:0.0,y:0.0,z:0.0};
  flight.effect=EffectModule::req_follow(b,Hash40::new("sys_flash"),Hash40::new("top"),&zero,&zero,0.45,true,0,0,0,0,0,false,false) as u32;flight.born=flight.age;
  if flight.effect!=0{EffectModule::set_rgb(b,flight.effect,0.8,0.3,1.0);}
 }
 // Freeze once particles exist; never repeatedly seek/restart the effect timeline.
 if flight.effect!=0 && flight.age-flight.born>=3{EffectModule::set_rate(b,flight.effect,0.0);}
}
unsafe extern "C" fn end_status(w:&mut L2CWeaponCommon)->L2CValue{
 if let Some((_,i))=owner(w.module_accessor){
  if FLIGHTS[i].effect!=0{EffectModule::kill(w.module_accessor,FLIGHTS[i].effect,true,true);}
  reset(i);
 }
 0.into()
}
pub fn install(){unsafe{
 // This Smashline release deduplicates by original owner/kind; Mario is already the dice.
 ARTICLE=4+smashline::clone_weapon("luigi",*WEAPON_KIND_LUIGI_FIREBALL,"dolly","tossball",false);
 Agent::new("dolly_tossball")
 .status(Pre,0,pre).status(Init,0,empty).status(Main,0,main_status).status(Exec,0,empty).status(End,0,end_status).install();
}}
