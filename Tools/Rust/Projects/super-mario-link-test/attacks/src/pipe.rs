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
const HOLD:i32=1200; // idle frames after growth or last contact
const MAX_AGE:i32=1800;
const STEP:f32=0.46;
const SHRINK:i32=16;
#[derive(Clone,Copy)]
struct Pipe{surface:u32,owner:u32,id:u32,x:f32,y:f32,dir:f32,age:i32,request:i32,pushing:bool,release:i32}
const EMPTY:Pipe=Pipe{surface:NONE,owner:NONE,id:NONE,x:0.,y:0.,dir:1.,age:0,request:-10,pushing:false,release:-1};
static mut PIPES:[Pipe;8]=[EMPTY;8];

pub(crate) unsafe fn original<T>(f:&mut T,line:StatusLine,k:i32)->L2CValue{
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
pub(super) unsafe fn defer(f:&mut Fighter)->L2CValue{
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
        // The first dash pose is already low. From rest, start directly
        // on the upright reach. Blend from an established stride on approach.
        let fresh=MotionModule::motion_kind(b)==Hash40::new("wait").hash || (MotionModule::motion_kind(b)==Hash40::new("dash").hash && MotionModule::frame(b)<1.);
        let blend=if fresh {0.}else{5.};
        MotionModule::change_motion(b,Hash40::new("pipe_start"),0.,1.,false,blend,false,false);
        println!("[pipe] reach blend {}",blend);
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
    // Allow a stride of braking room before the engine enters STOP_WALL.
    let lead=if s.pushing || s.age-s.request<=2 {2.4}
        else if StatusModule::status_kind(b)==*FIGHTER_STATUS_KIND_RUN || StatusModule::status_kind(b)==*FIGHTER_STATUS_KIND_DASH || StatusModule::status_kind(b)==*FIGHTER_STATUS_KIND_TURN_DASH {2.2}
        else {1.25};
    let gap=(s.x-PostureModule::pos_x(b))*s.dir;
    s.age>=GROW && s.age<MAX_AGE && s.release<HOLD &&
        StatusModule::situation_kind(b)==*SITUATION_KIND_GROUND &&
        (PostureModule::pos_y(b)-s.y).abs()<1.0 &&
        gap>=R && gap<=DIST+lead && PostureModule::lr(b)*s.dir>0. &&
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

// Re-evaluate the stage ledge, not the fighter's animated root. Units are world units.
#[derive(Clone,Copy)]
struct Gate { id:u32, owned:u8 }
const CLEAR:Gate=Gate{id:NONE,owned:0};
static mut GATES:[Gate;8]=[CLEAR;8];
unsafe fn ledge_choices(){
 let terms=[*FIGHTER_STATUS_TRANSITION_TERM_ID_CONT_CLIFF_CLIMB,*FIGHTER_STATUS_TRANSITION_TERM_ID_CONT_CLIFF_ATTACK,*FIGHTER_STATUS_TRANSITION_TERM_ID_CONT_CLIFF_ESCAPE];
 for j in 0..app::Fighter_get_fighter_entry_count().min(8) as usize {
    let id=app::Fighter_get_id_from_entry_id(j as i32);
    if id==NONE || !app::sv_battle_object::is_active(id){GATES[j]=CLEAR;continue;}
    let b=app::sv_battle_object::module_accessor(id);
    if b.is_null(){continue;}
    let status=StatusModule::status_kind(b);
    let hang=status==*FIGHTER_STATUS_KIND_CLIFF_WAIT || status==*FIGHTER_STATUS_KIND_CLIFF_CATCH || status==*FIGHTER_STATUS_KIND_CLIFF_CATCH_MOVE;
    let mut g=GATES[j];
    if g.id!=id {g=CLEAR;}
    let mut blocked=false;
    if hang {
        let ledge=GroundModule::hang_cliff_pos_3f(b);
        let inward=PostureModule::lr(b);
        for i in 0..8 {
            let p=PIPES[i];
            if p.surface==NONE || p.release>=HOLD || !app::sv_battle_object::is_active(p.surface) || !app::sv_battle_object::is_active(p.id){continue}
            let gap=(p.x-ledge.x)*inward-R;
            if (ledge.y-p.y).abs()<=1. && gap>=-1. && gap<=1. {blocked=true;}
            if g.id==NONE || p.age%15==0 {println!("[gate] slot {} ledge {} {} inward {} gap {} blocked {} status {} age {}",j,ledge.x,ledge.y,inward,gap,blocked,status,p.age);}
        }
    }
    if blocked {
        g.id=id;
        for (i,&t) in terms.iter().enumerate(){
            if !WorkModule::is_enable_transition_term_forbid(b,t) {
                WorkModule::enable_transition_term_forbid_indivi(b,t);
                g.owned|=1<<i;
            }
        }
    } else if g.id!=NONE {
        for (i,&t) in terms.iter().enumerate(){
            if g.owned&(1<<i)!=0{WorkModule::unable_transition_term_forbid_indivi(b,t);}
        }
        println!("[gate] release slot {} status {} mask {} allowed {} {} {}",j,status,g.owned,WorkModule::is_enable_transition_term(b,terms[0]),WorkModule::is_enable_transition_term(b,terms[1]),WorkModule::is_enable_transition_term(b,terms[2]));
        g=CLEAR;
    }
    GATES[j]=g;
 }
}

unsafe fn dispose(s:&mut Pipe) {
 retire_solid(&mut s.surface);
}
pub unsafe fn retire_solid(surface:&mut u32) {
 let id=std::mem::replace(surface,NONE);
 if id==NONE || !app::sv_battle_object::is_active(id){return;}
 let mut slot=0usize;
 if skyline::nn::ro::LookupSymbol(&mut slot,b"_ZN3lib9SingletonIN3app11ItemManagerEE9instance_E\0".as_ptr() as _ )!=0 || slot==0{return;}
 let items=*(slot as *const *mut app::ItemManager);
 if items.is_null(){return;}
 let obj=ItemManager::find_active_item_from_id(items,id) as *mut app::BattleObject;
 if obj.is_null() || (*obj).battle_object_id!=id || (*obj).kind!=*ITEM_KIND_BOX as u32{return;}
 let mgr=manager();
 if mgr!=0{
    let base=skyline::hooks::getRegionAddress(skyline::hooks::Region::Text) as usize;
    let remove:unsafe extern "C" fn(usize,*mut app::BattleObject)=std::mem::transmute(base+0x15b8f40);
    remove(mgr,obj);
 }
 ItemManager::remove_item_from_id(items,id);
 println!("[pipe] retired surface {}",id);
}
pub unsafe extern "C" fn cleanup(w:&mut Weapon)->L2CValue{
    if let Some(i)=index(w.module_accessor){
        dispose(&mut PIPES[i]);
        PIPES[i]=EMPTY;ledge_choices();return 0.into()
    }
    original(w,StatusLine::End,0)
}
extern "C" {
 #[link_name="\u{1}_ZN3app7sv_item32create_item_init_normal_safe_posENS_8ItemKindEiiRKN3phx8Vector3fES5_fj"]
 fn surface_item(kind:i32,variation:i32,extra:i32,position:*const Vector3f,safe:*const Vector3f,lr:f32,owner:u32)->*mut app::BattleObject;
}

// OpenSmash 13.0.5 item collision manager. Standard carrier avoids a dependency on Steve's fighter params.
#[repr(C,align(16))]
#[derive(Copy,Clone)]
struct P2(f32,f32,f32,f32);
unsafe fn manager()->usize{
 let text=skyline::hooks::getRegionAddress(skyline::hooks::Region::Text) as usize;
 let singleton=*((text+0x52c3958) as *const usize);
 if singleton==0 {return 0;}
 *(singleton as *const usize)
}
unsafe fn setup(s:&mut Pipe,obj:*mut app::BattleObject){
 let (bottom,top)=if s.age<GROW {(-0.15,0.)}else{(0.18,HEIGHT)};
 register_solid(obj,R,bottom,top,0.);
}
unsafe fn register_solid(obj:*mut app::BattleObject,r:f32,bottom:f32,top:f32,facing:f32){
 let mgr=manager(); println!("[pipe] manager {}",mgr);
 if mgr==0{return;}
 let base=skyline::hooks::getRegionAddress(skyline::hooks::Region::Text) as usize;
 let add:unsafe extern "C" fn(usize,*mut app::BattleObject,u32,*const P2,*const P2,*const u32,u32,u32)->i32=std::mem::transmute(base+0x15b8b30);
 let p=|x:f32,y:f32|P2(x,y,0.,0.);
 if facing!=0. {
 // One closed outline so crossing the crown never encounters an interior wall.
 // Heights in game units from rump to brow. Reverse the samples for a leftward run,
 // keeping the polygon ordered left to right and all floor normals facing up.
 let profile=[(-1.,-1.30),(-0.8,0.00),(-0.5,1.22),(-0.2,1.69),
              (0.1,1.66),(0.4,1.24),(0.7,0.41),(0.85,-0.68),(1.,-2.38)];
 let mut points=[p(-r,bottom);12];
 for (i,&(x,y)) in profile.iter().enumerate() {
  let j=if facing<0. {profile.len()-i} else {i+1};
  points[j]=p(x*r*facing.signum(),top+y);
 }
 points[10]=p(r,bottom);
 let mut normals=[p(0.,0.);11];
 for (n,edge) in normals.iter_mut().zip(points.windows(2)) {
  let dx=edge[1].0-edge[0].0;
  let dy=edge[1].1-edge[0].1;
  let len=(dx*dx+dy*dy).sqrt();
  *n=p(-dy/len,dx/len);
 }
 let mut attrs=[0x81001808;11]; attrs[0]=0x81001208; attrs[9]=0x81001108; attrs[10]=0x81001408;
 let h=add(mgr,obj,points.len() as u32,points.as_ptr(),normals.as_ptr(),attrs.as_ptr(),0,0);
 println!("[deck] registered arch {}",h);
 return;
 }
 let points=[p(-r,bottom),p(-r,top),p(r,top),p(r,bottom),p(-r,bottom)];
 let normals=[p(-1.,0.),p(0.,1.),p(1.,0.),p(0.,-1.)];
 let attrs=[0x81001208,0x81001808,0x81001108,0x81001408];
 let h=add(mgr,obj,5,points.as_ptr(),normals.as_ptr(),attrs.as_ptr(),0,0);
 println!("[pipe] registered {}",h);
}
fn lift_height(age:i32)->f32 {
 if age<0 {return 0.;}
 // Collision updates a tick later than the visible rim.
 (HEIGHT-SHAFT)+SHAFT*ease((age+2) as f32/GROW as f32)
}
// The original stage wins coincident ground contacts. Carry feet through the
// rising plane until the solid proxy takes over, without changing inputs or speed.
unsafe fn carry(s:&Pipe){
 let top=s.y+lift_height(s.age)+0.09;
 let low=s.y+lift_height(s.age-2)-0.3;
 for j in 0..app::Fighter_get_fighter_entry_count().min(8) as usize {
    let id=app::Fighter_get_id_from_entry_id(j as i32);
    if id==NONE || !app::sv_battle_object::is_active(id){continue;}
    let f=app::sv_battle_object::module_accessor(id);
    let x=PostureModule::pos_x(f);
    let feet=PostureModule::pos_y(f);
    if (x-s.x).abs()<=R && feet>=low && feet<top {
       let grounded=StatusModule::situation_kind(f)==*SITUATION_KIND_GROUND;
       if grounded && feet<=s.y+0.2 {
          GroundModule::set_attach_ground(f,false);
          GroundModule::correct(f,app::GroundCorrectKind(*GROUND_CORRECT_KIND_AIR));
          StatusModule::set_situation_kind(f,app::SituationKind(*SITUATION_KIND_AIR),true);
       }
       else if grounded || feet<=s.y+0.2 {continue;}
       move_to(f,x,top);
    }
 }
}
unsafe fn surface(s:&mut Pipe,b:B){
 if s.release>=HOLD {dispose(s);return;}
 // A shallow moving lid keeps the underside of thin stages clear.
 let y=if s.age>0 && s.age<GROW {s.y+lift_height(s.age)}else{s.y};
 if s.age==GROW {dispose(s);}
 if s.age==0 || s.age==GROW {
    let pt=Vector3f{x:s.x,y,z:0.};
    let obj=surface_item(*ITEM_KIND_BOX,0,0,&pt,&pt,1.,s.owner);
    println!("[pipe] native result {}",obj as usize);
    if obj.is_null(){return;}
    s.surface=(*obj).battle_object_id;
    println!("[pipe] native id {} kind {}",s.surface,(*obj).kind);
    if (*obj).kind!=*ITEM_KIND_BOX as u32{s.surface=NONE;return;}
    setup(s,obj);
 }
 if s.surface==NONE || !app::sv_battle_object::is_active(s.surface){return}
 move_solid(s.surface,s.x,y);
 if s.age<=GROW+1 {carry(s);}
 if s.age<=24 || s.age%25==0 {
    let rival=app::Fighter_get_id_from_entry_id(1);
    if rival!=NONE && app::sv_battle_object::is_active(rival) {
      let other=app::sv_battle_object::module_accessor(rival);
      println!("[ledge] age {} x {} y {} status {} motion {:x}",s.age,PostureModule::pos_x(other),PostureModule::pos_y(other),StatusModule::status_kind(other),MotionModule::motion_kind(other));
    }
 }
 if s.age<=23 || s.age%25==0 {
    let mut hit=Vector2f{x:0.,y:0.};
    let ray=GroundModule::ray_check_hit_pos(b,&Vector2f{x:s.x,y:s.y+27.},&Vector2f{x:0.,y:-25.},&mut hit,true);
    let f=app::sv_battle_object::module_accessor(s.owner);println!("[pipe] fighter x {} y {} state {} stick {}",PostureModule::pos_x(f),PostureModule::pos_y(f),StatusModule::status_kind(f),ControlModule::get_stick_x(f));
    println!("[pipe] native age {} x {} top {} y {} wall {}",s.age,s.x,ray,hit.y,GroundModule::ray_check(b,&Vector2f{x:s.x-12.,y:s.y+10.},&Vector2f{x:10.,y:0.},true));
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
    
    if s.age>=GROW && s.release<HOLD {
        if s.age>=MAX_AGE {s.release=HOLD;}
        else {
            let status=StatusModule::status_kind(owner);
            if status!=*FIGHTER_STATUS_KIND_SPECIAL_LW {s.pushing=false;}
            if s.pushing && pressing(owner,&s) {
                s.release=-1;
                if MotionModule::motion_kind(owner)!=Hash40::new("pipe_start").hash && can_step(b,&s) {
                    s.x+=STEP*s.dir;
                }
                let goal=s.x-s.dir*DIST;
                let x=PostureModule::pos_x(owner);
                let offset=if MotionModule::motion_kind(owner)==Hash40::new("pipe_start").hash {
                    (x-goal)*(1.-ease(MotionModule::frame(owner)/9.))
                }else{0.};
                move_to(owner,goal+offset,s.y);
            }else if !s.pushing {
                if s.release<0 {s.release=0;}
                if status==*FIGHTER_STATUS_KIND_STOP_WALL || status==*FIGHTER_STATUS_KIND_WALK || status==*FIGHTER_STATUS_KIND_DASH ||
                    status==*FIGHTER_STATUS_KIND_RUN || status==*FIGHTER_STATUS_KIND_TURN_DASH {
                    s.dir=if PostureModule::pos_x(owner)<s.x {1.}else{-1.};
                    if pressing(owner,&s) && s.age-s.request>2 {
                        s.request=s.age;
                        PIPES[i]=s;
                        println!("[pipe] approach {} at {} age {}",status,PostureModule::pos_x(owner),s.age);
                        // Consume contact before dash startup can carry Mario into the wall.
                        StatusModule::change_status_force(owner,*FIGHTER_STATUS_KIND_SPECIAL_LW,false);
                        s=PIPES[i];
                    }
                }
            }
        }
    }
    if s.release>=HOLD+SHRINK{
        dispose(&mut s);
        PIPES[i]=s;
        VisibilityModule::set_whole(b,false);
        w.clear_lua_stack();w.push_lua_stack(&mut Hash40::new_raw(0x199c462b5d).into());
        app::sv_battle_object::notify_event_msc_cmd(w.lua_state_agent);w.clear_lua_stack();
        PIPES[i]=EMPTY;ledge_choices();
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
    surface(&mut s,b);
    if s.age%35==0{println!("[pipe] tick {} x {} y {} k {}",s.age,s.x,s.y,k);}
    s.age+=1;if s.release>=0{s.release+=1;}
    PIPES[i]=s;ledge_choices();0.into()
}
// Intercept a forward tap before the dash pose has been evaluated.
unsafe extern "C" fn dash_entry(f:&mut Fighter)->L2CValue{
    let b=f.module_accessor;
    if ours(b) {
        let i=entry(b);
        if i<8 {
            let s=&mut PIPES[i];
            if s.owner==(*b).battle_object_id && s.id!=NONE && app::sv_battle_object::is_active(s.id) && !s.pushing {
                s.dir=if PostureModule::pos_x(b)<s.x {1.}else{-1.};
                if pressing(b,s){
                    s.request=s.age;
                    StatusModule::set_status_kind_interrupt(b,*FIGHTER_STATUS_KIND_SPECIAL_LW);
                    return 1.into()
                }
            }
        }
    }
    original(f,StatusLine::Pre,*FIGHTER_STATUS_KIND_DASH)
}
pub unsafe fn register(){
    println!("[pipe] install walk to push");
    for specific in [true,false]{
        let mut agent=Agent::new("luigi");
        if specific{agent.set_costume(vec![120]);}
        let k=*FIGHTER_STATUS_KIND_SPECIAL_LW;
        agent.status(smashline::Pre,*FIGHTER_STATUS_KIND_DASH,dash_entry).status(Init,k,init).status(Main,k,start).status(Exec,k,exec).status(End,k,end).install();
    }
}

pub unsafe fn spawn_cloud(owner:u32,x:f32,y:f32,r:f32)->u32 {
 let mgr=manager();
 if mgr==0{return NONE}
 let pt=Vector3f{x,y,z:0.};
 let obj=surface_item(*ITEM_KIND_BOX,0,0,&pt,&pt,1.,owner);
 if obj.is_null() || (*obj).kind!=*ITEM_KIND_BOX as u32{return NONE}
 // One upward-facing floor with the pass-through bit. No walls or underside.
 let points=[P2(-r,0.,0.,0.),P2(r,0.,0.,0.)];
 let normals=[P2(0.,1.,0.,0.)];
 let attrs=[0x81001808u32 | (1<<13)];
 let base=skyline::hooks::getRegionAddress(skyline::hooks::Region::Text) as usize;
 let add:unsafe extern "C" fn(usize,*mut app::BattleObject,u32,*const P2,*const P2,*const u32,u32,u32)->i32=std::mem::transmute(base+0x15b8b30);
 let h=add(mgr,obj,2,points.as_ptr(),normals.as_ptr(),attrs.as_ptr(),0,0);
 let mut id=(*obj).battle_object_id;
 if h<0 {retire_solid(&mut id);}
 id
}
pub unsafe fn spawn_solid(owner:u32,x:f32,y:f32,r:f32,depth:f32,facing:f32)->u32 {
 if manager()==0 {return NONE;}
 let pt=Vector3f{x,y,z:0.};
 let obj=surface_item(*ITEM_KIND_BOX,0,0,&pt,&pt,1.,owner);
 if obj.is_null() || (*obj).kind!=*ITEM_KIND_BOX as u32 {return NONE;}
 register_solid(obj,r,-depth,0.,facing);
 (*obj).battle_object_id
}
pub unsafe fn move_solid(id:u32,x:f32,y:f32){
 let m=app::sv_battle_object::module_accessor(id);
 AreaModule::set_whole(m,false);
 AttackModule::clear_all(m);
 VisibilityModule::set_whole(m,false);
 HitModule::set_whole(m,app::HitStatus(*HIT_STATUS_OFF),0);
 GroundModule::set_collidable(m,false);
 KineticModule::unable_energy_all(m);
 KineticModule::clear_speed_all(m);
 move_to(m,x,y);
}
