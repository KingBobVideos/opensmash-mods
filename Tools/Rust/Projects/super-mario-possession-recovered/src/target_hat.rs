use super::*;
static mut HIDDEN_HATS:[u32;8]=[INVALID;8];

pub(super) unsafe fn tick(b:*mut BattleObjectModuleAccessor){
 let id=(*b).battle_object_id;
 let active=session_for(id).filter(|&i|SESSIONS[i].target==id);
 let color=WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_COLOR);
 let kind=app::utility::get_kind(&mut *b);
 let ness=kind==*FIGHTER_KIND_NESS&&(0..8).contains(&color);

 if ness&&active.is_some(){
  let i=active.unwrap();HIDDEN_HATS[i]=id;
  ModelModule::set_joint_scale(b,Hash40::new("hat"),&Vector3f{x:0.0001,y:0.0001,z:0.0001});
 }else{restore(b);}
}
pub(super) unsafe fn restore(b:*mut BattleObjectModuleAccessor){
 let id=(*b).battle_object_id;
 for i in 0..8{if HIDDEN_HATS[i]==id{
  ModelModule::set_joint_scale(b,Hash40::new("hat"),&Vector3f{x:1.0,y:1.0,z:1.0});
  HIDDEN_HATS[i]=INVALID;
 }}
}
pub(super) unsafe fn forget(id:u32){for i in 0..8{if id==INVALID||HIDDEN_HATS[i]==id{HIDDEN_HATS[i]=INVALID;}}}

