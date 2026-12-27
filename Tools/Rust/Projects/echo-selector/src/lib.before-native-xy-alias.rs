//! Lab-only controller shortcut for existing stacked moveset echoes (SSBU 13.0.5).
//! X/Y after token placement calls native selection/card/token routines.
//! Uses the requesting human hand's UI input; no battle controls or saved profiles.
use skyline::hooks::{getRegionAddress,Region};
use std::{fs::OpenOptions,io::Write};
const MASK:u32=0x90; // Native UI X | Y (not nn::hid's bit order).

const PAIRS:&[(u64,u64)]=&[
    (0xedaf3c863,0x1349e5319c),
    (0xf5421de55,0xf59ad171a),
    (0xee02f04df,0x13c7b1f0a2),
    (0xf8fd5aee6,0x10d13bd82f),
    (0xef0a34740,0xec43acdfb)
];
fn counterpart(tag:u64)->Option<u64>{
 if tag>>56!=0xc1{return None}
 let hash=tag&0xff_ffff_ffff;
 PAIRS.iter().find_map(|&(a,b)|if hash==a{Some(0xc100_0000_0000_0000|b)}else if hash==b{Some(0xc100_0000_0000_0000|a)}else{None})
}
fn clear_edge(value:u32)->u32{value & !2}
fn log(message:&str){if let Ok(mut f)=OpenOptions::new().create(true).append(true).open("sd:/ultimate/echo-controller-shortcut.txt"){let _=writeln!(f,"{message}");}}
static mut LAST_SCENE:usize=0;
static mut SEEN:[u64;8]=[0;8];
fn shaped(p:usize)->bool{p>=0x10000 && p&7==0}
unsafe fn read<T:Copy>(p:usize,o:usize)->T{std::ptr::read_unaligned((p+o)as *const T)}
unsafe fn write<T>(p:usize,o:usize,v:T){std::ptr::write_unaligned((p+o)as *mut T,v)}
unsafe fn object(p:usize)->Option<usize>{if !shaped(p){return None}let v=read::<usize>(p,8);shaped(v).then_some(v)}
unsafe fn range(scene:usize,offset:usize)->Option<(usize,usize)>{
 let a=read::<usize>(scene,offset);let z=read::<usize>(scene,offset+8);
 (shaped(a)&&z>=a&&(z-a)%16==0&&z-a<=160).then_some((a,z))
}
unsafe fn panel_for(scene:usize,port:u32)->Option<usize>{
 let (a,z)=range(scene,0x250)?;
 (a..z).step_by(16).filter_map(|r|object(r)).find(|&p|read::<u32>(p,0x150)==port)
}
unsafe fn collect(scene:usize)->[Option<(u32,u64,u64)>;8]{
 let mut pending=[None;8];
 if !shaped(scene){return pending}
 if LAST_SCENE!=scene{LAST_SCENE=scene;SEEN=[0;8];log(&format!("SCENE mode={} variant={}",read::<u32>(scene,0x16c),read::<u32>(scene,0x170)));}
 let Some((a,z))=range(scene,0x238)else{return pending};
 for reference in (a..z).step_by(16){
  let Some(hand)=object(reference)else{continue};
  let port=read::<u32>(hand,0x28);
  if port>=8||read::<u32>(hand,0x30)!=port||read::<u8>(hand,0x36)==0{continue}
  let Some(panel)=panel_for(scene,port)else{continue};
  if read::<u8>(panel,0x6bd)==0{continue}
  let tag=read::<u64>(panel,0x200);
  let Some(target)=counterpart(tag)else{continue};
  if SEEN[port as usize]!=tag{SEEN[port as usize]=tag;log(&format!("PAIRED P{} tag={tag:#x} ready={} handactive={}",port+1,read::<u8>(panel,0x6bd),read::<u8>(hand,0x36)));}
  let wrapper=read::<usize>(hand,0x10);let Some(input)=object(wrapper)else{continue};
  if read::<u8>(input,0x4aa)==0{continue}
  // Read existing native mappings. The CSS constructor binds Y at action 7
  // and X at action 19; scan their masks so controller variants remain native.
  let pressed=(0..51).any(|index|read::<u32>(input,index*4)&MASK!=0
      &&read::<u32>(input,0x198+index*4)&2!=0);
  if !pressed{continue}
  // Consume only this X/Y press from competing native actions (e.g. names).
  // Held/history flags and shoulder costume controls remain native.
  for index in 0..51{
   if read::<u32>(input,index*4)&MASK!=0{
    let offset=0x198+index*4;write(input,offset,clear_edge(read::<u32>(input,offset)));
   }
  }
  pending[port as usize]=Some((port,tag,target));
 }
 pending
}
#[skyline::hook(offset=0x01a12f60)]
unsafe fn update(scene:usize){
 let state=if shaped(scene){read::<u32>(scene,0x138)}else{u32::MAX};
 let pending=collect(scene);
 original!()(scene);
 if !shaped(scene)||read::<u32>(scene,0x138)!=state{return}
 for (port,old,target) in pending.into_iter().flatten(){
  let Some(panel)=panel_for(scene,port)else{continue};
  if read::<u8>(panel,0x6bd)==0||read::<u64>(panel,0x200)!=old{continue}
  let base=getRegionAddress(Region::Text)as usize;
  let set:unsafe extern "C" fn(usize,u64,u64,u32)=std::mem::transmute(base+0x01a029b0);
  let refresh_token:unsafe extern "C" fn(usize,u32)=std::mem::transmute(base+0x01a1c300);
  let refresh_selection:unsafe extern "C" fn(usize,u32)=std::mem::transmute(base+0x01a19420);
  // Native setter refreshes the card and selected token, and clamps costume 0.
  set(panel,target,target,0);
  refresh_token(scene,port);refresh_selection(scene,port);
  log(&format!("TOGGLE P{} {old:#x} -> {target:#x}",port+1));
 }
}
#[skyline::main(name="echo_controller_shortcut")]
pub fn main(){
 unsafe{
  let b=getRegionAddress(Region::Text)as usize;
  let checks:[(usize,[u32;4]);4]=[
   (0x01a12f60,[0xfc180fea,0x6d0123e9,0xa9026ffc,0xa90367fa]),
   (0x01a029b0,[0xd10183ff,0xf9000bf9,0xa9025ff8,0xa90357f6]),
   (0x1a1c300,[0xa9be4ff4,0xa9017bfd,0x910043fd,0x2a0103f4]),
   (0x1a19420,[0xd10543ff,0xa9115ffc,0xa91257f6,0xa9134ff4]),
  ];
  if !checks.iter().all(|(at,words)|words.iter().enumerate().all(|(i,w)|read::<u32>(b,at+i*4)==*w)){
   log("DISABLED: native signature mismatch; no shortcut hook installed");return
  }
  skyline::install_hooks!(update);log("ENABLED v2: native mapped X/Y actions; selected stacked echo; Training included");
 }
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn every_pair_round_trips(){for &(a,b)in PAIRS{let tag=0xc100_0000_0000_0000|a;assert_eq!(counterpart(counterpart(tag).unwrap()),Some(tag));assert_ne!(a,b)}}
 #[test]fn ignores_unpaired_and_non_character_tags(){assert_eq!(counterpart(0),None);assert_eq!(counterpart(0xc100_0000_0000_1234),None);assert_eq!(counterpart(PAIRS[0].0),None)}
 #[test]fn consumes_fresh_only(){assert_eq!(clear_edge(0x13),0x11);assert_eq!(clear_edge(0x10),0x10);assert_eq!(clear_edge(2),0)}
}
