use super::*;
use smash::lua2cpp::{L2CFighterCommon as Fighter,L2CWeaponCommon as Weapon};
use smash::phx::{Vector2f,Vector3f};
use smashline::{Main,Init,Exec,End,StatusLine};
#[derive(Clone,Copy,PartialEq)]
enum Phase{Entry,Run,Jump,Fall,Land,Stun}
impl Phase{
 fn data(self)->(&'static str,&'static str,&'static [(f32,f32)]){
  use crate::ride::*;
  match self{
   Phase::Entry=>("ride_entry","bull_entry",&ENTRY),
   Phase::Run=>("ride_run","bull_run",&RUN),
   Phase::Jump=>("ride_jump","bull_jump",&JUMP),
   Phase::Fall=>("ride_fall","bull_fall",&FALL),
   Phase::Land=>("ride_land","bull_land",&LAND),
   Phase::Stun=>("ride_stun","bull_stun",&STUN),
  }
 }
}
impl Bull{
 fn advance(&mut self){
  let (next,frame)=if self.stun>0{(Phase::Stun,(self.stun-1) as usize)}
  else if self.age<120{(Phase::Entry,self.age as usize)}
  else if self.air>0{
   let a=(self.air-1) as usize;
   if a<17{(Phase::Jump,a)}else{(Phase::Fall,if a<57{a-17}else{20+(a-37)%20})}
  }else if self.phase==Phase::Jump || self.phase==Phase::Fall{(Phase::Land,0)}
  else if self.phase==Phase::Land && self.frame+1<8{(Phase::Land,self.frame+1)}
  else if self.phase==Phase::Land{(Phase::Run,10)}
  else if self.phase==Phase::Run{(Phase::Run,(self.frame+1)%20)}
  else if self.age<130{(Phase::Entry,self.age as usize)}
  else{(Phase::Run,0)};
  self.phase=next;self.frame=frame;
 }
 unsafe fn play(self,b:B,player:bool){
  let (rider,bull,offsets)=self.phase.data();
  let name=if player{rider}else if self.d<0.{
   match self.phase{
    Phase::Entry=>"bull_entry_l",Phase::Run=>"bull_run_l",
    Phase::Jump=>"bull_jump_l",Phase::Fall=>"bull_fall_l",
    Phase::Land=>"bull_land_l",Phase::Stun=>"bull_stun_l",
   }
  }else{bull};
  // Keep tracking the saddle while the dismount clip runs on its own clock.
  let rising=player && MotionModule::motion_kind(b)==Hash40::new("rushexit").hash;
  if !rising && MotionModule::motion_kind(b)!=Hash40::new(name).hash{
   motion(b,name);
   println!("[ride] {} t {} length {} attached {}",name,self.age,MotionModule::end_frame(b),self.ride);
  }
  if !rising {MotionModule::set_frame(b,self.frame as f32,false);}
  if self.age>=115 {
   ModelModule::set_joint_rotate(b,Hash40::new("rot"),&Vector3f{x:-self.pitch.to_degrees(),y:0.,z:0.},app::MotionNodeRotateCompose{_address:*MOTION_NODE_ROTATE_COMPOSE_NONE as u8},app::MotionNodeRotateOrder{_address:*MOTION_NODE_ROTATE_ORDER_XYZ as u8});
  }
  if player && self.age>46{
   let (dx,dy)=offsets[self.frame];
   let (sn,cs)=self.pitch.sin_cos();
   let (dx,dy)=(dx*cs-dy*sn,dx*sn+dy*cs);
   PostureModule::set_pos(b,&Vector3f{x:self.x+dx*self.d,y:self.y+dy,z:PostureModule::pos_z(b)});
   KineticModule::clear_speed_all(b);
  }
 }
}

type B=*mut app::BattleObjectModuleAccessor;
const NONE:u32=u32::MAX;
#[derive(Clone,Copy)]
struct Bull{deck:u32,pitch:f32,phase:Phase,owner:u32,id:u32,x:f32,y:f32,d:f32,age:i32,air:i32,vy:f32,ride:bool,stun:i32,frame:usize,hit:bool}
const EMPTY:Bull=Bull{deck:NONE,pitch:0.,phase:Phase::Entry,owner:NONE,id:NONE,x:0.,y:0.,d:1.,age:0,air:-1,vy:0.,ride:false,stun:0,frame:0,hit:false};
static mut HERD:[Bull;8]=[EMPTY;8];
unsafe fn ours(b:B)->bool{WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_COLOR)==120}
unsafe fn slot(b:B)->usize{WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_ENTRY_ID) as usize}
// The native fireball can be consumed on hit. Only the invisible
// attack article carries an attack. The visible mount always owns physics.
#[derive(Clone,Copy)]
struct Carrier{horns:bool,owner:u32,mount:u32,id:u32}
const INACTIVE:Carrier=Carrier{horns:false,owner:NONE,mount:NONE,id:NONE};
static mut CARRIERS:[Carrier;8]=[INACTIVE;8];
unsafe fn carrier_index(b:B)->Option<usize>{
 (0..8).find(|&i|CARRIERS[i].id==(*b).battle_object_id)
}
unsafe fn stop_attack(i:usize){
 let id=CARRIERS[i].id;
 if id!=NONE && app::sv_battle_object::is_active(id){
  AttackModule::clear_all(app::sv_battle_object::module_accessor(id));
 }
}
unsafe extern "C" fn follow(w:&mut Weapon)->L2CValue{
 let b=w.module_accessor;
 let Some(i)=carrier_index(b) else{return 0.into()};
 let c=CARRIERS[i];let s=HERD[i];
 if s.id!=c.mount || s.owner!=c.owner || s.stun>0 || s.age>258 || !app::sv_battle_object::is_active(c.mount) ||
    AttackModule::is_infliction_status(b,*COLLISION_KIND_MASK_ALL){
  crate::blocks::erase(w);CARRIERS[i]=INACTIVE;return 0.into();
 }
 // Anchor the free bull's attack in world space ahead of its back.
 // A mid-charge dismount replaces the existing ID without resetting its hit list.
 let free=!s.ride;
 let (x,y)=if free {(s.x+s.d*11.5,s.y+7.5)}else{(s.x,s.y)};
 PostureModule::set_pos(b,&Vector3f{x,y,z:0.});
 if s.age>120 && (!s.hit || (free && !c.horns)){
  // Same power mounted and free. Only the contact volume changes on dismount.
  let (radius,height,near,far)=if free {(5.8,0.,0.,0.)}else{(6.7,9.,3.,11.)};
  // The free platform keeps moving in hitstop. Release the victim before
  // the solid underside overtakes them and reverses their launch.
  let hitlag=if free {0.35}else{1.};
  let h=hit(1,2,22.,40,98,25,radius,height,near,far,hitlag,0.);
  strike(w,h,Kind::Bull);
  CARRIERS[i].horns=free;
  HERD[i].hit=true;
  println!("[rush] carrier armed {} age {}",c.id,s.age);
 }
 0.into()
}
pub unsafe fn pending(b:B)->Option<usize>{
 let o=WorkModule::get_int(b,*WEAPON_INSTANCE_WORK_ID_INT_LINK_OWNER) as u32;
 (0..8).find(|&i|o!=NONE && ((HERD[i].owner==o && HERD[i].id==NONE)||(CARRIERS[i].owner==o && CARRIERS[i].id==NONE)))
}
pub unsafe fn index(b:B)->Option<usize>{(0..8).find(|&i|HERD[i].id==(*b).battle_object_id || CARRIERS[i].id==(*b).battle_object_id)}
pub unsafe fn hide(b:B){set_bull_visible(b,false);}
unsafe fn set_bull_visible(b:B,visible:bool){
 for j in ["bull0","bull1","bull2","bull3","bull4","bull5","bull6","bull0shape","bull1shape","bull2shape","bull3shape","bull4shape","bull5shape","bull6shape"]{
 ModelModule::set_mesh_visibility(b,Hash40::new(j),visible);}
}
unsafe fn motion(b:B,n:&str){MotionModule::change_motion(b,Hash40::new(n),0.,0.,false,0.,false,false);}
const PUSH_OFF:f32=10.;
unsafe fn leave(f:&mut Fighter,jump:bool)->L2CValue{
 let b=f.module_accessor;
 let i=slot(b);if i<8{HERD[i].ride=false;}
 JostleModule::set_status(b,true);
 ControlModule::clear_command(b,true);
 if jump{
  println!("[rush] dismount jumps={}",WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_JUMP_COUNT));
  crate::flight::launch(b,2.22,0.117);
  // Continue through takeoff without restarting the jump or spending a double jump.
  println!("[rush] airborne exit frame {}",MotionModule::frame(b));
  return f.sub_shift_status_main(L2CValue::Ptr(kickoff as *const () as _));
 }else{
  f.change_status((if StatusModule::situation_kind(b)==*SITUATION_KIND_GROUND{*FIGHTER_STATUS_KIND_WAIT}else{*FIGHTER_STATUS_KIND_FALL}).into(),false.into());
 }
 1.into()
}
unsafe extern "C" fn kickoff(f:&mut Fighter)->L2CValue{
 let b=f.module_accessor;
 if f.sub_transition_group_check_air_cliff().get_bool(){return 1.into();}
 if StatusModule::situation_kind(b)==*SITUATION_KIND_GROUND{
  f.change_status((*FIGHTER_STATUS_KIND_LANDING).into(),false.into());return 1.into();
 }
 if MotionModule::is_end(b)||MotionModule::frame(b)>=PUSH_OFF+18.{
  println!("[rush] release to fall jumps={}",WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_JUMP_COUNT));
  f.change_status((*FIGHTER_STATUS_KIND_FALL).into(),false.into());return 1.into();
 }
 0.into()
}
unsafe extern "C" fn start(f:&mut Fighter)->L2CValue{
 let b=f.module_accessor;
 if !ours(b){return crate::pipe::original(f,StatusLine::Main,*FIGHTER_STATUS_KIND_SPECIAL_S);}
 // Changing straight back to Fall/Wait inside status entry can recursively
 // re-enter status selection on the same input. Use the same short
 // command-clearing return as an unavailable Pipe Push.
 let i=slot(b);if i>=8{return crate::pipe::defer(f);}
 let prev=HERD[i];
 if prev.id!=NONE && app::sv_battle_object::is_active(prev.id){
  println!("[rush] deferred repeat while active age {}",prev.age);
  return crate::pipe::defer(f);
 }
 crate::pipe::retire_solid(&mut HERD[i].deck);
 let ground=StatusModule::situation_kind(b)==*SITUATION_KIND_GROUND;
 KineticModule::change_kinetic(b,if ground{*FIGHTER_KINETIC_TYPE_GROUND_STOP}else{*FIGHTER_KINETIC_TYPE_AIR_STOP});
 KineticModule::clear_speed_all(b);
 let d=PostureModule::lr(b);
 HERD[i]=Bull{owner:(*b).battle_object_id,x:PostureModule::pos_x(b),y:PostureModule::pos_y(b),d,ride:true,air:if ground{-1}else{0},..EMPTY};
 motion(b,"ride_entry");
 println!("[rush] start {} ground {} motion {} frames {}",i,ground,MotionModule::motion_kind(b),MotionModule::end_frame(b));
 ArticleModule::generate_article(b,*FIGHTER_LUIGI_GENERATE_ARTICLE_FIREBALL,false,-1);
 if HERD[i].id==NONE{HERD[i]=EMPTY;return crate::pipe::defer(f);}
 f.sub_shift_status_main(L2CValue::Ptr(riding as *const () as _))
}
pub unsafe fn resume(b:B){
 if !ours(b){return;}
 let i=slot(b);if i>=8{return;}
 let s=HERD[i];
 if s.owner!=(*b).battle_object_id || s.id==NONE{return;}
 if !app::sv_battle_object::is_active(s.id){HERD[i]=EMPTY;return;}
 if s.age<116 || s.age>=258 || s.stun!=0 || s.hit || CARRIERS[i].owner!=NONE{return;}
 CARRIERS[i]=Carrier{horns:false,owner:s.owner,mount:s.id,id:NONE};
 ArticleModule::generate_article(b,*FIGHTER_LUIGI_GENERATE_ARTICLE_FIREBALL,false,-1);
 if CARRIERS[i].id==NONE{CARRIERS[i]=INACTIVE;}
}
unsafe extern "C" fn riding(f:&mut Fighter)->L2CValue{
 let b=f.module_accessor;let i=slot(b);
 if i>=8{return leave(f,false);}
 resume(b);let s=HERD[i];
 let rising=MotionModule::motion_kind(b)==Hash40::new("rushexit").hash;
 if !s.ride || s.id==NONE || !app::sv_battle_object::is_active(s.id){
  // A late jump request must survive the last few ticks of the ride.
  if rising && s.owner==(*b).battle_object_id && s.stun==0 {
   if MotionModule::frame(b)<PUSH_OFF {return 0.into();}
   return leave(f,true);
  }
  return leave(f,false);
 }
 if s.age>46 && StatusModule::situation_kind(b)!=*SITUATION_KIND_AIR{
  StatusModule::set_situation_kind(b,app::SituationKind(*SITUATION_KIND_AIR),true);
  GroundModule::correct(b,app::GroundCorrectKind(*GROUND_CORRECT_KIND_AIR));
  KineticModule::change_kinetic(b,*FIGHTER_KINETIC_TYPE_AIR_STOP);
  KineticModule::clear_speed_all(b);
  JostleModule::set_status(b,false);
 }
 // The article continues moving the rider until the takeoff key.
 if rising {
  if MotionModule::frame(b)>=PUSH_OFF {return leave(f,true);}
  return 0.into();
 }
 if s.age>64 && (ControlModule::check_button_trigger(b,*CONTROL_PAD_BUTTON_JUMP)||ControlModule::check_button_trigger(b,*CONTROL_PAD_BUTTON_JUMP_MINI)){
  ControlModule::clear_command(b,true);
  MotionModule::change_motion(b,Hash40::new("rushexit"),0.,1.,false,3.,false,false);
  println!("[rush] push-off age {}",s.age);
 }
 0.into()
}
unsafe extern "C" fn end(f:&mut Fighter)->L2CValue{
 let b=f.module_accessor;
 if !ours(b){return crate::pipe::original(f,StatusLine::End,*FIGHTER_STATUS_KIND_SPECIAL_S);}
 let i=slot(b);if i<8{HERD[i].ride=false;}
 JostleModule::set_status(b,true);0.into()
}
unsafe extern "C" fn init(f:&mut Fighter)->L2CValue{
 if !ours(f.module_accessor){return crate::pipe::original(f,StatusLine::Init,*FIGHTER_STATUS_KIND_SPECIAL_S);}0.into()
}
unsafe extern "C" fn exec(f:&mut Fighter)->L2CValue{
 if !ours(f.module_accessor){return crate::pipe::original(f,StatusLine::Exec,*FIGHTER_STATUS_KIND_SPECIAL_S);}0.into()
}
pub unsafe fn spawn(w:&mut Weapon)->L2CValue{
 let b=w.module_accessor;let i=pending(b).unwrap();let d=HERD[i].d;
 let carrier=CARRIERS[i].owner!=NONE && CARRIERS[i].id==NONE && HERD[i].id!=NONE;
 if carrier{CARRIERS[i].id=(*b).battle_object_id;}else{HERD[i].id=(*b).battle_object_id;}
 LinkModule::remove_model_constraint(b,true);
 HitModule::set_whole(b,app::HitStatus(*HIT_STATUS_OFF),0);JostleModule::set_status(b,false);
 GroundModule::set_collidable(b,false);KineticModule::unable_energy_all(b);KineticModule::clear_speed_all(b);
 GroundModule::correct(b,app::GroundCorrectKind(*GROUND_CORRECT_KIND_NONE));
 PostureModule::set_lr(b,d);PostureModule::update_rot_y_lr(b);PostureModule::set_scale(b,1.,false);
 if carrier{
  VisibilityModule::set_whole(b,false);
  println!("[rush] carrier {} follows {}",CARRIERS[i].id,HERD[i].id);
  follow(w);return w.fastshift(L2CValue::Ptr(follow as *const () as _));
 }
 VisibilityModule::set_whole(b,true);motion(b,if d<0.{"bull_entry_l"}else{"bull_entry"});
 // Fireball objects are pooled. A previous block or pipe disabled these
 // meshes individually, so whole-object visibility alone is insufficient.
 set_bull_visible(b,true);
 for n in ["pushpipe","pushpipeshape","pullblock","pullblockshape"]{ModelModule::set_mesh_visibility(b,Hash40::new(n),false);}
 println!("[rush] article {} motion {} frames {}",HERD[i].id,MotionModule::motion_kind(b),MotionModule::end_frame(b));
 tick(w);w.fastshift(L2CValue::Ptr(tick as *const () as _))
}
pub unsafe fn cleanup(w:&mut Weapon)->L2CValue{
 if let Some(i)=carrier_index(w.module_accessor){
  println!("[rush] carrier end age {}",HERD[i].age);
  CARRIERS[i]=INACTIVE;
 }else if let Some(i)=index(w.module_accessor){crate::pipe::retire_solid(&mut HERD[i].deck);stop_attack(i);HERD[i]=EMPTY;}
 0.into()
}
unsafe fn floor(b:B,x:f32,y:f32,depth:f32)->Option<f32>{
 let mut p=Vector2f{x:0.,y:0.};
 if GroundModule::ray_check_hit_pos(b,&Vector2f{x,y},&Vector2f{x:0.,y:-depth},&mut p,true){Some(p.y)}else{None}
}
// Walk short connected segments to avoid treating a steep ramp as either
// a wall at chest height or a hole directly below the next hoof.
unsafe fn surface(b:B,x:f32,y:f32,dx:f32)->Option<f32>{
 let steps=dx.abs().ceil().max(1.) as i32;
 let climb=2.05*dx.abs()/(steps as f32)+0.22;
 let mut h=y;
 for j in 1..=steps{
  h=floor(b,x+dx*j as f32/steps as f32,h+climb,2.*climb)?;
 }
 Some(h)
}
unsafe fn blocked(b:B,s:&Bull)->bool{
 let mut hit=Vector2f{x:0.,y:0.};
 if !GroundModule::ray_check_hit_pos(b,&Vector2f{x:s.x,y:s.y+7.},&Vector2f{x:s.d*11.,y:0.},&mut hit,false){return false;}
 if s.air>=0{return true;}
 let dx=hit.x-s.x;
 // There must be a real climb all the way to the contact. A low floor
 // that continues underneath a wall cannot qualify as a ramp.
 !matches!(surface(b,s.x,s.y,dx+s.d*0.35),Some(h) if h>=s.y+6.1)
}
unsafe fn impact(b:B,s:&Bull){
 let p=Vector3f{x:s.x+s.d*10.,y:s.y+9.,z:2.};
 let r=Vector3f{x:0.,y:0.,z:0.};
 EffectModule::req(b,Hash40::new("sys_smash_flash"),&p,&r,1.35,0,0,false,0);
 println!("[terrain] wall x {} y {} speed {}",s.x,s.y,s.vy);
}
unsafe fn rebound(b:B,s:&mut Bull){
 let j=s.stun-1;
 if (4..=18).contains(&j){
  let back=-s.d*(19-j) as f32*0.105;
  if GroundModule::ray_check(b,&Vector2f{x:s.x,y:s.y+5.},&Vector2f{x:back-s.d*5.,y:0.},false)==0{
   if s.air>=0{s.x+=back;}
   else if let Some(h)=surface(b,s.x,s.y,back){s.x+=back;s.y=h;}
  }
 }
 if s.air>=0{
  s.vy=(s.vy-0.14).max(-3.8);
  if let Some(h)=floor(b,s.x,s.y+0.15,0.35+(-s.vy).max(0.)){s.y=h;s.air=-1;s.vy=0.;}
  else{s.y+=s.vy;}
 }
 if j==18 && s.air<0{
  EffectModule::req(b,Hash40::new("sys_landing_smoke"),&Vector3f{x:s.x,y:s.y,z:0.},&Vector3f{x:0.,y:0.,z:0.},1.4,0,0,false,0);
 }
}
unsafe extern "C" fn tick(w:&mut Weapon)->L2CValue{
 let b=w.module_accessor;let i=match index(b){Some(i)=>i,None=>return 0.into()};
 let mut s=HERD[i];
 if StopModule::is_stop(b){return 0.into();}
 let t=s.age;
 let valid=app::sv_battle_object::is_active(s.owner);
 let dead=!valid || {let o=app::sv_battle_object::module_accessor(s.owner);let st=StatusModule::status_kind(o);st==*FIGHTER_STATUS_KIND_DEAD||st==*FIGHTER_STATUS_KIND_REBIRTH||st==*FIGHTER_STATUS_KIND_ENTRY};
 if dead || t>=258 || s.stun!=0 || s.ride || t<60 {
  crate::pipe::retire_solid(&mut s.deck);
 }
 // Continue only the visible article after the original ride timer.
 let wall=s.stun>84;
 if !dead && s.air<0 && (wall || (t>=258 && s.stun==0)) {
  let j=if wall{s.stun-85}else{t-258};
  if j < if wall{48}else{58} {
   if j==0 {s.ride=false;stop_attack(i);}
   if !wall && j<16 && !blocked(b,&s){
    let dx=s.d*1.85*(1.-j as f32/16.).powi(2);
    if let Some(y)=surface(b,s.x,s.y,dx){
     s.x+=dx;s.y=y;
    }
   }
   let a=surface(b,s.x,s.y,s.d*6.).unwrap_or(s.y);
   let z=surface(b,s.x,s.y,-s.d*6.).unwrap_or(s.y);
   s.pitch+=0.5*(((a-z)/12.).atan().clamp(-0.78,0.78)-s.pitch);
   PostureModule::set_pos(b,&Vector3f{x:s.x,y:s.y,z:0.});
   let name=match (wall,s.d<0.){(false,false)=>"bull_exit",(false,true)=>"bull_exit_l",(true,false)=>"bull_retreat",(true,true)=>"bull_retreat_l"};
   if j==0{
    motion(b,name);
    println!("[rush] finish {} length {} at {}",name,MotionModule::end_frame(b),t);
   }
   MotionModule::set_frame(b,j as f32,false);
   ModelModule::set_joint_rotate(b,Hash40::new("rot"),&Vector3f{x:-s.pitch.to_degrees(),y:0.,z:0.},app::MotionNodeRotateCompose{_address:*MOTION_NODE_ROTATE_COMPOSE_NONE as u8},app::MotionNodeRotateOrder{_address:*MOTION_NODE_ROTATE_ORDER_XYZ as u8});
   if !wall && (j==3 || j==9){
    let p=Vector3f{x:s.x+s.d*5.,y:s.y+0.3,z:1.};
    let r=Vector3f{x:0.,y:if s.d<0.{180.}else{0.},z:0.};
    EffectModule::req(b,Hash40::new("sys_dash_smoke"),&p,&r,0.78,0,0,false,0);
   }
   s.age+=1;if wall{s.stun+=1;}HERD[i]=s;return 0.into();
  }
 }
 if dead || (!s.ride && t<60) || (t>=258 && s.stun==0) || s.y< -120. || s.stun>84{
  println!("[rush] expire {} {}",s.id,t);
  stop_attack(i);crate::blocks::erase(w);HERD[i]=EMPTY;return 0.into();
 }
 if t>=120 && s.stun==0 {
  let speed=if s.air<0{1.85*((t-119) as f32/10.).min(1.)}else{1.72};
  if blocked(b,&s){impact(b,&s);s.vy=0.;
   s.stun=1;crate::pipe::retire_solid(&mut s.deck);stop_attack(i);
  }else{
   s.x+=s.d*speed;
   if s.air<0{
    if let Some(y)=surface(b,s.x-s.d*speed,s.y,s.d*speed){s.y=y;}
    else{s.air=0;s.vy=1.55;println!("[rush] edge {} {}",s.x,s.y);}
   }
   if s.air>=0{
    s.y+=s.vy;
    if s.vy<0.{
     if let Some(y)=floor(b,s.x,s.y-s.vy+0.2,-s.vy+0.3){s.y=y;s.air=-1;s.vy=0.;}
    }
    if s.air>=0{s.air+=1;s.vy=(s.vy-0.094).max(-3.8);}
   }
  }
 }
 if s.stun>0{rebound(b,&mut s);}
 let slope=if s.air<0 && s.stun==0 && t>=116 {
  let ahead=surface(b,s.x,s.y,s.d*6.).unwrap_or(s.y);
  let behind=surface(b,s.x,s.y,-s.d*6.).unwrap_or(s.y);
  ((ahead-behind)/12.).atan().clamp(-0.78,0.78)
 }else{0.};
 s.pitch+=0.5*(slope-s.pitch);
 if s.pitch.abs()<0.003{s.pitch=0.;}
 if t>=120 && (t%5==0 || s.stun==1){println!("[terrain] {} x {} y {} pitch {} air {} stun {}",t,s.x,s.y,s.pitch,s.air,s.stun);}
 s.advance();
 if s.stun>0{s.stun+=1;}
 PostureModule::set_pos(b,&Vector3f{x:s.x,y:s.y,z:0.});
 s.play(b,false);
 update_deck(&mut s);
 if s.ride {
  let rider=app::sv_battle_object::module_accessor(s.owner);
  if StatusModule::status_kind(rider)==*FIGHTER_STATUS_KIND_SPECIAL_S && ours(rider) {
   s.play(rider,true);
  }
 }
 // Baked DashFast contacts in the ten-frame loop: fore at 0, hind at 3.
 if s.stun==0 && s.air<0 && (t==116 || (s.phase==Phase::Land && s.frame==0) || (s.phase==Phase::Run && (s.frame%10==0 || s.frame%10==3))){
  let rear=s.frame%10==3;
  let p=Vector3f{x:s.x-s.d*if rear{9.}else{4.},y:s.y+0.35-s.pitch.sin()*if rear{9.}else{4.},z:1.3};
  let rot=Vector3f{x:0.,y:if s.d<0.{180.}else{0.},z:0.};
  EffectModule::req(b,Hash40::new(if rear{"sys_dash_smoke"}else{"sys_run_smoke"}),&p,&rot,if rear{0.92}else{0.64},0,0,false,0);
 }

 if t%15==0{println!("[rush] t {} frame {} xy {} {} riding {}",t,s.frame,s.x,s.y,s.ride);}
 s.age+=1;HERD[i]=s;0.into()
}
pub unsafe fn register(){
 for specific in [true,false]{
  let mut a=Agent::new("luigi");if specific{a.set_costume(vec![120]);}
  let k=*FIGHTER_STATUS_KIND_SPECIAL_S;
  a.status(Init,k,init).status(Main,k,start).status(Exec,k,exec).status(End,k,end).install();
 }
}


// One native closed arched surface per free bull. The front edge ends
// behind the horns. Keep the underside above the bull's terrain probes.
unsafe fn update_deck(s:&mut Bull) {
 if s.ride || s.stun!=0 || !(60..258).contains(&s.age) {return;}
 let (_,_,track)=s.phase.data();
 let (dx,dy)=track[s.frame];
 let (sn,cs)=s.pitch.sin_cos();
 // Center the walkable arc over the back and brow in either direction.
 const HALF_WIDTH:f32=10.0;
 let x=s.x+s.d*(dx*cs-dy*sn+1.8);
 let y=s.y+(dx*sn+dy*cs).max(13.0);
 if s.deck==NONE || !app::sv_battle_object::is_active(s.deck) {
  s.deck=crate::pipe::spawn_solid(s.owner,x,y,HALF_WIDTH,5.,s.d);
  println!("[deck] create {} age {}",s.deck,s.age);
 }
 if s.deck!=NONE {
  crate::pipe::move_solid(s.deck,x,y);
  // Keep the individual crate hurtboxes off as well as the whole object.
  let deck=app::sv_battle_object::module_accessor(s.deck);
  HitModule::set_status_all(deck,app::HitStatus(*HIT_STATUS_OFF),0);
  if s.age%10==0 {println!("[deck] age {} x {} y {}",s.age,x,y);}
 }
}
