use super::*;
use smash::lua2cpp::L2CWeaponCommon as Weapon;
use smash::phx::{Vector2f,Vector3f};
type B=*mut app::BattleObjectModuleAccessor;
const NONE:u32=u32::MAX;
const RELEASE:u16=17;
#[derive(Clone,Copy)]
struct Drop {owner:u32,id:u32,x:f32,y:f32,z:f32,vx:f32,vy:f32,age:u32,team:u64,reflect:bool}
const EMPTY:Drop=Drop{owner:NONE,id:NONE,x:0.,y:0.,z:0.,vx:0.,vy:0.,age:0,team:0,reflect:false};
static mut POOL:[Drop;40]=[EMPTY;40];
pub unsafe fn pending(b:B)->Option<usize>{
 let owner=WorkModule::get_int(b,*WEAPON_INSTANCE_WORK_ID_INT_LINK_OWNER) as u32;
 (0..40).find(|&i|owner!=NONE && POOL[i].owner==owner && POOL[i].id==NONE)
}
pub unsafe fn index(b:B)->Option<usize>{
 (0..40).find(|&i|POOL[i].id==(*b).battle_object_id && POOL[i].id!=NONE)
}
pub unsafe fn show(b:B,on:bool){
 for name in ["waterdrop","waterdropshape"]{ModelModule::set_mesh_visibility(b,Hash40::new(name),on);}
}
pub unsafe fn spray(a:&mut L2CAgentBase){
 let b=a.module_accessor;
 for (j,(vx,vy)) in [(1.68,1.67),(1.21,1.41),(0.82,1.09)].iter().copied().enumerate(){
  if !at(a,RELEASE+j as u16*2){continue}
  let dir=PostureModule::lr(b);let pos=*PostureModule::pos(b);let mut tip=pos;
  ModelModule::joint_global_position(b,Hash40::new("nose_8"),&mut tip,true);
  let Some(i)=(0..40).find(|&i|POOL[i].owner==NONE || (POOL[i].id!=NONE && !app::sv_battle_object::is_active(POOL[i].id))) else {return};
  let dx=((tip.x-pos.x)*dir).clamp(7.,21.);
  let dy=(tip.y-pos.y).clamp(5.,24.);
  POOL[i]=Drop{owner:(*b).battle_object_id,x:pos.x+dir*dx,y:pos.y+dy,z:pos.z,vx:dir*vx,vy,..EMPTY};
  ArticleModule::generate_article(b,*FIGHTER_LUIGI_GENERATE_ARTICLE_FIREBALL,false,-1);

  if POOL[i].id==NONE {POOL[i]=EMPTY;}
 }
}
unsafe fn splash(b:B,s:Drop){
 let v=Vector3f{x:s.x,y:s.y,z:s.z};
 let rot=Vector3f{x:0.,y:0.,z:0.};
 EffectModule::req(b,Hash40::new("sys_water_landing"),&v,&rot,0.29,0,0,false,0);
}
pub unsafe fn cleanup(w:&mut Weapon,i:usize)->L2CValue{
 let b=w.module_accessor;let s=POOL[i];POOL[i]=EMPTY;
 if s.age>0 && s.age<64{splash(b,s);}

 show(b,false);0.into()
}
pub unsafe fn launch(w:&mut Weapon,i:usize)->L2CValue{
 let b=w.module_accessor;
 POOL[i].id=(*b).battle_object_id;POOL[i].team=TeamModule::team_no(b);
 LinkModule::remove_model_constraint(b,true);
 HitModule::set_whole(b,app::HitStatus(*HIT_STATUS_OFF),0);JostleModule::set_status(b,false);
 GroundModule::set_collidable(b,false);KineticModule::unable_energy_all(b);KineticModule::clear_speed_all(b);
 GroundModule::correct(b,app::GroundCorrectKind(*GROUND_CORRECT_KIND_NONE));
 PostureModule::set_scale(b,1.,false);
 VisibilityModule::set_whole(b,true);crate::bull::hide(b);
 for n in ["pushpipe","pushpipeshape","pullblock","pullblockshape"]{ModelModule::set_mesh_visibility(b,Hash40::new(n),false);}
 show(b,true);
 tick(w);w.fastshift(L2CValue::Ptr(tick as *const () as _))
}
unsafe extern "C" fn tick(w:&mut Weapon)->L2CValue{
 let b=w.module_accessor;let Some(i)=index(b) else{return 0.into()};
 let mut s=POOL[i];
 let team=TeamModule::team_no(b);let reflected=ReflectModule::is_reflect(b);
 if team!=s.team || (reflected && !s.reflect){
  s.team=team;s.vx*= -1.18;s.vy=1.05;PostureModule::set_lr(b,s.vx.signum());PostureModule::update_rot_y_lr(b);
 }
 s.reflect=reflected;
 if StopModule::is_stop(b) && s.age>0 {POOL[i]=s;return 0.into()}
 if s.age>0{
  s.vy=(s.vy-0.174).max(-3.6);
  let mut point=Vector2f{x:0.,y:0.};
  let start=Vector2f{x:s.x,y:s.y};
  let delta=Vector2f{x:s.vx*1.75,y:s.vy+if s.vy<0. {-2.1}else{0.}};
  if s.age>=64 || GroundModule::ray_check_hit_pos(b,&start,&delta,&mut point,s.vy<0.){
   if s.age<64{s.x=point.x;s.y=point.y;}
   POOL[i]=s;crate::blocks::erase(w);return 0.into()
  }
  s.x+=s.vx;s.y+=s.vy;
 }
 PostureModule::set_pos(b,&Vector3f{x:s.x,y:s.y,z:s.z});
 if s.age==0{
  PostureModule::set_lr(b,s.vx.signum());PostureModule::update_rot_y_lr(b);
  strike(w,hit(0,0,3.,48,58,29,2.65,0.,0.,0.,0.65,0.),Kind::Water);
 }
 s.age+=1;POOL[i]=s;0.into()
}

