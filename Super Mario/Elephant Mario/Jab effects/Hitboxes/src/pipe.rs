use super::*;
use smash::lua2cpp::{L2CFighterCommon as Fighter,L2CWeaponCommon as Weapon};
use smash::phx::{Vector2f,Vector3f};
use smashline::{Main,Init,Exec,End,StatusLine};
type B=*mut app::BattleObjectModuleAccessor;
const NONE:u32=u32::MAX;
const HEIGHT:f32=20.7926;
const SHAFT:f32=16.99034;
const R:f32=7.06;
const DIST:f32=15.0;
const GROW:i32=18;
const HOLD:i32=240; // idle frames after growth or last contact
const MAX_AGE:i32=380;
const STEP:f32=0.46;
const SHRINK:i32=16;
#[derive(Clone,Copy)]
struct Pipe{owner:u32,id:u32,x:f32,y:f32,dir:f32,age:i32,request:i32,pushing:bool,release:i32,riders:[u32;8],offsets:[f32;8]}
const EMPTY:Pipe=Pipe{owner:NONE,id:NONE,x:0.,y:0.,dir:1.,age:0,request:-10,pushing:false,release:-1,riders:[NONE;8],offsets:[0.;8]};
static mut PIPES:[Pipe;8]=[EMPTY;8];

unsafe fn original<T>(f:&mut T,line:StatusLine,k:i32)->L2CValue{
    type Query=extern "C" fn(*mut (),StatusLine,i32)->Option<std::ptr::NonNull<()>>;
    let mut ptr=0usize;
    if skyline::nn::ro::LookupSymbol(&mut ptr,b"smashline_get_original_status\0".as_ptr() as _)==0 && ptr!=0{
        let get:Query=std::mem::transmute(ptr);
        if let Some(o)=get(f as *mut T as _,line,k){
            let cb:unsafe extern "C" fn(&mut T)->L2CValue=std::mem::transmute(o.as_ptr());
            return cb(f);
        }
    }
    0.into()
}
unsafe fn ours(b:B)->bool{WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_COLOR)==120}
unsafe fn entry(b:B)->usize{WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_ENTRY_ID) as usize}
unsafe fn finish(f:&mut Fighter)->L2CValue{
    let ground=StatusModule::situation_kind(f.module_accessor)==*SITUATION_KIND_GROUND;
    ControlModule::clear_command(f.module_accessor,true);
    f.change_status((if ground{*FIGHTER_STATUS_KIND_WAIT}else{*FIGHTER_STATUS_KIND_FALL}).into(),false.into());1.into()
}
unsafe fn supported(b:B,x:f32,y:f32)->bool{
    [-R,0.,R].iter().all(|dx|GroundModule::ray_check(b,&Vector2f{x:x+dx,y:y+0.4},&Vector2f{x:0.,y:-0.8},true)!=0)
}
unsafe extern "C" fn cancel(f:&mut Fighter)->L2CValue{
    if MotionModule::frame(f.module_accessor)<4. {return 0.into();}
    finish(f)
}
unsafe fn defer(f:&mut Fighter)->L2CValue{
    let b=f.module_accessor;
    let air=StatusModule::situation_kind(b)!=*SITUATION_KIND_GROUND;
    if air{KineticModule::change_kinetic(b,*FIGHTER_KINETIC_TYPE_FALL);}
    MotionModule::change_motion(b,Hash40::new(if air{"fall"}else{"wait"}),0.,1.,false,0.,false,false);
    ControlModule::clear_command(b,true);
    f.sub_shift_status_main(L2CValue::Ptr(cancel as *const () as _))}
unsafe extern "C" fn start(f:&mut Fighter)->L2CValue{
    let b=f.module_accessor;
    if !ours(b){return original(f,StatusLine::Main,*FIGHTER_STATUS_KIND_SPECIAL_LW);}
    let i=entry(b);
    // A contact request reuses the grounded motion controller, without spawning an article.
    if i<8 && PIPES[i].owner==(*b).battle_object_id && PIPES[i].age-PIPES[i].request<=2
        && PIPES[i].id!=NONE && app::sv_battle_object::is_active(PIPES[i].id) && pressing(b,&PIPES[i]) {
        let s=&mut PIPES[i];
        s.request=-10;
        s.pushing=true;
        KineticModule::change_kinetic(b,*FIGHTER_KINETIC_TYPE_GROUND_STOP);
        KineticModule::clear_speed_all(b);
        GroundModule::correct(b,app::GroundCorrectKind(*GROUND_CORRECT_KIND_GROUND_CLIFF_STOP));
        MotionModule::change_motion(b,Hash40::new("pipe_start"),5.,1.,false,4.,false,false);
        println!("[pipe] contact age {} dir {} x {}",s.age,s.dir,s.x);
        return f.sub_shift_status_main(L2CValue::Ptr(push as *const () as _))
    }
    if i>=8 || StatusModule::situation_kind(b)!=*SITUATION_KIND_GROUND || (PIPES[i].id!=NONE && app::sv_battle_object::is_active(PIPES[i].id)){
        println!("[pipe] unavailable");
        return defer(f);
    }
    let dir=PostureModule::lr(b);
    let x=PostureModule::pos_x(b)+dir*DIST;
    let y=PostureModule::pos_y(b);
    println!("[pipe] start {} {} {}",x,y,dir);
    if !supported(b,x,y){println!("[pipe] no floor");return defer(f);}
    println!("[pipe] supported");
    GroundModule::correct(b,app::GroundCorrectKind(*GROUND_CORRECT_KIND_GROUND_CLIFF_STOP));
    KineticModule::change_kinetic(b,*FIGHTER_KINETIC_TYPE_GROUND_STOP);
    KineticModule::clear_speed_all(b);
    MotionModule::change_motion(b,Hash40::new("pipe_start"),0.,1.,false,2.,false,false);
    PIPES[i]=Pipe{owner:(*b).battle_object_id,x,y,dir,..EMPTY};
    println!("[pipe] generating");
    ArticleModule::generate_article(b,*FIGHTER_LUIGI_GENERATE_ARTICLE_FIREBALL,false,-1);
    if PIPES[i].id==NONE{PIPES[i]=EMPTY;return defer(f);}
    f.sub_shift_status_main(L2CValue::Ptr(push as *const () as _))
}
unsafe fn pressing(b:B,s:&Pipe)->bool {
    let gap=(s.x-PostureModule::pos_x(b))*s.dir;
    s.age>=GROW && s.age<MAX_AGE && s.release<HOLD &&
        StatusModule::situation_kind(b)==*SITUATION_KIND_GROUND &&
        (PostureModule::pos_y(b)-s.y).abs()<1.0 &&
        gap>=R && gap<=DIST+0.65 && PostureModule::lr(b)*s.dir>0. &&
        ControlModule::get_stick_x(b)*s.dir>0.28
}
unsafe fn can_step(b:B,s:&Pipe)->bool {
    let step=s.dir*STEP;
    supported(b,s.x+step,s.y) && GroundModule::ray_check(b,&Vector2f{x:s.x,y:s.y+4.},&Vector2f{x:step+s.dir*R,y:0.},false)==0
}
unsafe extern "C" fn push(f:&mut Fighter)->L2CValue{
    let b=f.module_accessor;
    let i=entry(b);
    let s=PIPES[i];
    if s.id==NONE || !app::sv_battle_object::is_active(s.id) || StatusModule::situation_kind(b)!=*SITUATION_KIND_GROUND{return finish(f);}
    let current=MotionModule::motion_kind(b);
    if current==Hash40::new("pipe_end").hash {
        if MotionModule::is_end(b) || MotionModule::frame(b)>=12. {return finish(f);}
    }else if !s.pushing {
        if s.age>=GROW {return finish(f);}
    }else if !pressing(b,&s) {
        PIPES[i].pushing=false;
        println!("[pipe] let go {} age {}",s.x,s.age);
        MotionModule::change_motion(b,Hash40::new("pipe_end"),0.,1.,false,4.,false,false);
    }else if current!=Hash40::new("pipe_start").hash || MotionModule::frame(b)>=14. {
        let target=Hash40::new(if can_step(b,&s){"pipe_walk"}else{"pipe_stop"});
        if current!=target.hash || MotionModule::is_end(b) {
            MotionModule::change_motion(b,target,0.,1.,false,if current==target.hash{0.}else{4.},false,false);
        }
    }
    0.into()
}
macro_rules! replace_lw {
    ($name:ident,$line:ident)=>{
        unsafe extern "C" fn $name(f:&mut Fighter)->L2CValue{
            if !ours(f.module_accessor){return original(f,StatusLine::$line,*FIGHTER_STATUS_KIND_SPECIAL_LW);}
            0.into()
        }
    }
}
replace_lw!(init,Init);
replace_lw!(exec,Exec);
replace_lw!(end,End);

pub unsafe fn pending(b:B)->Option<usize>{
    let owner=WorkModule::get_int(b,*WEAPON_INSTANCE_WORK_ID_INT_LINK_OWNER) as u32;
    (0..8).find(|&i|owner!=NONE && PIPES[i].owner==owner && PIPES[i].id==NONE)
}
pub unsafe fn index(b:B)->Option<usize>{(0..8).find(|&i|PIPES[i].id==(*b).battle_object_id)}
pub unsafe extern "C" fn spawn(w:&mut Weapon)->L2CValue{
    let b=w.module_accessor;
    let i=match pending(b){Some(i)=>i,None=>return original(w,StatusLine::Main,0)};
    PIPES[i].id=(*b).battle_object_id;
    LinkModule::remove_model_constraint(b,true);
    HitModule::set_whole(b,app::HitStatus(*HIT_STATUS_OFF),0);
    JostleModule::set_status(b,false);
    GroundModule::set_collidable(b,false);
    KineticModule::unable_energy_all(b);
    KineticModule::clear_speed_all(b);
    VisibilityModule::set_whole(b,true);
    for (name,on) in [("pullblockshape",false),("pushpipeshape",true),("pushpipe",true),("pullblock",false)]{ModelModule::set_mesh_visibility(b,Hash40::new(name),on);}
    println!("[pipe] created {}",PIPES[i].id);
    tick(w);w.fastshift(L2CValue::Ptr(tick as *const () as _))
}
unsafe fn move_to(b:B,x:f32,y:f32){
    PostureModule::set_pos(b,&Vector3f{x,y,z:PostureModule::pos_z(b)});
}
unsafe fn release_top(s:&mut Pipe,j:usize){
    let id=s.riders[j];s.riders[j]=NONE;
    if id!=NONE && app::sv_battle_object::is_active(id){
        let b=app::sv_battle_object::module_accessor(id);
        let walking=StatusModule::situation_kind(b)==*SITUATION_KIND_GROUND && PostureModule::pos_y(b)>s.y+HEIGHT-2.;
        if walking{
            GroundModule::correct(b,app::GroundCorrectKind(*GROUND_CORRECT_KIND_AIR));
            StatusModule::set_situation_kind(b,app::SituationKind(*SITUATION_KIND_AIR),true);
            StatusModule::change_status_request_from_script(b,*FIGHTER_STATUS_KIND_FALL,false);
        }
        GroundModule::set_offset_y(b,s.offsets[j]);
    }
}
pub unsafe extern "C" fn cleanup(w:&mut Weapon)->L2CValue{
    if let Some(i)=index(w.module_accessor){
        for j in 0..8{release_top(&mut PIPES[i],j);}
        PIPES[i]=EMPTY;return 0.into()
    }
    original(w,StatusLine::End,0)
}
unsafe fn collide(s:&mut Pipe,dx:f32,k:f32){
    let top=s.y+HEIGHT-SHAFT*(1.-k);
    for j in 0..app::Fighter_get_fighter_entry_count().min(8) as usize{
        let id=app::Fighter_get_id_from_entry_id(j as i32);
        if id==NONE || !app::sv_battle_object::is_active(id){release_top(s,j);continue;}
        let b=app::sv_battle_object::module_accessor(id);
        let x=PostureModule::pos_x(b);
        let y=PostureModule::pos_y(b);
        let vy=KineticModule::get_sum_speed_y(b,*KINETIC_ENERGY_RESERVE_ATTRIBUTE_MAIN);
        let rel=x-s.x;
        if s.riders[j]!=NONE{
            if id!=s.riders[j] || rel.abs()>R || vy>0.1 || k<1. || (y-top).abs()>5. {
                release_top(s,j);
            }else{
                move_to(b,x+dx,top);continue;
            }
        }
        if y>top+0.2 || y<s.y-10. {continue;}
        if k>=1. && rel.abs()<R && y>=top+vy.min(0.)-1.0 && vy<=0. {
            s.riders[j]=id;
            s.offsets[j]=GroundModule::get_offset_y(b);
            GroundModule::set_offset_y(b,-HEIGHT);
            move_to(b,x,top);
            StatusModule::set_situation_kind(b,app::SituationKind(*SITUATION_KIND_GROUND),true);
            GroundModule::correct(b,app::GroundCorrectKind(*GROUND_CORRECT_KIND_GROUND));
            StatusModule::change_status_request_from_script(b,*FIGHTER_STATUS_KIND_LANDING,false);
            println!("[pipe] top {}",j);
        }else if rel.abs()<R+4.1 && y<top-0.2 {
            let sign=if rel<0.{-1.}else{1.};
            move_to(b,s.x+sign*(R+4.1),y);
            if s.age%10==0{println!("[pipe] side {} {}",j,sign);}
        }
    }
}
fn ease(t:f32)->f32{let u=t.clamp(0.,1.);u*u*(3.-2.*u)}
unsafe extern "C" fn tick(w:&mut Weapon)->L2CValue{
    let b=w.module_accessor;
    let i=match index(b){Some(i)=>i,None=>return 0.into()};
    if StopModule::is_stop(b){return 0.into();}
    let mut s=PIPES[i];
    let owner=if app::sv_battle_object::is_active(s.owner){app::sv_battle_object::module_accessor(s.owner)}else{std::ptr::null_mut()};
    if owner.is_null() || !supported(b,s.x,s.y){s.release=HOLD+SHRINK;}
    let mut dx=0.;
    if s.age>=GROW && s.release<HOLD {
        if s.age>=MAX_AGE {s.release=HOLD;}
        else {
            let status=StatusModule::status_kind(owner);
            if status!=*FIGHTER_STATUS_KIND_SPECIAL_LW {s.pushing=false;}
            if s.pushing && pressing(owner,&s) {
                s.release=-1;
                if MotionModule::motion_kind(owner)!=Hash40::new("pipe_start").hash && can_step(b,&s) {
                    dx=STEP*s.dir;
                    s.x+=dx;
                }
                move_to(owner,s.x-s.dir*DIST,s.y);
            }else if !s.pushing {
                if s.release<0 {s.release=0;}
                if status==*FIGHTER_STATUS_KIND_WALK || status==*FIGHTER_STATUS_KIND_DASH ||
                    status==*FIGHTER_STATUS_KIND_RUN || status==*FIGHTER_STATUS_KIND_TURN_DASH {
                    s.dir=if PostureModule::pos_x(owner)<s.x {1.}else{-1.};
                    if pressing(owner,&s) && s.age-s.request>2 {
                        s.request=s.age;
                        PIPES[i]=s;
                        println!("[pipe] approach {} at {} age {}",status,PostureModule::pos_x(owner),s.age);
                        StatusModule::change_status_request_from_script(owner,*FIGHTER_STATUS_KIND_SPECIAL_LW,false);
                        s=PIPES[i];
                    }
                }
            }
        }
    }
    if s.release>=HOLD+SHRINK{
        for j in 0..8{release_top(&mut s,j);}
        PIPES[i]=s;
        VisibilityModule::set_whole(b,false);
        w.clear_lua_stack();w.push_lua_stack(&mut Hash40::new_raw(0x199c462b5d).into());
        app::sv_battle_object::notify_event_msc_cmd(w.lua_state_agent);w.clear_lua_stack();
        PIPES[i]=EMPTY;
        println!("[pipe] gone");
        return 0.into()
    }
    let k=ease((s.age+1) as f32/GROW as f32)*(1.-ease((s.release-HOLD) as f32/SHRINK as f32));
    PostureModule::set_scale(b,1.,false);
    ModelModule::set_joint_translate(b,Hash40::new("piperim"),&Vector3f{x:0.,y:-SHAFT*(1.-k),z:0.},false,false);
    // Only this status
    // expands the pipe bone. Mesh visibility is reset at every spawn.
    ModelModule::set_joint_scale(b,Hash40::new("pipebase"),&Vector3f{x:1.,y:1.,z:1.});

    move_to(b,s.x,s.y);
    if s.age>1{collide(&mut s,dx,k);}
    if s.age%35==0{println!("[pipe] tick {} x {} y {} k {}",s.age,s.x,s.y,k);}
    s.age+=1;if s.release>=0{s.release+=1;}
    PIPES[i]=s;0.into()
}
pub unsafe fn register(){
    println!("[pipe] install walk to push");
    for specific in [true,false]{
        let mut agent=Agent::new("luigi");
        if specific{agent.set_costume(vec![120]);}
        let k=*FIGHTER_STATUS_KIND_SPECIAL_LW;
        agent.status(Init,k,init).status(Main,k,start).status(Exec,k,exec).status(End,k,end).install();
    }
}


