use super::*;
use smash::lua2cpp::L2CWeaponCommon;
use smash::lib::L2CAgent;
pub static mut ARTICLE:i32=-1;
static mut SPAWNED:[bool;8]=[false;8];
pub unsafe fn spawn_once(b:*mut BattleObjectModuleAccessor,i:usize){
 if !SPAWNED[i] && ARTICLE>=0 {SPAWNED[i]=true;ArticleModule::generate_article(b,ARTICLE,false,-1);}
}
pub unsafe fn catch(b:*mut BattleObjectModuleAccessor,i:usize){
 if SPAWNED[i]{ArticleModule::remove_exist(b,ARTICLE,app::ArticleOperationTarget(*ARTICLE_OPE_TARGET_ALL));SPAWNED[i]=false;}
}
pub unsafe fn reset(i:usize){SPAWNED[i]=false;}
unsafe fn owner(w:*mut BattleObjectModuleAccessor)->Option<(*mut BattleObjectModuleAccessor,usize)>{
 let id=WorkModule::get_int(w,*WEAPON_INSTANCE_WORK_ID_INT_LINK_OWNER) as u32;
 if !app::sv_battle_object::is_active(id){return None;}
 let b=app::sv_battle_object::module_accessor(id);
 if !ours(b){return None;}
 index(b).map(|i|(b,i))
}
unsafe extern "C" fn pre(w:&mut L2CWeaponCommon)->L2CValue{
 StatusModule::init_settings(w.module_accessor,app::SituationKind(*SITUATION_KIND_AIR),*WEAPON_KINETIC_TYPE_NORMAL,*GROUND_CORRECT_KIND_AIR as u32,app::GroundCliffCheckKind(0),false,*WEAPON_STATUS_WORK_KEEP_FLAG_ALL_FLAG,*WEAPON_STATUS_WORK_KEEP_FLAG_ALL_INT,*WEAPON_STATUS_WORK_KEEP_FLAG_ALL_FLOAT,0);
 0.into()
}
unsafe extern "C" fn empty(_w:&mut L2CWeaponCommon)->L2CValue{0.into()}
unsafe fn remove(w:&mut L2CWeaponCommon){
 AttackModule::clear_all(w.module_accessor);
 w.clear_lua_stack();w.push_lua_stack(&mut Hash40::new_raw(0x199c462b5d).into());
 app::sv_battle_object::notify_event_msc_cmd(w.lua_state_agent);w.clear_lua_stack();
}
unsafe extern "C" fn main_status(w:&mut L2CWeaponCommon)->L2CValue{
 let b=w.module_accessor;
 KineticModule::clear_speed_all(b);
 KineticModule::unable_energy_all(b);
 VisibilityModule::set_whole(b,false);
 if let Some((_,i))=owner(b){PostureModule::set_pos(b,&BALLS[i].position);}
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
  if MotionModule::frame(b)<CATCH{PostureModule::set_pos(w.module_accessor,&BALLS[i].position);return 0.into();}
 }
 remove(w);0.into()
}
pub fn install(){unsafe{
 // This Smashline release deduplicates by original owner/kind; Mario is already the dice.
 ARTICLE=4+smashline::clone_weapon("luigi",*WEAPON_KIND_LUIGI_FIREBALL,"dolly","tossball",false);
 Agent::new("dolly_tossball")
 .status(Pre,0,pre).status(Init,0,empty).status(Main,0,main_status).status(Exec,0,empty).status(End,0,empty).install();
}}
