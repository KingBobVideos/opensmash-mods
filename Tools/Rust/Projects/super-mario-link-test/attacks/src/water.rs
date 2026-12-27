use super::*;
use smash::lua2cpp::L2CWeaponCommon as Weapon;
use smash::phx::{Vector2f,Vector3f};
type B=*mut app::BattleObjectModuleAccessor;
const NONE:u32=u32::MAX;
// ACMD runs before motion advances. Sample game frame 23 (Blender 24).
const RELEASE:u16=24;
#[derive(Clone,Copy)]
struct Drop {mist:u8,power:f32,owner:u32,id:u32,x:f32,y:f32,z:f32,vx:f32,vy:f32,age:u32,team:u64,reflect:bool}
const EMPTY:Drop=Drop{mist:0,power:0.,owner:NONE,id:NONE,x:0.,y:0.,z:0.,vx:0.,vy:0.,age:0,team:0,reflect:false};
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
 if !at(a,RELEASE){return}
 let i=slot(b);
 let power=TANKS[i].fill;
 TANKS[i].fill=0.;
 for (lane,(vx,vy)) in [(1.34,1.02),(1.09,0.38),(0.78,-0.26)].into_iter().enumerate(){
  let dir=PostureModule::lr(b);let pos=*PostureModule::pos(b);let mut tip=pos;
  ModelModule::joint_global_position(b,Hash40::new("nose_8"),&mut tip,true);
  let Some(i)=(0..40).find(|&i|POOL[i].owner==NONE || (POOL[i].id!=NONE && !app::sv_battle_object::is_active(POOL[i].id))) else {return};
  let dx=((tip.x-pos.x)*dir).clamp(7.,21.);
  let dy=(tip.y-pos.y).clamp(5.,24.);
  POOL[i]=Drop{owner:(*b).battle_object_id,x:pos.x+dir*dx,y:pos.y+dy,z:pos.z,power,vx:dir*vx*(0.6+0.4*power),vy,..EMPTY};
  // One shared muzzle spray, angled forward along the trunk.
  if lane==0 {
   foam(b,POOL[i],"sys_splash",0.39+0.15*power,0.,-75.*dir,1.4);
   foam(b,POOL[i],"sys_water_landing",0.44+0.12*power,0.,-88.*dir,1.32);
  }
  ArticleModule::generate_article(b,*FIGHTER_LUIGI_GENERATE_ARTICLE_FIREBALL,false,-1);

  println!("[water] burst {} drop {} power {} offset {} {}",MotionModule::frame(b),POOL[i].id,power,dx,dy);
  if POOL[i].id==NONE {POOL[i]=EMPTY;}
 }
}
// Surface spray trails the velocity, including after reflection. Emit once
// per motion step so frozen drops cannot keep spawning particles in hitstop.
unsafe fn foam(b:B,s:Drop,kind:&str,scale:f32,back:f32,turn:f32,rate:f32){
 let speed=(s.vx*s.vx+s.vy*s.vy).sqrt().max(0.01);
 let v=Vector3f{x:s.x-back*s.vx/speed,y:s.y-back*s.vy/speed,z:s.z+0.9};
 let rot=Vector3f{x:0.,y:0.,z:turn};
 let fx=EffectModule::req(b,Hash40::new(kind),&v,&rot,scale,0,-1,false,0) as u32;
 if fx!=0 && fx!=u32::MAX {
  EffectModule::set_rgb(b,fx,0.19,0.73,1.48);
  EffectModule::set_rate(b,fx,rate);
 }
}
unsafe fn surface(b:B,s:Drop){
 let angle=s.vy.atan2(s.vx).to_degrees()+90.;
 let flip=if s.age%4<2 {1.}else{-1.};
 let volume=0.88+0.22*s.power;
 if s.age%2==0 {
  foam(b,s,"sys_water_walk",0.59*volume,1.6,angle+flip*24.,1.32);
 }else{
  // Alternate the two sides of the wake, leaving the leading edge readable.
  let mut lip=s;
  let speed=(s.vx*s.vx+s.vy*s.vy).sqrt().max(0.01);
  lip.x-=flip*1.95*s.vy/speed;
  lip.y+=flip*1.95*s.vx/speed;
  foam(b,lip,"sys_water_walk",0.39*volume,1.,angle-flip*56.,1.17);
 }
 if s.age%4==1 {
  foam(b,s,"sys_water_landing",0.34*volume,0.4,angle-flip*15.,1.42);
 }
}
unsafe fn splash(b:B,s:Drop){
 let volume=0.84+0.22*s.power;
 if s.mist>0 {
  // Tall center with two fans spreading along the ground.
  foam(b,s,"sys_splash",0.46*volume,0.,0.,1.2);
  foam(b,s,"sys_water_landing",0.73*volume,0.,0.,1.);
  for side in [-1.,1.] {
   let mut edge=s;
   edge.x+=side*2.1;
   foam(b,edge,"sys_water_walk",0.63*volume,0.,-side*62.,1.15);
  }
 }else{
  foam(b,s,"sys_water_landing",0.61*volume,0.,35.,1.15);
  foam(b,s,"sys_water_walk",0.81*volume,0.,-68.,1.12);
 }
}
pub unsafe fn cleanup(w:&mut Weapon,i:usize)->L2CValue{
 let b=w.module_accessor;let s=POOL[i];POOL[i]=EMPTY;
 if s.mist==0 && s.age>0 && s.age<64{splash(b,s);}

 ModelModule::set_alpha(b,1.);
 show(b,false);0.into()
}
pub unsafe fn launch(w:&mut Weapon,i:usize)->L2CValue{
 let b=w.module_accessor;
 POOL[i].id=(*b).battle_object_id;POOL[i].team=TeamModule::team_no(b);
 LinkModule::remove_model_constraint(b,true);
 HitModule::set_whole(b,app::HitStatus(*HIT_STATUS_OFF),0);JostleModule::set_status(b,false);
 GroundModule::set_collidable(b,false);KineticModule::unable_energy_all(b);KineticModule::clear_speed_all(b);
 GroundModule::correct(b,app::GroundCorrectKind(*GROUND_CORRECT_KIND_NONE));
 PostureModule::set_scale(b,1.30,false);
 VisibilityModule::set_whole(b,true);crate::bull::hide(b);
 for n in ["pushpipe","pushpipeshape","pullblock","pullblockshape"]{ModelModule::set_mesh_visibility(b,Hash40::new(n),false);}
 show(b,true);
 ModelModule::set_alpha(b,0.52);
 tick(w);w.fastshift(L2CValue::Ptr(tick as *const () as _))
}
unsafe extern "C" fn tick(w:&mut Weapon)->L2CValue{
 let b=w.module_accessor;let Some(i)=index(b) else{return 0.into()};
 let mut s=POOL[i];
 if s.mist>0 {
  if StopModule::is_stop(b){return 0.into()}
  if s.mist>=3 {
   println!("[spray] wind hit {}",AttackModule::is_infliction_status(b,*COLLISION_KIND_MASK_HIT));
   crate::blocks::erase(w);
  }else{s.mist+=1;POOL[i]=s;}
  return 0.into()
 }
 let team=TeamModule::team_no(b);let reflected=ReflectModule::is_reflect(b);
 if team!=s.team || (reflected && !s.reflect){
  s.team=team;s.vx*= -1.18;s.vy=1.05;PostureModule::set_lr(b,s.vx.signum());PostureModule::update_rot_y_lr(b);
 }
 s.reflect=reflected;
 if StopModule::is_stop(b) && s.age>0 {POOL[i]=s;return 0.into()}
 if s.age>0{
  if !reflected && AttackModule::is_infliction_status(b,*COLLISION_KIND_MASK_HIT | *COLLISION_KIND_MASK_SHIELD){
   println!("[spray] direct {}",s.x);
   crate::blocks::erase(w);return 0.into()
  }
  s.vy=(s.vy-0.202).max(-3.6);
  let mut point=Vector2f{x:0.,y:0.};
  let start=Vector2f{x:s.x,y:s.y};
  let delta=Vector2f{x:s.vx,y:s.vy+if s.vy<0. {-2.75}else{0.}};
  if s.age>=64 {crate::blocks::erase(w);return 0.into()}
  if GroundModule::ray_check_hit_pos(b,&start,&delta,&mut point,s.vy<0.){
   // On terrain the damaging ball becomes a three-tick, zero-damage gust.
   AttackModule::clear_all(b);
   show(b,false);
   s.x=point.x;s.y=point.y;s.mist=1;POOL[i]=s;
   PostureModule::set_pos(b,&Vector3f{x:s.x,y:s.y,z:s.z});
   PostureModule::set_scale(b,1.,false);
   splash(b,s);
   strike(w,hit(0,0,0.,12,100,22+(16.*s.power) as i32,6.5,1.5,0.,0.,0.,0.),Kind::SprayWind);
   println!("[spray] mist {} {}",s.x,s.y);
   return 0.into()
  }
  s.x+=s.vx;s.y+=s.vy;
 }
 PostureModule::set_pos(b,&Vector3f{x:s.x,y:s.y,z:s.z});
 if s.age==0{
  PostureModule::set_lr(b,s.vx.signum());PostureModule::update_rot_y_lr(b);
  strike(w,hit(0,0,1.5+2.*s.power,26,22,20+(24.*s.power) as i32,2.65,0.,0.,0.,0.65,0.),Kind::Water);
  AttackModule::set_optional_hit_effect(b,0,Hash40::new("sys_water_landing"));
 }
 surface(b,s);
 s.age+=1;POOL[i]=s;0.into()
}


use smash::lua2cpp::L2CFighterCommon as Fighter;
use smashline::{Main,Init,Exec,End,StatusLine};

#[derive(Clone,Copy)]
struct Tank {owner:u32, fill:f32}
static mut TANKS:[Tank;8]=[Tank{owner:NONE,fill:0.};8];
unsafe fn ours(b:B)->bool{WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_COLOR)==120}
unsafe fn slot(b:B)->usize{
 let i=WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_ENTRY_ID).clamp(0,7) as usize;
 let id=(*b).battle_object_id;
 if TANKS[i].owner!=id { TANKS[i]=Tank{owner:id,fill:0.}; }
 i
}
unsafe extern "C" fn reset(f:&mut Fighter){
 let b=f.module_accessor;
 if ours(b) && matches!(StatusModule::status_kind(b),k if k==*FIGHTER_STATUS_KIND_DEAD || k==*FIGHTER_STATUS_KIND_ENTRY || k==*FIGHTER_STATUS_KIND_REBIRTH){TANKS[slot(b)].fill=0.;}
}
unsafe fn grounded(b:B)->bool{StatusModule::situation_kind(b)==*SITUATION_KIND_GROUND}
unsafe fn physics(b:B){
 let g=grounded(b);
 GroundModule::correct(b,app::GroundCorrectKind(if g{*GROUND_CORRECT_KIND_GROUND_CLIFF_STOP}else{*GROUND_CORRECT_KIND_AIR}));
 KineticModule::change_kinetic(b,if g{*FIGHTER_KINETIC_TYPE_GROUND_STOP}else{*FIGHTER_KINETIC_TYPE_FALL});
}
unsafe fn play(b:B,charge:bool,blend:f32){
 let name=if charge{"water_charge"}else if grounded(b){"special_n"}else{"special_air_n"};
 println!("[water] {} fill {}",name,TANKS[slot(b)].fill);
 MotionModule::change_motion(b,Hash40::new(name),0.,1.,false,blend,false,false);
}
unsafe extern "C" fn start(f:&mut Fighter)->L2CValue{
 let b=f.module_accessor;
 if !ours(b){return crate::pipe::original(f,StatusLine::Main,*FIGHTER_STATUS_KIND_SPECIAL_N)}
 physics(b);
 play(b,TANKS[slot(b)].fill==0.,0.);
 f.sub_shift_status_main(L2CValue::Ptr(water_loop as *const () as _))
}
// Time the spray to the three pulses at the tip, before each swallow.
unsafe fn intake(b:B,frame:f32){
 let prev=MotionModule::prev_frame(b);
 for (beat,size) in [(31.,0.8),(56.,0.92),(90.,1.)]{
  for (lead,kind,scale,dx,dy) in [
   (9.,"sys_water_walk",0.57,2.7,-1.35),
   (5.,"sys_water_landing",0.40,1.45,-0.85),
   (1.,"sys_water_walk",0.40,0.35,-0.45)
  ]{
   let cue=beat-lead;
   if prev>=cue || frame<cue {continue}
   let mut tip=*PostureModule::pos(b);
   ModelModule::joint_global_position(b,Hash40::new("nose_8"),&mut tip,true);
   tip.x+=PostureModule::lr(b)*dx;
   tip.y+=dy;
   let rot=Vector3f{x:0.,y:0.,z:0.};
   let fx=EffectModule::req(b,Hash40::new(kind),&tip,&rot,scale*size,0,-1,false,0) as u32;
   if fx!=0 && fx!=u32::MAX {
    EffectModule::set_rgb(b,fx,0.38,0.90,1.48);
    EffectModule::set_rate(b,fx,1.25);
   }
   println!("[intake] {} {} {} height {}",frame,kind,fx,tip.y);
  }
 }
}

unsafe extern "C" fn water_loop(f:&mut Fighter)->L2CValue{
 let b=f.module_accessor;
 if StatusModule::is_situation_changed(b){physics(b);}
 let g=grounded(b);
 let mut next=if g{*FIGHTER_STATUS_KIND_WAIT}else{*FIGHTER_STATUS_KIND_FALL};
 let mut done=MotionModule::is_end(b);
 if MotionModule::motion_kind(b)==Hash40::new("water_charge").hash {
  let frame=MotionModule::frame(b);
  if !StopModule::is_stop(b){intake(b,frame);}
  if frame>=3. {
   TANKS[slot(b)].fill=(frame/119.).min(1.);
   if ControlModule::check_button_trigger(b,*CONTROL_PAD_BUTTON_SPECIAL){play(b,false,3.);return 0.into()}
   if ControlModule::check_button_trigger(b,*CONTROL_PAD_BUTTON_GUARD){
    if g{next=*FIGHTER_STATUS_KIND_GUARD_ON;} done=true;
   }else if ControlModule::check_button_trigger(b,*CONTROL_PAD_BUTTON_JUMP){
    if g{next=*FIGHTER_STATUS_KIND_JUMP_SQUAT;done=true;}
    else if WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_JUMP_COUNT)<WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_JUMP_COUNT_MAX){next=*FIGHTER_STATUS_KIND_JUMP_AERIAL;done=true;}
   }
  }
 }
 if done{f.change_status(next.into(),false.into());return 1.into()}
 0.into()
}
macro_rules! passthrough_water {
 ($name:ident,$line:ident)=>{unsafe extern "C" fn $name(f:&mut Fighter)->L2CValue{
  if ours(f.module_accessor){0.into()}else{crate::pipe::original(f,StatusLine::$line,*FIGHTER_STATUS_KIND_SPECIAL_N)}
 }};
}
passthrough_water!(init,Init);
passthrough_water!(exec,Exec);
passthrough_water!(end,End);
pub unsafe fn register(){
 for specific in [true,false]{
  let mut agent=Agent::new("luigi");
  if specific{agent.set_costume(vec![120]);}else{agent.on_line(Main,reset);}
  let k=*FIGHTER_STATUS_KIND_SPECIAL_N;
  agent.status(Init,k,init).status(Main,k,start).status(Exec,k,exec).status(End,k,end).install();
 }
}
