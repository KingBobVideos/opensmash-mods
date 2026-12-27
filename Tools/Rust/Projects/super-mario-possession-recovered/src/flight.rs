use super::*;
#[derive(Clone,Copy)]
struct Flight{owner:u32,handle:u32,glow:[u32;2],sounds:[i32;3],pos:Vector3f,dir:f32,age:u32,return_age:u32,hover:bool,back:bool,fired:bool,tilt:f32,spin:f32,hit:bool,target:u32,spring_frame:u32}
const ZERO:Vector3f=Vector3f{x:0.0,y:0.0,z:0.0};
const EMPTY_FLIGHT:Flight=Flight{owner:INVALID,handle:0,glow:[0;2],sounds:[-1;3],pos:ZERO,dir:1.0,age:0,return_age:0,hover:false,back:false,fired:false,tilt:0.0,spin:0.0,hit:false,target:INVALID,spring_frame:0};
static mut FLIGHTS:[Flight;8]=[EMPTY_FLIGHT;8];
pub(super) unsafe fn begin(b:*mut BattleObjectModuleAccessor){if let Some(i)=entry(b){FLIGHTS[i].fired=false;}}
pub(super) unsafe fn forget(id:u32){for i in 0..8{if id==INVALID||FLIGHTS[i].owner==id{FLIGHTS[i]=EMPTY_FLIGHT;}}}
unsafe fn clear(b:*mut BattleObjectModuleAccessor,i:usize){stop_flight_sounds(b,i);clear_glow(b,i);hat_model(b,false);if FLIGHTS[i].hit{AttackModule::clear(b,7,false);}let h=FLIGHTS[i].handle;if h!=0&&EffectModule::is_exist_effect(b,h){EffectModule::kill(b,h,true,true);}let fired=FLIGHTS[i].fired;FLIGHTS[i]=EMPTY_FLIGHT;FLIGHTS[i].fired=fired;}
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
 FLIGHTS[i]=Flight{owner:(*b).battle_object_id,handle:h,glow:[0;2],sounds:[-1;3],pos:p,dir:PostureModule::lr(b),age:0,return_age:0,hover:false,back:false,fired:true,tilt:0.0,spin:90.0*PostureModule::lr(b),hit:true,target:INVALID,spring_frame:0};
 hat_model(b,true);
 update_glow(b,i,true);
 flight_sound(b,i);
 create_hitbox(b,lua,p,false);
 log!("Cappy model effect and capture hitbox launched at Throw frame60");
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
 if f.target!=INVALID{stop_flight_sounds(b,i);clear_glow(b,i);attached_tick(b);return;}
 if unavailable(StatusModule::status_kind(b))||session_for(f.owner).is_some(){clear(b,i);return;}
 if StopModule::is_stop(b){return;}
 FLIGHTS[i].age=FLIGHTS[i].age.saturating_add(1);
 FLIGHTS[i].spin=(f.spin+if f.back{18.0}else{36.0}*f.dir)%360.0;
 if f.hit && !f.back && StatusModule::status_kind(b)!=*FIGHTER_STATUS_KIND_SPECIAL_S{AttackModule::clear(b,7,false);FLIGHTS[i].hit=false;}
 if !f.back{
  let next=floor(b,Vector3f{x:f.pos.x+2.6*f.dir,y:f.pos.y,z:f.pos.z});
  let shield=AttackModule::is_infliction_status(b,*COLLISION_KIND_MASK_SHIELD);
  let wall=!f.hover&&GroundModule::ray_check(b,&Vector2f{x:f.pos.x,y:f.pos.y.max(next.y)},&Vector2f{x:2.6*f.dir,y:0.0},true)!=0;
  if f.hover||FLIGHTS[i].age>=24||wall||shield{
   // Shield contact still recalls immediately; otherwise B holds the endpoint.
   if !shield&&ControlModule::check_button_on(b,*CONTROL_PAD_BUTTON_SPECIAL){
    FLIGHTS[i].hover=true;
    // Hover is a spring only, even before Mario finishes the throw motion.
    if FLIGHTS[i].hit{AttackModule::clear(b,7,false);FLIGHTS[i].hit=false;}
   }else{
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
   clear(b,i);
   SoundModule::play_se(b,Hash40::new("se_mario_appeal_s06"),true,false,false,false,app::enSEType(0));
   return;
  }
  let next=Vector3f{x:f.pos.x+dx/d*4.0,y:f.pos.y+dy/d*4.0,z:f.pos.z+dz/d*4.0};
  FLIGHTS[i].pos=if dx.abs()>6.0{floor(b,next)}else{next};
 }
 if FLIGHTS[i].back&&!FLIGHTS[i].hit{
  // Only the first return frame creates the hitbox; subsequent frames move it.
  if FLIGHTS[i].return_age<=1{create_hitbox(b,lua,FLIGHTS[i].pos,true);FLIGHTS[i].hit=true;}
 }
 if !EffectModule::is_exist_effect(b,f.handle){log!(&format!("Cappy model effect ended early at age={}",FLIGHTS[i].age));clear(b,i);return;}
 // Allow the particle emitter to become visible before holding its frame.
 if FLIGHTS[i].age>=8{EffectModule::set_rate(b,f.handle,0.0);}
 if FLIGHTS[i].age==8||FLIGHTS[i].age==24{log!(&format!("Cappy model effect alive age={} return={} pos={:.2},{:.2}",FLIGHTS[i].age,FLIGHTS[i].back,FLIGHTS[i].pos.x,FLIGHTS[i].pos.y));}
 EffectModule::set_pos(b,f.handle,&FLIGHTS[i].pos);
 if FLIGHTS[i].spring_frame>0{
  let n=(FLIGHTS[i].spring_frame-1) as usize;
  let v=spring::SCALE[n];
  EffectModule::set_scale(b,f.handle,&Vector3f{x:v[0],y:v[1],z:v[2]});
  FLIGHTS[i].spring_frame=if n+1<spring::SCALE.len(){FLIGHTS[i].spring_frame+1}else{0};
 }else{EffectModule::set_scale(b,f.handle,&Vector3f{x:1.0,y:1.0,z:1.0});}
 update_glow(b,i,FLIGHTS[i].age%14==0);
 if FLIGHTS[i].age%3==0{flight_sound(b,i);}
 if FLIGHTS[i].hit{AttackModule::set_offset(b,7,&local_point(b,FLIGHTS[i].pos));}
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
 a[15]=0.0f32.into();a[16]=1.0f32.into();a[17]=(*ATTACK_SETOFF_KIND_OFF).into();a[18]=(*ATTACK_LR_CHECK_POS).into();a[19]=false.into();a[20]=0.into();a[21]=0.0f32.into();a[22]=0.into();
 a[23]=false.into();a[24]=false.into();a[25]=true.into();a[26]=true.into();a[27]=false.into();
 a[28]=(*COLLISION_SITUATION_MASK_GA).into();a[29]=(*COLLISION_CATEGORY_MASK_FIGHTER).into();a[30]=(*COLLISION_PART_MASK_ALL).into();a[31]=false.into();
 a[32]=Hash40::new("collision_attr_normal").into();a[33]=(*ATTACK_SOUND_LEVEL_S).into();a[34]=(*COLLISION_SOUND_ATTR_NONE).into();a[35]=(*ATTACK_REGION_OBJECT).into();
 if returning{
  // Revamp game_specials late hit: 8%, 75 degrees, KBG40/BKB80,
  // radius8, .75 hitlag, SDI1, no rehit. Offset follows the independent hat.
  a[3]=8.0f32.into();a[4]=75.into();a[5]=40.into();a[7]=80.into();a[8]=8.0f32.into();
  a[15]=0.75f32.into();a[25]=false.into();a[26]=false.into();a[27]=true.into();
  a[33]=(*ATTACK_SOUND_LEVEL_M).into();a[34]=(*COLLISION_SOUND_ATTR_PUNCH).into();
 }
 let mut agent=smash::lib::L2CAgent::new(lua);agent.clear_lua_stack();for v in a.iter_mut(){agent.push_lua_stack(v);}app::sv_animcmd::ATTACK(lua);agent.clear_lua_stack();
}
pub(super) unsafe fn outward(b:*mut BattleObjectModuleAccessor)->bool{entry(b).map(|i|FLIGHTS[i].owner==(*b).battle_object_id&&!FLIGHTS[i].back&&!FLIGHTS[i].hover).unwrap_or(false)}
pub(super) unsafe extern "C" fn contact(f:&mut L2CFighterCommon,a:&L2CValue,b:&L2CValue)->L2CValue{
 let owner=f.module_accessor;let i=match entry(owner){Some(i)=>i,None=>return 0.into()};
 if !INPUT_READY||!ours(owner)||!FLIGHTS[i].hit||FLIGHTS[i].back||FLIGHTS[i].hover||session_for((*owner).battle_object_id).is_some(){return 0.into();}
 for data in [a,b]{if data.val_type!=smash::lib::L2CValueType::Table{continue;}
  let kind=&data["kind_"];let target=&data["object_id_"];
  if kind.val_type!=smash::lib::L2CValueType::Int||kind.get_i32()!=*COLLISION_KIND_HIT||target.val_type!=smash::lib::L2CValueType::Int{continue;}
  let id=target.get_u32();if id==(*owner).battle_object_id||session_for(id).is_some(){continue;}
  if let Some(t)=object(id){if unavailable(StatusModule::status_kind(t)){continue;}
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
unsafe fn head_rotation(t:*mut BattleObjectModuleAccessor,head:Vector3f)->Option<Vector3f>{
 // Head-local X points up and Y points forward. The model is Y-up/Z-forward.
 // Sample directions and remove scale; do not copy rest-basis Euler angles.
 let mut up=ZERO;let mut front=ZERO;
 ModelModule::joint_global_position_with_offset(t,Hash40::new("head"),&Vector3f{x:1.0,y:0.0,z:0.0},&mut up,true);
 ModelModule::joint_global_position_with_offset(t,Hash40::new("head"),&Vector3f{x:0.0,y:1.0,z:0.0},&mut front,true);
 let up=unit(Vector3f{x:up.x-head.x,y:up.y-head.y,z:up.z-head.z})?;
 let front=unit(Vector3f{x:front.x-head.x,y:front.y-head.y,z:front.z-head.z})?;
 let right=unit(cross(up,front))?;
 let front=unit(cross(right,up))?;
 // Matrix columns are right/up/front. Decompose Rz * Ry * Rx, with an
 // explicit singular case for the +/-90-degree yaw common in side views.
 let horizontal=(right.x*right.x+right.y*right.y).sqrt();
 let yaw=(-right.z).atan2(horizontal);
 let (pitch,roll)=if horizontal>0.0001{
  (up.z.atan2(front.z),right.y.atan2(right.x))
 }else{((-front.y).atan2(up.y),0.0)};
 Some(Vector3f{x:pitch.to_degrees(),y:yaw.to_degrees(),z:roll.to_degrees()})
}
// Fit extracted from the saved Ness Blender project. Compose in the same
// orthonormal hat frame as head_rotation, not raw sampled Z (which can mirror).
// Canonical axes: hat right = cross(head up, head forward), Y = up, Z = forward.
struct BoneFit { bone: &'static str, offset: [f32;3], axes: [[f32;3];3], scale: [f32;3] }
unsafe fn costume_bone_fit(kind:i32,color:i32)->Option<BoneFit>{
 if kind==*FIGHTER_KIND_WARIO && (32..36).contains(&color) { return Some(BoneFit { bone:"head", offset:[0.000000002, -1.114285111, -0.034711074], axes:[[1.000000000, 0.000000003, 0.000000044],[-0.000000005, 0.993272364, 0.115801454],[-0.000000046, -0.115801498, 0.993272364]], scale:[1.309611184, 1.322635838, 1.322635845] }); }
 if kind==*FIGHTER_KIND_SAMUS && (32..40).contains(&color) { return Some(BoneFit { bone:"head", offset:[0.000000025, 0.138635695, -0.587534726], axes:[[1.000000000, -0.000000002, 0.000000044],[-0.000000013, 0.947441459, 0.319929183],[-0.000000040, -0.319929034, 0.947441518]], scale:[0.485240870, 0.485240728, 0.485240739] }); }
 if kind==*FIGHTER_KIND_KOOPA && (32..40).contains(&color) { return Some(BoneFit { bone:"head", offset:[0.000000008, 4.759532928, -0.255927175], axes:[[1.000000000, 0.000000039, 0.000000044],[-0.000000006, 0.980624735, 0.195895672],[-0.000000030, -0.195895433, 0.980624795]], scale:[1.260934119, 1.116063162, 1.116063333] }); }
 if kind==*FIGHTER_KIND_LUCAS && (120..128).contains(&color) { return Some(BoneFit { bone:"head", offset:[0.000001107, 1.921696782, -0.477006912], axes:[[1.000000000, -0.000000041, 0.000000087],[0.000000023, 0.979093492, 0.203410774],[-0.000000104, -0.203410715, 0.979093552]], scale:[1.048085950, 1.002035638, 1.046140007] }); }
 if kind==*FIGHTER_KIND_GAMEWATCH && (0..8).contains(&color) { return Some(BoneFit { bone:"head", offset:[0.000000004, 0.644360542, -0.095237970], axes:[[0.999999940, 0.000000119, 0.000000044],[0.000000013, 0.958089828, -0.286467731],[-0.000000042, 0.286467731, 0.958089828]], scale:[1.103380691, 1.103380674, 1.103380674] }); }
 if kind==*FIGHTER_KIND_DAISY && (0..8).contains(&color) { return Some(BoneFit { bone:"head", offset:[0.000000007, 0.005934807, -0.157757431], axes:[[1.000000000, -0.000000000, 0.000000044],[0.000000000, 1.000000000, -0.000000346],[-0.000000047, 0.000000490, 1.000000000]], scale:[0.936532316, 0.947470259, 0.805218938] }); }
 if kind==*FIGHTER_KIND_PEACH && (0..8).contains(&color) { return Some(BoneFit { bone:"head", offset:[0.000000021, 0.669641495, -0.438161463], axes:[[1.000000000, -0.000000000, 0.000000044],[0.000000000, 1.000000000, -0.000000358],[-0.000000047, 0.000000477, 0.999999940]], scale:[0.821509768, 0.821509478, 0.821509659] }); }
 if kind==*FIGHTER_KIND_LUIGI && (0..8).contains(&color) { return Some(BoneFit { bone:"head", offset:[0.000001124, -0.150317997, -0.233078122], axes:[[1.000000000, 0.000000000, 0.000000044],[0.000000002, 0.998794377, -0.049089827],[-0.000000044, 0.049089838, 0.998794377]], scale:[0.965160920, 1.215475436, 1.093968758] }); }
 if kind==*FIGHTER_KIND_POPO && (0..8).contains(&color) { return Some(BoneFit { bone:"head", offset:[0.000000001, 2.350224018, -0.223350495], axes:[[1.000000000, -0.000000011, 0.000000044],[0.000000000, 1.000000000, -0.000003477],[-0.000000006, 0.000003477, 1.000000000]], scale:[1.175174240, 1.175173885, 1.175173986] }); }
 if kind==*FIGHTER_KIND_BUDDY && (0..8).contains(&color) { return Some(BoneFit { bone:"head", offset:[-0.000000059, 1.654767156, 1.354917884], axes:[[0.999999940, -0.000000000, 0.000000044],[-0.000000005, 0.993588448, 0.113057144],[-0.000000043, -0.113057159, 0.993588448]], scale:[0.601663531, 0.692105835, 0.692105880] }); }
 if kind==*FIGHTER_KIND_SONIC && (0..8).contains(&color) { return Some(BoneFit { bone:"head", offset:[0.000000037, 3.741173029, -0.836271286], axes:[[1.000000000, -0.000000000, 0.000000044],[-0.000000028, 0.772992969, 0.634414673],[-0.000000034, -0.634414673, 0.772992969]], scale:[0.764830352, 0.851524895, 0.851524895] }); }
 if kind==*FIGHTER_KIND_MARTH && (20..28).contains(&color) { return Some(BoneFit { bone:"head", offset:[0.000000723, 1.505779862, -0.805714190], axes:[[1.000000000, -0.000000131, 0.000000652],[0.000000002, 0.980983615, 0.194090337],[-0.000000665, -0.194090366, 0.980983615]], scale:[1.507791074, 1.507790778, 1.507790625] }); }
 if kind==*FIGHTER_KIND_SONIC && (120..128).contains(&color) { return Some(BoneFit { bone:"head", offset:[0.000000094, 1.971882224, -2.161577702], axes:[[1.000000000, -0.000000000, 0.000000044],[-0.000000018, 0.915260077, 0.402863383],[-0.000000040, -0.402863383, 0.915260077]], scale:[1.209890245, 1.093465366, 1.093465366] }); }

 if kind==*FIGHTER_KIND_WOLF && (120..128).contains(&color) { return Some(BoneFit { bone:"head", offset:[0.000000078, 4.368110657, -1.788518310], axes:[[0.999999940, -0.000000000, 0.000000044],[-0.000000028, 0.760431945, 0.649417698],[-0.000000033, -0.649417639, 0.760431886]], scale:[0.710247711, 0.861319025, 0.922872246] }); }

 if kind==*FIGHTER_KIND_IKE && (40..48).contains(&color) { return Some(BoneFit { bone:"body", offset:[0.000000094, 5.742747784, -0.161378801], axes:[[1.000000000, -0.000000219, 0.000000262],[0.000000175, 0.988005638, 0.154418141],[-0.000000293, -0.154418066, 0.988005638]], scale:[0.861759173, 0.861759074, 0.861759065] }); }
 if kind==*FIGHTER_KIND_DOLLY && (120..128).contains(&color) { return Some(BoneFit { bone:"head", offset:[-0.000003164, -0.214344457, 0.515712440], axes:[[1.000000000, 0.000000010, 0.000006123],[-0.000000000, 1.000000000, 0.000000882],[-0.000006135, -0.000000757, 1.000000000]], scale:[0.837966275, 0.922002072, 0.883995310] }); }
 if kind==*FIGHTER_KIND_MARIO && (32..40).contains(&color) { return Some(BoneFit { bone:"head", offset:[0.000000104, 0.072570018, 0.060080100], axes:[[1.000000000, -0.000002777, 0.000001631],[0.000002780, 1.000000000, 0.000002891],[-0.000001635, -0.000002772, 1.000000000]], scale:[0.933741155, 0.933741283, 0.933741155] }); }
 if kind==*FIGHTER_KIND_EDGE && (120..128).contains(&color) { return Some(BoneFit { bone:"body", offset:[-0.000000038, -0.917980134, -1.125548363], axes:[[1.000000000, -0.000000087, 0.000000131],[0.000000061, 0.982356191, 0.187019348],[-0.000000145, -0.187019289, 0.982356191]], scale:[1.759366717, 1.759367486, 1.759367469] }); }
 if kind==*FIGHTER_KIND_BUDDY && (32..40).contains(&color) { return Some(BoneFit { bone:"head", offset:[0.004361662, 2.463500261, 0.343166590], axes:[[1.000000000, -0.000002947, 0.000003587],[0.000001321, 0.921349764, 0.388734728],[-0.000004451, -0.388734668, 0.921349764]], scale:[0.795976356, 0.795976169, 0.795976160] }); }
 if kind==*FIGHTER_KIND_SONIC && (64..72).contains(&color) { return Some(BoneFit { bone:"head", offset:[0.000000923, 3.627313614, -0.497135282], axes:[[0.999999940, -0.000000219, 0.000000262],[0.000000219, 1.000000000, 0.000002009],[-0.000000262, -0.000002009, 1.000000000]], scale:[0.756691684, 0.830274599, 0.830274599] }); }

 if kind==*FIGHTER_KIND_BUDDY && (32..40).contains(&color) {
  return Some(BoneFit { bone:"head", offset:[2.463500261, 0.343166590, 0.004361662], axes:[[-0.000002947, 0.000003587, 1.000000000], [0.921349764, 0.388734728, 0.000001321], [-0.388734668, 0.921349764, -0.000004451]], scale:[0.795976356, 0.795976169, 0.795976160] });
 }
 if kind==*FIGHTER_KIND_SONIC && (64..72).contains(&color) {
  return Some(BoneFit { bone:"head", offset:[3.627313614, -0.497135282, 0.000000923], axes:[[-0.000000219, 0.000000262, 0.999999940], [1.000000000, 0.000002009, 0.000000219], [-0.000002009, 1.000000000, -0.000000262]], scale:[0.756691684, 0.830274599, 0.830274599] });
 }

 if kind==*FIGHTER_KIND_KOOPA && (0..8).contains(&color) {
  return Some(BoneFit { bone:"head", offset:[0.000000003, 2.656276941, -0.098764263], axes:[[1.000000000, 0.000000039, 0.000000044], [-0.000000001, 0.999612637, 0.027831189], [-0.000000031, -0.027831028, 0.999612642]], scale:[1.226340890, 1.226340760, 1.226340993] });
 }
 if kind==*FIGHTER_KIND_SHIZUE && (0..8).contains(&color) {
  return Some(BoneFit { bone:"head", offset:[0.000000495, 2.983672380, -0.382251918], axes:[[1.000000000, 0.000000000, 0.000000044], [-0.000000003, 0.997168664, 0.075197450], [-0.000000044, -0.075197525, 0.997168658]], scale:[1.000000119, 1.000000116, 1.000000002] });
 }
 if kind==*FIGHTER_KIND_NESS && (0..8).contains(&color) {
  return Some(BoneFit { bone:"head", offset:[0.000000630, 3.930213690, -0.597599745], axes:[[1.000000000, 0.000000005, 0.000000044], [-0.000000014, 0.963231696, 0.268672105], [-0.000000049, -0.268671990, 0.963231728]], scale:[0.720000029, 0.719999921, 0.719999897] });
 }
 if kind==*FIGHTER_KIND_RIDLEY {
  return Some(BoneFit { bone:"head", offset:[-0.000000011, 2.532978296, 0.252311647], axes:[[1.000000000, 0.000000002, 0.000000044], [-0.000000041, 0.438169931, 0.898892158], [-0.000000020, -0.898892216, 0.438169812]], scale:[0.601115763, 0.601115733, 0.601115760] });
 }
 if kind==*FIGHTER_KIND_PICHU && (120..128).contains(&color) {
  return Some(BoneFit { bone:"head", offset:[0.000000040, 4.262697697, -0.905157447], axes:[[1.000000000, -0.000000000, 0.000000044], [-0.000000005, 0.992838449, 0.119464697], [-0.000000043, -0.119464670, 0.992838452]], scale:[0.795056283, 0.795056206, 0.795056324] });
 }
 if kind==*FIGHTER_KIND_SAMUS && (0..8).contains(&color) {
  return Some(BoneFit { bone:"head", offset:[0.000000024, 0.250507385, -0.578319371], axes:[[1.000000000, -0.000000002, 0.000000044], [-0.000000018, 0.906307380, 0.422619134], [-0.000000038, -0.422618994, 0.906307446]], scale:[0.518349469, 0.518349318, 0.518349314] });
 }
 if kind==*FIGHTER_KIND_GANON && (0..8).contains(&color) {
  return Some(BoneFit { bone:"head", offset:[0.000000032, 0.066225894, -0.676247597], axes:[[1.000000000, 0.000000002, 0.000000044], [-0.000000014, 0.957519411, 0.288368820], [-0.000000045, -0.288368676, 0.957519455]], scale:[0.720000088, 0.719999801, 0.719999955] });
 }
 if kind==*FIGHTER_KIND_CAPTAIN && (0..8).contains(&color) {
  return Some(BoneFit { bone:"head", offset:[-0.000000004, 0.201884434, 0.088427253], axes:[[1.000000000, 0.000000003, 0.000000044], [-0.000000000, 1.000000000, 0.000002265], [-0.000000044, -0.000002235, 1.000000000]], scale:[0.607115448, 0.607115328, 0.607115448] });
 }
 if kind==*FIGHTER_KIND_DEDEDE && (0..8).contains(&color) {
  return Some(BoneFit { bone:"head", offset:[0.000000865, 3.372200012, -0.943873465], axes:[[1.000000000, -0.000000001, 0.000000044], [-0.000000003, 0.997776721, 0.066645448], [-0.000000042, -0.066645271, 0.997776732]], scale:[1.420939207, 1.420939306, 1.420939289] });
 }
 if kind==*FIGHTER_KIND_IKE && (0..8).contains(&color) {
  return Some(BoneFit { bone:"head", offset:[0.000000238, 0.591104209, -0.777907968], axes:[[1.000000000, -0.000000281, 0.000000089], [0.000000243, 0.954177610, 0.299240853], [-0.000000171, -0.299240755, 0.954177641]], scale:[0.587038159, 0.587038445, 0.587038489] });
 }
 if kind==*FIGHTER_KIND_PURIN && (96..112).contains(&color) {
  return Some(BoneFit { bone:"head", offset:[0.000000051, 1.097764134, -1.176473141], axes:[[1.000000000, -0.000000000, 0.000000044], [-0.000000018, 0.908075900, 0.418805636], [-0.000000040, -0.418805610, 0.908075911]], scale:[1.111891866, 1.111891966, 1.111891821] });
 }
 if kind==*FIGHTER_KIND_YOSHI && (0..8).contains(&color) {
  return Some(BoneFit { bone:"head", offset:[-0.000000016, 3.409919739, -0.241267800], axes:[[1.000000000, 0.000000051, 0.000000044], [-0.000000006, 0.996172789, -0.087405805], [0.000000065, 0.087405831, 0.996172787]], scale:[1.146491766, 1.146491657, 1.146491659] });
 }
 if kind==*FIGHTER_KIND_MURABITO && (0..8).contains(&color) {
  return Some(BoneFit { bone:"head", offset:[0.000000044, 4.234629631, -1.008570910], axes:[[1.000000000, 0.000000119, 0.000000044], [-0.000000000, 0.999954483, 0.009541047], [-0.000000044, -0.009541047, 0.999954483]], scale:[0.972964168, 0.926064443, 0.926064443] });
 }
 if kind==*FIGHTER_KIND_SNAKE && (0..8).contains(&color) {
  return Some(BoneFit { bone:"head", offset:[0.000000006, 0.593630373, -0.149728715], axes:[[1.000000000, 0.000000125, 0.000000044], [-0.000000004, 0.994872384, 0.101138218], [-0.000000040, -0.101138285, 0.994872377]], scale:[0.474288255, 0.506455655, 0.511742640] });
 }
 None
}
unsafe fn place_bone_fit(t:*mut BattleObjectModuleAccessor,fit:&BoneFit)->Option<(Vector3f,Vector3f,Vector3f)>{
 let bone=Hash40::new(fit.bone);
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
 let up=unit(up_axis)?;
 let right=unit(cross(up,front_axis))?;
 let front=unit(cross(right,up))?;
 let horizontal=(right.x*right.x+right.y*right.y).sqrt();
 let yaw=(-right.z).atan2(horizontal);
 let (pitch,roll)=if horizontal>0.0001{(up.z.atan2(front.z),right.y.atan2(right.x))}else{((-front.y).atan2(up.y),0.0)};
 Some((pos,Vector3f{x:pitch.to_degrees(),y:yaw.to_degrees(),z:roll.to_degrees()},Vector3f{x:axis_scale[0],y:axis_scale[1],z:axis_scale[2]}))
}
pub(super) unsafe fn attached_tick(b:*mut BattleObjectModuleAccessor){
 let i=match entry(b){Some(i)=>i,None=>return};let f=FLIGHTS[i];if f.owner!=(*b).battle_object_id||f.target==INVALID{return;}
 if unavailable(StatusModule::status_kind(b)){clear(b,i);return;}
 let valid=session_for(f.owner).map(|j|SESSIONS[j].target==f.target).unwrap_or(false)||PENDING[i]==f.target;
 if !valid{clear(b,i);return;}
 let t=match object(f.target){Some(t)=>t,None=>{clear(b,i);return;}};
 if unavailable(StatusModule::status_kind(t)){clear(b,i);return;}
 let mut head=ZERO;ModelModule::joint_global_position(t,Hash40::new("head"),&mut head,true);
 if !head.x.is_finite()||!head.y.is_finite()||!head.z.is_finite(){return;}
 let mut rot=head_rotation(t,head).unwrap_or(Vector3f{x:0.0,y:90.0*PostureModule::lr(t),z:0.0});
 let kind=app::utility::get_kind(&mut *t);
 // Character fit offsets live in Head-local space, so nods and turns carry
 // the offset with the skull instead of leaving it in world-up coordinates.
 // Head-local Z corresponds to the hat's right/X axis.
 let goomba=kind==*FIGHTER_KIND_PICHU&&(120..128).contains(&WorkModule::get_int(t,*FIGHTER_INSTANCE_WORK_ID_INT_COLOR));
 let offset=if goomba{Vector3f{x:3.0,y:0.0,z:0.0}}else if kind==*FIGHTER_KIND_LINK{Vector3f{x:if [1,3,5,7].contains(&WorkModule::get_int(t,*FIGHTER_INSTANCE_WORK_ID_INT_COLOR)){2.0}else{0.0},y:-1.0,z:0.0}}else if kind==*FIGHTER_KIND_BAYONETTA{Vector3f{x:-0.5,y:0.0,z:0.0}}else if kind==*FIGHTER_KIND_LUCAS{Vector3f{x:4.0,y:0.0,z:-0.5}}else if kind==*FIGHTER_KIND_MEWTWO{Vector3f{x:1.5,y:0.0,z:0.0}}else if kind==*FIGHTER_KIND_ROBOT{Vector3f{x:1.0,y:0.0,z:0.0}}else{ZERO};
 let mut hat_pos=head;
 ModelModule::joint_global_position_with_offset(t,Hash40::new("head"),&offset,&mut hat_pos,true);

 if !hat_pos.x.is_finite()||!hat_pos.y.is_finite()||!hat_pos.z.is_finite(){hat_pos=head;}
 let fit=if kind==*FIGHTER_KIND_RIDLEY{0.601115752}else if goomba{0.795056271}else if kind==*FIGHTER_KIND_BAYONETTA{0.54}else if [*FIGHTER_KIND_KIRBY,*FIGHTER_KIND_PURIN,*FIGHTER_KIND_DEDEDE].contains(&kind){1.45}else if [*FIGHTER_KIND_KOOPA,*FIGHTER_KIND_KROOL,*FIGHTER_KIND_DONKEY].contains(&kind){1.6}else if [*FIGHTER_KIND_MARIO,*FIGHTER_KIND_MARIOD,*FIGHTER_KIND_LUIGI,*FIGHTER_KIND_WARIO].contains(&kind){1.0}else{0.72};
 let manual=BoneFit {bone:"head",offset:[offset.z,offset.x,offset.y],axes:[[1.0,0.0,0.0],[0.0,1.0,0.0],[0.0,0.0,1.0]],scale:[fit;3]};
 let saved=costume_bone_fit(kind,WorkModule::get_int(t,*FIGHTER_INSTANCE_WORK_ID_INT_COLOR)).unwrap_or(manual);
 let scale=fit*PostureModule::scale(t);
 let mut hat_scale=Vector3f{x:scale,y:scale,z:scale};
 if let Some((position,rotation,size))=place_bone_fit(t,&saved){hat_pos=position;rot=rotation;hat_scale=size;}
 if !EffectModule::is_exist_effect(b,f.handle){clear(b,i);return;}
 EffectModule::set_rate(b,f.handle,0.0);EffectModule::set_pos(b,f.handle,&hat_pos);EffectModule::set_rot(b,f.handle,&rot);
 EffectModule::set_scale(b,f.handle,&hat_scale);
 // Re-enable only this handle after hidden Mario's ordinary effects are hidden.
 let paper_mario=kind==*FIGHTER_KIND_PIKMIN&&(64..80).contains(&WorkModule::get_int(t,*FIGHTER_INSTANCE_WORK_ID_INT_COLOR));
 EffectModule::set_visible(b,f.handle,VisibilityModule::is_visible(t)&&!paper_mario);
 FLIGHTS[i].pos=hat_pos;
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
// Only a descending fighter crossing Cappy's upper surface can spring.
pub(super) unsafe fn spring_contact(t:*mut BattleObjectModuleAccessor){
 let id=(*t).battle_object_id;
 if unavailable(StatusModule::status_kind(t))||session_for(id).is_some()||StopModule::is_stop(t)||!VisibilityModule::is_visible(t){return;}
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

// Original Revamp effect_specials (0x2de4): star trace scale .1 / Y .8,
// spin wind scale .45 / Y .5, RGB (1,.93,.5), repeated every 14 frames.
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





