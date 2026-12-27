use super::*;
const ON:&str="ui/replace/chara/chara_7/chara_7_up_on_00.bntx";
const OFF:&str="ui/replace/chara/chara_7/chara_7_upoff_00.bntx";
const BASE:[u64;5]=[0xedaf3c863,0xf5421de55,0xee02f04df,0xef0a34740,0xf8fd5aee6];
const ECHO:[u64;5]=[0x1349e5319c,0xf59ad171a,0x13c7b1f0a2,0xec43acdfb,0x10d13bd82f];
static mut LOAD_LOG:u32=0;
static mut SELECT_LOG:u32=0;
static mut LOOKUP_LOG:u32=0;
fn paired(id:u64)->bool{BASE.contains(&(id&0xffffffffff))||ECHO.contains(&(id&0xffffffffff))}
// Enqueue the two resources alongside the existing CSS portraits, before the
// native resource manager closes its loading phase. Its own cache deduplicates.
extern "C" {fn load_ui_file_hook(manager:*mut u8,path:*const u64,priority:i64,flags:u32);}
// CSK already owns the native enqueue hook. Chain its exported wrapper rather
// than rejecting or overwriting its native trampoline.
#[skyline::hook(replace=load_ui_file_hook)]
unsafe fn request(manager:*mut u8,path:*const u64,priority:i64,flags:u32){
 call_original!(manager,path,priority,flags);
 // CSK may load a costume-specific replacement rather than a base chara_7.
 // Seed both assets for every live texture manager; native lookup deduplicates.
 if !manager.is_null()&&!path.is_null(){
  if LOAD_LOG<4{LOAD_LOG+=1;log!(&format!("Echo preload manager={:x} source={:x}",manager as usize,*path));}
  for name in [ON,OFF]{let hash=Hash40::new(name).hash;call_original!(manager,&hash,priority,flags);}
 }
}
// Only this call site assigns the small echo-selector portrait. The normal
// roster grid continues requesting the unmodified portrait type 7.
#[skyline::hook(offset=0x19efee8,inline)]
unsafe fn selector(ctx:&mut skyline::hooks::InlineCtx){
 if SELECT_LOG<12{SELECT_LOG+=1;log!(&format!("Echo selector id={:x} paired={}",ctx.registers[1].x(),paired(ctx.registers[1].x())));}
 if paired(ctx.registers[1].x()){ctx.registers[3].set_w(47);}
}
// Selection/costume changes replace the same pane with type 1, not type 7.
// Keep a separate sentinel so a missing custom resource uses the correct fallback.
#[skyline::hook(offset=0x19fdfc4,inline)]
unsafe fn selector_update(ctx:&mut skyline::hooks::InlineCtx){
 if paired(ctx.registers[1].x()){
  if SELECT_LOG<24{SELECT_LOG+=1;log!(&format!("Echo live selector id={:x}",ctx.registers[1].x()));}
  ctx.registers[3].set_w(48);
 }
}
unsafe fn lookup(wrapper:*mut *mut u8,hash:u64)->Option<*mut u8>{
 if wrapper.is_null(){return None;}let manager=*wrapper;if manager.is_null(){return None;}
 let mut node=*(manager.add(0x40) as *const *mut u8);
 for _ in 0..256{
  if node.is_null(){return None;}
  let key=*(node.add(0x20) as *const u64)&0xffffffffff;
  if key==hash{return Some(node.add(0x30));}
  node=*(node.add(if key<hash{8}else{0}) as *const *mut u8);
 }
 None
}
#[skyline::hook(offset=0x323f330)]
unsafe fn portrait(wrapper:*mut *mut u8,id:u64,color:i32,kind:i32)->*mut u8{
 if (kind==47||kind==48)&&paired(id){
  // The selector shows the OTHER fighter: a base portrait means Echo is on.
  let name=if BASE.contains(&(id&0xffffffffff)){ON}else{OFF};
  let result=lookup(wrapper,Hash40::new(name).hash);
  if LOOKUP_LOG<12{LOOKUP_LOG+=1;log!(&format!("Echo texture {} cached={}",name,result.is_some()));}
  if let Some(p)=result{return p;}
  return call_original!(wrapper,id,color,if kind==48{1}else{7});
 }
 call_original!(wrapper,id,color,kind)
}
pub(super) fn install(){unsafe{
 let base=skyline::hooks::getRegionAddress(skyline::hooks::Region::Text) as usize;
 let checks:[(usize,[u8;16]);3]=[
 (0x19fdfc4,[0xdb,0x04,0x61,0x94,0xfb,0x8f,0x40,0xf9,0xe1,0x03,0x00,0xaa,0xe0,0x03,0x1b,0xaa]),
 (0x323f330,[0xff,0xc3,0x00,0xd1,0xf3,0x0b,0x00,0xf9,0xfd,0x7b,0x02,0xa9,0xfd,0x83,0x00,0x91]),
 (0x19efee8,[0x12,0x3d,0x61,0x94,0xb3,0x03,0x55,0xf8,0xe1,0x03,0x00,0xaa,0xe0,0x03,0x13,0xaa])];
 let mut csk=0usize;
 let found=skyline::nn::ro::LookupSymbol(&mut csk,b"load_ui_file_hook\0".as_ptr() as _)==0&&csk!=0;
 if found&&checks.iter().all(|(at,bytes)|std::slice::from_raw_parts((base+at) as *const u8,16)==bytes){
  skyline::install_hooks!(request,portrait,selector,selector_update);
  boot_log("Echo On/Off selector hooks enabled");
 }else{for (at,_) in checks{log!(&format!("Echo UI check {:x}: {:02x?}",at,std::slice::from_raw_parts((base+at) as *const u8,16)));}boot_log("Echo selector signature mismatch or CSK export absent; UI hooks skipped");}
}}
