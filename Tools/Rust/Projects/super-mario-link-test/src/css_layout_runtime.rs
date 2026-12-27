//! ARCropolis callback adapter. The nested load resolves the next callback,
//! active mod override, or vanilla resource (ARC 4.1.1 VirtualChain semantics).
//! All scratch buffers are released after the CSS archive is loaded.
use crate::css_layout::{self, MAX_SIZE, PATH};
use std::sync::atomic::{AtomicU8,Ordering};

type Callback=extern "C" fn(u64,*mut u8,usize,&mut usize)->bool;
extern "C" {
    fn arcrop_register_callback(hash:u64,max_size:usize,callback:Callback);
    fn arcrop_load_file(hash:u64,buffer:*mut u8,len:usize,out_size:&mut usize)->bool;
}
static REPORTED:AtomicU8=AtomicU8::new(0);
extern "C" fn layout_callback(hash:u64,buffer:*mut u8,len:usize,out_size:&mut usize)->bool {
    if buffer.is_null() || len>MAX_SIZE {return false;}
    let mut size=0;
    // This API is designed to be called inside the load callback. Calling it
    // from startup would not hold the filesystem's required lock.
    if !unsafe {arcrop_load_file(hash,buffer,len,&mut size)} || size>len {return false;}
    *out_size=size;
    let input=unsafe {std::slice::from_raw_parts(buffer,size)};
    match css_layout::patch(input) {
        Ok(patched) if patched.len()<=len => {
            unsafe {std::ptr::copy_nonoverlapping(patched.as_ptr(),buffer,patched.len());}
            *out_size=patched.len();
            if REPORTED.fetch_or(1,Ordering::Relaxed)&1==0 {
                crate::trace("CSS runtime-layout-r1: third portrait added to selected layout; no EIA UI override required");
            }
        },
        result => {
            // Keep the exact loaded custom CSS, including other callbacks.
            // Returning false here would re-read the base and lose that chain.
            if REPORTED.fetch_or(2,Ordering::Relaxed)&2==0 {
                let reason=result.err().unwrap_or("patched archive exceeds callback capacity");
                crate::trace(&format!("CSS runtime-layout-r1: unchanged custom layout fallback: {}; third name remains in team label",reason));
            }
        }
    }
    true
}
pub fn install() {
    unsafe {arcrop_register_callback(smash::hash40(PATH),MAX_SIZE,layout_callback);}
    crate::trace("CSS runtime-layout-r1: selected-layout callback registered; no bundled UI files");
}
