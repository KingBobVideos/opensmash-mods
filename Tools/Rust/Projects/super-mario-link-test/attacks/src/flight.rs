use super::*;
use crate::flight_steps::{Step,recovery_step};
use smash::lua2cpp::L2CFighterCommon as Fighter;
use smash::phx::Vector2f;
use smashline::{Main, Init, Exec, End, original_status};
type B = *mut app::BattleObjectModuleAccessor;
unsafe fn ours(b:B)->bool {WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_COLOR)==120}
unsafe fn grounded(b:B)->bool{ StatusModule::situation_kind(b)==*SITUATION_KIND_GROUND }
unsafe fn transition(f:&mut Fighter,kind:i32)->L2CValue{
    f.change_status(kind.into(),false.into()); 1.into()
}
unsafe fn motion(b:B,name:&str){
    MotionModule::change_motion(b,Hash40::new(name),0.,1.,false,0.,false,false);
}
unsafe fn gravity(b:B,velocity:f32,accel:f32,terminal:f32){
    let g=KineticModule::get_energy(b,*FIGHTER_KINETIC_ENERGY_ID_GRAVITY) as *mut app::FighterKineticEnergyGravity;
    if g.is_null(){return;}
    KineticModule::enable_energy(b,*FIGHTER_KINETIC_ENERGY_ID_GRAVITY);
    FighterKineticEnergyGravity::set_limit_speed(g,terminal);
    FighterKineticEnergyGravity::set_stable_speed(g,terminal);
    FighterKineticEnergyGravity::set_accel(g,-accel);
    FighterKineticEnergyGravity::set_speed(g,velocity);
}
pub(crate) unsafe fn launch(b:B,vy:f32,accel:f32){
    StatusModule::set_situation_kind(b,app::SituationKind(*SITUATION_KIND_AIR),true);
    GroundModule::correct(b,app::GroundCorrectKind(*GROUND_CORRECT_KIND_AIR));
    GroundModule::set_cliff_check(b,app::GroundCliffCheckKind(*GROUND_CLIFF_CHECK_KIND_ALWAYS_BOTH_SIDES));
    KineticModule::change_kinetic(b,*FIGHTER_KINETIC_TYPE_FALL);
    gravity(b,vy,accel,vy+0.4);
}
unsafe extern "C" fn smash(f:&mut Fighter)->L2CValue {
    if !ours(f.module_accessor){return original_status(Main,f,*FIGHTER_STATUS_KIND_ATTACK_HI4)(f);}
    // Stock startup and hold retain their own charge multiplier and restart frame.
    f.status_AttackHi4();
    f.sub_shift_status_main(L2CValue::Ptr(smash_tick as *const () as _))
}
unsafe extern "C" fn smash_tick(f:&mut Fighter)->L2CValue{
    let b=f.module_accessor;
    let t=MotionModule::frame(b);
    if t<9.0 && !grounded(b){return transition(f,*FIGHTER_STATUS_KIND_FALL);}
    if t>=9.0 && KineticModule::get_kinetic_type(b)!=*FIGHTER_KINETIC_TYPE_FALL {
        if t<11.0 {launch(b,2.52,0.121);}
    }
    if t>11.0 && grounded(b){return transition(f,*FIGHTER_STATUS_KIND_LANDING);}
    if t>16.0 && f.sub_transition_group_check_air_cliff().get_bool(){return 1.into();}
    if MotionModule::is_end(b) || t>=49.0{return transition(f,*FIGHTER_STATUS_KIND_FALL);}
    0.into()
}
unsafe extern "C" fn special(f:&mut Fighter)->L2CValue{
    let b=f.module_accessor;
    if !ours(b){return original_status(Main,f,*FIGHTER_STATUS_KIND_SPECIAL_HI)(f);}
    let ground=grounded(b);
    if ground {
        GroundModule::correct(b,app::GroundCorrectKind(*GROUND_CORRECT_KIND_GROUND_CLIFF_STOP));
        KineticModule::change_kinetic(b,*FIGHTER_KINETIC_TYPE_GROUND_STOP);
    } else {
        KineticModule::change_kinetic(b,*FIGHTER_KINETIC_TYPE_AIR_STOP);
        gravity(b,0.,0.03,0.4);
    }
    motion(b,if ground{"special_hi"}else{"special_air_hi"});
    f.sub_shift_status_main(L2CValue::Ptr(special_tick as *const () as _))
}
unsafe extern "C" fn special_tick(f:&mut Fighter)->L2CValue {
    let b=f.module_accessor;
    let t=MotionModule::frame(b);
    let closing=MotionModule::motion_kind(b)==Hash40::new("special_hi_drop").hash;
    if (closing || t>=7.) && f.sub_transition_group_check_air_cliff().get_bool(){return 1.into();}
    // Allow the fist pose to continue until vertical travel actually tops out.
    let mut t=t;
    if !closing && !grounded(b) && (19.0..28.0).contains(&t) {
        let vy=KineticModule::get_sum_speed_y(b,*KINETIC_ENERGY_RESERVE_ATTRIBUTE_MAIN);
        if vy<=0.08 {
            MotionModule::set_rate(b,1.);
            MotionModule::set_frame(b,28.,true);
            t=28.;
        } else if t>=27. {
            MotionModule::set_rate(b,0.);
        }
    }
    let ground = grounded(b);
    if crate::flight_steps::can_glide_cancel(t, closing, ground) {
        // Native checks handle directional attacks and spent air dodges.
        WorkModule::enable_transition_term_group(b, *FIGHTER_STATUS_TRANSITION_GROUP_CHK_AIR_ESCAPE);
        WorkModule::enable_transition_term_group(b, *FIGHTER_STATUS_TRANSITION_GROUP_CHK_AIR_ATTACK);
        if f.sub_transition_group_check_air_escape().get_bool()
            || f.sub_transition_group_check_air_attack().get_bool() {
            return 1.into();
        }
    }
    let step=recovery_step(t,closing,ground,KineticModule::get_kinetic_type(b)==*FIGHTER_KINETIC_TYPE_FALL,
        ControlModule::get_stick_y(b)< -0.65,MotionModule::is_end(b));
    match step{
        Step::Launch=>launch(b,3.54,0.154),
        Step::Land=>{
            WorkModule::set_float(b,18.,*FIGHTER_INSTANCE_WORK_ID_FLOAT_LANDING_FRAME);
            return transition(f,*FIGHTER_STATUS_KIND_LANDING_FALL_SPECIAL);
        }
        Step::Fall=>return transition(f,*FIGHTER_STATUS_KIND_FALL),
        Step::Close=>{
            MotionModule::change_motion(b,Hash40::new("special_hi_drop"),0.,1.,false,3.,false,false);
            KineticModule::change_kinetic(b,*FIGHTER_KINETIC_TYPE_FALL);
            gravity(b,-0.3,0.09,2.2);
        }
        Step::Glide=>{
            gravity(b,-0.18,0.025,0.36);
            let ctrl=KineticModule::get_energy(b,*FIGHTER_KINETIC_ENERGY_ID_CONTROL) as *mut app::FighterKineticEnergyController;
            if !ctrl.is_null(){
                let speed=Vector2f{x:2.0,y:0.};
                KineticEnergyNormal::set_stable_speed(ctrl as _,&speed);
                KineticEnergyNormal::set_limit_speed(ctrl as _,&speed);
                FighterKineticEnergyController::set_accel_x_mul(ctrl,0.138);
                FighterKineticEnergyController::set_accel_x_add(ctrl,0.026);
            }
        }
        Step::Continue=>{}
    }
    0.into()
}
// Luigi may have no callback for a given optional line.
unsafe fn optional_original(f:&mut Fighter,line:smashline::StatusLine)->L2CValue{
    type Query=extern "C" fn(*mut Fighter,smashline::StatusLine,i32)->Option<std::ptr::NonNull<()>>;
    type Fn=unsafe extern "C" fn(&mut Fighter)->L2CValue;
    let mut ptr=0usize;
    if skyline::nn::ro::LookupSymbol(&mut ptr,b"smashline_get_original_status\0".as_ptr() as _)==0 && ptr!=0{
        let get:Query=std::mem::transmute(ptr);
        if let Some(original)=get(f,line,*FIGHTER_STATUS_KIND_SPECIAL_HI){
            let cb:Fn=std::mem::transmute(original.as_ptr());
            return cb(f);
        }
    }
    0.into()
}
macro_rules! skip_stock {
    ($func:ident,$line:ident) => {
        unsafe extern "C" fn $func(f:&mut Fighter)->L2CValue {
            if !ours(f.module_accessor){return optional_original(f,smashline::StatusLine::$line);}
            0.into()
        }
    }
}
skip_stock!(init,Init);
skip_stock!(exec,Exec);
skip_stock!(end,End);
pub fn register(){
    Agent::new("luigi").on_line(Main,crawl).install();
    for specific in [true,false]{
        let k=*FIGHTER_STATUS_KIND_SPECIAL_HI;
        let mut agent=Agent::new("luigi");
        if specific{ agent.set_costume(vec![120]); }
        agent
            .status(Main,*FIGHTER_STATUS_KIND_ATTACK_HI4,smash)
            .status(Init,k,init).status(Main,k,special).status(Exec,k,exec).status(End,k,end)
            .install();
    }
}



// The native crawl controller recalculates playback from the desired speed
// and clip travel every tick. Limit it only while the elephant is crawling.
unsafe extern "C" fn crawl(f:&mut Fighter){
    let b=f.module_accessor;
    let motion=MotionModule::motion_kind(b);
    if (motion==Hash40::new("squat_f").hash || motion==Hash40::new("squat_b").hash) && ours(b) {
        let kinetic=KineticModule::get_energy(b,*FIGHTER_KINETIC_ENERGY_ID_MOTION) as *mut app::FighterKineticEnergyMotion;
        if !kinetic.is_null(){ FighterKineticEnergyMotion::set_speed_mul(kinetic,0.8); }
    }
}


