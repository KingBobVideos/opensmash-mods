use skyline::hooks::{getRegionAddress,Region};
use smash::{app::{self,BattleObjectModuleAccessor as B,lua_bind::*},lua2cpp::L2CFighterCommon};
use std::sync::atomic::{AtomicBool,Ordering};
#[repr(align(8))]
struct Capsules([u8;18*56]);
static BOXES:Capsules=Capsules(*include_bytes!("capsules.bin"));
static REPORTED:AtomicBool=AtomicBool::new(false);
// Native HitModule list format from the existing 13.0.5 Elephant body plugin.
unsafe fn apply(b:*mut B) {
    if b.is_null() || app::utility::get_kind(&mut *b)!=9 || WorkModule::get_int(b,0x10000042)!=120{return;}
    let module=*((b as *const usize).add(0xb0/8));
    if module==0{return;}
    let table=*(module as *const usize);
    if table==0{return;}
    let method=|off:usize|*((table+off) as *const usize);
    let text=getRegionAddress(Region::Text) as usize;
    if method(0x78)!=text+0x469520 || method(0x40)!=text+0x468e20 || method(0x98)!=text+0x469840 {return;}
    let read=|off:usize|*((module+off) as *const usize);
    let part=read(0x60);
    let rows=read(0x70);
    if read(0x20)==0 || read(0x58)!=1 || read(0x68)<18 || rows==0 || part==0 || read(0x28)==0 {return;}
    let n=HitModule::get_part_size(b,0) as usize;
    let used=(module+0x78) as *mut u32;
    if *(part as *const u32)!=0 || *((part+4) as *const u16)!=0 || *used as usize!=n || !matches!(n,11|18) {return;}
    let list=[BOXES.0.as_ptr() as usize,18usize];
    type ListFn=unsafe extern "C" fn(usize,*const usize,u32);
    if n==11 {
        // Single body part, no subsequent ranges. Register from slot zero,
        // reusing its handles, then bind native collision masks and defaults.
        let register:ListFn=std::mem::transmute(method(0x78));
        let bind:unsafe extern "C" fn(usize,u32,u32,f32,f32,f32)=std::mem::transmute(method(0x40));
        let f=|off:usize|*((part+off) as *const f32);
        // Keep existing timers, including spawn protection, when binding.
        let saved=std::ptr::read_unaligned((part+0x18) as *const [u8;31]);
        *used=0;
        register(module,list.as_ptr(),0);
        bind(module,*((part+16) as *const u32),0,f(8),f(12),f(20));
        std::ptr::write_unaligned((part+0x18) as *mut [u8;31],saved);
    } else {
        let replace:ListFn=std::mem::transmute(method(0x98));
        replace(module,list.as_ptr(),0);
    }
    WorkModule::on_flag(b,0x200000ce);
    let mut matched=0;
    let mut handles=[0usize;18];
    for i in 0..18 {
        let row=rows+80*i;
        let handle=*((row+64) as *const usize);
        if handle!=0 && !handles[..i].contains(&handle) && handle==*((read(0x28)+48+i*8) as *const usize) &&
            std::slice::from_raw_parts((row+8) as *const u8,56)==&BOXES.0[i*56..i*56+56] {
            handles[i]=handle;
            matched+=1;
        }
    }
    if matched!=18 || !REPORTED.swap(true,Ordering::Relaxed) {
        skyline::println!("[super_mario] verified {}/18 capsule records and handles, capacity {}, count {}",matched,read(0x68),HitModule::get_part_size(b,0));
    }
}
#[skyline::hook(offset=0x6935f0)]
unsafe fn reset(b:*mut B){original!()(b);apply(b);}
unsafe extern "C" fn start(f:&mut L2CFighterCommon){apply(f.module_accessor);}
pub fn install() {
    unsafe {
        let text=getRegionAddress(Region::Text) as *const u8;
        for (site,words) in [(0x6935f0,[0xd100c3ffu32,0xa9014ff4,0xa9027bfd,0x910083fd,0xaa0003f3,0xb9400800,0x97f463d6,0xb4000080]),
        (0x693550,[0xd10183ff,0xf90023f3,0xa9057bfd,0x910143fd,0x3dc00061,0x910023eb,0x9100216c,0x9100516b])] {
            if std::slice::from_raw_parts(text.add(site) as *const u32,8)!=words {
                skyline::println!("[super_mario] incompatible body layout");return;
            }
        }
        skyline::install_hooks!(reset); READY.store(true,Ordering::Release);
    }
    smashline::Agent::new("luigi").set_costume(vec![120]).on_start(start).install();
    skyline::println!("[super_mario] body ready");
}

static READY:AtomicBool=AtomicBool::new(false);
static ACTIVE:[std::sync::atomic::AtomicU32;8]=[const{std::sync::atomic::AtomicU32::new(u32::MAX)};8];
// Partner bodies can be created before the costume is assigned. On the first
// active frame only, verify that the native reset picked up the Elephant list.
pub unsafe fn check_active(b:*mut B,id:usize, color:i32) {
    if !READY.load(Ordering::Acquire) {return;}
    let key=((*b).battle_object_id<<8)|(color as u32);
    if ACTIVE[id].swap(key,Ordering::Relaxed)==key{return;}
    if color==120 {
        apply(b);
        skyline::println!("[super_mario] active c120, hurtbox count {}",HitModule::get_part_size(b,0));
    } else {
        skyline::println!("[super_mario] active Mario c{}",color);
    }
}

