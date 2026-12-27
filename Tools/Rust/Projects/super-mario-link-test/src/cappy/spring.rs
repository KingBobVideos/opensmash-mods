use super::*;
#[derive(Clone,Copy)]
struct Rider{id:u32,pos:Vector3f,previous:Vector3f,valid:bool,cooldown:u32,pending:bool,wait:u32,jumps:i32}
const ZERO:Vector3f=Vector3f{x:0.0,y:0.0,z:0.0};
const EMPTY_RIDER:Rider=Rider{id:INVALID,pos:ZERO,previous:ZERO,valid:false,cooldown:0,pending:false,wait:0,jumps:0};
static mut RIDERS:[Rider;8]=[EMPTY_RIDER;8];
pub(super) unsafe fn forget(id:u32){for i in 0..8{if id==INVALID||RIDERS[i].id==id{RIDERS[i]=EMPTY_RIDER;}}}
pub(super) unsafe fn tick(b:*mut BattleObjectModuleAccessor){
 let i=match entry(b){Some(i)=>i,None=>return};let id=(*b).battle_object_id;
 let r=&mut RIDERS[i];if r.id!=id{*r=EMPTY_RIDER;r.id=id;}
 if StopModule::is_stop(b){return;}
 r.previous=r.pos;r.pos=*PostureModule::pos(b);r.cooldown=r.cooldown.saturating_sub(1);
 if r.pending{
  r.wait+=1;
  if StatusModule::status_kind(b)==*FIGHTER_STATUS_KIND_JUMP{
   // Sonic's param_gimmickjump.shoot_speed is 3.8 (distinct from Sonic's
   // own up-special's 8.2). Use normal jump control/cancels, preserve the
   // rider's remaining aerial jumps, and never force helpless fall.
   let gravity=KineticModule::get_energy(b,*FIGHTER_KINETIC_ENERGY_ID_GRAVITY) as *mut app::FighterKineticEnergyGravity;
   if !gravity.is_null(){FighterKineticEnergyGravity::set_speed(gravity,3.8);}
   WorkModule::set_int(b,r.jumps,*FIGHTER_INSTANCE_WORK_ID_INT_JUMP_COUNT);
   skyline::println!("[Cappy] spring restored jumps {} actual {}",r.jumps,WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_JUMP_COUNT));
   r.pending=false;
  }else if r.wait>5||unavailable(StatusModule::status_kind(b)){r.pending=false;}
 }
}
pub(super) unsafe fn can_bounce(b:*mut BattleObjectModuleAccessor)->bool{
 let i=match entry(b){Some(i)=>i,None=>return false};let r=&mut RIDERS[i];
 if !r.valid{r.valid=true;return false;}
 let status=StatusModule::status_kind(b);
 if r.pending||r.cooldown>0||StatusModule::is_changing(b){return false;}
 // Do not break captures/throws or character-owned cinematic states.
 if status>=*FIGHTER_STATUS_KIND_CAPTURE_PULLED&&status<=*FIGHTER_STATUS_KIND_THROWN{return false;}
 StatusModule::situation_kind(b)==*SITUATION_KIND_AIR
}
pub(super) unsafe fn crosses_top(b:*mut BattleObjectModuleAccessor,hat:Vector3f)->bool{
 let i=match entry(b){Some(i)=>i,None=>return false};let r=RIDERS[i];
 // Hat pivot is at its brim; upper surface is three units above it. A swept
 // contact sweep temporarily accepts both ascending and descending crossings.
 let top=hat.y+3.0;let old=r.previous;let p=r.pos;
 if !p.x.is_finite()||!p.y.is_finite()||!old.y.is_finite(){return false;}
 // Preserve the original lower contact band for jumps from beside Cappy.
 if old.y.min(p.y)>top+3.0 || old.y.max(p.y)<hat.y-5.0 || (old.y-p.y).abs()>40.0{return false;}
 let u=if (old.y-p.y).abs()>0.0001{((old.y-top)/(old.y-p.y)).clamp(0.0,1.0)}else{0.0};
 let x=old.x+(p.x-old.x)*u;let z=old.z+(p.z-old.z)*u;
 (x-hat.x).abs()<=8.0+PostureModule::scale(b)&&(z-hat.z).abs()<=8.0
}
pub(super) unsafe fn bounce(b:*mut BattleObjectModuleAccessor){
 let i=match entry(b){Some(i)=>i,None=>return};let r=&mut RIDERS[i];
 r.cooldown=24;r.pending=true;r.wait=0;r.jumps=WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_JUMP_COUNT);
 WorkModule::off_flag(b,*FIGHTER_STATUS_WORK_ID_FLAG_RESERVE_JUMP_MINI);
 WorkModule::off_flag(b,*FIGHTER_INSTANCE_WORK_ID_FLAG_RESERVE_JUMP_MINI_ATTACK);
 StatusModule::change_status_request_from_script(b,*FIGHTER_STATUS_KIND_JUMP,false);
}

// Exact evaluated Top-bone scale keys from the user's Cappy Spring.blend.
// Root-only animation: game X/Z are horizontal, game Y is the spring axis.
pub(super) const SCALE:[[f32;3];19]=[
 [1.000000000,1.000000000,1.000000000],
 [1.202942252,0.779064298,1.202942252],
 [1.405884266,0.558128595,1.405884266],
 [1.371970773,0.593902528,1.371970773],
 [1.282562494,0.688215554,1.282562494],
 [1.156157851,0.821554720,1.156157851],
 [1.011254907,0.974406779,1.011254907],
 [0.866351902,1.127259135,0.866351902],
 [0.739947081,1.260598183,0.739947081],
 [0.650538921,1.354911208,0.650538921],
 [0.616625428,1.390685081,0.616625428],
 [0.633098543,1.373897791,0.633098543],
 [0.676527679,1.329640627,0.676527679],
 [0.737927556,1.267069936,0.737927556],
 [0.808312714,1.195342541,0.808312714],
 [0.878697872,1.123615265,0.878697872],
 [0.940097690,1.061044574,0.940097690],
 [0.983526886,1.016787291,0.983526886],
 [1.000000000,1.000000000,1.000000000],
];




