use super::*;
use smash::phx::Vector3f as V;

// Blender 9 is the shared pose, 9..69 the hold. The pulse exits at 84.
// Keep all contacts on the gameplay plane as the trunk turns toward camera.
pub(super) unsafe fn blast(a:&mut L2CAgentBase) {
    if at(a,8) { WorkModule::on_flag(a.module_accessor,*FIGHTER_STATUS_ATTACK_FLAG_START_SMASH_HOLD); }
    if at(a,23) {
        strike_segment(a,hit(23,27,19.,40,88,37,5.7,8.,6.,19.,1.22,0.),Kind::Trumpet,0,10.);
        strike_segment(a,hit(23,27,12.,40,83,36,6.2,10.,21.,29.,0.9,0.),Kind::Trumpet,1,10.);
        strike_segment(a,hit(23,30,0.,15,100,0,6.6,10.,31.,43.,0.,0.),Kind::Gust,2,10.);
    }
    if at(a,28) {
        AttackModule::clear(a.module_accessor,0,false);
        AttackModule::clear(a.module_accessor,1,false);
    }
    if at(a,31) { AttackModule::clear_all(a.module_accessor); }
}
pub(super) unsafe fn fx(a:&mut L2CAgentBase) {
    for (frame,name,y,z,pitch,size,alpha) in [
        (4,"sys_smash_flash",20.,0.,0.,0.8,1.),
        (22,"sys_landing_smoke",0.,-4.,0.,0.9,0.8),
        (23,"sys_attack_speedline",10.,19.,0.,1.12,0.58),
        (23,"sys_spin_wind",10.,23.,90.,0.58,0.85),
        (25,"sys_spin_wind",10.,31.,90.,0.81,0.68),
        (28,"sys_spin_wind",10.,40.,90.,1.02,0.42)
    ] {
        if at(a,frame) {
            let b=a.module_accessor;
            let h=EffectModule::req_follow(b,Hash40::new(name),Hash40::new("top"),
                &V{x:0.,y,z},&V{x:pitch,y:0.,z:0.},size,true,0,0,0,0,0,false,false) as u32;
            if h!=0 && h!=u32::MAX {
                EffectModule::set_alpha(b,h,alpha);
                if frame>=23 {
                    EffectModule::set_rgb(b,h,0.65,0.92,1.25);
                    EffectModule::set_rate(b,h,1.65);
                }
            }
        }
    }
}
unsafe extern "C" fn sound(a:&mut L2CAgentBase) {
    if !elephant(a,"sound_attacks4") {return;}
    for (t,name) in [(18,"se_common_swing_l"),(23,"se_common_smashswing_04")] {
        if at(a,t) {SoundModule::play_se(a.module_accessor,Hash40::new(name),true,false,false,false,app::enSEType(0));}
    }
}
pub(super) fn sounds(agent:&mut Agent) {
    agent.sound_acmd("sound_attacks4",sound,Priority::High);
}
