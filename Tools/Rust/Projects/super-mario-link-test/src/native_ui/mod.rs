//! Stock ARCropolis integration. Only the game's scene-registration calls are
//! hooked. ARC's NRO, its memory, resources and original factories are untouched.
#![allow(dead_code,unused_variables)]
macro_rules! debug { ($($args:tt)*) => {}; }
macro_rules! info { ($($args:tt)*) => {}; }
macro_rules! warn { ($($args:tt)*) => { skyline::println!($($args)*); }; }
pub mod game;
mod guards;
pub mod labels;
pub mod offsets;
pub mod screen;
mod settings_scene;
mod router;
use std::{ffi::CStr,sync::OnceLock};
use game::{scene::{SceneTableEntry,SequenceScene},scene_vtable::{Factory,SceneImpl}};

#[derive(Clone,Copy)]
pub struct Hash40(pub u64);
pub fn offset_to_addr(offset:usize)->*const () {
    unsafe {(skyline::hooks::getRegionAddress(skyline::hooks::Region::Text) as usize+offset) as *const ()}
}
struct Tables {
    original:usize,
    replacement:&'static [SceneTableEntry],
    children:&'static [SceneTableEntry],
}
// Immutable tables and permanent plugin factory addresses; never scene objects.
unsafe impl Send for Tables {}
unsafe impl Sync for Tables {}
static TABLES:OnceLock<Tables>=OnceLock::new();
const ARC_NAMES:[&[u8];6]=[
    b"ArcadiaTopScene",b"ArcadiaConfigScene",b"ArcadiaLogLevelScene",
    b"ArcadiaWorkspaceScene",b"ArcadiaScene",b"ArcadiaChangelogScene",
];
unsafe fn matching_table(table:*const SceneTableEntry)->bool {
    if table.is_null() {return false;}
    for (i,name) in ARC_NAMES.iter().enumerate() {
        let entry=&*table.add(i);
        if entry.name.is_null() || entry.factory.is_null() || CStr::from_ptr(entry.name.cast()).to_bytes()!=*name {return false;}
    }
    let end=&*table.add(ARC_NAMES.len());end.name.is_null() && end.factory.is_null()
}
unsafe fn replacement(table:*const SceneTableEntry)->*const SceneTableEntry {
    if let Some(t)=TABLES.get() {return if t.original==table as usize {t.replacement.as_ptr()}else{table};}
    if !matching_table(table) {return table;}
    let t=TABLES.get_or_init(|| {
        let mut replacement:Vec<_>=(0..6).map(|i|SceneTableEntry{name:(*table.add(i)).name,factory:(*table.add(i)).factory}).collect();
        let config_factory=replacement[1].factory;
        let logging_factory=replacement[2].factory;
        replacement[1].factory=&Factory::<router::EiaConfigRouter>::INSTANCE as *const _ as *const _;
        replacement.push(SceneTableEntry::END);
        let children=vec![
            SceneTableEntry{name:settings_scene::EiaCategoryScene::NAME.as_ptr().cast(),factory:&Factory::<settings_scene::EiaCategoryScene>::INSTANCE as *const _ as *const _},
            SceneTableEntry{name:settings_scene::EiaSettingsScene::NAME.as_ptr().cast(),factory:&Factory::<settings_scene::EiaSettingsScene>::INSTANCE as *const _ as *const _},
            SceneTableEntry{name:b"EiaStockArcConfig\0".as_ptr(),factory:config_factory},
            SceneTableEntry{name:b"EiaStockArcLogging\0".as_ptr(),factory:logging_factory},
            SceneTableEntry::END,
        ];
        skyline::println!("[EIA live settings] Stock ARC native configuration connected.");
        Tables{original:table as usize,replacement:Box::leak(replacement.into_boxed_slice()),children:Box::leak(children.into_boxed_slice())}
    });
    t.replacement.as_ptr()
}
#[skyline::hook(offset=0x3723a90)]
unsafe fn register_table(driver:*mut SequenceScene,table:*const SceneTableEntry) {
    original!()(driver,replacement(table));
}
#[skyline::hook(offset=0x3723e70)]
unsafe fn unregister_table(driver:*mut SequenceScene,table:*const SceneTableEntry) {
    let table=TABLES.get().filter(|t|t.original==table as usize).map_or(table,|t|t.replacement.as_ptr());
    original!()(driver,table);
}
pub unsafe fn install()->bool {
    let base=skyline::hooks::getRegionAddress(skyline::hooks::Region::Text) as *const u8;
    for &(at,words) in guards::SIGNATURES.iter().chain(guards::HOOK_ENTRIES) {
        for (i,&expected) in words.iter().enumerate() {
            if (base.add(at+i*4) as *const u32).read()!=expected {
                skyline::println!("[EIA live settings] Native menu disabled: signature mismatch at {:#x}",at+i*4);
                return false;
            }
        }
    }
    skyline::install_hooks!(register_table,unregister_table);
    skyline::println!("[EIA live settings] Waiting for stock ARC native menu.");true
}
