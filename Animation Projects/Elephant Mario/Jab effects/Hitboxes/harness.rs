// Offline callback test. Captures animation events without an emulator.
#![allow(non_snake_case,non_upper_case_globals,unused_unsafe,dead_code)]
use std::cell::RefCell;
thread_local! {static LOG:RefCell<Vec<String>>=RefCell::new(Vec::new());}
fn log(line:String){LOG.with(|v|v.borrow_mut().push(line));}
#[derive(Default)]struct L2CAgentBase { lua_state_agent:u64, module_accessor:u64, stack:Vec<L2CValue> }
#[derive(Clone)]struct L2CValue(String);
impl L2CValue{fn new()->Self{Self("nil".into())}fn get_bool(&self)->bool{true}}
macro_rules! into {($t:ty)=>{impl From<$t> for L2CValue{fn from(v:$t)->Self{Self(v.to_string())}}}}
into!(bool);into!(i32);into!(f32);
struct Hash40;impl Hash40{fn new(v:&str)->L2CValue{L2CValue(v.into())}}
impl L2CAgentBase{
 fn push_lua_stack(&mut self,v:&mut L2CValue){self.stack.push(v.clone())}
 fn clear_lua_stack(&mut self){self.stack.clear()}
 fn pop_lua_stack(&mut self,_:i32)->L2CValue{L2CValue::new()}
}
mod acmd{
 pub fn SET_SPEED_EX(ptr:u64){
  let a=unsafe{&*(ptr as *const super::L2CAgentBase)};
  assert!(super::OVERRIDE.with(|v|v.get()));assert_eq!(a.stack.len(),3);
  assert_eq!(a.stack[2].0,super::KINETIC_ENERGY_RESERVE_ATTRIBUTE_MAIN.to_string());
  super::log(format!("speed {} {}",a.stack[0].0,a.stack[1].0));
 }
 pub fn frame(_:u64,f:f32){assert!(!super::OVERRIDE.with(|v|v.get()));super::log(format!("frame {f}"))}
 pub fn is_excute(_:u64){}
 pub fn ATTACK(ptr:u64){
  let a=unsafe{&*(ptr as *const super::L2CAgentBase)};
  assert_eq!(a.stack.len(),36);
  super::log(format!("hit {}",a.stack.iter().map(|v|v.0.clone()).collect::<Vec<_>>().join(" ")));
 }
}
mod app{pub struct AttackHeight(pub i32);}
mod AttackModule{
 pub fn clear_all(_:u64){super::log("clear".into())}
 pub fn set_attack_height_all(_:u64,_:super::app::AttackHeight,_:bool){super::log("low".into())}
 pub fn set_add_reaction_frame(_:u64,_:i32,f:f32,_:bool){super::log(format!("bonus {f}"))}
}
thread_local!{static OVERRIDE:std::cell::Cell<bool>=std::cell::Cell::new(false);}
mod WorkModule{
 fn set(x:i32,b:bool){if x==*super::FIGHTER_INSTANCE_WORK_ID_FLAG_NO_SPEED_OPERATION_CHK{super::OVERRIDE.with(|v|v.set(b));}}
 pub fn is_flag(_:u64,_:i32)->bool{super::OVERRIDE.with(|v|v.get())}
 pub fn get_int(color:u64,_:i32)->i32{color as i32}
 pub fn on_flag(_:u64,x:i32){set(x,true);super::log(format!("on {x}"))}
 pub fn off_flag(_:u64,x:i32){set(x,false);super::log(format!("off {x}"))}
}
mod CancelModule{pub fn enable_cancel(_:u64){super::log("cancel".into())}}

struct Agent{specific:bool}
enum Priority{High}
unsafe fn stock(a:&mut L2CAgentBase,name:&str){
 assert_ne!(a.module_accessor,120); a.stack.push(L2CValue(name.into()));
}
type Callback=unsafe extern "C" fn(&mut L2CAgentBase);
impl Agent{
 fn new(s:&str)->Self{assert_eq!(s,"luigi");Self{specific:false}}
 fn set_costume(&mut self,c:Vec<usize>)->&mut Self{assert_eq!(c,[120]);self.specific=true;self}
 fn check(&self,k:&str,f:Callback,game:bool){
  if k=="game_attackairlw"{
   let mut a=L2CAgentBase::default(); a.lua_state_agent=(&mut a as *mut L2CAgentBase) as u64;
   OVERRIDE.with(|v|v.set(true)); let n=LOG.with(|v|v.borrow().len());
   unsafe{hip_speed(&mut a,-3.8)};assert!(OVERRIDE.with(|v|v.replace(false)));LOG.with(|v|v.borrow_mut().truncate(n));
  }
  for color in [0,7,119,121,120] {
   let mut a=L2CAgentBase::default(); a.module_accessor=color;
   a.lua_state_agent=(&mut a as *mut L2CAgentBase) as u64;
   if game && color==120{log(format!("move {k}"));}
   let n=LOG.with(|v|v.borrow().len());
   unsafe{f(&mut a)};
   if color!=120 {assert_eq!(a.stack.pop().unwrap().0,k);}
   if !game && color==120 && k=="effect_attacklw4" {
    LOG.with(|v|{let mut rows=v.borrow_mut();assert_eq!(rows[n..],["frame 19","sys_landing_smoke","sys_landing_smoke","frame 22","sys_smash_flash_s","sys_smash_flash_s"]);rows.truncate(n);});
   }
   if !game && color==120 && matches!(k,"effect_attack11"|"effect_attack12"|"effect_attack13"){
 LOG.with(|v|{let mut rows=v.borrow_mut();assert_eq!(rows[n..],[format!("frame {}",match k{"effect_attack11"=>6,"effect_attack12"=>8,_=>8}),"sys_attack_arc_d".to_string(),"sys_attack_speedline".to_string()]);rows.truncate(n);});
}
if color!=120 || !game {assert_eq!(LOG.with(|v|v.borrow().len()),n);}
   assert!(a.stack.is_empty());
  }
 }
 fn game_acmd(&mut self,k:&str,f:Callback,_:Priority){self.check(k,f,true);}
 fn effect_acmd(&mut self,k:&str,f:Callback,_:Priority){self.check(k,f,false);}
 fn install(&self){LOG.with(|v|{if !self.specific{println!("{}",v.borrow().join("\n"));}v.borrow_mut().clear();});}
}
mod MotionModule{pub fn set_rate(_:u64,r:f32){super::log(format!("rate {r}"));}}
mod smash{pub mod phx{pub struct Vector2f{pub x:f32,pub y:f32} #[derive(Clone,Copy)]pub struct Vector3f{pub x:f32,pub y:f32,pub z:f32}}}
mod KineticModule{pub fn add_speed(_:u64,v:&super::smash::phx::Vector3f){super::log(format!("lift {} {} {}",v.x,v.y,v.z));}pub fn change_kinetic(_:u64,k:i32){assert_eq!(k,*super::FIGHTER_KINETIC_TYPE_MOTION);super::log("trans".into());}}
mod blocks{
 pub unsafe fn register(){
  use super::*;
  let mut a=L2CAgentBase::default();
  a.lua_state_agent=&a as *const _ as u64;
  for angle in [52,270]{
   strike(&mut a,hit(20,26,17.,angle,88,39,4.55,0.,0.,0.,1.2,0.),Kind::Block);
   let line=LOG.with(|v| v.borrow_mut().pop().unwrap());
   let args:Vec<_>=line.split_whitespace().skip(1).collect();
   assert_eq!(args[2],"rot");
   assert_eq!(args[4],angle.to_string());
   assert_eq!(args[23],"true");
   assert_eq!(args[27],"false");
  }
 }
 pub unsafe fn spawn(a:&mut super::L2CAgentBase){assert_eq!(a.module_accessor,120);super::log("articles".into());}
}
mod GroundModule{
 use super::smash::phx::Vector2f;
 pub fn ray_check(_:u64,_:&Vector2f,_:&Vector2f,_:bool)->i32{1}
}
mod PostureModule{
 use super::smash::phx::Vector3f;
 pub fn pos(_:u64)->&'static Vector3f{&Vector3f{x:0.,y:0.,z:0.}}
 pub fn lr(_:u64)->f32{1.}
pub fn pos_x(_:u64)->f32{0.0}}


mod EffectModule {
 use super::{L2CValue,smash::phx::Vector3f};
 pub fn req_follow(m:u64,e:L2CValue,b:L2CValue,_:&Vector3f,_:&Vector3f,s:f32,_:bool,_:u32,_:i32,_:i32,_:i32,_:i32,_:bool,_:bool)->u64{
  assert_eq!(m,120);assert_eq!(b.0,"top");assert!(s>0.);super::log(e.0);1
 }
 pub fn set_rate(_:u64,_:u32,r:f32){assert!(r>0.)}
 pub fn set_alpha(_:u64,_:u32,r:f32){assert!(r>0. && r<=1.)}
 pub fn set_rgb(_:u64,_:u32,_:f32,_:f32,_:f32){}
}
