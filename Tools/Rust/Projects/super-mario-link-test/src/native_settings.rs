//! Settings owned by EIA; no private ARCropolis API or custom loader required.
use std::sync::{Mutex,atomic::{AtomicBool,Ordering}};
use crate::{live_settings,options};
static PLAYER: Mutex<usize>=Mutex::new(0);
static SAVE_FAILED: AtomicBool=AtomicBool::new(false);
pub fn value(row:u32)->String {
    if row==7 && SAVE_FAILED.load(Ordering::Relaxed) {return "Save failed".into();}
    live_settings::value(&options::current(),*PLAYER.lock().unwrap(),row)
}
fn save(next:options::Options)->bool {
    let result=options::save_live(next);
    SAVE_FAILED.store(result.is_err(),Ordering::Relaxed);
    if let Err(error)=&result {skyline::println!("[EIA live settings] Save failed: {}",error);}
    result.is_ok()
}
pub fn change(row:u32,step:i32)->bool {
    if step==0 || row>=live_settings::ROWS {return false;}
    if row==1 {
        let mut player=PLAYER.lock().unwrap();*player=(*player as i32+step.signum()).rem_euclid(8) as usize;return true;
    }
    let player=*PLAYER.lock().unwrap();
    live_settings::edit(&options::current(),player,row,step).map(save).unwrap_or(false)
}
pub unsafe fn install() {crate::native_ui::install();}
