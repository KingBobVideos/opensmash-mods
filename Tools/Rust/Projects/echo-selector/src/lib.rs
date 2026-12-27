//! X aliases Y only in SSBU 13.0.5's native character-select controller map.
//! No roster/panel/token writes or battle-control hooks. Native Y owns echo toggle.
// Shared Echo selector visuals and native CSS X/Y shortcut.
// No battle logic or possession dependency. Eden uses its exefs patch. OpenSmash supplies stacking here.
use smash::phx::Hash40;
fn boot_log(s: &str) { skyline::println!("[Echo Selector] {}", s); }
macro_rules! log { ($s:expr) => {{ #[cfg(feature="verbose-trace")] log($s); }}; }
mod echo_ui;
use skyline::hooks::{getRegionAddress,Region,InlineCtx};
use std::{fs::OpenOptions,io::Write};
const X:u32=0x10;
const Y:u32=0x80;
fn alias_x_to_y(mask:u32)->u32{let without_x=mask & !X;if mask & Y !=0 {without_x|X}else{without_x}}
fn log(s:&str){if let Ok(mut f)=OpenOptions::new().create(true).append(true).open("sd:/ultimate/echo-controller-shortcut.txt"){let _=writeln!(f,"{s}");}}
static mut REPORTED:u32=0;
// Native loop has completed the 51 standard per-hand assignments. x8 is the current
// verified LayoutView pointer; native CMP immediately after this store refreshes flags.
#[skyline::hook(offset=0x01a23db8,inline)]
unsafe fn css_assignments(ctx:&InlineCtx){
 let input=ctx.registers[8].x()as usize;
 if input<0x10000||input&7!=0{return}
 for index in 0..51{
  let p=(input+index*4)as *mut u32;
  p.write_unaligned(alias_x_to_y(p.read_unaligned()));
 }
 #[cfg(feature = "verbose-trace")]
 if REPORTED<8{REPORTED+=1;log(&format!("BOUND v3 native CSS X=Y controller-map {}",REPORTED));}
}
#[skyline::main(name="echo_selector")]
pub fn main(){
 #[cfg(feature = "opensmash")]
 unsafe { force_stacked_echoes(); }
 echo_ui::install();
 unsafe{
 let base=getRegionAddress(Region::Text)as usize;
 let expected:[u32;4]=[0xb900dd09,0xf100229f,0xf8756b68,0xb900e117];
 if !expected.iter().enumerate().all(|(i,w)|((base+0x01a23db8+i*4)as *const u32).read_unaligned()==*w){
  skyline::println!("[Echo Shortcut] Disabled: CSS constructor signature mismatch");return
 }
 skyline::install_hooks!(css_assignments);
 skyline::println!("[Echo Shortcut] Enabled: native CSS X/Y alias");
}}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn x_routes_only_to_y_actions(){assert_eq!(alias_x_to_y(X),0);assert_eq!(alias_x_to_y(Y),X|Y);assert_eq!(alias_x_to_y(X|Y),X|Y)}
 #[test]fn unrelated_buttons_unchanged(){for v in [0,0x20,0x40,0x100,0x200,0x500,0x40000]{assert_eq!(alias_x_to_y(v),v)}}
 #[test]fn preserves_y_and_combination_bits(){assert_eq!(alias_x_to_y(Y|0x20),Y|X|0x20);assert_eq!(alias_x_to_y(X|0x20),0x20);for v in 0..0x1000{assert_eq!(alias_x_to_y(v)&Y,v&Y);assert_eq!(alias_x_to_y(alias_x_to_y(v)),alias_x_to_y(v));}}
}

#[cfg(feature = "opensmash")]
unsafe fn force_stacked_echoes(){
 let base=getRegionAddress(Region::Text) as usize;
 let sites:[(usize,[u32;4]);2]=[
  (0x182c450,[0x39400529,0x7100013f,0x1a9f07e9,0x39044669]),
  (0x18394e0,[0x39400529,0x7100013f,0x1a9f07e9,0x3904aae9]),
 ];
 for (at,words) in sites {
  let actual=std::slice::from_raw_parts((base+at) as *const u32,4);
  if (actual[0]!=words[0] && actual[0]!=0x52800009) || actual[1..]!=words[1..] {
   skyline::println!("[Echo Selector] Stacked disabled: signature mismatch at {:x}",at);return;
  }
 }
 for (at,_) in sites {
  if skyline::patching::Patch::in_text(at).data(0x52800009u32).is_err(){
   skyline::println!("[Echo Selector] Stacked patch failed at {:x}",at);return;
  }
 }
 skyline::println!("[Echo Selector] Stacked preference forced at both 13.0.5 sites");
}
