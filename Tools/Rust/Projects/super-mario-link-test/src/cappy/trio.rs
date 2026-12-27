use super::*;
#[path="cloud.rs"] pub(crate) mod cloud;
use smash::lua2cpp::L2CWeaponCommon as Weapon;
type B=*mut BattleObjectModuleAccessor;
const FIRE:u8=1;
const ICE:u8=2;
const CAT:u8=6;
const SOAP:u8=8;
const IRON:u8=9;
// Shared capture status. The bubble owns the timeout and dropping the
// projectile releases the victim even when interrupted by another move.
const CAUGHT:i32=0x2fa;
#[derive(Clone,Copy)]
struct Ball{owner:u32,id:u32,kind:u8,pos:Vector3f,vx:f32,vy:f32,age:u32,bounces:u8,held:bool,victim:u32,life:u32,team:u64,reflect:bool}
const NIL:Ball=Ball{owner:INVALID,id:INVALID,kind:0,pos:Vector3f{x:0.,y:0.,z:0.},vx:0.,vy:0.,age:0,bounces:0,held:false,victim:INVALID,life:0,team:0,reflect:false};
static mut BALLS:[Ball;16]=[NIL;16];
static mut CAST:[u8;8]=[0;8];

static mut PAW_FX:[u16;8]=[0;8];
static mut CLAWS:[[u32;2];8]=[[0;2];8];
static mut CONTACT_FRAME:[f32;8]=[0.;8];
static mut FROZEN:[bool;8]=[false;8];
unsafe fn claw_speed(b:B,i:usize,stop:bool){
 if FROZEN[i]==stop{return}
 FROZEN[i]=stop;
 for h in CLAWS[i]{
  if h!=0 && EffectModule::is_exist_effect(b,h){
   EffectModule::set_rate(b,h,if stop{0.}else{1.24});
   skyline::println!("[clawrate] {} freeze {}",h,stop);
  }
 }
}
static mut SENT:[bool;8]=[false;8];
pub(super) unsafe fn acting(i:usize)->bool{CAST[i]!=0}
unsafe fn motion(b:B,k:u8)->Hash40{
 let air=StatusModule::situation_kind(b)==*SITUATION_KIND_AIR;
 Hash40::new(match (k,air){(FIRE|ICE,false)=>"trio_ice",(FIRE|ICE,true)=>"trio_iceair",(IRON,false)=>"trio_shot",(IRON,true)=>"trio_shotair",(CAT,false)=>"cat_scratch",(CAT,true)=>"cat_scratchair",(_,false)=>"trio_bubble",_=>"trio_bubbleair"})
}
pub(super) unsafe fn begin(f:&mut L2CFighterCommon,i:usize,k:u8)->L2CValue{
 let b=f.module_accessor;
 CLAWS[i]=[0;2];FROZEN[i]=false;CAST[i]=k;SENT[i]=false;PAW_FX[i]=0;
 if k==7{return cloud::begin(f,i)}
 AttackModule::clear_all(b);throw::physics(b,false,f.lua_state_agent);
 MotionModule::change_motion(b,motion(b,k),0.,1.,false,3.,false,false);
 skyline::println!("[trio] start {} len {}",k,MotionModule::end_frame(b));
 f.sub_shift_status_main(L2CValue::Ptr(step as *const () as _))
}
pub(super) unsafe fn finish(b:B,i:usize){if CAST[i]==CAT{claw_speed(b,i,false);CLAWS[i]=[0;2];AttackModule::clear_all(b);} CAST[i]=0;SENT[i]=false;}
unsafe fn fx(b:B,n:&str,p:&Vector3f,size:f32){
 let handle=EffectModule::req(b,Hash40::new(n),p,&Vector3f{x:0.,y:0.,z:0.},size,0,-1,false,0) as u32;
 if n=="sys_smash_flash_s" && handle!=0 && handle!=u32::MAX{EffectModule::set_rgb(b,handle,0.15,0.78,1.65);}
}
unsafe fn sound(b:B,n:&str){SoundModule::play_se(b,Hash40::new(n),true,false,false,false,app::enSEType(0));}
unsafe extern "C" fn step(f:&mut L2CFighterCommon)->L2CValue{
 let b=f.module_accessor;let Some(i)=entry(b) else{return 0.into()};
 let k=CAST[i];let m=motion(b,k);
 if StopModule::is_stop(b){return 0.into()}
 if MotionModule::motion_kind(b)!=m.hash{
  throw::physics(b,false,f.lua_state_agent);
  MotionModule::change_motion_inherit_frame(b,m,-1.,1.,3.,false,false);
 }
 let frame=MotionModule::frame(b);
 if k==CAT {
  scratch(f,i,frame);
  if MotionModule::is_end(b){idle(b);}
  return 0.into()
 }
 if !SENT[i]&&frame>=match k{FIRE|ICE=>17.,IRON=>2.,SOAP=>41.,_=>9.}{
  SENT[i]=true;
  let owner=(*b).battle_object_id;
  if matches!(k,FIRE|ICE){
   ArticleModule::generate_article(b,*FIGHTER_MARIO_GENERATE_ARTICLE_FIREBALL,false,-1);
   sound(b,"se_mario_special_n01");
  }else if let Some(j)=(0..16).find(|&j|BALLS[j].owner==INVALID||!app::sv_battle_object::is_active(BALLS[j].id)){
   let mut p=*PostureModule::pos(b);let lr=PostureModule::lr(b);
   p.y+=if k==SOAP{10.5}else{7.5};p.x+=lr*if k==SOAP{9.}else{7.};
   BALLS[j]=Ball{owner,kind:k,pos:p,vx:lr*if k==IRON{0.}else{0.85},vy:if k==IRON{0.}else{0.08},held:k==IRON,..NIL};
   ArticleModule::generate_article(b,*FIGHTER_MARIO_GENERATE_ARTICLE_FIREBALL,false,-1);
   skyline::println!("[trio] spawn {} {}",k,BALLS[j].id);
   if BALLS[j].id==INVALID{BALLS[j]=NIL;}
   else if k==SOAP{
    skyline::println!("[trio] bubble release frame {} air {}",frame,StatusModule::situation_kind(b)==*SITUATION_KIND_AIR);sound(b,"se_common_water_hit");
    // Use the leading glove in either facing direction. Visual only.
    let mut right=[p;2];let mut left=[p;2];
    ModelModule::joint_global_position(b,Hash40::new("handr"),right.as_mut_ptr(),true);
    ModelModule::joint_global_position(b,Hash40::new("handl"),left.as_mut_ptr(),true);
    let mut palm=if (right[0].x-left[0].x)*lr>=0.{right[0]}else{left[0]};
    palm.x+=lr*1.0;palm.z+=1.5;
    fx(b,"sys_sleep",&palm,0.85);
   }

  }
 }
 if MotionModule::is_end(b){idle(b);}
 0.into()
}
unsafe fn pending(b:B)->Option<usize>{
 let id=WorkModule::get_int(b,*WEAPON_INSTANCE_WORK_ID_INT_LINK_OWNER) as u32;
 (0..16).find(|&j|BALLS[j].owner==id&&id!=INVALID&&BALLS[j].id==INVALID)
}
unsafe fn idx(b:B)->Option<usize>{(0..16).find(|&i|BALLS[i].id==(*b).battle_object_id)}
unsafe fn original(w:&mut Weapon,line:StatusLine)->L2CValue{
 type Query=extern "C" fn(*mut Weapon,StatusLine,i32)->Option<std::ptr::NonNull<()>>;
 let mut ptr=0usize;
 if skyline::nn::ro::LookupSymbol(&mut ptr,b"smashline_get_original_status\0".as_ptr() as _)==0 && ptr!=0{
  let get:Query=std::mem::transmute(ptr);
  if let Some(o)=get(w,line,0){let cb:unsafe extern "C" fn(&mut Weapon)->L2CValue=std::mem::transmute(o.as_ptr());return cb(w);}
 }
 0.into()
}
unsafe extern "C" fn pre(w:&mut Weapon)->L2CValue{
 if pending(w.module_accessor).is_none(){return original(w,StatusLine::Pre)}
 StatusModule::init_settings(w.module_accessor,app::SituationKind(*SITUATION_KIND_AIR),*WEAPON_KINETIC_TYPE_NORMAL,*GROUND_CORRECT_KIND_NONE as u32,app::GroundCliffCheckKind(0),false,*WEAPON_STATUS_WORK_KEEP_FLAG_ALL_FLAG,*WEAPON_STATUS_WORK_KEEP_FLAG_ALL_INT,*WEAPON_STATUS_WORK_KEEP_FLAG_ALL_FLOAT,0);0.into()
}
unsafe extern "C" fn init(w:&mut Weapon)->L2CValue{if pending(w.module_accessor).is_some(){0.into()}else{original(w,StatusLine::Init)}}
// Snapshot the flower at release. Native fireballs retain their own status,
// kinetic energies, damage falloff and lifetime even after reflection.
unsafe extern "C" fn exec(w:&mut Weapon)->L2CValue{
 let b=w.module_accessor;
 let Some(i)=idx(b) else{return original(w,StatusLine::Exec)};
 let mut ball=BALLS[i];
 if !matches!(ball.kind,FIRE|ICE){return 0.into()}
 let result=original(w,StatusLine::Exec);
 if StopModule::is_stop(b){return result}
 let p=*PostureModule::pos(b);

 if ball.kind==ICE{
  let h=EffectModule::get_last_handle(b) as u32;
  if h!=0 && h!=u32::MAX && EffectModule::is_exist_effect(b,h){EffectModule::set_rgb(b,h,0.02,0.65,3.0);}
  EffectModule::kill_all(b,0,true,true);
  // Native fire damage draws flames on the victim even with an optional
  // hit effect. Use a non-freezing impact and leave the attack numbers intact.
  for slot in 0..2 {
   if !AttackModule::is_attack(b,slot,false){continue}
   let data=AttackModule::attack_data(b,slot,false);
   if !data.is_null() && (*data).attr==Hash40::new("collision_attr_fire").hash {
    (*data).attr=Hash40::new("collision_attr_normal").hash;
   }
   AttackModule::set_optional_hit_effect(b,slot,Hash40::new("sys_hit_ice"));
  }

  if let Some(o)=object(ball.owner){
   // One crystal burst at the palm, independent of the projectile trail.
   if ball.age==0 {
    let palm=Vector3f{x:p.x+PostureModule::lr(b)*1.,y:p.y+2.8,z:p.z+3.};
    fx(o,"sys_hit_ice",&palm,0.30);
   }
   // Leave lingering vapor at successive world positions. The larger
   // crystal burst is reserved for a bounce or a fighter hit.
   {
    let h=EffectModule::req(o,Hash40::new("sys_erace_smoke"),&p,&Vector3f{x:0.,y:0.,z:0.},0.50,0,-1,false,0) as u32;
    if h!=0 && h!=u32::MAX {
     EffectModule::set_rgb(o,h,0.72,0.91,1.15);
     EffectModule::set_alpha(o,h,0.75);
     // Stretch each ice puff across 2.54x as many frames, independent of projectile speed.
     EffectModule::set_rate(o,h,0.65);
    }
   }


   if ball.age>0 && p.y>ball.pos.y && ball.vy<0. {
    let mut floor=Vector2f{x:0.,y:0.};
    if GroundModule::ray_check_hit_pos(b,&Vector2f{x:ball.pos.x,y:ball.pos.y+0.5},&Vector2f{x:0.,y:-4.},&mut floor,true){
     fx(o,"sys_ice_landing",&Vector3f{x:floor.x,y:floor.y,z:ball.pos.z},0.36);
    }
   }

  }
  ball.vy=p.y-ball.pos.y;ball.pos=p;
 }
 ball.age+=1; BALLS[i]=ball;
 result
}
unsafe extern "C" fn end(w:&mut Weapon)->L2CValue{
 let b=w.module_accessor;
 if let Some(i)=idx(b){let k=BALLS[i].kind;if k==7{cloud::end(BALLS[i].id);} BALLS[i]=NIL;
 if k==ICE && AttackModule::is_infliction_status(b,*COLLISION_KIND_MASK_HIT){
  if let Some(o)=object(WorkModule::get_int(b,*WEAPON_INSTANCE_WORK_ID_INT_LINK_OWNER) as u32){
   let mut p=*PostureModule::pos(b);p.x+=PostureModule::lr(b)*2.0;p.y+=1.5;p.z+=2.;
   fx(o,"sys_hit_ice",&p,0.62);
  }
 }
 if matches!(k,FIRE|ICE){return original(w,StatusLine::End)}
 ModelModule::set_alpha(b,1.);0.into()}else{original(w,StatusLine::End)}
}
unsafe fn pop(w:&mut Weapon,i:usize)->L2CValue{
 let b=w.module_accessor;let s=BALLS[i];BALLS[i].victim=INVALID;
 let hit=AttackModule::is_infliction_status(b,*COLLISION_KIND_MASK_HIT);
 skyline::println!("[trio] pop {} age {} hit {}",s.kind,s.age,hit);
 fx(b,match s.kind{SOAP=>"sys_splash",_=>"sys_smoke_a"},&s.pos,if s.kind==SOAP{0.115}else{0.38});
 AttackModule::clear_all(b);VisibilityModule::set_whole(b,false);
 w.clear_lua_stack();w.push_lua_stack(&mut Hash40::new_raw(0x199c462b5d).into());
 app::sv_battle_object::notify_event_msc_cmd(w.lua_state_agent);w.clear_lua_stack();0.into()
}
unsafe fn strike(w:&mut Weapon){
 let b=w.module_accessor;
 let mut a:Vec<L2CValue>=(0..36).map(|_|L2CValue::new()).collect();
 a[0]=0.into();a[1]=0.into();a[2]=Hash40::new("rot").into();
 a[3]=15.0f32.into();a[4]=47.into();
 a[5]=69.into();a[6]=0.into();a[7]=49.into();
 a[8]=1.1f32.into();for n in 9..12{a[n]=0.0f32.into();}
 a[15]=1.0f32.into();a[16]=1.0f32.into();a[17]=(*ATTACK_SETOFF_KIND_ON).into();a[18]=(*ATTACK_LR_CHECK_SPEED).into();a[19]=false.into();a[20]=0.into();a[21]=0.0f32.into();a[22]=0.into();
 a[23]=true.into();a[24]=false.into();a[25]=false.into();a[26]=false.into();a[27]=false.into();
 a[28]=(*COLLISION_SITUATION_MASK_GA).into();a[29]=(*COLLISION_CATEGORY_MASK_ALL).into();a[30]=(*COLLISION_PART_MASK_ALL).into();a[31]=false.into();
 a[32]=Hash40::new("collision_attr_normal").into();a[33]=(*ATTACK_SOUND_LEVEL_M).into();a[34]=(*COLLISION_SOUND_ATTR_HEAVY).into();a[35]=(*ATTACK_REGION_OBJECT).into();
 w.clear_lua_stack();for v in a.iter_mut(){w.push_lua_stack(v);}app::sv_animcmd::ATTACK(w.lua_state_agent);w.clear_lua_stack();
}
unsafe extern "C" fn launch(w:&mut Weapon)->L2CValue{
 let b=w.module_accessor;let Some(i)=pending(b) else{
  let owner=WorkModule::get_int(b,*WEAPON_INSTANCE_WORK_ID_INT_LINK_OWNER) as u32;
  let kind=object(owner).and_then(|o|entry(o)).map(|n|CAST[n]).unwrap_or(0);
  let result=original(w,StatusLine::Main);for name in ["cloudpad","puffsmile","puffrest"]{ModelModule::set_mesh_visibility(b,Hash40::new(name),false);}
  if kind==ICE {EffectModule::kill_all(b,0,true,true);}
  if matches!(kind,FIRE|ICE){
   if let Some(j)=(0..16).find(|&j|BALLS[j].owner==INVALID||!app::sv_battle_object::is_active(BALLS[j].id)){
    BALLS[j]=Ball{owner,kind,id:(*b).battle_object_id,..NIL};
   }
   for label in ["ironorb","soapwall","frostorb","cloudpad","puffsmile","puffrest"]{ModelModule::set_mesh_visibility(b,Hash40::new(label),kind==ICE&&label=="frostorb");}
  }
  return result
 };
 BALLS[i].id=(*b).battle_object_id;BALLS[i].team=TeamModule::team_no(b);
 let k=BALLS[i].kind;
 LinkModule::remove_model_constraint(b,true);
 HitModule::set_whole(b,app::HitStatus(*HIT_STATUS_OFF),0);JostleModule::set_status(b,false);
 GroundModule::set_collidable(b,false);KineticModule::unable_energy_all(b);KineticModule::clear_speed_all(b);
 GroundModule::correct(b,app::GroundCorrectKind(*GROUND_CORRECT_KIND_NONE));
 VisibilityModule::set_whole(b,true);
 for (label,id) in [("ironorb",IRON),("soapwall",SOAP),("frostorb",ICE),("cloudpad",7),("puffsmile",7),("puffrest",7)]{ModelModule::set_mesh_visibility(b,Hash40::new(label),k==id);}
 if k==7{if let Some(n)=object(BALLS[i].owner).and_then(|o|entry(o)){cloud::launch(n,BALLS[i].id);}}
 PostureModule::set_scale(b,if k==SOAP{5.}else{2.6},false);
 ModelModule::set_alpha(b,if k==SOAP{0.46}else{1.});
 tick(w);w.fastshift(L2CValue::Ptr(tick as *const () as _))
}
unsafe fn caught(id:u32)->Option<usize>{
 (0..16).find(|&i|BALLS[i].victim==id&&app::sv_battle_object::is_active(BALLS[i].id))
}
unsafe fn soap(b:B,s:&mut Ball)->bool{
 let Some(owner)=object(s.owner) else{return true};
 if s.victim!=INVALID{
  s.life+=1;
  let Some(t)=object(s.victim) else{return true};
  if s.life>=55 || s.life>2 && StatusModule::status_kind(t)!=CAUGHT{return true}
  s.pos.y+=0.13;s.pos.x+=s.vx*0.16;
  PostureModule::set_scale(b,8.5,false);return false
 }
 if unavailable(StatusModule::status_kind(owner)){return true}
 let p=*PostureModule::pos(owner);
 if !capture_busy(s.owner) && s.age>6 && (p.x-s.pos.x).abs()<6.8 && (p.z-s.pos.z).abs()<7. && p.y>=s.pos.y-1. && p.y<s.pos.y+7. && KineticModule::get_sum_speed_y(owner,*KINETIC_ENERGY_RESERVE_ATTRIBUTE_MAIN)<=0. && spring::can_bounce(owner){
  skyline::println!("[trio] spring {}",s.age);spring::bounce(owner);return true
 }
 for j in 0..app::Fighter_get_fighter_entry_count().min(8) as usize{
  let id=app::Fighter_get_id_from_entry_id(j as i32);
  if id==s.owner||capture_busy(id)||caught(id).is_some(){continue}
  let Some(t)=object(id) else{continue};
  if capture_protected(t)||TeamModule::team_no(t)==TeamModule::team_no(owner){continue}
  let st=StatusModule::status_kind(t);
  if (*FIGHTER_STATUS_KIND_CAPTURE_PULLED..=*FIGHTER_STATUS_KIND_THROWN).contains(&st)||st==CAUGHT{continue}
  let q=*PostureModule::pos(t);
  if (q.x-s.pos.x).abs()<7. && (q.y+6.*PostureModule::scale(t)-s.pos.y).abs()<9. && (q.z-s.pos.z).abs()<7.{
   s.victim=id;s.life=0;skyline::println!("[trio] trap {}",id);
   StatusModule::change_status_request_from_script(t,CAUGHT,true);break
  }
 }
 false
}
unsafe extern "C" fn tick(w:&mut Weapon)->L2CValue{
 let b=w.module_accessor;let Some(i)=idx(b) else{return 0.into()};let mut s=BALLS[i];
 if StopModule::is_stop(b)&&s.age>0{return 0.into()}
 
 if s.kind==7{return cloud::tick(w,i)}
 if s.held{
  let Some(o)=object(s.owner) else{return pop(w,i)};
  if StatusModule::status_kind(o)!=*FIGHTER_STATUS_KIND_SPECIAL_N{return pop(w,i)}
  // Keep the joint output separate from projectile velocities.
  let mut hand=[s.pos;2];
  ModelModule::joint_global_position(o,Hash40::new("haver"),hand.as_mut_ptr(),true);
  s.pos=hand[0];
  if MotionModule::frame(o)<28.{PostureModule::set_pos(b,&s.pos);BALLS[i]=s;return 0.into()}
  s.held=false;s.vx=PostureModule::lr(o)*1.05;s.vy=1.18;sound(o,"se_common_swing_l");
 }
 let reflected=ReflectModule::is_reflect(b);
 if s.kind!=SOAP && (TeamModule::team_no(b)!=s.team||reflected&&!s.reflect){
  s.team=TeamModule::team_no(b);s.vx*= -1.15;
 }
 s.reflect=reflected;

 if s.age>0 && s.kind!=SOAP && !reflected && AttackModule::is_infliction_status(b,*COLLISION_KIND_MASK_HIT|*COLLISION_KIND_MASK_SHIELD){return pop(w,i)}
 if s.kind==SOAP{
  if s.victim==INVALID{
   let mut wall=Vector2f{x:0.,y:0.};
   if GroundModule::ray_check_hit_pos(b,&Vector2f{x:s.pos.x,y:s.pos.y},&Vector2f{x:s.vx,y:0.},&mut wall,false){return pop(w,i)}
   s.pos.x+=s.vx;s.vx*=0.981;s.pos.y+=0.055*(s.age as f32*0.085).cos();
   if s.age>150{return pop(w,i)}
  }
  if soap(b,&mut s){return pop(w,i)}
  if s.age%23==7{let mut v=s.pos;v.y+=3.4;v.x-=2.1;v.z+=4.;fx(b,"sys_smash_flash_s",&v,0.12);}
 }else if s.age>0{
  let radius=2.6;
  let mut hit=Vector2f{x:0.,y:0.};
  s.vy-=0.115;
  if s.age>100{return pop(w,i)}
  if GroundModule::ray_check_hit_pos(b,&Vector2f{x:s.pos.x,y:s.pos.y},&Vector2f{x:s.vx,y:s.vy-if s.vy<0.{radius}else{0.}},&mut hit,s.vy<0.){
   if s.vy>=0.||s.bounces>=2{return pop(w,i)}
   s.pos.y=hit.y+radius+0.05;s.vy=-s.vy*0.52;s.bounces+=1;
   s.vx*=0.67;
   fx(b,"sys_down_smoke",&s.pos,0.33);
  }else{s.pos.y+=s.vy;}
  s.pos.x+=s.vx;
 }
 PostureModule::set_pos(b,&s.pos);
 if s.age==0&&s.kind!=SOAP{PostureModule::set_lr(b,s.vx.signum());PostureModule::update_rot_y_lr(b);strike(w);}
 s.age+=1;BALLS[i]=s;0.into()
}
unsafe extern "C" fn caught_pre(f:&mut L2CFighterCommon)->L2CValue{
 StatusModule::init_settings(f.module_accessor,app::SituationKind(*SITUATION_KIND_AIR),*FIGHTER_KINETIC_TYPE_UNIQ,*GROUND_CORRECT_KIND_AIR as u32,app::GroundCliffCheckKind(0),true,0,0,0,0);
 FighterStatusModuleImpl::set_fighter_status_data(f.module_accessor,false,*FIGHTER_TREADED_KIND_NO_REAC,false,false,false,0,0,0,0);0.into()
}
unsafe extern "C" fn caught_main(f:&mut L2CFighterCommon)->L2CValue{
 let b=f.module_accessor;
 KineticModule::clear_speed_all(b);KineticModule::unable_energy_all(b);JostleModule::set_status(b,false);
 MotionModule::change_motion(b,Hash40::new("damage_air_2"),0.,0.55,false,3.,false,false);
 skyline::println!("[trio] caught {}",(*b).battle_object_id);
 f.sub_shift_status_main(L2CValue::Ptr(trapped as *const () as _))
}
unsafe extern "C" fn trapped(f:&mut L2CFighterCommon)->L2CValue{
 let b=f.module_accessor;let Some(i)=caught((*b).battle_object_id) else{idle(b);return 0.into()};
 let mut p=BALLS[i].pos;p.y-=5.*PostureModule::scale(b);PostureModule::set_pos(b,&p);0.into()
}
unsafe extern "C" fn released(f:&mut L2CFighterCommon)->L2CValue{
 let b=f.module_accessor;JostleModule::set_status(b,true);
 if let Some(i)=caught((*b).battle_object_id){BALLS[i].life=55;}
 skyline::println!("[trio] released");0.into()
}
pub(super) fn install(){

 Agent::new("mario_fireball").status(Pre,0,pre).status(Init,0,init).status(Main,0,launch).status(Exec,0,exec).status(End,0,end).install();
 Agent::new("fighter").status(Pre,CAUGHT,caught_pre).status(Main,CAUGHT,caught_main).status(End,CAUGHT,released).install();
}
















unsafe fn paw_light(b:B,name:&str,bone:&str,pos:(f32,f32,f32),angle:f32,size:f32,rate:f32){
 let (x,y,z)=pos;
 let h=EffectModule::req_follow(b,Hash40::new(name),Hash40::new(bone),
 &Vector3f{x,y,z},&Vector3f{x:angle,y:0.,z:0.},size,true,0,0,0,0,0,false,false) as u32;
 if h!=0 && h!=u32::MAX && EffectModule::is_exist_effect(b,h){
  EffectModule::set_rgb(b,h,0.25,0.78,1.65);
  EffectModule::set_rate(b,h,rate);
 }
}
unsafe fn scratch_accents(b:B,i:usize,f:f32){
 let ground=StatusModule::situation_kind(b)==*SITUATION_KIND_GROUND;
 // One-shot cues across ground/air motion swaps and hitstop.
 for (bit,t) in [(4u16,23.),(8,29.),(16,33.),(32,35.),(64,38.),(128,42.),(256,46.),(512,49.)]{
  if PAW_FX[i]&bit!=0 || f<t || f>=t+2. {continue}
  PAW_FX[i]|=bit;
  match bit {
   4|8|16|32|256|512=>{
    for bone in ["handr","handl"]{
     let (x,y,s)=match bit{4=>(-0.8,0.,0.27),8=>(0.6,0.,0.38),16=>(2.,-1.3,0.36),32=>(2.6,0.,0.64),256=>(1.7,0.,0.29),_=>(0.3,0.,0.18)};
     paw_light(b,"sys_smash_flash_s",bone,(x,y,0.),0.,s,1.65);
     if bit==32 {paw_light(b,"sys_smash_flash_s",bone,(2.,1.45,0.),0.,0.34,1.55);}
    }
   }
   64=>paw_light(b,"sys_attack_speedline","top",(0.,15.,-4.),35.,0.79,1.65),
   128 if ground=>{
    for x in [-3.,3.]{
     let h=EffectModule::req_follow(b,Hash40::new("sys_landing_smoke"),Hash40::new("top"),&Vector3f{x,y:0.,z:if x<0.{11.}else{7.}},&Vector3f{x:0.,y:0.,z:0.},0.54,true,0,0,0,0,0,false,false) as u32;
     if h!=0 && h!=u32::MAX {EffectModule::set_rate(b,h,1.4);}
    }
   }
   _=>{}
  }
 }
 if f>=39. && f<45. && PAW_FX[i]&1024==0 && AttackModule::is_infliction_status(b,*COLLISION_KIND_MASK_HIT){
  PAW_FX[i]|=1024;
  CONTACT_FRAME[i]=f;
  claw_speed(b,i,true);
  let y=if f<41.{9.}else{4.};
  paw_light(b,"sys_attack_impact","top",(0.,y,11.),0.,1.08,1.65);
  paw_light(b,"sys_smash_flash","top",(0.,y,11.),0.,0.58,1.8);
  skyline::println!("[scratch] impact {}",f);
 }
}

// One continuous attack part. Move existing IDs so the victim list survives every sweep sample.
unsafe fn scratch(w:&mut L2CFighterCommon,i:usize,frame:f32){
 let b=w.module_accessor;
 if frame>=38. && frame<44. && !SENT[i] {
  SENT[i]=true;
  sound(b,"se_common_swing_l");
 }
 // Wait for motion to advance, including repeated ticks on the impact frame.
 if FROZEN[i] && frame>CONTACT_FRAME[i]+0.5{claw_speed(b,i,false);}
 scratch_accents(b,i,frame);
 // Two separately positioned instances of the transplanted scratch.
 for (bit,start,x,y,z,pitch,roll,size) in [(1u16,38.,2.45,7.8,0.15,73.,93.,0.86),(2,39.,-1.6,8.65,5.1,90.,94.,0.91)] {
  if frame<start || frame>=44. || PAW_FX[i]&bit!=0 {continue}
  PAW_FX[i]|=bit;
  let lr=PostureModule::lr(b);
  let fx=EffectModule::req_follow(b,Hash40::new("catpaw_scratch"),Hash40::new("top"),
    &Vector3f{x,y,z},&Vector3f{x:pitch,y:90.,z:roll*lr},size,true,0,0,0,0,0,false,false) as u32;
  let ok=fx!=0 && fx!=u32::MAX && EffectModule::is_exist_effect(b,fx);
  if ok {
    EffectModule::set_rgb(b,fx,0.24,0.61,1.4);
    CLAWS[i][(bit-1) as usize]=fx;EffectModule::set_rate(b,fx,1.24);
  }
  skyline::println!("[scratch] paw {} handle {} loaded {} lr {}",bit,fx,ok,lr);
 }
 if frame<39. {return}
 if frame>=44. {if AttackModule::is_attack(b,0,false){skyline::println!("[scratch] end {} hit {}",frame,AttackModule::is_infliction_status(b,*COLLISION_KIND_MASK_HIT));AttackModule::clear_all(b);}return}
 let samples:[[(f32,f32);3];5]=[
 [(8.9,11.79),(13.08,8.),(9.,5.6)],
 [(4.76,11.82),(10.19,9.86),(7.,5.6)],
 [(3.7,11.74),(6.37,11.46),(5.6,5.6)],
 [(3.7,11.72),(3.7,11.55),(4.6,5.6)],
 [(3.7,11.59),(3.7,11.28),(4.4,5.6)]];
 for (id,(y,z)) in samples[(frame as usize)-39].iter().copied().enumerate(){
  if AttackModule::is_attack(b,id as i32,false){
   AttackModule::set_offset(b,id as i32,&Vector3f{x:0.,y,z});continue
  }
  let mut a:Vec<L2CValue>=(0..36).map(|_|L2CValue::new()).collect();
  a[0]=(id as i32).into();a[1]=0.into();a[2]=Hash40::new("top").into();
  a[3]=22.0f32.into();a[4]=42.into();a[5]=78.into();a[6]=0.into();a[7]=34.into();
  a[8]=(if id==2{3.9f32}else{5.2f32}).into();a[9]=0.0f32.into();a[10]=y.into();a[11]=z.into();
  a[15]=1.25f32.into();a[16]=1.0f32.into();a[17]=(*ATTACK_SETOFF_KIND_ON).into();a[18]=(*ATTACK_LR_CHECK_F).into();a[19]=false.into();a[20]=0.into();a[21]=0.0f32.into();a[22]=0.into();
  for j in 23..27{a[j]=false.into();} a[27]=true.into();
  a[28]=(*COLLISION_SITUATION_MASK_GA).into();a[29]=(*COLLISION_CATEGORY_MASK_ALL).into();a[30]=(*COLLISION_PART_MASK_ALL).into();a[31]=false.into();
  a[32]=Hash40::new("collision_attr_cutup").into();a[33]=(*ATTACK_SOUND_LEVEL_L).into();a[34]=(*COLLISION_SOUND_ATTR_CUTUP).into();a[35]=(*ATTACK_REGION_PUNCH).into();
  w.clear_lua_stack();for v in a.iter_mut(){w.push_lua_stack(v);}app::sv_animcmd::ATTACK(w.lua_state_agent);w.clear_lua_stack();
 }
}
