use super::*;
use core::arch::aarch64::{float32x4_t,vgetq_lane_f32};
#[derive(Clone,Copy)]
struct Mash{human:bool,seeded:bool,buttons:u32,direction:u8,pending:bool,started:bool,credit:f32,flash_wait:u32,count:u32}
const EMPTY_MASH:Mash=Mash{human:false,seeded:false,buttons:0,direction:0,pending:false,started:false,credit:0.0,flash_wait:0,count:0};
static mut MASH:[Mash;8]=[EMPTY_MASH;8];
pub(super) unsafe fn clear(i:usize){MASH[i]=EMPTY_MASH;}
pub(super) unsafe fn clear_all(){MASH=[EMPTY_MASH;8];}
pub(super) unsafe fn prepare(i:usize,b:*mut BattleObjectModuleAccessor){
 clear(i);
 // Ignore ordinary CPU movement decisions; only the victim player's own
 // controller should count as mashing. Failure to resolve leaves the 10s timer.
 let mut address=0usize;
 if skyline::nn::ro::LookupSymbol(&mut address,b"_ZN3lib9SingletonIN3app14FighterManagerEE9instance_E\0".as_ptr() as _)!=0||address==0{return;}
 let manager=*(address as *const *mut app::FighterManager);if manager.is_null(){return;}
 let info=FighterManager::get_fighter_information(manager,app::FighterEntryID(WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_ENTRY_ID)));
 if !info.is_null(){MASH[i].human=!FighterInformation::is_operation_cpu(info);}
 log!(&format!("victim mash input enabled={}",MASH[i].human));
}

// Verified at main 13.0.5 +0x3f91c0..0x3f9250. The native provider is
// refreshed via vtable+0x18, returns a SIMD stick vector at +0x20 and buttons
// at +0x30. Read it before Mario's provider is substituted; never overwrite
// either fighter's command history or feed the victim's inputs into movement.
pub(super) unsafe fn sample(i:usize,source:*mut u8){
 if !MASH[i].human||source.is_null(){return;}
 let table=*(source as *const *const usize);if table.is_null(){return;}
 let update:unsafe extern "C" fn(*mut u8)=std::mem::transmute(*table.add(0x18/8));
 let stick:unsafe extern "C" fn(*mut u8)->float32x4_t=std::mem::transmute(*table.add(0x20/8));
 let buttons:unsafe extern "C" fn(*mut u8)->u32=std::mem::transmute(*table.add(0x30/8));
 update(source);
 let axis=stick(source);let x=vgetq_lane_f32::<0>(axis);let y=vgetq_lane_f32::<1>(axis);
 let held=buttons(source)&0xffff;
 let direction=if !x.is_finite()||!y.is_finite(){0}else{
  (if x>0.5{1}else if x< -0.5{2}else{0})|(if y>0.5{4}else if y< -0.5{8}else{0})
 };
 let m=&mut MASH[i];
 if m.seeded&&((held&!m.buttons)!=0||(direction!=0&&direction!=m.direction)){m.pending=true;}
 m.seeded=true;m.buttons=held;m.direction=direction;
}
pub(super) unsafe fn tick(i:usize,b:*mut BattleObjectModuleAccessor,elapsed:u32)->bool{
 let m=&mut MASH[i];
 m.flash_wait=m.flash_wait.saturating_sub(1);
 if m.pending{
  m.pending=false;m.started=true;m.count+=1;
  let damage=DamageModule::damage(b,0).max(0.0);
  // 18 frames per input at 0%; 9 at 100%; 6 at 200%. One credit per
  // simulation frame, so pressing multiple buttons together is not multiplied.
  m.credit+=18.0/(1.0+damage/100.0);
  if m.flash_wait==0{
   let zero=Vector3f{x:0.0,y:0.0,z:0.0};
   // Native grab mash GFX: main +0x618b38, SYS_CLATTER at virtualcenter,
   // unit scale, zero transforms. Use a finite one-shot, not a looping effect.
   EffectModule::req_on_joint(b,Hash40::new("sys_clatter"),Hash40::new("virtualcenter"),&zero,&zero,1.0,&zero,&zero,false,0,0,0);
   m.flash_wait=4;
  }
  if m.count==1{log!(&format!("victim mash detected target={} damage={:.1}; possession capped at 300 frames",(*b).battle_object_id,damage));}
 }
 // No inputs: keep 600 frames. Beginning to mash caps total possession at
 // 300 frames; damage-scaled input credits can finish it sooner.
 m.started&&(elapsed as f32+m.credit>=300.0)
}
