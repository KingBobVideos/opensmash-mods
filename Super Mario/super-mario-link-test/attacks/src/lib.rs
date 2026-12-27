mod trumpet;
mod hip_armor;
mod water;
mod ride;
mod bull;
pub mod pipe;
mod blocks;
mod block_path;
mod flight;
mod flight_steps;
use smash::app::{self, lua_bind::*, sv_animcmd as acmd};
use smash::lib::{lua_const::*, L2CValue};
use smash::lua2cpp::L2CAgentBase;
use smash::phx::Hash40;
use smashline::{Agent, Priority};

// Inclusive ACMD frames. All volumes use the facing-relative "top" joint.
// A zero-length segment is a sphere. Format is shared with preview.py.
#[derive(Clone, Copy)]
struct Hit {
    start: u16, end: u16, damage: f32, angle: i32, growth: i32, base: i32,
    radius: f32, height: f32, near: f32, far: f32, hitlag: f32, extra: f32,
}
const fn hit(start:u16,end:u16,damage:f32,angle:i32,growth:i32,base:i32,radius:f32,
           height:f32,near:f32,far:f32,hitlag:f32,extra:f32)->Hit {
    Hit{start,end,damage,angle,growth,base,radius,height,near,far,hitlag,extra}
}
//                       first last dmg  ang kbg bkb radius y     z1    z2   lag bonus
const JAB1: Hit = hit(5,8,2.2,78,25,18,4.0,7.2,4.0,16.4,1.4,11.0);
const JAB2: Hit = hit(6,10,1.7,78,25,18,4.3,7.8,4.0,16.2,1.2,14.0);
const JAB3: Hit = hit(7,11,4.0,68,80,60,4.6,8.1,4.0,15.6,1.5,0.0);
const LOW1: Hit = hit(5,9,2.2,85,18,14,3.4,3.5,3.5,15.0,1.1,10.0);
const LOW2: Hit = hit(17,21,1.7,85,18,14,3.5,3.6,3.5,15.0,1.1,13.0);
const LOW3: Hit = hit(32,38,4.0,74,80,60,4.1,4.3,3.5,15.6,1.4,0.0);
const DASH1: Hit = hit(7,14,15.0,45,61,80,7.0,8.6,5.5,5.5,1.2,0.0);
const DASH2: Hit = hit(15,18,11.0,45,55,80,5.2,8.6,4.6,4.6,1.1,0.0);
const NAIR1: Hit = hit(4,7,12.0,60,95,40,10.0,12.0,0.0,0.0,1.0,0.0);
const NAIR2: Hit = hit(8,23,7.0,80,95,40,6.0,8.0,0.0,0.0,1.0,0.0);

// Hip Drop begins after the flip. The floor ripple is a separate landing script.
const PLUNGE: Hit = hit(16,31,12.0,270,77,22,5.7,2.6,-1.0,-1.0,1.1,0.0);
const SPLASH: Hit = hit(1,3,3.0,72,70,42,3.0,2.0,-8.0,8.0,0.8,0.0);

#[derive(Copy, Clone, PartialEq)]
enum Kind { Trumpet, Gust, SprayWind, Pummel, BackSwipe, FairArm, FairShoulder, Trunk, HipCheck, Water, Bull, Block, Uppercut, Jab, Low, Dash, Neutral, Plunge, Splash }
unsafe fn at(a:&mut L2CAgentBase, frame:u16)->bool {
    acmd::frame(a.lua_state_agent,frame as f32);
    a.clear_lua_stack();
    acmd::is_excute(a.lua_state_agent);
    let yes=a.pop_lua_stack(1).get_bool();
    a.clear_lua_stack();
    yes
}
unsafe fn strike(a:&mut L2CAgentBase, h:Hit, kind:Kind) {
    strike_segment(a,h,kind,0,h.height);
}
unsafe fn strike_segment(a:&mut L2CAgentBase,h:Hit,kind:Kind,id:i32,end_y:f32){
    let dash=kind==Kind::Dash;
    let body=matches!(kind,Kind::HipCheck | Kind::Dash | Kind::Neutral | Kind::Plunge | Kind::Splash);
    let setoff=if dash {*ATTACK_SETOFF_KIND_OFF} else {*ATTACK_SETOFF_KIND_ON};
    // Each block faces away from the pull handle, including on the mirrored side.
    // Position checks would launch targets on the inner half back toward Mario.
    let facing=if body && !dash && kind!=Kind::HipCheck {*ATTACK_LR_CHECK_POS} else {*ATTACK_LR_CHECK_F};
    let region=if kind==Kind::Block {*ATTACK_REGION_OBJECT} else if body {*ATTACK_REGION_BODY} else {*ATTACK_REGION_PUNCH};
    let level=if h.damage>=10.0 {*ATTACK_SOUND_LEVEL_L} else if h.damage>=4.0 {*ATTACK_SOUND_LEVEL_M} else {*ATTACK_SOUND_LEVEL_S};
    let sound=if body {*COLLISION_SOUND_ATTR_KICK} else {*COLLISION_SOUND_ATTR_PUNCH};
    let mut args:[L2CValue;36]=[
        0i32.into(),0.into(),Hash40::new(if kind==Kind::Uppercut {"handl"} else {"top"}).into(),h.damage.into(),h.angle.into(),
        h.growth.into(),0.into(),h.base.into(),h.radius.into(),0.0f32.into(),h.height.into(),h.near.into(),
        L2CValue::new(),L2CValue::new(),L2CValue::new(),h.hitlag.into(),1.0f32.into(),
        setoff.into(),facing.into(),false.into(),(if dash {1i32} else {0}).into(),0.0f32.into(),0.into(),
        false.into(),false.into(),false.into(),false.into(),true.into(),
        (*COLLISION_SITUATION_MASK_GA).into(),(*COLLISION_CATEGORY_MASK_ALL).into(),
        (*COLLISION_PART_MASK_ALL).into(),false.into(),Hash40::new("collision_attr_normal").into(),
        level.into(),sound.into(),region.into()
    ];
    if matches!(kind,Kind::FairArm | Kind::FairShoulder) {
        args[0]=id.into();
        args[2]=Hash40::new(if kind==Kind::FairArm {"arml"} else {"shoulderl"}).into();
        args[9]=h.near.into(); // bone-local X along the arm
        args[11]=0.0f32.into();
    }
    if kind==Kind::HipCheck && h.damage<15.0 {args[0]=1i32.into();}
    if kind==Kind::Bull {
        args[2]=Hash40::new("rot").into();
        args[27]=false.into();
        // The active mounted attack overlaps the BOX when a running rider
        // steps off. Exclude items from both phases, even on the spawn tick.
        args[29]=(*COLLISION_CATEGORY_MASK_ALL & !*COLLISION_CATEGORY_MASK_ITEM).into();
    }
    if kind==Kind::SprayWind {
        args[2]=Hash40::new("rot").into();
        args[6]=h.base.into(); // Fixed push, independent of victim percent.
        args[7]=0i32.into();
        args[17]=(*ATTACK_SETOFF_KIND_OFF).into();
        args[25]=true.into();
        args[26]=true.into();
        args[27]=false.into();
        args[29]=(*COLLISION_CATEGORY_MASK_FIGHTER).into();
        args[32]=Hash40::new("collision_attr_none").into();
        args[34]=(*COLLISION_SOUND_ATTR_NONE).into();
        args[35]=(*ATTACK_REGION_NONE).into();
    }
    if kind==Kind::Water { args[34]=(*COLLISION_SOUND_ATTR_WATER).into();args[32]=Hash40::new("collision_attr_water").into();args[35]=(*ATTACK_REGION_WATER).into(); }
    if matches!(kind, Kind::Block | Kind::Water) {
        args[2]=Hash40::new("rot").into();
        args[23]=true.into(); // reflectable
        args[27]=false.into(); // indirect
    }
    if kind==Kind::Pummel {args[6]=30i32.into();args[17]=(*ATTACK_SETOFF_KIND_OFF).into();}
    if matches!(kind,Kind::Trumpet|Kind::Gust) {
        args[0]=id.into();
        args[17]=(*ATTACK_SETOFF_KIND_OFF).into();
        args[35]=(*ATTACK_REGION_NONE).into();
        if kind==Kind::Gust {
            args[6]=52i32.into();
            args[25]=true.into();
            args[26]=true.into();
            args[27]=false.into();
            args[32]=Hash40::new("collision_attr_none").into();
            args[34]=(*COLLISION_SOUND_ATTR_NONE).into();
        }
    }
    if kind==Kind::BackSwipe {args[0]=id.into();args[18]=(*ATTACK_LR_CHECK_B).into();}
    if kind==Kind::Trunk {args[0]=id.into();args[18]=(*ATTACK_LR_CHECK_POS).into();}
    if h.far!=h.near || end_y!=h.height {
        args[12]=0.0f32.into();args[13]=end_y.into();args[14]=h.far.into();
    }
    a.clear_lua_stack();
    for v in &mut args {a.push_lua_stack(v);}
    acmd::ATTACK(a.lua_state_agent);
    a.clear_lua_stack();
    if h.extra>0.0 { AttackModule::set_add_reaction_frame(a.module_accessor,0,h.extra,false); }
    if kind==Kind::Low || kind==Kind::Splash { AttackModule::set_attack_height_all(a.module_accessor,app::AttackHeight(*ATTACK_HEIGHT_LOW),false); }
}
unsafe fn sequence(a:&mut L2CAgentBase,kind:Kind,steps:&[Hit]){
    for (i,&h) in steps.iter().enumerate(){
        if at(a,h.start){ strike(a,h,kind); }
        // Contiguous phases overwrite ID 0 without resetting its hit list.
        // Gaps really clear it so successive sweeps can each connect.
        if steps.get(i+1).map(|n|n.start)!=Some(h.end+1) && at(a,h.end+1){
            AttackModule::clear_all(a.module_accessor);
        }
    }
}
// The exported clips play at native speed. Only the follow-up windows are gated here.
unsafe fn jab(a:&mut L2CAgentBase,h:Hit,next:u16){
    sequence(a,Kind::Jab,&[h]);
    if at(a,next){
        WorkModule::on_flag(a.module_accessor,*FIGHTER_STATUS_ATTACK_FLAG_ENABLE_COMBO);
        WorkModule::on_flag(a.module_accessor,*FIGHTER_STATUS_ATTACK_FLAG_ENABLE_NO_HIT_COMBO);
    }
}
unsafe extern "C" fn jab1(a:&mut L2CAgentBase){jab(a,JAB1,15);}
unsafe extern "C" fn jab2(a:&mut L2CAgentBase){jab(a,JAB2,16);}
unsafe extern "C" fn jab3(a:&mut L2CAgentBase){
    sequence(a,Kind::Jab,&[JAB3]);
}
// Game 10..23 = Blender 11..24. Facing-relative (forward, height),
// root, middle, tip projected onto the fight plane. First three rows scoop in close.
const TRUNK_SWEEP:[[f32;6];14]=[
    [4.00, 8.00, 12.00, 8.00, 16.20, 5.50],
    [4.50, 9.00, 12.50, 9.60, 17.30, 6.60],
    [5.00, 11.00, 12.50, 12.50, 17.00, 9.20],
    [4.97, 17.04, 11.83, 15.75, 16.89, 12.99],
    [3.49, 17.99, 10.61, 19.38, 16.25, 17.52],
    [2.08, 18.64, 8.28, 22.96, 14.43, 22.67],
    [0.71, 19.02, 4.72, 25.58, 10.72, 27.49],
    // Raise the outer endpoint at the apex only (frames 17-19).
    [-0.30, 18.96, 0.29, 27.21, 5.57, 33.05],
    [-0.92, 18.58, -4.25, 27.05, -1.24, 37.35],
    [-1.28, 17.95, -7.38, 25.04, -8.27, 34.32],
    [-1.28, 17.18, -8.92, 22.74, -13.56, 28.91],
    [-0.97, 16.33, -9.47, 20.43, -16.44, 23.77],
    // Lower only the outer endpoint on frames 22-23 for short grounded targets behind us.
    [-0.51, 15.43, -9.03, 18.03, -16.40, 17.25],
    [-0.03, 14.50, -7.87, 15.76, -14.41, 11.75],
];
unsafe fn trunk_tilt(a:&mut L2CAgentBase) {
    for (i,&[z0,y0,zm,ym,zt,yt]) in TRUNK_SWEEP.iter().enumerate() {
        if at(a,10+i as u16) {
            // Keep IDs and part unchanged throughout to retain the hit list.
            for (id,z,y,end_z,end_y,dmg,radius) in [(0,zm,ym,zt,yt,11.,3.7),(1,z0,y0,zm,ym,8.,3.8)] {
                let h=hit(10,23,dmg,85,87,43,radius,y,z,end_z,1.05,0.);
                strike_segment(a,h,Kind::Trunk,id,end_y);
            }
        }
    }
    if at(a,24) {AttackModule::clear_all(a.module_accessor);}
}
unsafe fn trunk_arc(a:&mut L2CAgentBase) {
    use smash::phx::Vector3f;
    if at(a,15) {
        let b=a.module_accessor;
        let fx=EffectModule::req_follow(b,Hash40::new("sys_attack_arc_d"),Hash40::new("top"),
            &Vector3f{x:-5.,y:16.,z:0.},&Vector3f{x:-90.,y:90.,z:0.},1.52,true,0,0,0,0,0,false,false) as u32;
        if fx!=0 && fx!=u32::MAX {
            EffectModule::set_rate(b,fx,0.85);
            EffectModule::set_alpha(b,fx,0.72);
            EffectModule::set_rgb(b,fx,0.12,0.61,1.55);
        }
    }
}
// Blender 13-16. Prioritize the leading edge over the inner body.
unsafe fn hip_check(a:&mut L2CAgentBase){
    if at(a,9){hip_armor::start(a.module_accessor);}
    if at(a,12){
        strike(a,hit(12,15,15.,361,98,35,4.4,8.4,10.6,11.4,1.35,0.),Kind::HipCheck);
        strike(a,hit(12,15,10.,361,80,30,4.5,7.3,3.0,6.0,1.,0.),Kind::HipCheck);
    }
    if at(a,16){hip_armor::finish(a.module_accessor);AttackModule::clear_all(a.module_accessor);}
    if at(a,32){CancelModule::enable_cancel(a.module_accessor);}
}
unsafe extern "C" fn low(a:&mut L2CAgentBase){
    sequence(a,Kind::Low,&[LOW1,LOW2,LOW3]);
}
unsafe extern "C" fn dash(a:&mut L2CAgentBase){
    // Let motion energy consume Trans once, including the slowing recovery.
    if at(a,1){
        KineticModule::change_kinetic(a.module_accessor,*FIGHTER_KINETIC_TYPE_MOTION);
        println!("[dash travel] start {}",PostureModule::pos_x(a.module_accessor));
    }
    sequence(a,Kind::Dash,&[DASH1,DASH2]);
    if at(a,49){ println!("[dash travel] end {}",PostureModule::pos_x(a.module_accessor)); }
}
// Mario forward air. Reuse IDs throughout so the meteor cannot re-hit.
unsafe fn forward_air(a:&mut L2CAgentBase){
    if at(a,3){WorkModule::on_flag(a.module_accessor,*FIGHTER_STATUS_ATTACK_AIR_FLAG_ENABLE_LANDING);}
    if at(a,16){
        strike(a,hit(16,16,12.,361,80,30,3.,0.,3.2,3.2,1.,0.),Kind::FairArm);
    }
    for (start,end,dmg,angle,kbg,bkb,x) in [(17,20,14.,280,78,32,3.4),(21,21,10.,361,80,20,3.2)]{
        if at(a,start){
            strike(a,hit(start,end,dmg,angle,kbg,bkb,4.,0.,0.,0.,1.,0.),Kind::FairShoulder);
            strike_segment(a,hit(start,end,dmg,angle,kbg,bkb,4.6,0.,x,x,1.,0.),Kind::FairArm,1,0.);
        }
    }
    if at(a,22){AttackModule::clear_all(a.module_accessor);}
    if at(a,43){WorkModule::off_flag(a.module_accessor,*FIGHTER_STATUS_ATTACK_AIR_FLAG_ENABLE_LANDING);}
}
// Wide scoop. Local top Z/Y pairs sampled from Blender 12-18, including the rim.
// Project onto the fight plane and keep both IDs live through the full swing.
const BACK_SCOOP:[[f32;6];7]=[
    [-10.2,11.5,-17.2,7.6,-19.4,1.1],
    [-11.1,12.0,-18.7,10.7,-24.1,5.5],
    [-11.2,13.6,-19.2,15.4,-27.0,11.9],
    [-10.0,15.7,-18.2,20.5,-27.5,18.2],
    [-8.7,17.5,-16.1,24.0,-25.9,23.8],
    [-7.5,18.8,-13.6,26.1,-23.0,28.3],
    [-6.2,19.5,-10.7,26.7,-18.8,30.6],
];
unsafe fn back_scoop(a:&mut L2CAgentBase){
    if at(a,4){WorkModule::on_flag(a.module_accessor,*FIGHTER_STATUS_ATTACK_AIR_FLAG_ENABLE_LANDING);}
    for (i,&[z0,y0,zm,ym,zt,yt]) in BACK_SCOOP.iter().enumerate(){
        if at(a,11+i as u16){
            let clean=(1..=4).contains(&i);
            let outer=if clean {15.} else {11.};
            for (id,z,y,end_z,end_y,dmg,angle,kbg,bkb,radius,lag) in [
                (0,zm,ym,zt,yt,outer,38,91,34,3.8,1.12),
                (1,z0,y0,zm,ym,10.,48,84,32,4.3,1.0)] {
                strike_segment(a,hit(11,17,dmg,angle,kbg,bkb,radius,y,z,end_z,lag,0.),Kind::BackSwipe,id,end_y);
            }
        }
    }
    if at(a,18){AttackModule::clear_all(a.module_accessor);}
    if at(a,41){WorkModule::off_flag(a.module_accessor,*FIGHTER_STATUS_ATTACK_AIR_FLAG_ENABLE_LANDING);}
}
unsafe fn back_scoop_fx(a:&mut L2CAgentBase){
    use smash::phx::Vector3f;
    if at(a,12){
        let b=a.module_accessor;
        let fx=EffectModule::req_follow(b,Hash40::new("sys_attack_arc_d"),Hash40::new("top"),
            &Vector3f{x:-4.,y:12.,z:-15.},&Vector3f{x:-90.,y:-90.,z:-48.},1.19,true,0,0,0,0,0,false,false) as u32;
        if fx!=0 && fx!=u32::MAX {
            EffectModule::set_rate(b,fx,1.19);
            EffectModule::set_alpha(b,fx,0.58);
            EffectModule::set_rgb(b,fx,0.22,0.72,1.42);
            // Taper the rising stroke before the body turns or lands.
            if at(a,15) { EffectModule::set_alpha(b,fx,0.46); }
            if at(a,16) { EffectModule::set_alpha(b,fx,0.21); }
        }
    }
}
unsafe extern "C" fn neutral(a:&mut L2CAgentBase){
    if at(a,3){WorkModule::on_flag(a.module_accessor,*FIGHTER_STATUS_ATTACK_AIR_FLAG_ENABLE_LANDING);}
    sequence(a,Kind::Neutral,&[NAIR1,NAIR2]);
    if at(a,35){WorkModule::off_flag(a.module_accessor,*FIGHTER_STATUS_ATTACK_AIR_FLAG_ENABLE_LANDING);}
    // JumpFinish is 97 frames. Allow an action after the reference recovery.
    if at(a,40){CancelModule::enable_cancel(a.module_accessor);}
}
// The high jump opens on frame 9, one frame after lift.

const HIGH_JUMP: Hit = hit(9,19,13.0,85,91,39,6.3,16.9,-2.8,2.0,1.15,0.0);
unsafe extern "C" fn up_air(a:&mut L2CAgentBase){
    if at(a,3){WorkModule::on_flag(a.module_accessor,*FIGHTER_STATUS_ATTACK_AIR_FLAG_ENABLE_LANDING);}
    if at(a,8){
        // One impulse leaves horizontal momentum and normal gravity intact.
        KineticModule::add_speed(a.module_accessor,&smash::phx::Vector3f{x:0.0,y:1.35,z:0.0});
    }
    sequence(a,Kind::Neutral,&[HIGH_JUMP]);
    if at(a,38){WorkModule::off_flag(a.module_accessor,*FIGHTER_STATUS_ATTACK_AIR_FLAG_ENABLE_LANDING);}
}
// Preserve a speed override already owned by the fighter's current status.
unsafe fn hip_speed(a:&mut L2CAgentBase, y:f32) {
    let flag=*FIGHTER_INSTANCE_WORK_ID_FLAG_NO_SPEED_OPERATION_CHK;
    let prior=WorkModule::is_flag(a.module_accessor,flag);
    if !prior { WorkModule::on_flag(a.module_accessor,flag); }
    a.clear_lua_stack();
    let mut speed:[L2CValue;3]=[0.0f32.into(),y.into(),(*KINETIC_ENERGY_RESERVE_ATTRIBUTE_MAIN).into()];
    for arg in &mut speed {a.push_lua_stack(arg);}
    acmd::SET_SPEED_EX(a.lua_state_agent);
    a.clear_lua_stack();
    if !prior { WorkModule::off_flag(a.module_accessor,flag); }
}
unsafe extern "C" fn down_air(a:&mut L2CAgentBase){
    if at(a,3){
        WorkModule::on_flag(a.module_accessor,*FIGHTER_STATUS_ATTACK_AIR_FLAG_ENABLE_LANDING);
        hip_speed(a,0.65);
    }
    if at(a,PLUNGE.start){
        hip_speed(a,-3.8);
        strike(a,PLUNGE,Kind::Plunge);
    }
    if at(a,PLUNGE.end+1){AttackModule::clear_all(a.module_accessor);}
    if at(a,33){WorkModule::off_flag(a.module_accessor,*FIGHTER_STATUS_ATTACK_AIR_FLAG_ENABLE_LANDING);}
}
unsafe extern "C" fn landing(a:&mut L2CAgentBase){
    sequence(a,Kind::Splash,&[SPLASH]);
}

// An entry can be allocated before a form swap. Read the live fighter color
// at dispatch time. Missing vanilla landing scripts are legal.
// Independent articles own both hits and all reflector interactions.
unsafe extern "C" fn pull_smash(a:&mut L2CAgentBase){
    if at(a,13){ WorkModule::on_flag(a.module_accessor,*FIGHTER_STATUS_ATTACK_FLAG_START_SMASH_HOLD); }
    if at(a,18){blocks::spawn(a);}
}
unsafe extern "C" fn high_smash(a:&mut L2CAgentBase){
    if at(a,6){ WorkModule::on_flag(a.module_accessor,*FIGHTER_STATUS_ATTACK_FLAG_START_SMASH_HOLD); }
    sequence(a,Kind::Neutral,&[hit(9,11,16.0,86,88,41,7.0,8.5,-5.5,6.0,1.25,0.0),hit(12,22,16.0,86,88,41,7.3,17.3,-4.0,4.0,1.25,0.0)]);
}
unsafe extern "C" fn punch(a:&mut L2CAgentBase){
    sequence(a,Kind::Uppercut,&[hit(6,18,8.0,81,77,54,5.9,0.0,0.0,0.0,1.0,0.0)]);
}
unsafe extern "C" fn recovery(_: &mut L2CAgentBase){}
// Facing-relative, self-expiring arcs. Keep gameplay independent of trunk rotation.
unsafe fn jab_arc(a:&mut L2CAgentBase,name:&str){
    use smash::phx::Vector3f;
    if name=="effect_attacklw4" {
        for (frame,fx,y,size) in [(19,"sys_landing_smoke",0.1,0.57),(22,"sys_smash_flash_s",9.4,0.55)] {
            if at(a,frame) {
                for z in [-16.5,16.5] {
                    let root=*PostureModule::pos(a.module_accessor);
                    if GroundModule::ray_check(a.module_accessor,&smash::phx::Vector2f{x:root.x+PostureModule::lr(a.module_accessor)*z,y:root.y+3.},&smash::phx::Vector2f{x:0.,y:-6.},true)==0 {continue;}
                    let pos=Vector3f{x:-3.,y,z};
                    let rot=Vector3f{x:0.,y:0.,z:0.};
                    EffectModule::req_follow(a.module_accessor,Hash40::new(fx),Hash40::new("top"),&pos,&rot,size,true,0,0,0,0,0,false,false);
                }
            }
        }
        return;
    }
    match name {
        "effect_attacks4"|"effect_attacks4hi"|"effect_attacks4lw"=>trumpet::fx(a),
        "effect_attackairb"=>back_scoop_fx(a),
        "effect_attackhi3"=>trunk_arc(a),
        "effect_attack11"=>jab_trail(a,JAB1),
        "effect_attack12"=>jab_trail(a,JAB2),
        "effect_attack13"=>jab_trail(a,JAB3),
        _=>{}
    }
}
// Lift, cross-swipe, rising finish. The arc runs from local -X through +Z to +X.
unsafe fn jab_trail(a:&mut L2CAgentBase,h:Hit){
    use smash::phx::Vector3f;
    let (x,y,z,pitch,yaw,roll,size,rate,alpha)=match h.start {
        5 => (-2.1,13.2,10.7,29.,-65.,61.,0.95,1.34,0.80),
        6 => (-14.0,12.65,10.0,180.,-151.,23.,0.775,1.30,0.73),
        7 => (-3.1,13.65,9.6,23.5,-54.5,76.,1.01,1.07,0.88),
        _=>return,
    };
    if at(a,if h.start==5 {6}else{8}){
        let b=a.module_accessor;
        let fx=EffectModule::req_follow(b,Hash40::new("sys_attack_arc_d"),Hash40::new("top"),
            &Vector3f{x,y,z},&Vector3f{x:pitch,y:yaw,z:roll},size,true,0,0,0,0,0,false,false) as u32;
        if fx!=0 && fx!=u32::MAX {
            EffectModule::set_rate(b,fx,rate);
            EffectModule::set_alpha(b,fx,alpha);
            EffectModule::set_rgb(b,fx,0.12,0.61,1.55);
        }
    }
}
unsafe fn stock(a:&mut L2CAgentBase,name:&str){
    // Luigi's native ACMD wrappers read a pointer to an argument list in x1.
    // Smashline invokes our wrapper with only the agent. Explicitly supply
    // an empty list when delegating, even after a symbol lookup.
    type Callback = unsafe extern "C" fn(&mut L2CAgentBase, *const usize);
    type Lookup = extern "C" fn(&mut L2CAgentBase,Hash40)->Option<Callback>;
    let mut addr=0usize;
    if skyline::nn::ro::LookupSymbol(&mut addr,b"smashline_get_original_acmd\0".as_ptr() as _)==0 && addr!=0 {
        let lookup:Lookup=std::mem::transmute(addr);
        if let Some(original)=lookup(a,Hash40::new(name)){let empty=0usize; original(a,&empty);}
    }
}
use smash::lua2cpp::L2CFighterCommon as GrabFighter;
use smashline::{Main as GrabMain, original_status as original_grab_status};
unsafe extern "C" fn grab_main(f:&mut GrabFighter)->L2CValue {
    let b=f.module_accessor;
    let k=StatusModule::status_kind(b);
    if WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_COLOR)!=120 {return original_grab_status(GrabMain,f,k)(f);}

    if k==*FIGHTER_STATUS_KIND_THROW {return f.status_Throw();}
    if k==*FIGHTER_STATUS_KIND_CATCH_WAIT {return f.status_CatchWait();}
    if k==*FIGHTER_STATUS_KIND_CATCH_ATTACK {return f.status_CatchAttack();}
    if k==*FIGHTER_STATUS_KIND_CATCH_DASH_PULL {return f.status_CatchDashPull();}
    f.status_CatchPull()
}
unsafe fn register_grabs(){
    for specific in [false,true]{
        let mut g=Agent::new("luigi");if specific {g.set_costume(vec![120]);}
        for k in [*FIGHTER_STATUS_KIND_THROW,*FIGHTER_STATUS_KIND_CATCH_PULL,*FIGHTER_STATUS_KIND_CATCH_DASH_PULL,*FIGHTER_STATUS_KIND_CATCH_WAIT,*FIGHTER_STATUS_KIND_CATCH_ATTACK]{g.status(GrabMain,k,grab_main);}
        g.install();
    }

}
unsafe fn hand_grab(a:&mut L2CAgentBase,start:u16,tip:f32) {
    if at(a,start-1){GrabModule::set_rebound(a.module_accessor,true);}
    if at(a,start){
        let mut args:[L2CValue;11]=[0i32.into(),Hash40::new("top").into(),4.4f32.into(),
            0f32.into(),7.2f32.into(),(tip.signum()*3.5).into(),
            0f32.into(),7.2f32.into(),tip.into(),(*FIGHTER_STATUS_KIND_CAPTURE_PULLED).into(),(*COLLISION_SITUATION_MASK_GA).into()];
        a.clear_lua_stack();
        for v in &mut args {a.push_lua_stack(v);}
        acmd::CATCH(a.lua_state_agent);
        a.clear_lua_stack();
        (*(a as *mut _ as *mut smash::lua2cpp::L2CFighterAnimcmdGameCommon)).game_CaptureCutCommon();
    }
    if at(a,start+3){
        GrabModule::clear_all(a.module_accessor);
        WorkModule::on_flag(a.module_accessor,*FIGHTER_STATUS_CATCH_FLAG_CATCH_WAIT);
        GrabModule::set_rebound(a.module_accessor,false);
    }
}
unsafe extern "C" fn standing_grab(a:&mut L2CAgentBase){hand_grab(a,8,13.5);}
unsafe extern "C" fn dash_grab(a:&mut L2CAgentBase){hand_grab(a,12,14.0);}
unsafe extern "C" fn pivot_grab(a:&mut L2CAgentBase){hand_grab(a,13,-14.5);}
unsafe extern "C" fn trunk_pummel(a:&mut L2CAgentBase){
    if at(a,8){
        strike(a,hit(8,8,1.6,361,100,0,5.6,9.5,9.0,14.0,1.25,0.),Kind::Pummel);
        AttackModule::set_catch_only_all(a.module_accessor,true,false);
    }
    if at(a,9){AttackModule::clear_all(a.module_accessor);}
}

unsafe fn throw_absolute(a:&mut L2CAgentBase,kind:i32,damage:f32,angle:i32,kbg:i32,bkb:i32,lr:i32) {
    let mut args:[L2CValue;16]=[kind.into(),0i32.into(),damage.into(),angle.into(),kbg.into(),0i32.into(),bkb.into(),
        0.0f32.into(),1.0f32.into(),lr.into(),0.0f32.into(),true.into(),Hash40::new("collision_attr_normal").into(),
        (*ATTACK_SOUND_LEVEL_S).into(),(*COLLISION_SOUND_ATTR_NONE).into(),(*ATTACK_REGION_THROW).into()];
    a.clear_lua_stack();
    for v in &mut args { a.push_lua_stack(v); }
    acmd::ATTACK_ABS(a.lua_state_agent);
    a.clear_lua_stack();
}
unsafe fn elephant_throw(a:&mut L2CAgentBase,release:u16,damage:f32,angle:i32,kbg:i32,bkb:i32,back:bool) {
    if at(a,1) {
        throw_absolute(a,*FIGHTER_ATTACK_ABSOLUTE_KIND_THROW,damage,angle,kbg,bkb,if back {*ATTACK_LR_CHECK_B} else {*ATTACK_LR_CHECK_F});
        throw_absolute(a,*FIGHTER_ATTACK_ABSOLUTE_KIND_CATCH,3.,361,100,60,*ATTACK_LR_CHECK_F);
    }
    if at(a,release) {
        let b=a.module_accessor;
        let mut args:[L2CValue;5]=[(*FIGHTER_ATTACK_ABSOLUTE_KIND_THROW).into(),Hash40::new("throw").into(),
            WorkModule::get_int64(b,*FIGHTER_STATUS_THROW_WORK_INT_TARGET_OBJECT).into(),
            WorkModule::get_int64(b,*FIGHTER_STATUS_THROW_WORK_INT_TARGET_HIT_GROUP).into(),
            WorkModule::get_int64(b,*FIGHTER_STATUS_THROW_WORK_INT_TARGET_HIT_NO).into()];
        a.clear_lua_stack();
        for v in &mut args { a.push_lua_stack(v); }
        acmd::ATK_HIT_ABS(a.lua_state_agent);
        a.clear_lua_stack();
    }
}
// Blender starts at 1. Release on the last carried pose before the preview trajectory.
unsafe fn toss_forward(a:&mut L2CAgentBase){elephant_throw(a,31,10.,35,74,60,false);}
unsafe fn toss_back(a:&mut L2CAgentBase){elephant_throw(a,37,12.,43,82,64,true);}
unsafe fn toss_up(a:&mut L2CAgentBase){elephant_throw(a,25,10.,88,78,67,false);}
unsafe fn toss_down(a:&mut L2CAgentBase){elephant_throw(a,40,9.,68,62,66,false);}


// Dispatch
unsafe fn elephant(a:&mut L2CAgentBase,name:&str)->bool {
    let color=WorkModule::get_int(a.module_accessor,*FIGHTER_INSTANCE_WORK_ID_INT_COLOR);
    println!("[elephant_attacks] {} color {}",name,color);
    if color==120 {true} else {stock(a,name);false}
}
macro_rules! replace_moves {
    ($($game:ident,$effect:ident,$action:ident;)+) => {
        $(
            unsafe extern "C" fn $game(a:&mut L2CAgentBase){
                if elephant(a,stringify!($game)) { $action(a); }
            }
            unsafe extern "C" fn $effect(a:&mut L2CAgentBase){
                if elephant(a,stringify!($effect)) { jab_arc(a,stringify!($effect)); }
            }
        )+
        fn register(agent:&mut Agent) {
            $(
                agent.game_acmd(stringify!($game),$game,Priority::High);
                agent.effect_acmd(stringify!($effect),$effect,Priority::High);
            )+
            trumpet::sounds(agent);
            agent.install();
        }
    }
}
unsafe fn trumpet_blast(a:&mut L2CAgentBase){trumpet::blast(a);}
unsafe fn spray(a:&mut L2CAgentBase){ water::spray(a); }
replace_moves! {
    game_specialn,effect_specialn,spray;
    game_specialairn,effect_specialairn,spray;
    game_attacks4,effect_attacks4,trumpet_blast;
    game_attacks4hi,effect_attacks4hi,trumpet_blast;
    game_attacks4lw,effect_attacks4lw,trumpet_blast;
    game_attacklw4,effect_attacklw4,pull_smash;
    game_attackhi4,effect_attackhi4,high_smash;
    game_specialhi,effect_specialhi,punch;
    game_specialairhi,effect_specialairhi,punch;
    game_specialhidrop,effect_specialhidrop,recovery;
    game_attack11,effect_attack11,jab1;
    game_attack12,effect_attack12,jab2;
    game_attack13,effect_attack13,jab3;
    game_attackhi3,effect_attackhi3,trunk_tilt;
    game_attacks3,effect_attacks3,hip_check;
    game_attacks3hi,effect_attacks3hi,hip_check;
    game_attacks3lw,effect_attacks3lw,hip_check;
    game_attacklw3,effect_attacklw3,low;
    game_attackdash,effect_attackdash,dash;
    game_throwf,effect_throwf,toss_forward;
    game_throwb,effect_throwb,toss_back;
    game_throwhi,effect_throwhi,toss_up;
    game_throwlw,effect_throwlw,toss_down;
    game_catchpull,effect_catchpull,recovery;
    game_catchwait,effect_catchwait,recovery;
    game_catch,effect_catch,standing_grab;
    game_catchdash,effect_catchdash,dash_grab;
    game_catchturn,effect_catchturn,pivot_grab;
    game_catchattack,effect_catchattack,trunk_pummel;
    game_attackairb,effect_attackairb,back_scoop;
    game_attackairf,effect_attackairf,forward_air;
    game_attackairn,effect_attackairn,neutral;
    game_attackairhi,effect_attackairhi,up_air;
    game_attackairlw,effect_attackairlw,down_air;
    game_landingairlw,effect_landingairlw,landing;
}

pub fn install(){
    // Reserve room for a complete spray alongside the pipe and two blocks.
    // Verify Smashline 2 before calling its three-argument count API.
    // OpenSmash also uses this version-specific import for ABI selection.
    let mut descriptor_api=0usize;
    unsafe {
        if skyline::nn::ro::LookupSymbol(&mut descriptor_api,b"smashline_clone_article_descriptor\0".as_ptr() as _)==0 && descriptor_api!=0 {
            smashline::update_weapon_count(*FIGHTER_KIND_LUIGI, *FIGHTER_LUIGI_GENERATE_ARTICLE_FIREBALL, 6);
        }
    }
    unsafe { register_grabs(); }
    hip_armor::register();
    unsafe {blocks::register();}
    unsafe {pipe::register();water::register();bull::register();} flight::register();
    register(Agent::new("luigi").set_costume(vec![120]));
    register(&mut Agent::new("luigi"));
}














