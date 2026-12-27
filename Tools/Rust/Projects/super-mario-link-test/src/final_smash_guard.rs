//! Protect only the fighter requesting the swap. A different player's Final
//! must not create an EIA-wide lockout or a post-Final timer.
//! Read live owner state; leave native Final cleanup and article lifetime intact.
use smash::{app::{self, lua_bind::*}, lib::lua_const::*};

pub const SIGNATURES: &[(usize, &[u32])] = &[
    // Retained 2.7.1 native compatibility anchor; no global predicate is called.
    (0x015cd4f0, &[0x9001e768,0xf9427d08,0xf9400108,0x39c2f108,0x7100011f,0x5400006d,0x320003e0,0xd65f03c0,0xb001eae8,0xf944ed08,0xf9400108,0xb940bd08,0x7100011f,0x1a9f07e0,0xd65f03c0]),
];

pub unsafe fn blocked(boma: *mut app::BattleObjectModuleAccessor, status: i32) -> bool {
    if boma.is_null() { return true; }
    // FINAL_STATUS includes this owner's fighter-specific Final phases.
    // FINAL/FINAL_AVAILABLE only indicate possession and are not blockers.
    status == *FIGHTER_STATUS_KIND_FINAL
        || WorkModule::is_flag(boma, *FIGHTER_INSTANCE_WORK_ID_FLAG_FINAL_STATUS)
        || (app::utility::get_kind(&mut *boma) == *FIGHTER_KIND_ZELDA
            && ArticleModule::is_exist(boma, *FIGHTER_ZELDA_GENERATE_ARTICLE_TRIFORCE))
}
