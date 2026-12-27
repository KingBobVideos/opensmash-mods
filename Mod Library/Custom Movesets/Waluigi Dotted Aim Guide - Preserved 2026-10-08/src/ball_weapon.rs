use super::*;
use smash::lua2cpp::L2CWeaponCommon;
use smash::lib::L2CAgent;
pub static mut ARTICLE:i32=-1;
static mut SPAWNED:[bool;8]=[false;8];
static mut SERVE_SEEN:[bool;8]=[false;8];
static mut SERVE_CAUGHT:[bool;8]=[false;8];
pub unsafe fn serve_ball_lost(entry:usize)->bool{
 SERVE_SEEN[entry] && !SERVE_CAUGHT[entry] && !active(entry)
}
const NO_BALL:u32=u32::MAX;
const PER_PLAYER:usize=8;
const CAPACITY:usize=8*PER_PLAYER;
static mut CURRENT_IDS:[u32;CAPACITY]=[NO_BALL;CAPACITY];
static mut SERVE_SLOT:[Option<usize>;8]=[None;8];
static mut RETIRED:[bool;CAPACITY]=[false;CAPACITY];
unsafe fn weapon_slot(b:*mut BattleObjectModuleAccessor)->Option<usize>{
 let id=(*b).battle_object_id;
 (0..CAPACITY).find(|&i|CURRENT_IDS[i]==id)
}
unsafe fn current(entry:usize)->Option<usize>{
 SERVE_SLOT[entry].filter(|&i|CURRENT_IDS[i]!=NO_BALL && app::sv_battle_object::is_active(CURRENT_IDS[i]) && !RETIRED[i])
}
unsafe fn clear_slot(i:usize){
 if SERVE_SLOT[i/PER_PLAYER]==Some(i){SERVE_SLOT[i/PER_PLAYER]=None;}
 CURRENT_IDS[i]=NO_BALL;RETIRED[i]=false;FLIGHTS[i]=FLIGHT;
 RIBBONS[i]=EMPTY_RIBBON;VOLLEY_CONTACTS[i]=0;
}

// Damage ownership is independent of status cleanup and per-frame Flight copies.
static mut ARM_EPOCH:[u64;CAPACITY]=[0;CAPACITY];
static mut CREATED_EPOCH:[u64;CAPACITY]=[u64::MAX;CAPACITY];
pub unsafe fn begin_serve(i:usize){SERVE_SLOT[i]=None;SPAWNED[i]=false;SERVE_SEEN[i]=false;SERVE_CAUGHT[i]=false;}
unsafe fn next_arm(i:usize,reason:&str){
 ARM_EPOCH[i]=ARM_EPOCH[i].wrapping_add(1);
 skyline::println!("[BallArmV3] request entry={} epoch={} reason={}\n",i,ARM_EPOCH[i],reason);
}
static mut VOLLEY_CONTACTS:[u8;CAPACITY]=[0;CAPACITY];
#[derive(Clone,Copy)]
struct Flight { trail_tick:u32, spin:f32, attack_started:bool, detached:bool, guided:bool, pos:Vector3f, vx:f32, vy:f32, age:u32, effect:u32, born:u32, refresh_attack:bool, volley_cooldown:u32 }
const FLIGHT:Flight=Flight{trail_tick:0,spin:0.0,attack_started:false,detached:false,guided:false,pos:Vector3f{x:0.0,y:0.0,z:0.0},vx:0.0,vy:0.0,age:0,effect:0,born:0,refresh_attack:false,volley_cooldown:0};
static mut FLIGHTS:[Flight;CAPACITY]=[FLIGHT;CAPACITY];
pub unsafe fn active(entry:usize)->bool{current(entry).is_some()}
pub unsafe fn independent(entry:usize)->bool{current(entry).map_or(false,|i|FLIGHTS[i].detached)}
fn toss_release_vy(frame:f32)->f32{
 let t=((frame-RELEASE)/(CATCH-RELEASE)).clamp(0.0,1.0);
 4.0*HEIGHT*(1.0-2.0*t)/(CATCH-RELEASE)
}
pub unsafe fn prepare_swing(i:usize,guarantee:bool,frame:f32){
 // Release from the current toss position and velocity without pulling toward the racket.
 if guarantee{detach(i,frame);}
 let i=match current(i){Some(i)=>i,None=>return};
 FLIGHTS[i].detached=true;FLIGHTS[i].guided=false;
}
pub unsafe fn launch_velocity(b:*mut BattleObjectModuleAccessor)->(f32,f32){
 let stick=ControlModule::get_stick_y(b).clamp(-1.0,1.0);
 let aim=if stick.abs()<0.15{0.0}else{stick.signum()*(stick.abs()-0.15)/0.85};
 let angle=if aim>=0.0{-20.0+65.0*aim}else{-20.0+45.0*aim};
 let radians=angle.to_radians();
 (PostureModule::lr(b)*4.5*radians.cos(),4.5*radians.sin())
}
pub unsafe fn strike(b:*mut BattleObjectModuleAccessor,i:usize,contact:Vector3f,guarantee:bool,launch:(f32,f32)){
 let i=match current(i){Some(i)=>i,None=>return};
 let p=FLIGHTS[i].pos;
 if !guarantee && (p.x-contact.x).powi(2)+(p.y-contact.y).powi(2)+(p.z-contact.z).powi(2)>81.0{return;}
 next_arm(i,"racket");
 let flight=&mut FLIGHTS[i];flight.guided=false;
 let (vx,vy)=launch;flight.vx=vx;flight.vy=vy;flight.age=0;flight.born=0;flight.refresh_attack=true;flight.volley_cooldown=12;
 let weapon=app::sv_battle_object::module_accessor(CURRENT_IDS[i]);
 TeamModule::set_team(weapon,TeamModule::team_no(b) as i32,true);TeamModule::set_team_owner_id(weapon,(*b).battle_object_id);
 hit_visual(weapon,flight.pos);
 // Forward smash: DOLLY_PUNCH at sound level L, resolved through Waluigi's bank.
 SoundModule::play_se(b,Hash40::new("se_dolly_hit_punch_l"),true,false,false,false,app::enSEType(0));
}
// One normal-speed burst at the successful strike position, not attached to flight.
unsafe fn hit_visual(b:*mut BattleObjectModuleAccessor,pos:Vector3f){
 let zero=Vector3f{x:0.0,y:0.0,z:0.0};
 EffectModule::req(b,Hash40::new("sys_spirits_up_s"),&pos,&zero,1.0,0,-1,false,0);
}
pub unsafe fn detach(i:usize,frame:f32)->bool{
 let entry=i;
 let i=match current(entry){Some(i)=>i,None=>return false};
 if FLIGHTS[i].detached{return true;}
 // Dodge/swing may detach on RELEASE before the weapon's attached update runs.
 // Carry the due activation into its independent update, at the same release timing.
 let activation_due=!FLIGHTS[i].attack_started && frame>=RELEASE;
 FLIGHTS[i]=Flight{effect:FLIGHTS[i].effect,spin:FLIGHTS[i].spin,attack_started:FLIGHTS[i].attack_started,refresh_attack:FLIGHTS[i].refresh_attack || activation_due,detached:true,pos:BALLS[entry].position,vy:toss_release_vy(frame),..FLIGHT};true
}
pub unsafe fn spawn_once(b:*mut BattleObjectModuleAccessor,i:usize){
 if !SPAWNED[i] && ARTICLE>=0 {SPAWNED[i]=true;ArticleModule::generate_article(b,ARTICLE,false,-1);}
}
pub unsafe fn catch(_b:*mut BattleObjectModuleAccessor,entry:usize){
 SERVE_CAUGHT[entry]=true;
 if let Some(i)=current(entry){if !FLIGHTS[i].detached{RETIRED[i]=true;}}
 // A serve gets one generation attempt; catching must not permit another spawn.
 SERVE_SLOT[entry]=None;
}
pub unsafe fn reset(entry:usize){SERVE_SLOT[entry]=None;SPAWNED[entry]=false;}
pub unsafe fn retire_previous(b:*mut BattleObjectModuleAccessor){
 if let Some(entry)=index(b){
  if let Some(i)=current(entry){if !FLIGHTS[i].detached{RETIRED[i]=true;}}
  reset(entry);
 }
}
unsafe fn owner(w:*mut BattleObjectModuleAccessor)->Option<(*mut BattleObjectModuleAccessor,usize)>{
 let id=WorkModule::get_int(w,*WEAPON_INSTANCE_WORK_ID_INT_LINK_OWNER) as u32;
 if !app::sv_battle_object::is_active(id){return None;}
 let b=app::sv_battle_object::module_accessor(id);
 if b.is_null() || app::utility::get_category(&mut *b)!=*BATTLE_OBJECT_CATEGORY_FIGHTER || app::utility::get_kind(&mut *b)!=*FIGHTER_KIND_DOLLY
 || !(120..128).contains(&WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_COLOR)){return None;}
 index(b).map(|i|(b,i))
}
unsafe extern "C" fn pre(w:&mut L2CWeaponCommon)->L2CValue{
 StatusModule::init_settings(w.module_accessor,app::SituationKind(*SITUATION_KIND_AIR),*WEAPON_KINETIC_TYPE_NORMAL,*GROUND_CORRECT_KIND_NONE as u32,app::GroundCliffCheckKind(0),false,*WEAPON_STATUS_WORK_KEEP_FLAG_ALL_FLAG,*WEAPON_STATUS_WORK_KEEP_FLAG_ALL_INT,*WEAPON_STATUS_WORK_KEEP_FLAG_ALL_FLOAT,0);
 0.into()
}
unsafe extern "C" fn empty(_w:&mut L2CWeaponCommon)->L2CValue{0.into()}
unsafe fn remove(w:&mut L2CWeaponCommon){
 if let Some(i)=weapon_slot(w.module_accessor){
  if FLIGHTS[i].effect!=0{EffectModule::kill(w.module_accessor,FLIGHTS[i].effect,true,true);}
  clear_slot(i);
 }
 // Hide immediately; deferred destruction must not render a reset object at origin.
 VisibilityModule::set_whole(w.module_accessor,false);
 AttackModule::clear_all(w.module_accessor);
 w.clear_lua_stack();w.push_lua_stack(&mut Hash40::new_raw(0x199c462b5d).into());
 app::sv_battle_object::notify_event_msc_cmd(w.lua_state_agent);w.clear_lua_stack();
}
unsafe extern "C" fn main_status(w:&mut L2CWeaponCommon)->L2CValue{
 let b=w.module_accessor;
 if let Some((fighter,i))=owner(b){
  if !ours(fighter){remove(w);return 0.into();}
  let entry=i;
  let slot=(entry*PER_PLAYER..(entry+1)*PER_PLAYER).find(|&j|CURRENT_IDS[j]==NO_BALL || !app::sv_battle_object::is_active(CURRENT_IDS[j]));
  let i=match slot{Some(i)=>i,None=>{remove(w);return 0.into();}};
  clear_slot(i);CURRENT_IDS[i]=(*b).battle_object_id;SERVE_SLOT[entry]=Some(i);
  SERVE_SEEN[entry]=true;
  ARM_EPOCH[i]=0;CREATED_EPOCH[i]=u64::MAX;next_arm(i,"serve");
  FLIGHTS[i].pos=BALLS[entry].position;
  skyline::println!("[MultiBall] spawn entry={} slot={} id={}",entry,i,CURRENT_IDS[i]);
 }else{remove(w);return 0.into();}
 // Terrain response is entirely handled by our ray sweeps.
 GroundModule::correct(b,app::GroundCorrectKind(*GROUND_CORRECT_KIND_NONE));
 GroundModule::set_collidable(b,false);
 KineticModule::clear_speed_all(b);
 KineticModule::unable_energy_all(b);
 VisibilityModule::set_whole(b,true);
 if let Some(i)=weapon_slot(b){PostureModule::set_pos(b,&FLIGHTS[i].pos);}
 AttackModule::clear_all(b);
 w.fastshift(L2CValue::Ptr(step as *const () as _))
}
unsafe fn set_hitbox(w:&mut L2CWeaponCommon){
 let i=match weapon_slot(w.module_accessor){Some(i)=>i,None=>return};
 if CREATED_EPOCH[i]==ARM_EPOCH[i]{return;}
 CREATED_EPOCH[i]=ARM_EPOCH[i];
 skyline::println!("[BallArmV3] create entry={} epoch={} id={}\n",i,ARM_EPOCH[i],CURRENT_IDS[i]);
 AttackModule::clear_all(w.module_accessor);
 AttackModule::clear_inflict_kind_status(w.module_accessor);
 // Each successful volley permits another 7% collision.
 let mut a:[L2CValue;36]=std::array::from_fn(|_|L2CValue::new());
 a[0]=0.into();a[1]=0.into();a[2]=Hash40::new("top").into();a[3]=7.0f32.into();
 a[4]=70.into();a[5]=30.into();a[6]=0.into();a[7]=20.into();a[8]=1.5f32.into();
 for j in 9..12{a[j]=0.0f32.into();}
 a[15]=0.5f32.into();a[16]=1.0f32.into();a[17]=(*ATTACK_SETOFF_KIND_OFF).into();a[18]=(*ATTACK_LR_CHECK_POS).into();
 a[19]=false.into();a[20]=0.into();a[21]=0.0f32.into();a[22]=0.into();
 for j in 23..28{a[j]=false.into();}
 a[28]=(*COLLISION_SITUATION_MASK_GA).into();a[29]=(*COLLISION_CATEGORY_MASK_ALL).into();a[30]=(*COLLISION_PART_MASK_ALL).into();a[31]=false.into();
 a[32]=Hash40::new("collision_attr_normal").into();a[33]=(*ATTACK_SOUND_LEVEL_S).into();a[34]=(*COLLISION_SOUND_ATTR_PUNCH).into();a[35]=(*ATTACK_REGION_OBJECT).into();
 let mut agent=L2CAgent::new(w.lua_state_agent);agent.clear_lua_stack();for arg in a.iter_mut(){agent.push_lua_stack(arg);}app::sv_animcmd::ATTACK(w.lua_state_agent);agent.clear_lua_stack();
}
unsafe extern "C" fn step(w:&mut L2CWeaponCommon)->L2CValue{
 if let Some((b,entry))=owner(w.module_accessor){
  let i=match weapon_slot(w.module_accessor){Some(i)=>i,None=>{remove(w);return 0.into();}};
  if RETIRED[i]{remove(w);return 0.into();}
  if StatusModule::status_kind(b)==*FIGHTER_STATUS_KIND_DEAD || StatusModule::status_kind(b)==*FIGHTER_STATUS_KIND_REBIRTH{remove(w);return 0.into();}
  // Consume the current flight's damage on contact, even during hitstop.
  // Only release or a new racket/volley strike can create another hitbox.
  if AttackModule::is_infliction_status(w.module_accessor,*COLLISION_KIND_MASK_HIT | *COLLISION_KIND_MASK_SHIELD){
   AttackModule::clear_all(w.module_accessor);
  }
  if FLIGHTS[i].detached {
   if StopModule::is_stop(w.module_accessor){return 0.into();}
   let mut flight=FLIGHTS[i];flight.age+=1;
   let actual=*PostureModule::pos(w.module_accessor);
   if (actual.x-flight.pos.x).abs()>10.0 || (actual.y-flight.pos.y).abs()>10.0 {
    skyline::println!("[TennisBall] unexpected position id={} actual=({}, {}) expected=({}, {})",CURRENT_IDS[i],actual.x,actual.y,flight.pos.x,flight.pos.y);
   }
   GroundModule::correct(w.module_accessor,app::GroundCorrectKind(*GROUND_CORRECT_KIND_NONE));
   GroundModule::set_collidable(w.module_accessor,false);
   if flight.refresh_attack{set_hitbox(w);flight.refresh_attack=false;flight.attack_started=true;}
   if flight.age>240{remove(w);return 0.into();}
   let old=flight.pos;
   flight.vy=(flight.vy-0.08).max(-4.5);flight.pos.x+=flight.vx;flight.pos.y+=flight.vy;
   // Sweep horizontally to the leading edge, then vertically to the ball's edge.
   // Separate axes prevent a wall from being mistaken for a floor.
   let radius=1.5;
   if flight.vx.abs()>0.001 {
    let side=flight.vx.signum();
    let origin=smash::phx::Vector2f{x:old.x,y:old.y};
    let ray=smash::phx::Vector2f{x:flight.vx+side*radius,y:0.0};
    let mut hit=smash::phx::Vector2f{x:f32::NAN,y:f32::NAN};
    let mut normal=smash::phx::Vector2f{x:0.0,y:0.0};
    if GroundModule::ray_check_hit_pos_normal(w.module_accessor,&origin,&ray,&mut hit,&mut normal,true)!=0 && normal.x.abs()>0.5 && hit.x.is_finite() && hit.y.is_finite() && (hit.y-origin.y).abs()<0.1 && (hit.x-origin.x)*side>=-0.05 && (hit.x-origin.x).abs()<=ray.x.abs()+0.1 {
     flight.pos.x=hit.x-side*(radius+0.05);flight.vx=-flight.vx*0.85;
    }
   }
   if flight.vy.abs()>0.001 {
    let side=flight.vy.signum();
    let origin=smash::phx::Vector2f{x:flight.pos.x,y:old.y};
    let ray=smash::phx::Vector2f{x:0.0,y:flight.vy+side*radius};
    let mut hit=smash::phx::Vector2f{x:f32::NAN,y:f32::NAN};
    let mut normal=smash::phx::Vector2f{x:0.0,y:0.0};
    if GroundModule::ray_check_hit_pos_normal(w.module_accessor,&origin,&ray,&mut hit,&mut normal,true)!=0 && normal.y.abs()>0.5 && hit.x.is_finite() && hit.y.is_finite() && (hit.x-origin.x).abs()<0.1 && (hit.y-origin.y)*side>=-0.05 && (hit.y-origin.y).abs()<=ray.y.abs()+0.1 {
     flight.pos.y=hit.y-side*(radius+0.05);flight.vy=-flight.vy*0.55;flight.vx*=0.85;
     if side<0.0 && flight.vy<0.35{remove(w);return 0.into();}
    }
   }
   PostureModule::set_pos(w.module_accessor,&flight.pos);
   try_volley(w,i,&mut flight);
   update_visual(w.module_accessor,&mut flight,old);
   FLIGHTS[i]=flight;return 0.into();
  }
  if SERVE_SLOT[entry]==Some(i) && ours(b) && MotionModule::frame(b)<CATCH{
   let mut flight=FLIGHTS[i];let old=flight.pos;flight.pos=BALLS[entry].position;
   if !flight.attack_started && MotionModule::frame(b)>=RELEASE{set_hitbox(w);flight.attack_started=true;}
   if !StopModule::is_stop(w.module_accessor){update_visual(w.module_accessor,&mut flight,old);}
   PostureModule::set_pos(w.module_accessor,&flight.pos);
   if !StopModule::is_stop(w.module_accessor){try_volley(w,i,&mut flight);}
   FLIGHTS[i]=flight;return 0.into();
  }
 }
 remove(w);0.into()
}
// Rotate only by actual distance traveled; stopped frames preserve the angle.
unsafe fn update_visual(b:*mut BattleObjectModuleAccessor,flight:&mut Flight,old:Vector3f){
 let dx=flight.pos.x-old.x;let dy=flight.pos.y-old.y;let dz=flight.pos.z-old.z;
 let distance=(dx*dx+dy*dy+dz*dz).sqrt();
 if distance>0.001{flight.spin=(flight.spin+distance/1.5*57.29578)%360.0;}
 if let Some(i)=weapon_slot(b){
  if !flight.attack_started{RIBBONS[i]=EMPTY_RIBBON;}
  update_ribbon(b,i,flight.pos);
 }
 let rotation=Vector3f{x:flight.spin,y:0.0,z:0.0};
 ModelModule::set_joint_rotate(b,Hash40::new("rot"),&rotation,app::MotionNodeRotateCompose{_address:0},app::MotionNodeRotateOrder{_address:0});
}
#[derive(Clone,Copy)]
struct Ribbon { ready:bool, positions:[Vector3f;16] }
const EMPTY_RIBBON:Ribbon=Ribbon{ready:false,positions:[Vector3f{x:0.0,y:0.0,z:0.0};16]};
static mut RIBBONS:[Ribbon;CAPACITY]=[EMPTY_RIBBON;CAPACITY];
const TRAIL_BONES:[&str;32]=["trail000", "trail001", "trail010", "trail011", "trail020", "trail021", "trail030", "trail031", "trail040", "trail041", "trail050", "trail051", "trail060", "trail061", "trail070", "trail071", "trail080", "trail081", "trail090", "trail091", "trail100", "trail101", "trail110", "trail111", "trail120", "trail121", "trail130", "trail131", "trail140", "trail141", "trail150", "trail151"];
unsafe fn update_ribbon(b:*mut BattleObjectModuleAccessor,i:usize,pos:Vector3f){
 let ribbon=&mut RIBBONS[i];
 if !ribbon.ready{ribbon.positions=[pos;16];ribbon.ready=true;}
 else{for j in (1..16).rev(){ribbon.positions[j]=ribbon.positions[j-1];}ribbon.positions[0]=pos;}
 // Resolve parent axes rather than assuming the weapon's facing/model orientation.
 let mut origin=Vector3f{x:0.0,y:0.0,z:0.0};
 ModelModule::joint_global_position(b,Hash40::new("topn"),&mut origin,true);
 let mut axes=[origin;3];
 for a in 0..3 {
  let unit=Vector3f{x:if a==0{1.0}else{0.0},y:if a==1{1.0}else{0.0},z:if a==2{1.0}else{0.0}};
  ModelModule::joint_global_position_with_offset(b,Hash40::new("topn"),&unit,&mut axes[a],true);
  axes[a].x-=origin.x;axes[a].y-=origin.y;axes[a].z-=origin.z;
 }
 for j in 0..16 {
  let p=ribbon.positions[j];let near=ribbon.positions[j.saturating_sub(1)];let far=ribbon.positions[(j+1).min(15)];
  let dx=near.x-far.x;let dy=near.y-far.y;let len=(dx*dx+dy*dy).sqrt();
  let width=if len>0.001{1.6*(1.0-j as f32/16.0)}else{0.0};
  let nx=if len>0.001{-dy/len}else{0.0};let ny=if len>0.001{dx/len}else{0.0};
  for side in 0..2 {
   let sign=if side==0{-1.0}else{1.0};
   let delta=Vector3f{x:p.x-pos.x+nx*width*sign,y:p.y-pos.y+ny*width*sign,z:p.z-pos.z};
   let mut components=[0.0;3];
   for a in 0..3{let v=axes[a];let norm=v.x*v.x+v.y*v.y+v.z*v.z;
    if norm>0.0001{components[a]=(delta.x*v.x+delta.y*v.y+delta.z*v.z)/norm;}}
   let local=Vector3f{x:components[0],y:components[1],z:components[2]};
   ModelModule::set_joint_translate(b,Hash40::new(TRAIL_BONES[j*2+side]),&local,false,false);
  }
 }
}
// Custom sphere/capsule collision for live fighter hitboxes. This does not replace
// native item damage handling and deliberately excludes other weapon/item agents.
unsafe fn try_volley(w:&mut L2CWeaponCommon,i:usize,flight:&mut Flight){
 if flight.guided{return;}
 let cooling=flight.volley_cooldown>0;
 if cooling{flight.volley_cooldown-=1;}
 let previous_contacts=VOLLEY_CONTACTS[i];
 let mut contacts=0u8;
 let mut selected:Option<(u32,*mut BattleObjectModuleAccessor,i32)>=None;
 for entry in 0..app::Fighter::get_fighter_entry_count().min(8){
  let id=app::Fighter::get_id_from_entry_id(entry);
  if !app::sv_battle_object::is_active(id){continue;}
  let fighter=app::sv_battle_object::module_accessor(id);
  if fighter.is_null() || app::utility::get_category(&mut *fighter)!=*BATTLE_OBJECT_CATEGORY_FIGHTER{continue;}
  // The explicit racket strike handles our serve. Do not volley off leftover serve attacks.
  if id==WorkModule::get_int(w.module_accessor,*WEAPON_INSTANCE_WORK_ID_INT_LINK_OWNER) as u32 && ours(fighter){continue;}
  for attack_id in 0..8{
   if !AttackModule::is_attack(fighter,attack_id,false){continue;}
   let data=AttackModule::attack_data(fighter,attack_id,false);if data.is_null(){continue;}
   let data=&*data;
   if !data.power.is_finite() || data.power<=0.0 || !data.size.is_finite() || data.size<=0.0 || data.size>100.0{continue;}
   let local=Vector3f{x:data.x,y:data.y,z:data.z};
   let mut a=Vector3f{x:0.0,y:0.0,z:0.0};
   ModelModule::joint_global_position_with_offset(fighter,Hash40::new_raw(data.node),&local,&mut a,true);
   let mut end=a;
   if data.x2.is_finite() && data.y2.is_finite() && data.z2.is_finite() && (data.x2.abs()+data.y2.abs()+data.z2.abs())>0.001{
    let offset=Vector3f{x:data.x2,y:data.y2,z:data.z2};
    ModelModule::joint_global_position_with_offset(fighter,Hash40::new_raw(data.node),&offset,&mut end,true);
   }
   let dx=end.x-a.x;let dy=end.y-a.y;let dz=end.z-a.z;let length=dx*dx+dy*dy+dz*dz;
   let t=if length>0.0001{(((flight.pos.x-a.x)*dx+(flight.pos.y-a.y)*dy+(flight.pos.z-a.z)*dz)/length).clamp(0.0,1.0)}else{0.0};
   let distance=(flight.pos.x-a.x-t*dx).powi(2)+(flight.pos.y-a.y-t*dy).powi(2)+(flight.pos.z-a.z-t*dz).powi(2);
   let radius=1.5+data.size*PostureModule::scale(fighter);
   if !distance.is_finite() || distance>radius*radius{continue;}
   let bit=1u8<<(entry as u32);
   contacts|=bit;
   if !cooling && previous_contacts & bit==0 && selected.is_none(){selected=Some((id,fighter,data.vector));}
  }
 }
 VOLLEY_CONTACTS[i]=contacts;
 if let Some((id,fighter,attack_angle))=selected {
   let angle=if (0..=360).contains(&attack_angle){attack_angle as f32}else{35.0};
   let radians=angle.to_radians();
   // Launch away from the hitter; obtuse angles must not reverse this direction again.
   let separation=flight.pos.x-PostureModule::pos_x(fighter);
   let direction=if separation.abs()>0.1{separation.signum()}else{PostureModule::lr(fighter)};
   flight.detached=true;flight.guided=false;flight.vx=direction*4.5*radians.cos().abs();flight.vy=4.5*radians.sin();
   flight.age=0;flight.born=0;flight.volley_cooldown=12;
   if SERVE_SLOT[i/PER_PLAYER]==Some(i){BALLS[i/PER_PLAYER].detached=true;}
   TeamModule::set_team(w.module_accessor,TeamModule::team_no(fighter) as i32,true);TeamModule::set_team_owner_id(w.module_accessor,id);
   hit_visual(w.module_accessor,flight.pos);
   next_arm(i,"volley");
   set_hitbox(w);flight.attack_started=true;flight.refresh_attack=false;
 }
}
unsafe extern "C" fn end_status(w:&mut L2CWeaponCommon)->L2CValue{
 if let Some(i)=weapon_slot(w.module_accessor){
  if FLIGHTS[i].effect!=0{EffectModule::kill(w.module_accessor,FLIGHTS[i].effect,true,true);}
  clear_slot(i);
 }
 0.into()
}
pub fn install(){unsafe{
 // This Smashline release deduplicates by original owner/kind; Mario is already the dice.
 ARTICLE=4+smashline::clone_weapon("luigi",*WEAPON_KIND_LUIGI_FIREBALL,"dolly","tossball",false);
 Agent::new("dolly_tossball")
 .status(Pre,0,pre).status(Init,0,empty).status(Main,0,main_status).status(Exec,0,empty).status(End,0,end_status).install();
}}
