use super::*;
#[derive(Clone,Copy)]
struct Flight{anchor:u32,tried:bool,owner:u32,handle:u32,glow:[u32;2],sounds:[i32;3],pos:Vector3f,dir:f32,age:u32,return_age:u32,spring_frame:u8,hover:bool,back:bool,fired:bool,tilt:f32,spin:f32,hit:bool,target:u32,fit:Option<BoneFit>,}
const ZERO:Vector3f=Vector3f{x:0.0,y:0.0,z:0.0};
const EMPTY_FLIGHT:Flight=Flight{anchor:INVALID,tried:false,owner:INVALID,handle:0,glow:[0;2],sounds:[-1;3],pos:ZERO,dir:1.0,age:0,return_age:0,spring_frame:0,hover:false,back:false,fired:false,tilt:0.0,spin:0.0,hit:false,target:INVALID,fit:None,};
static mut FLIGHTS:[Flight;8]=[EMPTY_FLIGHT;8];
pub(super) unsafe fn begin(b:*mut BattleObjectModuleAccessor){if let Some(i)=entry(b){finish(b); FLIGHTS[i]=EMPTY_FLIGHT;}}
unsafe fn clear(b:*mut BattleObjectModuleAccessor,i:usize){remove_anchor(b,i);if let (Some(fit),Some(t))=(FLIGHTS[i].fit,object(FLIGHTS[i].target)){meshes(t,fit,false);}stop_flight_sounds(b,i);clear_glow(b,i);hat_model(b,false);if FLIGHTS[i].hit{AttackModule::clear(b,7,false);}let h=FLIGHTS[i].handle;if h!=0&&EffectModule::is_exist_effect(b,h){EffectModule::kill(b,h,true,true);}let fired=FLIGHTS[i].fired;FLIGHTS[i]=EMPTY_FLIGHT;FLIGHTS[i].fired=fired;}
pub(super) unsafe fn launch(b:*mut BattleObjectModuleAccessor,lua:u64){
 let i=match entry(b){Some(i)=>i,None=>return};if FLIGHTS[i].fired{return;}FLIGHTS[i].fired=true;
 if FLIGHTS[i].owner!=INVALID{return;}
 let mut p=*PostureModule::pos(b);ModelModule::joint_global_position(b,Hash40::new("throw"),&mut p,true);
 if !p.x.is_finite()||!p.y.is_finite()||!p.z.is_finite(){return;}
 let color=WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_COLOR);
 let effect=match color{
  40=>"supermario_cappy_hat_c40",41=>"supermario_cappy_hat_c41",42=>"supermario_cappy_hat_c42",43=>"supermario_cappy_hat_c43",
  44=>"supermario_cappy_hat_c44",45=>"supermario_cappy_hat_c45",46=>"supermario_cappy_hat_c46",47=>"supermario_cappy_hat_c47",_=>"supermario_cappy_hat"
 };
 let h=EffectModule::req(b,Hash40::new(effect),&p,&Vector3f{x:0.0,y:90.0*PostureModule::lr(b),z:0.0},1.0,0,-1,false,0) as u32;
 if h==0{return;}EffectModule::set_rate(b,h,1.0);EffectModule::set_alpha(b,h,1.0);
 FLIGHTS[i]=Flight{anchor:INVALID,tried:false,owner:(*b).battle_object_id,handle:h,glow:[0;2],sounds:[-1;3],pos:p,dir:PostureModule::lr(b),age:0,return_age:0,spring_frame:0,hover:false,back:false,fired:true,tilt:0.0,spin:90.0*PostureModule::lr(b),hit:true,target:INVALID,fit:None,};
 hat_model(b,true);
 if FLIGHTS[i].target!=INVALID {attached_tick(b);return;}
 update_glow(b,i,true);
 flight_sound(b,i);
 create_hitbox(b,lua,flight_center(FLIGHTS[i]),false);
 skyline::println!("[super_mario] Cappy launched c{} situation {}",color,StatusModule::situation_kind(b));
}
unsafe fn floor(b:*mut BattleObjectModuleAccessor,mut p:Vector3f)->Vector3f{
 let from=Vector2f{x:p.x,y:p.y+4.0};
 if GroundModule::ray_check(b,&from,&Vector2f{x:0.0,y:-8.0},true)==0{return p;}
 let(mut lo,mut hi)=(0.0f32,8.0f32);
 for _ in 0..8{let mid=(lo+hi)*0.5;if GroundModule::ray_check(b,&from,&Vector2f{x:0.0,y:-mid},true)!=0{hi=mid;}else{lo=mid;}}
 p.y=from.y-hi+2.0;p
}
pub(super) unsafe fn tick(b:*mut BattleObjectModuleAccessor,lua:u64){
 let i=match entry(b){Some(i)=>i,None=>return};let f=FLIGHTS[i];if f.owner!=(*b).battle_object_id{return;}
 hat_model(b,true);
 if FLIGHTS[i].target!=INVALID {attached_tick(b);return;}


 let status=StatusModule::status_kind(b);
 if unavailable(status)||session_for(f.owner).is_some()||
    (status>=*FIGHTER_STATUS_KIND_DAMAGE && status<=*FIGHTER_STATUS_KIND_DAMAGE_FALL)||
    (status>=*FIGHTER_STATUS_KIND_CAPTURE_PULLED && status<=*FIGHTER_STATUS_KIND_THROWN){
  clear(b,i);return;
 }
 if StopModule::is_stop(b){return;}
 FLIGHTS[i].age=FLIGHTS[i].age.saturating_add(1);
 FLIGHTS[i].spin=(f.spin+if f.back{18.0}else{36.0}*f.dir)%360.0;
 if f.hit && !f.back && StatusModule::status_kind(b)!=*FIGHTER_STATUS_KIND_SPECIAL_N{AttackModule::clear(b,7,false);FLIGHTS[i].hit=false;}
 if !f.back{
  let next=floor(b,Vector3f{x:f.pos.x+2.6*f.dir,y:f.pos.y,z:f.pos.z});
  let shield=!f.hover&&AttackModule::is_infliction_status(b,*COLLISION_KIND_MASK_SHIELD);
  let wall=!f.hover&&GroundModule::ray_check(b,&Vector2f{x:f.pos.x,y:f.pos.y.max(next.y)},&Vector2f{x:2.6*f.dir,y:0.0},true)!=0;
  if f.hover||FLIGHTS[i].age>=19||wall||shield{
   // Shield contact still recalls immediately; otherwise B holds the endpoint.
   if !shield&&ControlModule::check_button_on(b,*CONTROL_PAD_BUTTON_SPECIAL){
    if !f.hover{skyline::println!("[Cappy] hover at {} {}",f.pos.x,f.pos.y);}
    FLIGHTS[i].hover=true;
    // Keep the held hat harmless and available as a spring until release.
    if FLIGHTS[i].hit{AttackModule::clear(b,7,false);FLIGHTS[i].hit=false;}
   }else{
    if f.hover{skyline::println!("[Cappy] recalled after {} ticks",f.age);}
    FLIGHTS[i].back=true;FLIGHTS[i].hover=false;FLIGHTS[i].return_age=0;
    if FLIGHTS[i].hit{AttackModule::clear(b,7,false);FLIGHTS[i].hit=false;}
   }
  }else{FLIGHTS[i].pos=next;}
 }else{
  FLIGHTS[i].return_age=FLIGHTS[i].return_age.saturating_add(1);
  let mut goal=*PostureModule::pos(b);ModelModule::joint_global_position(b,Hash40::new("head"),&mut goal,true);
  let dx=goal.x-f.pos.x;let dy=goal.y-f.pos.y;let dz=goal.z-f.pos.z;let d=(dx*dx+dy*dy+dz*dz).sqrt();
  if !d.is_finite()||FLIGHTS[i].return_age>120{clear(b,i);return;}
  if d<4.0{
   skyline::println!("[super_mario] Cappy caught after {} ticks",f.age);
   clear(b,i);
   SoundModule::play_se(b,Hash40::new("se_mario_appeal_s06"),true,false,false,false,app::enSEType(0));
   return;
  }
  let next=Vector3f{x:f.pos.x+dx/d*4.0,y:f.pos.y+dy/d*4.0,z:f.pos.z+dz/d*4.0};
  FLIGHTS[i].pos=if dx.abs()>6.0{floor(b,next)}else{next};
 }
 if !EffectModule::is_exist_effect(b,f.handle){skyline::println!("[super_mario] Cappy effect lost");clear(b,i);return;}
 // Allow the particle emitter to become visible before holding its frame.
 if FLIGHTS[i].age>=8{EffectModule::set_rate(b,f.handle,0.0);}
 EffectModule::set_pos(b,f.handle,&FLIGHTS[i].pos);
 if FLIGHTS[i].spring_frame>0{
  let n=(FLIGHTS[i].spring_frame-1) as usize;
  let v=spring::SCALE[n];
  EffectModule::set_scale(b,f.handle,&Vector3f{x:v[0],y:v[1],z:v[2]});
  FLIGHTS[i].spring_frame=if n+1<spring::SCALE.len(){FLIGHTS[i].spring_frame+1}else{0};
 }else{EffectModule::set_scale(b,f.handle,&Vector3f{x:1.0,y:1.0,z:1.0});}
 update_glow(b,i,FLIGHTS[i].age%14==0);
 if FLIGHTS[i].age%3==0{flight_sound(b,i);}

 // Head local X is its up axis. Measure that direction instead of copying
 // bone Euler angles, which include the skeleton's rest-basis rotation.
 let mut target_tilt=0.0;
 if FLIGHTS[i].back{
  let mut head=ZERO;let mut up=ZERO;
  ModelModule::joint_global_position(b,Hash40::new("head"),&mut head,true);
  ModelModule::joint_global_position_with_offset(b,Hash40::new("head"),&Vector3f{x:1.0,y:0.0,z:0.0},&mut up,true);
  let ux=up.x-head.x;let uy=up.y-head.y;
  let p=FLIGHTS[i].pos;let distance=((head.x-p.x).powi(2)+(head.y-p.y).powi(2)+(head.z-p.z).powi(2)).sqrt();
  if ux.is_finite()&&uy.is_finite()&&distance.is_finite()&&ux*ux+uy*uy>0.0001{
   let proximity=((32.0-distance)/28.0).max(0.0).min(1.0);
   target_tilt=(-ux).atan2(uy).to_degrees().max(-55.0).min(55.0)*0.65*proximity;
  }
 }
 FLIGHTS[i].tilt+=(target_tilt-FLIGHTS[i].tilt)*0.2;
 // Accumulate phase so changing speed at turnaround never snaps rotation.
 let spin=FLIGHTS[i].spin;
 EffectModule::set_rot(b,f.handle,&Vector3f{x:0.0,y:spin,z:FLIGHTS[i].tilt});
 if FLIGHTS[i].back || FLIGHTS[i].hit {
  // Both ends use this frame's Top matrix, including when Mario moves.
  // Keep ID 7 alive within each leg. Start a fresh sweep at turnaround.
  let now=flight_center(FLIGHTS[i]);
  let prev=if f.back==FLIGHTS[i].back{flight_center(f)}else{now};
  if FLIGHTS[i].back && !FLIGHTS[i].hit && FLIGHTS[i].return_age==0{
   create_hitbox(b,lua,now,true);
   FLIGHTS[i].hit=true;
  }
  if FLIGHTS[i].hit{
   AttackModule::set_offset(b,7,&local_point(b,now));
   AttackModule::set_offset2(b,7,&local_point(b,prev));
  }
 }
}

// The flight model extends from Y 1.49 to 5.54 above the emitter.
// Rotate the visual midpoint with the hat, keeping the hit on the gameplay plane.
fn flight_center(f:Flight)->Vector3f{
 let (sin,cos)=f.tilt.to_radians().sin_cos();
 Vector3f{x:f.pos.x-3.5*sin,y:f.pos.y+3.5*cos,z:0.0}

}

// Transform the effect's world position into the animated Top bone basis.
unsafe fn local_point(b:*mut BattleObjectModuleAccessor,p:Vector3f)->Vector3f{
 let mut origin=ZERO;ModelModule::joint_global_position(b,Hash40::new("top"),&mut origin,true);
 let delta=Vector3f{x:p.x-origin.x,y:p.y-origin.y,z:p.z-origin.z};let mut coords=[0.0;3];
 for j in 0..3{let mut axis=ZERO;let mut offset=ZERO;if j==0{offset.x=1.0;}else if j==1{offset.y=1.0;}else{offset.z=1.0;}
  ModelModule::joint_global_position_with_offset(b,Hash40::new("top"),&offset,&mut axis,true);
  let v=Vector3f{x:axis.x-origin.x,y:axis.y-origin.y,z:axis.z-origin.z};let length=v.x*v.x+v.y*v.y+v.z*v.z;
  if length>0.0001{coords[j]=(delta.x*v.x+delta.y*v.y+delta.z*v.z)/length;}
 }
 Vector3f{x:coords[0],y:coords[1],z:coords[2]}
}
unsafe fn create_hitbox(b:*mut BattleObjectModuleAccessor,lua:u64,p:Vector3f,returning:bool){
 let q=local_point(b,p);let mut a:Vec<L2CValue>=(0..36).map(|_|L2CValue::new()).collect();
 a[0]=7.into();a[1]=0.into();a[2]=Hash40::new("top").into();a[3]=0.0f32.into();a[4]=361.into();
 for j in 5..8{a[j]=0.into();}a[8]=3.5f32.into();a[9]=q.x.into();a[10]=q.y.into();a[11]=q.z.into();
 a[12]=q.x.into();a[13]=q.y.into();a[14]=q.z.into();
 a[15]=0.0f32.into();a[16]=1.0f32.into();a[17]=(*ATTACK_SETOFF_KIND_OFF).into();a[18]=(*ATTACK_LR_CHECK_POS).into();a[19]=false.into();a[20]=0.into();a[21]=0.0f32.into();a[22]=0.into();
 a[23]=false.into();a[24]=false.into();a[25]=true.into();a[26]=true.into();a[27]=false.into();
 a[28]=(*COLLISION_SITUATION_MASK_GA).into();a[29]=(*COLLISION_CATEGORY_MASK_FIGHTER).into();a[30]=(*COLLISION_PART_MASK_ALL).into();a[31]=false.into();
 a[32]=Hash40::new("collision_attr_normal").into();a[33]=(*ATTACK_SOUND_LEVEL_S).into();a[34]=(*COLLISION_SOUND_ATTR_NONE).into();a[35]=(*ATTACK_REGION_OBJECT).into();
 // Outbound contact starts a capture. Only the return deals damage. Clear ID 7 at the turnaround to allow the second hit.
 a[3]=if returning {3.0f32}else{0.0f32}.into();
 a[4]=if returning {70i32}else{45i32}.into();
 a[5]=if returning {65i32}else{38i32}.into();
 a[7]=if returning {46i32}else{28i32}.into();
 a[8]=4.0f32.into();a[15]=0.65f32.into();
 a[25]=false.into();a[26]=false.into();a[27]=false.into();
 a[34]=(*COLLISION_SOUND_ATTR_PUNCH).into();
 if !returning && INPUT_READY {
  a[4]=361.into();a[5]=0.into();a[7]=0.into();a[15]=0.0f32.into();
  a[25]=true.into();a[26]=true.into();a[34]=(*COLLISION_SOUND_ATTR_NONE).into();
 }else if !returning {a[3]=5.0f32.into();}
 let mut agent=smash::lib::L2CAgent::new(lua);agent.clear_lua_stack();for v in a.iter_mut(){agent.push_lua_stack(v);}app::sv_animcmd::ATTACK(lua);agent.clear_lua_stack();
}
unsafe fn hair_model(b:*mut BattleObjectModuleAccessor,uncovered:bool){
 for (group,mesh,show) in [("Mario_Nohat","mario_nohat",uncovered),("Mario_Hair","mario_hair",!uncovered)]{
  let visibility=if !uncovered{*MESH_VISIBILITY_NONE}else if show{*MESH_VISIBILITY_TRUE}else{*MESH_VISIBILITY_FALSE};
  VisibilityModule::set_mesh_visibility(b,Hash40::new(group),visibility,true);
  ModelModule::set_mesh_visibility(b,Hash40::new(mesh),show);
 }
}
pub(super) unsafe fn windup_hair(b:*mut BattleObjectModuleAccessor,uncovered:bool){
 if let Some(i)=entry(b){if FLIGHTS[i].owner==INVALID{hair_model(b,uncovered);}}
}
unsafe fn hat_model(b:*mut BattleObjectModuleAccessor,away:bool){
 let scale=if away{0.0001}else{1.0};
 ModelModule::set_joint_scale(b,Hash40::new("hat"),&Vector3f{x:scale,y:scale,z:scale});
 let visibility=if away{*MESH_VISIBILITY_FALSE}else{*MESH_VISIBILITY_NONE};
 VisibilityModule::set_mesh_visibility(b,Hash40::new("Mario_Hathead"),visibility,true);
 ModelModule::set_mesh_visibility(b,Hash40::new("mario_hathead"),!away);
 hair_model(b,away);
}
unsafe fn clear_glow(b:*mut BattleObjectModuleAccessor,i:usize){
 for h in FLIGHTS[i].glow{if h!=0&&EffectModule::is_exist_effect(b,h){EffectModule::kill(b,h,true,true);}}
 FLIGHTS[i].glow=[0;2];
}
unsafe fn update_glow(b:*mut BattleObjectModuleAccessor,i:usize,refresh:bool){
 if refresh{clear_glow(b,i);}
 for j in 0..2{
  let mut pos=FLIGHTS[i].pos;pos.y+=if j==0{2.3}else{2.0};
  let mut h=FLIGHTS[i].glow[j];
  if refresh{
   let (effect,scale)=if j==0{("sys_starring_trace",0.1)}else{("sys_spin_wind",0.45)};
   h=EffectModule::req(b,Hash40::new(effect),&pos,&ZERO,scale,0,-1,false,0) as u32;
   FLIGHTS[i].glow[j]=h;
   if h!=0&&j==1{EffectModule::set_rgb(b,h,1.0,0.93,0.5);}
  }
  if h!=0&&EffectModule::is_exist_effect(b,h){EffectModule::set_pos(b,h,&pos);}
 }
}

// Original side-B cycles s02/s03/s04 with 3-frame spacing. Keep emission
// positional at Cappy and independent of Mario's motion/status duration.
unsafe fn stop_flight_sounds(b:*mut BattleObjectModuleAccessor,i:usize){
 for h in FLIGHTS[i].sounds{if h>=0{SoundModule::stop_se_handle(b,h,0);}}
 FLIGHTS[i].sounds=[-1;3];
}
unsafe fn flight_sound(b:*mut BattleObjectModuleAccessor,i:usize){
 let j=((FLIGHTS[i].age/3)%3) as usize;
 let old=FLIGHTS[i].sounds[j];if old>=0{SoundModule::stop_se_handle(b,old,0);}
 let name=["se_mario_appeal_s02","se_mario_appeal_s03","se_mario_appeal_s04"][j];
 FLIGHTS[i].sounds[j]=SoundModule::play_se_pos(b,Hash40::new(name),&FLIGHTS[i].pos,false,false) as i32;
}





pub(super) unsafe fn finish(b:*mut BattleObjectModuleAccessor){
 if let Some(i)=entry(b){
  // A hit can be queued during hitstop. If the throw ends before the
  // possession session starts, never carry that contact into damage or idle.
  if PENDING_OWNER[i]==(*b).battle_object_id {
   PENDING[i]=INVALID;PENDING_OWNER[i]=INVALID;PENDING_AGE[i]=0;
  }
  if FLIGHTS[i].owner==(*b).battle_object_id {clear(b,i);}
 }
}

pub(super) unsafe fn forget(id:u32){for i in 0..8{if id==INVALID||FLIGHTS[i].owner==id{FLIGHTS[i]=EMPTY_FLIGHT;}}}
pub(super) unsafe extern "C" fn contact(f:&mut L2CFighterCommon,a:&L2CValue,b:&L2CValue)->L2CValue{
 let owner=f.module_accessor;let i=match entry(owner){Some(i)=>i,None=>return 0.into()};
 if !INPUT_READY||!ours(owner)||!FLIGHTS[i].hit||FLIGHTS[i].back||FLIGHTS[i].hover||capture_busy((*owner).battle_object_id){return 0.into();}
 for data in [a,b]{if data.val_type!=smash::lib::L2CValueType::Table{continue;}
  let kind=&data["kind_"];let target=&data["object_id_"];
  if kind.val_type!=smash::lib::L2CValueType::Int||kind.get_i32()!=*COLLISION_KIND_HIT||target.val_type!=smash::lib::L2CValueType::Int{continue;}
  let id=target.get_u32();if id==(*owner).battle_object_id||capture_busy(id){continue;}
  if let Some(t)=object(id){if capture_protected(t){continue;}
   PENDING[i]=id;PENDING_OWNER[i]=(*owner).battle_object_id;PENDING_AGE[i]=0;
   AttackModule::clear(owner,7,false);FLIGHTS[i].hit=false;FLIGHTS[i].target=id;stop_flight_sounds(owner,i);clear_glow(owner,i);attached_tick(owner);log!(&format!("Cappy capture contact owner={} target={}",(*owner).battle_object_id,id));break;
  }
 }
 0.into()
}

pub(super) unsafe fn dismiss(b:*mut BattleObjectModuleAccessor){if let Some(i)=entry(b){if FLIGHTS[i].owner==(*b).battle_object_id{clear(b,i);}}}
fn unit(v:Vector3f)->Option<Vector3f>{
 let length=(v.x*v.x+v.y*v.y+v.z*v.z).sqrt();
 if !length.is_finite()||length<0.0001{return None;}
 Some(Vector3f{x:v.x/length,y:v.y/length,z:v.z/length})
}
fn cross(a:Vector3f,b:Vector3f)->Vector3f{Vector3f{x:a.y*b.z-a.z*b.y,y:a.z*b.x-a.x*b.z,z:a.x*b.y-a.y*b.x}}

#[derive(Clone,Copy)]
struct BoneFit {
 bone:Hash40, offset:[f32;3], axes:[[f32;3];3], scale:[f32;3],
 hidden:[u64;16]
}
const FIT_FILE:&str="sd:/ultimate/mods/[Moveset] Super Mario/cappy_fits.txt";
fn parse_fit(line:&str,kind:i32,color:i32)->Option<(i32,BoneFit)> {
 let mut fields=line.split('|');
 if fields.next()?.parse::<i32>().ok()?!=kind {return None;}
 let lo=fields.next()?.parse::<u8>().ok()? as i32;
 let hi=fields.next()?.parse::<u8>().ok()? as i32;
 if !(lo..=hi).contains(&color){return None;}
 let name=fields.next()?;
 if name.is_empty() || name.len()>128 || !name.is_ascii(){return None;}
 let mut floats=fields.next()?.split_ascii_whitespace();
 let mut v=[0f32;15];
 for n in &mut v {
  *n=floats.next()?.parse().ok()?;
  if !n.is_finite() || n.abs()>1000.0 {return None;}
 }
 if floats.next().is_some()||v[12..].iter().any(|n|*n<0.001||*n>100.0){return None;}
 let axes=[[v[3],v[4],v[5]],[v[6],v[7],v[8]],[v[9],v[10],v[11]]];
 for a in axes {if (a.iter().map(|x|x*x).sum::<f32>()-1.0).abs()>0.01{return None;}}
 let [a,b,c]=axes;
 let det=a[0]*(b[1]*c[2]-b[2]*c[1])+a[1]*(b[2]*c[0]-b[0]*c[2])+a[2]*(b[0]*c[1]-b[1]*c[0]);
 if (det-1.0).abs()>0.01{return None;}
 let mut hidden=[0u64;16];
 for (i,key) in fields.next()?.split(';').filter(|v|!v.is_empty()).enumerate(){
  if i>=16||key.len()>200||!key.is_ascii(){return None;}
  hidden[i]=smash::hash40(key);
 }
 Some((hi-lo,BoneFit{bone:Hash40::new(name),offset:[v[0],v[1],v[2]],axes,scale:[v[12],v[13],v[14]],hidden}))
}
fn lookup(data:&str,kind:i32,color:i32)->Option<BoneFit>{
 data.lines().rev().filter_map(|l|parse_fit(l,kind,color)).min_by_key(|x|x.0).map(|x|x.1)
}
fn load_fit(kind:i32,color:i32)->Option<BoneFit>{
 use std::io::Read;
 if let Ok(file)=std::fs::File::open(FIT_FILE){
  let mut data=String::new();
  if matches!(file.take(262145).read_to_string(&mut data),Ok(n) if n<=262144){
   if let Some(f)=lookup(&data,kind,color){
    skyline::println!("[Cappy] fit file kind {} c{} scale {} hides {}",kind,color,f.scale[0],f.hidden.iter().filter(|x|**x!=0).count());
    return Some(f);
   }
  }
 }
 lookup(include_str!("default_fits.txt"),kind,color)
}
unsafe fn meshes(t:*mut BattleObjectModuleAccessor,fit:BoneFit,hide:bool){
 for hash in fit.hidden {
  if hash==0{break;}
  let key=Hash40{hash};
  VisibilityModule::set_mesh_visibility(t,key,if hide{*MESH_VISIBILITY_FALSE}else{*MESH_VISIBILITY_NONE},true);
 }
}
unsafe fn automatic(t:*mut BattleObjectModuleAccessor,kind:i32)->BoneFit{
 let goomba=kind==*FIGHTER_KIND_PICHU&&(120..128).contains(&WorkModule::get_int(t,*FIGHTER_INSTANCE_WORK_ID_INT_COLOR));
 let offset=if goomba{Vector3f{x:3.0,y:0.0,z:0.0}}else if kind==*FIGHTER_KIND_LINK{Vector3f{x:if [1,3,5,7].contains(&WorkModule::get_int(t,*FIGHTER_INSTANCE_WORK_ID_INT_COLOR)){2.0}else{0.0},y:-1.0,z:0.0}}else if kind==*FIGHTER_KIND_BAYONETTA{Vector3f{x:-0.5,y:0.0,z:0.0}}else if kind==*FIGHTER_KIND_LUCAS{Vector3f{x:4.0,y:0.0,z:-0.5}}else if kind==*FIGHTER_KIND_MEWTWO{Vector3f{x:1.5,y:0.0,z:0.0}}else if kind==*FIGHTER_KIND_ROBOT{Vector3f{x:1.0,y:0.0,z:0.0}}else{ZERO};
 let fit=if kind==*FIGHTER_KIND_RIDLEY{0.601115752}else if goomba{0.795056271}else if kind==*FIGHTER_KIND_BAYONETTA{0.54}else if [*FIGHTER_KIND_KIRBY,*FIGHTER_KIND_PURIN,*FIGHTER_KIND_DEDEDE].contains(&kind){1.45}else if [*FIGHTER_KIND_KOOPA,*FIGHTER_KIND_KROOL,*FIGHTER_KIND_DONKEY].contains(&kind){1.6}else if [*FIGHTER_KIND_MARIO,*FIGHTER_KIND_MARIOD,*FIGHTER_KIND_LUIGI,*FIGHTER_KIND_WARIO].contains(&kind){1.0}else{0.72};
 BoneFit {bone:Hash40::new("head"),hidden:[0;16],offset:[offset.z,offset.x,offset.y],axes:[[1.0,0.0,0.0],[0.0,1.0,0.0],[0.0,0.0,1.0]],scale:[fit;3]}
}
unsafe fn place_bone_fit(t:*mut BattleObjectModuleAccessor,fit:&BoneFit)->Option<(Vector3f,Vector3f,Vector3f)>{
 let bone=fit.bone;
 let mut origin=ZERO;
 ModelModule::joint_global_position(t,bone,&mut origin,true);
 // Transform authored axes and translation with the same animated joint.
 // The sampled lengths already include overall fighter size.
 let transform=|v:[f32;3]| {
  let local=Vector3f{x:v[1],y:v[2],z:v[0]};
  let mut point=ZERO;
  ModelModule::joint_global_position_with_offset(t,bone,&local,&mut point,true);
  Vector3f{x:point.x-origin.x,y:point.y-origin.y,z:point.z-origin.z}
 };
 let delta=transform(fit.offset);
 let pos=Vector3f{x:origin.x+delta.x,y:origin.y+delta.y,z:origin.z+delta.z};
 let length=|v:Vector3f|(v.x*v.x+v.y*v.y+v.z*v.z).sqrt();
 let up_axis=transform(fit.axes[1]);
 let front_axis=transform(fit.axes[2]);
 let axis_scale=[length(transform(fit.axes[0]))*fit.scale[0],length(up_axis)*fit.scale[1],length(front_axis)*fit.scale[2]];
 if ![pos.x,pos.y,pos.z].iter().all(|x|x.is_finite()) || axis_scale.iter().any(|x|!x.is_finite()||*x<0.00001){return None;}
 let up=unit(up_axis)?;
 let right=unit(cross(up,front_axis))?;
 let front=unit(cross(right,up))?;
 let horizontal=(right.x*right.x+right.y*right.y).sqrt();
 let yaw=(-right.z).atan2(horizontal);
 let (pitch,roll)=if horizontal>0.0001{(up.z.atan2(front.z),right.y.atan2(right.x))}else{((-front.y).atan2(up.y),0.0)};
 Some((pos,Vector3f{x:pitch.to_degrees(),y:yaw.to_degrees(),z:roll.to_degrees()},Vector3f{x:axis_scale[0],y:axis_scale[1],z:axis_scale[2]}))
}
type Boma=*mut BattleObjectModuleAccessor;
unsafe fn anchor(b:Boma,id:u32)->Option<Boma>{
 let k=*FIGHTER_MARIO_GENERATE_ARTICLE_CAPPY;
 if !ArticleModule::is_exist(b,k){return None;}
 let a=ArticleModule::get_article(b,k);
 if a.is_null(){return None;}
 let key=Article::get_battle_object_id(a) as u32;
 if (id!=INVALID&&id!=key)||!app::sv_battle_object::is_active(key){return None;}
 let w=app::sv_battle_object::module_accessor(key);
 if w.is_null()||app::utility::get_kind(&mut *w)!=*WEAPON_KIND_MARIO_CAPPY{return None;}
 Some(w)
}
unsafe fn remove_anchor(b:Boma,i:usize){
 let f=FLIGHTS[i]; if f.anchor==INVALID{return;}
 FLIGHTS[i].anchor=INVALID;
 if let Some(w)=anchor(b,f.anchor){
  LinkModule::remove_model_constraint(w,true);
  if LinkModule::is_link(w,*WEAPON_LINK_NO_CONSTRAINT){LinkModule::unlink(w,*WEAPON_LINK_NO_CONSTRAINT);}
  ArticleModule::remove_exist(b,*FIGHTER_MARIO_GENERATE_ARTICLE_CAPPY,app::ArticleOperationTarget(*ARTICLE_OPE_TARGET_ALL));
  skyline::println!("[Anchor] removed");
 }
}
unsafe fn link_hat(b:Boma,t:Boma,i:usize,fit:BoneFit)->bool{
 let f=FLIGHTS[i];
 if f.tried && f.anchor==INVALID{return false;}
 if f.anchor!=INVALID{
  if let Some(w)=anchor(b,f.anchor){
   if LinkModule::is_model_constraint(w)&&LinkModule::is_link(w,*WEAPON_LINK_NO_CONSTRAINT){return true;}
  }
  skyline::println!("[Anchor] lost");remove_anchor(b,i);FLIGHTS[i].tried=true;return false;
 }
 FLIGHTS[i].tried=true;
 let k=*FIGHTER_MARIO_GENERATE_ARTICLE_CAPPY;
 if ArticleModule::is_exist(b,k){skyline::println!("[Anchor] busy");return false;}
 ArticleModule::generate_article(b,k,false,-1);
 let Some(w)=anchor(b,INVALID) else{skyline::println!("[Anchor] unavailable");return false;};
 FLIGHTS[i].anchor=(*w).battle_object_id;
 
 LinkModule::remove_model_constraint(w,true);
 let n=*WEAPON_LINK_NO_CONSTRAINT;
 if LinkModule::is_link(w,n){LinkModule::unlink(w,n);}
 LinkModule::link(w,n,(*t).battle_object_id);
 if !LinkModule::is_link(w,n){skyline::println!("[Anchor] link failed");remove_anchor(b,i);FLIGHTS[i].tried=true;return false;}
 LinkModule::set_model_constraint_pos_ort(w,n,Hash40::new("cappy"),fit.bone,(*CONSTRAINT_FLAG_POSITION|*CONSTRAINT_FLAG_ORIENTATION|*CONSTRAINT_FLAG_MTX|*CONSTRAINT_FLAG_OFFSET_TRANSLATE|*CONSTRAINT_FLAG_OFFSET_ROT|*CONSTRAINT_FLAG_OFFSET_SCALE) as u32,true);
 skyline::println!("[Anchor] mesh attached {} constraint {}",(*w).battle_object_id,LinkModule::is_model_constraint(w));
 VisibilityModule::set_whole(w,true);show_hat(w,true);fit_article(w,fit);
 EffectModule::set_visible(b,f.handle,false);
 true
}
pub(super) unsafe fn startup_cap(b:Boma){
 if let Some(w)=anchor(b,INVALID){
  show_hat(w,false);
  skyline::println!("[Anchor] startup eyes");
 }
}
unsafe fn show_hat(w:Boma,worn:bool){
 for name in ["eyepupil","eyeopenleft","eyeopenright","eyepupilshape","eyeopenleftshape","eyeopenrightshape"]{
  ModelModule::set_mesh_visibility(w,Hash40::new(name),!worn);
 }
 for name in ["possessioncap0","possessioncap1","possessioncap2","possessioncap3"]{
  ModelModule::set_mesh_visibility(w,Hash40::new(name),worn);
 }
 if !worn{ModelModule::set_joint_scale(w,Hash40::new("capfit"),&ZERO);}
}
unsafe fn fit_article(w:Boma,f:BoneFit){
 // The article vertices are already in joint coordinates (up, front, right).
 // Conjugate the saved orientation by the same cyclic permutation.
 let local=|a:[f32;3]|Vector3f{x:a[1],y:a[2],z:a[0]};
 let x=local(f.axes[1]);let y=local(f.axes[2]);let z=local(f.axes[0]);
 let horiz=(x.x*x.x+x.y*x.y).sqrt();
 let (rx,rz)=if horiz>0.0001{(y.z.atan2(z.z),x.y.atan2(x.x))}else{((-z.y).atan2(y.y),0.)};
 let angles=Vector3f{x:rx.to_degrees(),y:(-x.z).atan2(horiz).to_degrees(),z:rz.to_degrees()};
 // The engine multiplies translation by the article rotation and scale.
 // Convert the bone-space offset to article space once at capture.
 let o=local(f.offset);
 let dot=|axis:Vector3f|axis.x*o.x+axis.y*o.y+axis.z*o.z;
 let delta=Vector3f{x:dot(x)/f.scale[1],y:dot(y)/f.scale[2],z:dot(z)/f.scale[0]};
 LinkModule::set_constraint_translate_offset(w,&delta);
 LinkModule::set_constraint_rot_offset(w,&angles);
 LinkModule::set_constraint_scale_offset(w,&local(f.scale));
}

pub(super) unsafe fn attached_tick(b:*mut BattleObjectModuleAccessor){
 let i=match entry(b){Some(i)=>i,None=>return};let f=FLIGHTS[i];if f.owner!=(*b).battle_object_id||f.target==INVALID{return;}
 if unavailable(StatusModule::status_kind(b)){clear(b,i);return;}
 let valid=session_for(f.owner).map(|j|SESSIONS[j].target==f.target).unwrap_or(false)||PENDING[i]==f.target;
 if !valid{clear(b,i);return;}
 let t=match object(f.target){Some(t)=>t,None=>{clear(b,i);return;}};
 if unavailable(StatusModule::status_kind(t)){clear(b,i);return;}
 let kind=app::utility::get_kind(&mut *t);
 let fit=match f.fit{
  Some(fit)=>fit,
  None=>{
   let fit=load_fit(kind,WorkModule::get_int(t,*FIGHTER_INSTANCE_WORK_ID_INT_COLOR)).unwrap_or_else(||automatic(t,kind));
   FLIGHTS[i].fit=Some(fit);
   fit
  }
 };
 meshes(t,fit,true);
 if kind!=*FIGHTER_KIND_KIRBY && !(kind==*FIGHTER_KIND_PIKMIN&&(64..80).contains(&WorkModule::get_int(t,*FIGHTER_INSTANCE_WORK_ID_INT_COLOR))) && link_hat(b,t,i,fit){return;}
 let Some((hat_pos,rot,hat_scale))=place_bone_fit(t,&fit).or_else(||place_bone_fit(t,&automatic(t,kind))) else{return;};
 if !EffectModule::is_exist_effect(b,f.handle){clear(b,i);return;}
 EffectModule::set_rate(b,f.handle,0.0);EffectModule::set_pos(b,f.handle,&hat_pos);EffectModule::set_rot(b,f.handle,&rot);
 EffectModule::set_scale(b,f.handle,&hat_scale);
 // Re-enable only this handle after hidden Mario's ordinary effects are hidden.
 let paper_mario=kind==*FIGHTER_KIND_PIKMIN&&(64..80).contains(&WorkModule::get_int(t,*FIGHTER_INSTANCE_WORK_ID_INT_COLOR));
 EffectModule::set_visible(b,f.handle,VisibilityModule::is_visible(t)&&!paper_mario);
 FLIGHTS[i].pos=hat_pos;
}



// Let a completed throw hand control back to Mario while Cappy is away.
pub(super) unsafe fn free_flight(b:*mut BattleObjectModuleAccessor)->bool{
 let Some(i)=entry(b) else{return false;};
 let f=FLIGHTS[i];
 f.owner==(*b).battle_object_id && f.target==INVALID && (f.hover||f.back)
}
pub(super) unsafe fn spring_contact(t:*mut BattleObjectModuleAccessor){
 let id=(*t).battle_object_id;
 if unavailable(StatusModule::status_kind(t))||capture_busy(id)||StopModule::is_stop(t)||!VisibilityModule::is_visible(t){return;}
 if !spring::can_bounce(t){return;}
 for i in 0..8{
  let f=FLIGHTS[i];
  if f.owner==INVALID||!f.hover||f.back||f.target!=INVALID||session_for(f.owner).is_some(){continue;}
  let o=match object(f.owner){Some(o)=>o,None=>continue};
  if StopModule::is_stop(o){continue;}
  if spring::crosses_top(t,f.pos){
   FLIGHTS[i].spring_frame=1;
   spring::bounce(t);
   log!(&format!("Cappy spring owner={} rider={}",f.owner,id));return;
  }
 }
}


pub(super) unsafe fn hat_away(b:Boma)->bool {entry(b).map_or(false,|i|FLIGHTS[i].owner==(*b).battle_object_id)}
