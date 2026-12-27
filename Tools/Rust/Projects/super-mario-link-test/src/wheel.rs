// The appeal status owns the menu lifetime. Leaving it (including damage)
// drops the selection immediately, with no separate per-player latch.
use smash::{app::{lua_bind::*,BattleObjectModuleAccessor},lib::{L2CValue,lua_const::*},lua2cpp::{L2CAgentBase,L2CFighterCommon},phx::Hash40};
use smashline::*;

const NORMAL:u8=0;
const FIRE:u8=1;
const ICE:u8=2;
const ELEPHANT:u8=3;
const CAPE:u8=5;
const CAT:u8=6;
const FLUDD:u8=4;
const CLOUD:u8=7;
const BUBBLE:u8=8;
const METAL:u8=9;
#[derive(Clone,Copy)]
struct Outfit {owner:u32, worn:u8, swap_requested:bool, braking:bool}
const EMPTY:Outfit=Outfit{owner:u32::MAX,worn:NORMAL,swap_requested:false,braking:false};
static mut OUTFITS:[Outfit;8]=[EMPTY;8];
static mut RETURN_PICK:[Option<u8>;8]=[None;8];
static mut MENU_OPEN:[bool;8]=[false;8];
// Queue an intro only for an accepted wheel swap. A stock spawn or
// a normal taunt must never start the transformation.
static mut ARRIVING:[Option<u8>;8]=[None;8];
static mut STARTING:[Option<u8>;8]=[None;8];
static mut CHANGE_AT_HAND:[Option<u8>;8]=[None;8];
pub unsafe fn accepted(i:usize,from:i32){
    ARRIVING[i]=if from==120 {RETURN_PICK[i].take()} else {Some(ELEPHANT)};
}
unsafe fn start_power(b:*mut BattleObjectModuleAccessor,i:usize,pick:u8){
    ControlModule::clear_command(b,true);
    MotionModule::change_motion(b,Hash40::new("power_up"),0.,1.,false,0.,false,false);
    CHANGE_AT_HAND[i]=if pick==ELEPHANT {None} else {Some(pick)};
    skyline::println!("[wheel] power {} length {}",pick,MotionModule::end_frame(b));
}
const ORDER:[u8;10]=[NORMAL,FIRE,ICE,FLUDD,CAPE,CAT,CLOUD,BUBBLE,METAL,ELEPHANT];
#[derive(Clone,Copy)]
struct Cursor { pick:u8, stick:u8, held:u32 }
static mut CURSOR:[Cursor;8]=[Cursor{pick:NORMAL,stick:NORMAL,held:0};8];

// Smash maps both buttons to Jump. Use the live local owner's pad before
// interpreting the button pair, without changing the player's profile.
unsafe fn xy(b:*mut BattleObjectModuleAccessor,i:usize)->u32 {
    use skyline::hooks::{getRegionAddress,Region};
    use crate::{read,FIGHTER_MANAGER};
    if FIGHTER_MANAGER.is_null(){return 0}
    let info=FighterManager::get_fighter_information(FIGHTER_MANAGER,smash::app::FighterEntryID(i as i32));
    if info.is_null() || FighterInformation::is_operation_cpu(info){return 0}
    let base=getRegionAddress(Region::Text) as *const u8;
    let Some(port)=crate::swap_input::owner_port(b.cast(),base as usize) else{return 0};
    let inputs:*const u8=read(base,0x052c_50f0);
    if inputs.is_null() || read::<u8>(inputs,0x580+port as usize)!=0{return 0}
    let pad:i32=read(inputs,0x298+4*port as usize);
    if !(0..10).contains(&pad){return 0}
    let wrapper:*const u8=read(base,0x0533_9860+8*pad as usize);
    if wrapper.is_null(){return 0}
    let raw:*const u8=read(wrapper,0x10);
    if raw.is_null() || read::<u8>(raw,0xb8)==0 || read::<u8>(raw,0xbb)==0 ||
        !crate::swap_input::supported_device(read(raw,0x9c),read(raw,0xa0)){return 0}
    read::<u32>(raw,8)&0x90
}
unsafe fn initialize(b:*mut BattleObjectModuleAccessor,i:usize){
    let stick=choice(b);
    CURSOR[i]=Cursor{pick:stick,stick,held:xy(b,i)};
}
unsafe fn navigate(b:*mut BattleObjectModuleAccessor,i:usize)->u8{
    let mut c=CURSOR[i];
    let old=c.pick;
    let stick=choice(b);
    let held=xy(b,i);
    let pressed=held & !c.held;
    if pressed==16 || pressed==128 {
        let idx=ORDER.iter().position(|&v|v==old).unwrap_or(0);
        c.pick=ORDER[(idx+if pressed==16{1}else{9})%10];
    }else if stick!=c.stick{
        c.pick=stick;
    }
    c.stick=stick;c.held=held;CURSOR[i]=c;
    if c.pick!=old {
        SoundModule::play_se(b,Hash40::new("se_common_cursor"),true,false,false,false,smash::app::enSEType(0));
        skyline::println!("[wheel] select {} key {}",c.pick,pressed);
    }
    c.pick
}
unsafe fn choice(b:*mut BattleObjectModuleAccessor)->u8 {
    let x=ControlModule::get_stick_x(b);
    let y=ControlModule::get_stick_y(b);
    if x*x+y*y<0.25 {return NORMAL;}
    // Straight down is the Cat/Cloud boundary. Give digital down to Cat.
    if x==0.0 && y<0.0 {return CAT;}
    let sector=((x.atan2(y)*9.0/std::f32::consts::TAU).round() as i32).rem_euclid(9);
    [FIRE,ICE,FLUDD,CAPE,CAT,CLOUD,BUBBLE,METAL,ELEPHANT][sector as usize]
}
unsafe fn show(b:*mut BattleObjectModuleAccessor,name:&str,on:bool){
    ModelModule::set_mesh_visibility(b,Hash40::new(name),on);
}
pub unsafe fn dress(b:*mut BattleObjectModuleAccessor,i:usize,color:i32)->bool {
    let status=StatusModule::status_kind(b);
    let elephant=color==120;
    let ground=StatusModule::situation_kind(b)==*SITUATION_KIND_GROUND;
    if status==*FIGHTER_STATUS_KIND_ENTRY || status==*FIGHTER_STATUS_KIND_DEAD || status==*FIGHTER_STATUS_KIND_REBIRTH {
        ARRIVING[i]=None;STARTING[i]=None;RETURN_PICK[i]=None;CHANGE_AT_HAND[i]=None;
    }
    if let Some(pick)=ARRIVING[i] {
        if elephant==(pick==ELEPHANT) {
            ARRIVING[i]=None;
            MENU_OPEN[i]=false;
            if ground && status==*FIGHTER_STATUS_KIND_WAIT && pick!=NORMAL {
                STARTING[i]=Some(pick);
                ControlModule::clear_command(b,true);
                StatusModule::change_status_request_from_script(b,*FIGHTER_STATUS_KIND_APPEAL,true);
            }
            if !elephant { OUTFITS[i].worn=NORMAL; }
            skyline::println!("[wheel] arrival {} status {} ground {}",pick,status,ground);
        }
    } else if let Some(pick)=STARTING[i].take() {
        if ground && status==*FIGHTER_STATUS_KIND_APPEAL && elephant==(pick==ELEPHANT) {
            start_power(b,i,pick);
        }
    }
    let power=ground && status==*FIGHTER_STATUS_KIND_APPEAL && MotionModule::motion_kind(b)==Hash40::new("power_up").hash;
    if power {
        let frame=MotionModule::frame(b);
        if frame>=11. {
            if let Some(pick)=CHANGE_AT_HAND[i].take() {
                OUTFITS[i].worn=pick;
                skyline::println!("[wheel] hand {} outfit {}",frame,pick);
            }
        }
        if frame>=MotionModule::end_frame(b)-5. {CancelModule::enable_cancel(b);}
    } else { CHANGE_AT_HAND[i]=None; }
    if elephant {
        show(b,"powerhead",power && MotionModule::frame(b)<23.);
        if power || STARTING[i].is_some() {dial(b,None);return false;}
        let appeal=status==*FIGHTER_STATUS_KIND_APPEAL && StatusModule::situation_kind(b)==*SITUATION_KIND_GROUND;
        if !appeal {
            MENU_OPEN[i]=false;
            dial(b,None);
            return false;
        }
        let motion=MotionModule::motion_kind(b);
        if !MENU_OPEN[i] && (motion==Hash40::new("appeal_lw_r").hash || motion==Hash40::new("appeal_lw_l").hash
            || ControlModule::check_button_on(b,*CONTROL_PAD_BUTTON_APPEAL_LW)) {
            MENU_OPEN[i]=true;initialize(b,i);
            MotionModule::change_motion(b,Hash40::new("wait"),0.,1.,false,5.,false,false);
            skyline::println!("[wheel] elephant wait {}",MotionModule::end_frame(b));
        }
        if !MENU_OPEN[i] {return false;}
        let pick=navigate(b,i);
        let cancel=ControlModule::check_button_trigger(b,*CONTROL_PAD_BUTTON_SPECIAL);
        if cancel || ControlModule::check_button_trigger(b,*CONTROL_PAD_BUTTON_ATTACK) {
            MENU_OPEN[i]=false;
            dial(b,None);
            ControlModule::clear_command(b,true);
            if !cancel && (pick<=ICE || pick==FLUDD || pick==CAPE || pick==CAT || pick==CLOUD || pick==BUBBLE || pick==METAL) {
                RETURN_PICK[i]=Some(pick);
                skyline::println!("[wheel] elephant to {}",pick);
                return true;
            }
            StatusModule::change_status_request_from_script(b,*FIGHTER_STATUS_KIND_WAIT,false);
            return false;
        }
        dial(b,Some(pick));
        if MotionModule::frame(b)>=MotionModule::end_frame(b)-2. {MotionModule::set_frame(b,0.,true);}
        return false;
    }
    let owner=(*b).battle_object_id;
    let mut o=OUTFITS[i];
    if owner!=o.owner || status==*FIGHTER_STATUS_KIND_ENTRY || status==*FIGHTER_STATUS_KIND_DEAD || status==*FIGHTER_STATUS_KIND_REBIRTH{
        o=Outfit{owner,..EMPTY};crate::cappy::jet::reset(i);
    }
    let active=status==*FIGHTER_STATUS_KIND_APPEAL
        && MotionModule::motion_kind(b)==Hash40::new("appeal_lw_r").hash
        && StatusModule::situation_kind(b)==*SITUATION_KIND_GROUND;
    // Stick movement affects the dial only. Consume a confirmed swap once.
    let transform=o.swap_requested && status==*FIGHTER_STATUS_KIND_APPEAL
        && StatusModule::situation_kind(b)==*SITUATION_KIND_GROUND;
    let just_braked=o.braking;
    o.braking=o.worn==CAT && (status==*FIGHTER_STATUS_KIND_RUN_BRAKE || status==*FIGHTER_STATUS_KIND_WALK || status==*FIGHTER_STATUS_KIND_TURN);
    o.swap_requested=false;
    OUTFITS[i]=o;
    let view=o.worn;
    cape_lift(b,i,status,view==CAPE);
    dial(b,if active {Some(CURSOR[i].pick)} else {None});
    let original=match color {46=>"gamemodel",47=>"c07body",_=>"c00body"};
    chrome(b,i,view==METAL);
    show(b,original,view==NORMAL || view==FLUDD || view==CAPE || view==METAL);
    show(b,"wheel_cape",view==CAPE && !LIFT[i].active && status!=*FIGHTER_STATUS_KIND_SPECIAL_S);
    // One visible cloth sample per game tick. Preserve phase through stick changes.
    const WAVES:[&str;20]=["wheel_wave00","wheel_wave01","wheel_wave02","wheel_wave03","wheel_wave04","wheel_wave05","wheel_wave06","wheel_wave07","wheel_wave08","wheel_wave09","wheel_wave10","wheel_wave11","wheel_wave12","wheel_wave13","wheel_wave14","wheel_wave15","wheel_wave16","wheel_wave17","wheel_wave18","wheel_wave19"];
    let waving=view==CAPE && LIFT[i].active;
    let sample=(LIFT[i].phase as usize+19)%20;
    for (index,name) in WAVES.iter().enumerate() {
        show(b,name,waving && index==sample);
    }
    show(b,"wheel_fludd",view==FLUDD && !crate::cappy::jet::pumping(i));
    crate::cappy::trio::cloud::dress(b,i,view==CLOUD);
    show(b,"wheel_cloud",view==CLOUD);
    show(b,"wheel_cloudhat",view==CLOUD);
    show(b,"wheel_cat",view==CAT);
    // One size visible at a time. All sizes use the same independent claw joints.
    let action=MotionModule::motion_kind(b);
    let scratch=action==Hash40::new("cat_scratch").hash || action==Hash40::new("cat_scratchair").hash;
    let t=MotionModule::frame(b);
    let extent=if view==CAT && scratch { ((t-17.).min(58.-t)).clamp(0.,8.) as usize } else {0};
    for (j,name) in ["catnail1","catnail2","catnail3","catnail4","catnail5","catnail6","catnail7","catnail8"].iter().enumerate(){
        show(b,name,extent==j+1);
    }
    // Hide the former mesh swipes, including during costume changes.
    for cut in ["catcut0","catcut1","catcut2","catcut3","catcut4","catcut5","catcut6"] {
        show(b,cut,false);
    }
    if view==CAT && StatusModule::situation_kind(b)==*SITUATION_KIND_GROUND {
        let motion=MotionModule::motion_kind(b);
        for (original,cat,blend) in [("turn","cat_turn",3.0),("turn_run","cat_turn_run",3.0),("dash","cat_dash",3.0),("turn_dash","cat_turn_dash",3.0),("run","cat_run",3.0),("run_brake_l","cat_brake_l",4.0),("run_brake_r","cat_brake_r",4.0)] {
            if motion==Hash40::new(original).hash {
                MotionModule::change_motion_inherit_frame(b,Hash40::new(cat),-1.0,MotionModule::rate(b),blend,false,false);
                break;
            }
        }
    }
    if status==*FIGHTER_STATUS_KIND_WAIT && StatusModule::situation_kind(b)==*SITUATION_KIND_GROUND {
        let motion=MotionModule::motion_kind(b);
        let cat_wait=Hash40::new("cat_wait");
        let sit=Hash40::new("cat_sit");
        if view==CAT && motion==sit.hash {
            // Switch before Wait can start another variation. Both poses match here.
            if MotionModule::frame(b)>=MotionModule::end_frame(b)-1.0 {
                MotionModule::change_motion(b,cat_wait,0.,1.,false,0.,false,false);
            }
        } else if view==CAT && ["wait","wait_2","wait_3"].iter().any(|name| motion==Hash40::new(name).hash) {
            // Stay down after a walk or pivot. The run brake already ends seated.
            let prev=StatusModule::prev_status_kind(b,0);
            let was_low=prev==*FIGHTER_STATUS_KIND_SPECIAL_N || prev==*FIGHTER_STATUS_KIND_WALK || prev==*FIGHTER_STATUS_KIND_TURN;
            if was_low || just_braked || prev==*FIGHTER_STATUS_KIND_RUN_BRAKE {
                MotionModule::change_motion(b,cat_wait,0.,1.,false,if was_low {6.} else {0.},false,false);
            } else {
                MotionModule::change_motion(b,sit,0.,1.,false,3.,false,false);
            }
        } else if view!=CAT && (motion==cat_wait.hash || motion==sit.hash) {
            MotionModule::change_motion(b,Hash40::new("wait"),0.,1.,false,9.,false,false);
        }
    }
    if view==CAT {
        show(b,"mario_nohat",false);
        show(b,"mario_hair",true);
    }
    show(b,"wheel_bubble",view==BUBBLE);
    show(b,"wheel_bubblehat",view==BUBBLE && !super::cappy::hat_away(b));
    show(b,"wheel_fire",view==FIRE);
    show(b,"wheel_ice",view==ICE);
    show(b,"wheel_firehat",view==FIRE);
    show(b,"wheel_icehat",view==ICE);
    show(b,"mario_hathead",(view==NORMAL || view==FLUDD || view==CAPE || view==METAL) && !super::cappy::hat_away(b));
    transform
}
unsafe fn dial(b:*mut BattleObjectModuleAccessor,selection:Option<u8>){
    for (idx,name) in ["picknormal","pickfire","pickice","pickelephant","pickfludd","pickcape","pickcat","pickcloud","pickbubble","pickmetal"].iter().enumerate() {
        show(b,name,selection==Some(idx as u8));
    }
}
unsafe extern "C" fn open(f:&mut L2CFighterCommon)->L2CValue {
    let b=f.module_accessor;
    if !(40..=47).contains(&WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_COLOR))
        || !ControlModule::check_button_on(b,*CONTROL_PAD_BUTTON_APPEAL_LW)
        || super::cappy::consume_swap(b,false) {
        return original_status(Main,f,*FIGHTER_STATUS_KIND_APPEAL)(f);
    }
    MotionModule::change_motion(b,Hash40::new("appeal_lw_r"),0.,1.,false,5.,false,false);
    let i=WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_ENTRY_ID) as usize;
    if i<8 {initialize(b,i);}
    skyline::println!("[wheel] open length {}",MotionModule::end_frame(b));
    f.sub_shift_status_main(L2CValue::Ptr(hold as *const () as _))
}

unsafe extern "C" fn close(f:&mut L2CFighterCommon)->L2CValue {
    let b=f.module_accessor;
    ControlModule::clear_command(b,true);
    if StatusModule::situation_kind(b)!=*SITUATION_KIND_GROUND {
        f.change_status(FIGHTER_STATUS_KIND_FALL.into(),false.into());return 1.into()
    }
    let power=MotionModule::motion_kind(b)==Hash40::new("power_up").hash;
    if power && MotionModule::frame(b)>=MotionModule::end_frame(b)-5. &&
        f.sub_wait_ground_check_common(false.into()).get_bool() { return 1.into(); }
    if (power && MotionModule::is_end(b)) || (!power && MotionModule::frame(b)>=8.) {
        f.change_status(FIGHTER_STATUS_KIND_WAIT.into(),true.into());return 1.into()
    }
    0.into()
}
unsafe extern "C" fn hold(f:&mut L2CFighterCommon)->L2CValue {
    let b=f.module_accessor;
    if StatusModule::situation_kind(b)!=*SITUATION_KIND_GROUND {
        f.change_status(FIGHTER_STATUS_KIND_FALL.into(),false.into());return 1.into()
    }
    let i=WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_ENTRY_ID) as usize;
    if i>=8{return 0.into();}
    let pick=navigate(b,i);
    let cancel=ControlModule::check_button_trigger(b,*CONTROL_PAD_BUTTON_SPECIAL);
    if cancel || ControlModule::check_button_trigger(b,*CONTROL_PAD_BUTTON_ATTACK){
        dial(b,None);
        if !cancel && (pick<=ICE || pick==FLUDD || pick==CAPE || pick==CAT || pick==CLOUD || pick==BUBBLE || pick==METAL) && pick!=OUTFITS[i].worn {
            start_power(b,i,pick);
            return f.sub_shift_status_main(L2CValue::Ptr(close as *const () as _));
        }
        OUTFITS[i].swap_requested=!cancel && pick==ELEPHANT;
        skyline::println!("[wheel] outfit {} cancel {}",OUTFITS[i].worn,cancel);
        ControlModule::clear_command(b,true);

        MotionModule::change_motion(b,Hash40::new("wait"),0.,1.,false,7.,false,false);
        return f.sub_shift_status_main(L2CValue::Ptr(close as *const () as _));
    }
    if MotionModule::is_end(b) {
        MotionModule::set_frame(b,12.,true);
        skyline::println!("[wheel] loop");
    }
    0.into()
}
unsafe extern "C" fn quiet(_: &mut L2CAgentBase){}

// Feed both layers of the stock walk blend before it chooses the stride.
unsafe fn cat_walking(f:&mut L2CFighterCommon)->bool {
    let b=f.module_accessor;
    let i=WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_ENTRY_ID) as usize;
    i<8 && (40..=47).contains(&WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_COLOR))
        && OUTFITS[i].owner==(*b).battle_object_id && OUTFITS[i].worn==CAT
}
unsafe extern "C" fn walk_init(f:&mut L2CFighterCommon)->L2CValue {
    if !cat_walking(f) {return original_status(Init,f,*FIGHTER_STATUS_KIND_WALK)(f);}
    f.sub_walk_uniq_process_init_common(L2CValue::Hash40s("cat_walk_fast"), L2CValue::Hash40s("cat_walk_middle"), L2CValue::Hash40s("cat_walk_slow"), false.into());
    0.into()
}
unsafe extern "C" fn walk_exec(f:&mut L2CFighterCommon)->L2CValue {
    if !cat_walking(f) {return original_status(Exec,f,*FIGHTER_STATUS_KIND_WALK)(f);}
    f.sub_walk_uniq_process_main_common(L2CValue::Hash40s("cat_walk_fast"), L2CValue::Hash40s("cat_walk_middle"), L2CValue::Hash40s("cat_walk_slow"), L2CValue::Void());
    0.into()
}
pub fn install(){
    let mut a=Agent::new("mario");
    a.set_costume((40..48).collect());
    for name in ["appeallwr","appeallwl"]{
        a.game_acmd(&*format!("game_{}",name),quiet,Priority::High)
         .effect_acmd(&*format!("effect_{}",name),quiet,Priority::High)
         .sound_acmd(&*format!("sound_{}",name),quiet,Priority::High)
         .expression_acmd(&*format!("expression_{}",name),quiet,Priority::High);
    }
    a.status(Init,*FIGHTER_STATUS_KIND_WALK,walk_init)
     .status(Exec,*FIGHTER_STATUS_KIND_WALK,walk_exec)
     .status(Main,*FIGHTER_STATUS_KIND_APPEAL,open).install();
}

// Native Metal Box draw transition only, on the original Mario meshes.
static mut DRAW_OWNER:[Option<u32>;8]=[None;8];
unsafe fn chrome(b:*mut BattleObjectModuleAccessor,i:usize,on:bool) {
    let id=(*b).battle_object_id;
    let previous=DRAW_OWNER[i]==Some(id);
    let item=WorkModule::is_flag(b,*FIGHTER_INSTANCE_WORK_ID_FLAG_METAL);
    // The real item owns the finish until it expires. Reapply the outfit afterward.
    if item || !on && !previous { DRAW_OWNER[i]=None; return; }
    if previous==on {return;}
    // SSBU 13.0.5 ModelModule. Confirm the exact renderer method before dispatch.
    let model=*((b as *const u8).add(0x78) as *const usize);
    if model==0 {return;}
    let vt=*(model as *const usize);
    if vt==0 {return;}
    let addr=*((vt+0x268) as *const usize);
    let text=skyline::hooks::getRegionAddress(skyline::hooks::Region::Text) as usize;
    if addr!=text+0x490b60 {return;}
    let toggle:unsafe extern "C" fn(usize,u32,i32)=std::mem::transmute(addr);
    // Immediate swap at hand raise. The item itself uses a gradual reveal.
    toggle(model,on as u32,0);
    DRAW_OWNER[i]=if on {Some(id)} else {None};
}
#[derive(Clone,Copy)]
struct Lift {owner:u32, active:bool, aerial:bool, dir:i32, phase:f32}
const LIFT_EMPTY:Lift=Lift{owner:u32::MAX,active:false,aerial:false,dir:0,phase:0.};
static mut LIFT:[Lift;8]=[LIFT_EMPTY;8];
unsafe fn cape_lift(b:*mut BattleObjectModuleAccessor,i:usize,status:i32,cape:bool){
    let state=&mut LIFT[i];
    let owner=(*b).battle_object_id;
    if state.owner!=owner {*state=Lift{owner,..LIFT_EMPTY};}
    if !cape && !state.active {return;}
    let aerial=status==*FIGHTER_STATUS_KIND_FALL_AERIAL || status==*FIGHTER_STATUS_KIND_JUMP_AERIAL;
    let falling=StatusModule::situation_kind(b)==*SITUATION_KIND_AIR
        && (aerial || status==*FIGHTER_STATUS_KIND_FALL || status==*FIGHTER_STATUS_KIND_JUMP);
    let vy=KineticModule::get_sum_speed_y(b,*KINETIC_ENERGY_RESERVE_ATTRIBUTE_MAIN);
    let held=cape && falling && vy<=0.0 && ControlModule::check_button_on(b,*CONTROL_PAD_BUTTON_JUMP)
        && !WorkModule::is_flag(b,*FIGHTER_STATUS_WORK_ID_FLAG_RESERVE_DIVE);
    if StopModule::is_stop(b) || (!held && !state.active){return;}
    let x=ControlModule::get_stick_x(b)*PostureModule::lr(b);
    let dir=if x>0.35 {1} else if x< -0.35 {-1} else if x.abs()<0.2 || !state.active {0} else {state.dir};
    let idx=((if aerial {3} else {0})+dir+1) as usize;
    let standard=["fall_b","fall","fall_f","fall_aerial_b","fall_aerial","fall_aerial_f"];
    let clips=["cape_fall_b","cape_fall","cape_fall_f","cape_fall_aerial_b","cape_fall_aerial","cape_fall_aerial_f"];
    let current=MotionModule::motion_kind(b);

    if held {
        let g=KineticModule::get_energy(b,*FIGHTER_KINETIC_ENERGY_ID_GRAVITY) as *mut smash::app::FighterKineticEnergyGravity;
        if !g.is_null() && vy < -0.52 {FighterKineticEnergyGravity::set_speed(g,-0.52);}
        if !state.active || state.aerial!=aerial {state.phase=0.;}
        let key=Hash40::new(clips[idx]);
        if current!=key.hash {
            MotionModule::change_motion(b,key,state.phase,1.,false,if state.active {15.} else {18.},false,false);
            skyline::println!("[flutter] {} at {} y {}",clips[idx],state.phase,PostureModule::pos_y(b));
        }
        state.phase=(state.phase+1.)%60.;
        state.aerial=aerial;
        state.dir=dir;
    } else {
        if falling && clips.iter().any(|k|Hash40::new(k).hash==current) {
            MotionModule::change_motion(b,Hash40::new(standard[idx]),0.,1.,false,12.,false,false);
        }
        skyline::println!("[flutter] exit status {} y {}",status,PostureModule::pos_y(b));
    }
    state.active=held;
}





pub(crate) unsafe fn equipped(b:*mut BattleObjectModuleAccessor,i:usize)->bool{OUTFITS[i].owner==(*b).battle_object_id && OUTFITS[i].worn==FLUDD}
pub(crate) unsafe fn trio(b:*mut BattleObjectModuleAccessor,i:usize)->Option<u8>{let o=OUTFITS[i];if o.owner==(*b).battle_object_id && [FIRE,ICE,METAL,BUBBLE,CAT,CLOUD].contains(&o.worn){Some(o.worn)}else{None}}
