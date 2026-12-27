mod pipe;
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
enum Kind { Block, Uppercut, Jab, Low, Dash, Neutral, Plunge, Splash }
unsafe fn at(a:&mut L2CAgentBase, frame:u16)->bool {
    acmd::frame(a.lua_state_agent,frame as f32);
    a.clear_lua_stack();
    acmd::is_excute(a.lua_state_agent);
    let yes=a.pop_lua_stack(1).get_bool();
    a.clear_lua_stack();
    yes
}
unsafe fn strike(a:&mut L2CAgentBase, h:Hit, kind:Kind) {
    let dash=kind==Kind::Dash;
    let body=matches!(kind,Kind::Dash | Kind::Neutral | Kind::Plunge | Kind::Splash);
    let setoff=if dash {*ATTACK_SETOFF_KIND_OFF} else {*ATTACK_SETOFF_KIND_ON};
    let facing=if kind==Kind::Block || body && !dash {*ATTACK_LR_CHECK_POS} else {*ATTACK_LR_CHECK_F};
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
    if kind==Kind::Block {
        args[2]=Hash40::new("rot").into();
        args[23]=true.into(); // reflectable
        args[27]=false.into(); // indirect
    }
    if h.far!=h.near {
        args[12]=0.0f32.into();args[13]=h.height.into();args[14]=h.far.into();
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
    let (h,y,z,pitch,yaw,roll,size,rate,alpha)=match name {
        "effect_attack11" => (JAB1,14.4,9.4,47.,-66.,52.,0.88,1.02,0.88),
        "effect_attack12" => (JAB2,15.,17.,-12.,-48.,5.,0.91,0.82,0.78),
        "effect_attack13" => (JAB3,15.5,8.7,56.,-70.,48.,0.90,0.80,0.92),
        _=>return,
    };
    if at(a,if h.start==5 {6} else {8}) {
        let m=a.module_accessor;
        let pos=Vector3f{x:if h.start==7 {-8.} else {-2.},y,z};
        let rot=Vector3f{x:pitch,y:yaw,z:roll};
        let id=EffectModule::req_follow(m,Hash40::new("sys_attack_arc_d"),Hash40::new("top"),
            &pos,&rot,size,true,0,0,0,0,0,false,false) as u32;
        if id!=0 && id!=u32::MAX {
            EffectModule::set_rate(m,id,rate);
            EffectModule::set_alpha(m,id,alpha);
            EffectModule::set_rgb(m,id,0.12,0.61,1.55);
        }
        let line_pos=Vector3f{x:-5.,y:if h.start==6 {13.} else {5.},z:if h.start==6 {5.} else {4.}};
        let line_rot=Vector3f{x:if h.start==6 {-16.} else if h.start==5 {-44.} else {-39.},y:if h.start==6 {-63.} else {0.},z:0.};
        let line=EffectModule::req_follow(m,Hash40::new("sys_attack_speedline"),Hash40::new("top"),
            &line_pos,&line_rot,size*0.62,true,0,0,0,0,0,false,false) as u32;
        if line!=0 && line!=u32::MAX {
            EffectModule::set_rgb(m,line,0.20,0.78,1.45);
            EffectModule::set_alpha(m,line,0.55);
            EffectModule::set_rate(m,line,0.86);
        }
        println!("[jab fx] {} arc {} line {}",name,id,line);
    }
}
unsafe fn stock(a:&mut L2CAgentBase,name:&str){
    type Callback = unsafe extern "C" fn(&mut L2CAgentBase);
    type Lookup = extern "C" fn(&mut L2CAgentBase,Hash40)->Option<Callback>;
    let mut addr=0usize;
    if skyline::nn::ro::LookupSymbol(&mut addr,b"smashline_get_original_acmd\0".as_ptr() as _)==0 && addr!=0 {
        let lookup:Lookup=std::mem::transmute(addr);
        if let Some(original)=lookup(a,Hash40::new(name)){original(a);}
    }
}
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
            agent.install();
        }
    }
}
replace_moves! {
    game_attacklw4,effect_attacklw4,pull_smash;
    game_attackhi4,effect_attackhi4,high_smash;
    game_specialhi,effect_specialhi,punch;
    game_specialairhi,effect_specialairhi,punch;
    game_specialhidrop,effect_specialhidrop,recovery;
    game_attack11,effect_attack11,jab1;
    game_attack12,effect_attack12,jab2;
    game_attack13,effect_attack13,jab3;
    game_attacklw3,effect_attacklw3,low;
    game_attackdash,effect_attackdash,dash;
    game_attackairn,effect_attackairn,neutral;
    game_attackairhi,effect_attackairhi,up_air;
    game_attackairlw,effect_attackairlw,down_air;
    game_landingairlw,effect_landingairlw,landing;
}
#[skyline::main(name="elephant_attacks")]
pub fn main(){
    unsafe {blocks::register();}
    unsafe {pipe::register();} flight::register();
    register(Agent::new("luigi").set_costume(vec![120]));
    register(&mut Agent::new("luigi"));
}










