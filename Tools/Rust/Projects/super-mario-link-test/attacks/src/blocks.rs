use crate::pipe;
use super::*;
use smash::lua2cpp::L2CWeaponCommon as Weapon;
use smash::phx::{Vector2f,Vector3f};
use smashline::{Pre,Init,Main,Exec,End};
use crate::block_path::POP;
type B=*mut app::BattleObjectModuleAccessor;
const NONE:u32=u32::MAX;
#[derive(Clone,Copy)]
struct Block {
    spent:bool,id:u32,owner:u32,side:usize,age:usize,x:f32,y:f32,z:f32,dir:f32,
    power:f32,drop:bool,team:u64,returning:bool,vx:f32,vy:f32,life:i32,reflect:bool
}
const EMPTY:Block=Block{spent:false,id:NONE,owner:NONE,side:0,age:0,x:0.,y:0.,z:0.,dir:1.,
    power:1.,drop:false,team:0,returning:false,vx:0.,vy:0.,life:0,reflect:false};

// Battle callbacks run on the game's simulation thread. Keep independent copies
// for both sides and all fighters, including projectiles surviving a new swing.
static mut SLOTS:[Block;48]=[EMPTY;48];
unsafe fn below(b:B,x:f32,y:f32,length:f32)->bool {
    GroundModule::ray_check(b,&Vector2f{x,y},&Vector2f{x:0.,y:-length},true)!=0
}
pub unsafe fn spawn(a:&mut L2CAgentBase){
    let b=a.module_accessor;
    let owner=(*b).battle_object_id;
    let p=*PostureModule::pos(b);
    for side in 0..2 {
        let dir=PostureModule::lr(b)*if side==0 {1.} else {-1.};
        let drop=!below(b,p.x+16.5*dir,p.y+3.,6.);
        let power=AttackModule::power_mul_status(b);
        let slot=match (0..48).find(|&i|SLOTS[i].owner==NONE ||
            (SLOTS[i].id!=NONE && !app::sv_battle_object::is_active(SLOTS[i].id))) {Some(n)=>n,None=>return};
        SLOTS[slot]=Block{owner,side,dir,x:p.x,y:p.y,z:p.z,drop,power:if power>0. {power} else {1.},life:70,..EMPTY};
        println!("[pull] spawn {} side {} drop {} pos {} mul {} {}",owner,side,drop,p.x,power,AttackModule::power_mul(b));
        // Native generation enters the article callbacks synchronously. Never
        // leave a pending ticket that could capture a later neutral special.
        ArticleModule::generate_article(b,*FIGHTER_LUIGI_GENERATE_ARTICLE_FIREBALL,false,-1);
        if SLOTS[slot].id==NONE {SLOTS[slot]=EMPTY;}
    }
}
pub(crate) unsafe fn erase(w:&mut Weapon){
    let b=w.module_accessor;
    AttackModule::clear_all(b);VisibilityModule::set_whole(b,false);
    w.clear_lua_stack();w.push_lua_stack(&mut Hash40::new_raw(0x199c462b5d).into());
    app::sv_battle_object::notify_event_msc_cmd(w.lua_state_agent);w.clear_lua_stack();
}
unsafe fn pending(b:B)->bool{
    if crate::water::pending(b).is_some(){return true;}
    if crate::bull::pending(b).is_some(){return true;}
    if pipe::pending(b).is_some(){return true;}
    let owner=WorkModule::get_int(b,*WEAPON_INSTANCE_WORK_ID_INT_LINK_OWNER) as u32;
    (0..48).any(|i|SLOTS[i].owner==owner && owner!=NONE && SLOTS[i].id==NONE)
}
// Only down-smash spawns take this route. Every other fireball retains
// the game's callbacks, including statuses with no original handler.
unsafe fn original(w:&mut Weapon,line:smashline::StatusLine)->L2CValue{
    type Query=extern "C" fn(*mut Weapon,smashline::StatusLine,i32)->Option<std::ptr::NonNull<()>>;
    type Fn=unsafe extern "C" fn(&mut Weapon)->L2CValue;
    let mut ptr=0usize;
    if skyline::nn::ro::LookupSymbol(&mut ptr,b"smashline_get_original_status\0".as_ptr() as _)==0 && ptr!=0{
        let get:Query=std::mem::transmute(ptr);
        if let Some(o)=get(w,line,0){
            let cb:Fn=std::mem::transmute(o.as_ptr());
            return cb(w);
        }
    }
    0.into()
}
unsafe extern "C" fn pre(w:&mut Weapon)->L2CValue{
    if !pending(w.module_accessor){return original(w,smashline::StatusLine::Pre);}
    StatusModule::init_settings(w.module_accessor,app::SituationKind(*SITUATION_KIND_AIR),
        *WEAPON_KINETIC_TYPE_NORMAL,*GROUND_CORRECT_KIND_NONE as u32,app::GroundCliffCheckKind(0),
        false,*WEAPON_STATUS_WORK_KEEP_FLAG_ALL_FLAG,*WEAPON_STATUS_WORK_KEEP_FLAG_ALL_INT,*WEAPON_STATUS_WORK_KEEP_FLAG_ALL_FLOAT,0);0.into()
}
unsafe extern "C" fn init(w:&mut Weapon)->L2CValue{if pending(w.module_accessor){0.into()}else{original(w,smashline::StatusLine::Init)}}
unsafe extern "C" fn exec(w:&mut Weapon)->L2CValue{if crate::water::index(w.module_accessor).is_some() || crate::bull::index(w.module_accessor).is_some() || pipe::index(w.module_accessor).is_some() || (0..48).any(|i|SLOTS[i].id==(*w.module_accessor).battle_object_id){0.into()}else{original(w,smashline::StatusLine::Exec)}}
unsafe extern "C" fn end(w:&mut Weapon)->L2CValue{
    if let Some(i)=crate::water::index(w.module_accessor){return crate::water::cleanup(w,i);}
    if crate::bull::index(w.module_accessor).is_some(){return crate::bull::cleanup(w);}
    if pipe::index(w.module_accessor).is_some(){return pipe::cleanup(w);}
    let id=(*w.module_accessor).battle_object_id;
    for i in 0..48 {if SLOTS[i].id==id {
        // The native fireball can end on contact. Retain the path until the
        // owner's next tick, when its article slot is available again.
        let s=SLOTS[i];
        if !can_finish_path(s) {SLOTS[i]=EMPTY;}
        return 0.into();
    }}
    original(w,smashline::StatusLine::End)
}
unsafe extern "C" fn main(w:&mut Weapon)->L2CValue{
    if let Some(i)=crate::water::pending(w.module_accessor){return crate::water::launch(w,i);}
    if pending(w.module_accessor){crate::water::show(w.module_accessor,false);}
    if crate::bull::pending(w.module_accessor).is_some(){return crate::bull::spawn(w);}
    let b=w.module_accessor;let o=WorkModule::get_int(b,*WEAPON_INSTANCE_WORK_ID_INT_LINK_OWNER) as u32;
    if app::sv_battle_object::is_active(o) && WorkModule::get_int(app::sv_battle_object::module_accessor(o),*FIGHTER_INSTANCE_WORK_ID_INT_COLOR)==120 {crate::bull::hide(b);}
    if pipe::pending(w.module_accessor).is_some(){return pipe::spawn(w);}
    let b=w.module_accessor;
    let owner=WorkModule::get_int(b,*WEAPON_INSTANCE_WORK_ID_INT_LINK_OWNER) as u32;
    let i=match (0..48).find(|&i|SLOTS[i].owner==owner && SLOTS[i].id==NONE){
        Some(v)=>v,None=>{
        if app::sv_battle_object::is_active(owner) && WorkModule::get_int(app::sv_battle_object::module_accessor(owner),*FIGHTER_INSTANCE_WORK_ID_INT_COLOR)==120 {
            ModelModule::set_mesh_visibility(b,Hash40::new("pushpipe"),false);
    ModelModule::set_mesh_visibility(b,Hash40::new("pushpipeshape"),false);
    ModelModule::set_mesh_visibility(b,Hash40::new("pullblockshape"),false);
            ModelModule::set_mesh_visibility(b,Hash40::new("pullblock"),false);
        }
        return original(w,smashline::StatusLine::Main);
    }
    };
    let mut s=SLOTS[i];s.id=(*b).battle_object_id;s.team=TeamModule::team_no(b);
    LinkModule::remove_model_constraint(b,true);
    HitModule::set_whole(b,app::HitStatus(*HIT_STATUS_OFF),0);JostleModule::set_status(b,false);
    GroundModule::set_collidable(b,false);KineticModule::unable_energy_all(b);KineticModule::clear_speed_all(b);
    GroundModule::correct(b,app::GroundCorrectKind(*GROUND_CORRECT_KIND_NONE));
    PostureModule::set_lr(b,s.dir);PostureModule::update_rot_y_lr(b);
    PostureModule::set_scale(b,1.,false);
    VisibilityModule::set_whole(b,true);
    ModelModule::set_mesh_visibility(b,Hash40::new("pushpipe"),false);
    ModelModule::set_mesh_visibility(b,Hash40::new("pushpipeshape"),false);
    ModelModule::set_mesh_visibility(b,Hash40::new("pullblockshape"),true);
    ModelModule::set_mesh_visibility(b,Hash40::new("pullblock"),true);
    if s.drop && !s.spent {s.x+=s.dir*16.5;s.y+=4.25;}
    println!("[pull] ready {} owner {} side {} team {}",s.id,owner,s.side,s.team);
    SLOTS[i]=s;step(w);w.fastshift(L2CValue::Ptr(step as *const () as _))
}
unsafe extern "C" fn step(w:&mut Weapon)->L2CValue{
    let b=w.module_accessor;let id=(*b).battle_object_id;
    let i=match (0..48).find(|&i|SLOTS[i].id==id){Some(v)=>v,None=>return 0.into()};
    let mut s=SLOTS[i];
    let team=TeamModule::team_no(b);let reflected=ReflectModule::is_reflect(b);
    if team!=s.team || (reflected && !s.reflect && !s.returning) {
        s.team=team;s.returning=true;s.life=28;
        let pos=*PostureModule::pos(b);s.x=pos.x;s.y=pos.y;
        s.dir= -s.dir;
        PostureModule::set_lr(b,s.dir);
        PostureModule::update_rot_y_lr(b);
        s.vx=s.dir*2.35;s.vy=if s.drop {1.65} else {0.};
        println!("[pull] reflected {} team {} velocity {}",id,team,s.vx);
    }
    s.reflect=reflected;
    if StopModule::is_stop(b){SLOTS[i]=s;return 0.into();}
    let t=s.age;
    let mut size=Vector3f{x:1.,y:1.,z:1.};
    let mut pos=Vector3f{x:s.x,y:s.y,z:s.z};
    let mut done=s.life<=0;
    if s.returning {
        s.x+=s.vx;s.y+=s.vy;pos.x=s.x;pos.y=s.y;
    }else if s.drop {
        if t>0 {
            s.vy=(s.vy-0.21).max(-3.7);
            done|=below(b,s.x,s.y-3.92,0.1-s.vy);
            s.y+=s.vy;pos.y=s.y;
        }
    }else if t<POP[s.side].len(){
        let (dist,height,width,sy)=POP[s.side][t];
        pos.x+=s.dir*dist;pos.y+=height;size=Vector3f{x:width,y:sy,z:width};
    }else{done=true;}
    if done {SLOTS[i].life=0;erase(w);return 0.into();}
    PostureModule::set_pos(b,&pos);
    ModelModule::set_joint_scale(b,Hash40::new("pipebase"),&Vector3f{x:0.0001,y:0.0001,z:0.0001});
    ModelModule::set_joint_scale(b,Hash40::new("flare"),&size);
    if !s.returning && !s.spent {
        if t==2 {
            strike(w,hit(20,26,17.*s.power,if s.drop {290}else{52},88,39,4.55,0.,0.,0.,1.2,0.),Kind::Block);
        }
        if !s.drop && t==9 {AttackModule::clear_all(b);}
    }
    if t==2 || t==10 || t==24 {println!("[pull] tick {} {} pos {} {} visible {}",id,t,pos.x,pos.y,VisibilityModule::is_visible(b));}
    s.age+=1;s.life-=1;SLOTS[i]=s;0.into()
}
fn can_finish_path(s:Block)->bool{
    !s.spent && s.life>0 && s.age>=3 && (s.drop || s.returning || s.age<=10)
}
unsafe extern "C" fn resume_path(f:&mut smash::lua2cpp::L2CFighterCommon){crate::bull::resume(f.module_accessor);
    let b=f.module_accessor;
    let owner=(*b).battle_object_id;
    for i in 0..48 {
        let s=SLOTS[i];
        if s.owner!=owner || s.id==NONE || app::sv_battle_object::is_active(s.id) {continue;}
        SLOTS[i]=EMPTY;
        if !can_finish_path(s) || WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_COLOR)!=120 {continue;}
        let status=StatusModule::status_kind(b);
        if status==*FIGHTER_STATUS_KIND_DEAD || status==*FIGHTER_STATUS_KIND_REBIRTH || status==*FIGHTER_STATUS_KIND_ENTRY {continue;}
        SLOTS[i]=Block{id:NONE,spent:true,..s};
        ArticleModule::generate_article(b,*FIGHTER_LUIGI_GENERATE_ARTICLE_FIREBALL,false,-1);
        println!("[pull] finish path side {} age {} id {}",s.side,s.age,SLOTS[i].id);
        if SLOTS[i].id==NONE {SLOTS[i]=EMPTY;}
    }
}
pub unsafe fn register(){
    Agent::new("luigi").on_line(Main,resume_path).install();

    Agent::new("luigi_fireball").status(Pre,0,pre).status(Init,0,init).status(Main,0,main)
        .status(Exec,0,exec).status(End,0,end).install();
}

