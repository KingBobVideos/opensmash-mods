use super::*;
use smash::lua2cpp::L2CFighterCommon as Fighter;
use smash::phx::Vector3f as V;
type B=*mut app::BattleObjectModuleAccessor;
const ZERO:V=V{x:0.,y:0.,z:0.};
#[derive(Clone,Copy)]
struct Window { id:u32, damage:f32, active:bool }
const EMPTY:Window=Window{id:u32::MAX,damage:0.,active:false};
static mut SLOTS:[Window;8]=[EMPTY;8];

unsafe fn point(b:B, bone:Hash40, local:V)->V {
    let mut result=ZERO;
    ModelModule::joint_global_position_with_offset(b,bone,&local,&mut result,true);
    result
}
fn near(h:V,a:V,b:V,r:f32)->bool{
    let (x,y)=(h.x-a.x,h.y-a.y);
    let (dx,dy)=(b.x-a.x,b.y-a.y);
    let u=((x*dx+y*dy)/(dx*dx+dy*dy).max(0.00001)).clamp(0.,1.);
    (x-u*dx)*(x-u*dx)+(y-u*dy)*(y-u*dy)<=r*r
}
// The installed HB01 head sphere has a 4.29 radius. Use the midpoint
// of its short capsule, with a small margin covering the tips.
unsafe fn head_threat(b:B)->bool{
    let h=point(b,Hash40::new("head"),V{x:-0.062,y:0.62,z:-0.027});
    let radius=4.57*PostureModule::scale(b);
    let count=app::Fighter_get_fighter_entry_count().min(8) as usize;
    for j in 0..count+WEAPON_COUNT{
        let id=if j<count {app::Fighter_get_id_from_entry_id(j as i32)}else{WEAPONS[j-count]};
        if id==u32::MAX || id==(*b).battle_object_id || !app::sv_battle_object::is_active(id){continue;}
        let other=app::sv_battle_object::module_accessor(id);
        if other.is_null(){continue;}
        if j>=count && WorkModule::get_int(other,*WEAPON_INSTANCE_WORK_ID_INT_LINK_OWNER) as u32==(*b).battle_object_id {continue;}
        for index in 0..8{
            if !AttackModule::is_attack(other,index,false){continue;}
            let ptr=AttackModule::attack_data(other,index,false);
            if ptr.is_null(){continue;}
            let t=&*ptr;
            let bone=Hash40::new_raw(t.node);
            let p=point(other,bone,V{x:t.x,y:t.y,z:t.z});
            let q=if t.x2.is_finite() && t.y2.is_finite() && t.z2.is_finite() &&
                (t.x2!=0. || t.y2!=0. || t.z2!=0.) {
                point(other,bone,V{x:t.x2,y:t.y2,z:t.z2})
            }else{p};

            if near(h,p,q,radius+t.size*PostureModule::scale(other)){return true;}
        }
    }
    false
}
unsafe fn spark(b:B){
    let fx=EffectModule::req_follow(b,Hash40::new("sys_smash_flash_s"),Hash40::new("hip"),
        &ZERO,&ZERO,1.05,true,0,0,0,0,0,false,false) as u32;
    if fx!=0 && fx!=u32::MAX {EffectModule::set_rgb(b,fx,2.1,1.15,0.12);EffectModule::set_rate(b,fx,1.45);}
    SoundModule::play_se(b,Hash40::new("se_common_kick_hit_l"),true,false,false,false,app::enSEType(0));
}
unsafe fn gate(b:B, i:usize){
    let enabled=!head_threat(b);
    if enabled==SLOTS[i].active{return;}
    if enabled{
        DamageModule::set_no_reaction_mode_status(b,app::DamageNoReactionMode{_address:*DAMAGE_NO_REACTION_MODE_DAMAGE_POWER as u8},12.,12.,-1);
    }else{DamageModule::reset_no_reaction_mode_status(b);}
    SLOTS[i].active=enabled;
}
pub unsafe fn start(b:B){
    let i=WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_ENTRY_ID) as usize;
    if i>=8{return;}
    SLOTS[i]=Window{id:(*b).battle_object_id,damage:DamageModule::damage(b,0),active:false};
    gate(b,i);
}
pub unsafe fn finish(b:B){
    let i=WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_ENTRY_ID) as usize;
    if i>=8 || SLOTS[i].id!=(*b).battle_object_id{return;}
    if SLOTS[i].active {DamageModule::reset_no_reaction_mode_status(b);}
    SLOTS[i]=EMPTY;
}
unsafe extern "C" fn tick(f:&mut Fighter){
    let b=f.module_accessor;
    let i=WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_ENTRY_ID) as usize;
    if i>=8 || SLOTS[i].id!=(*b).battle_object_id{return;}
    if StatusModule::status_kind(b)!=*FIGHTER_STATUS_KIND_ATTACK_S3 ||
       WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_COLOR)!=120 {
        // A status change already reset the native status armor.
        SLOTS[i]=EMPTY;return;
    }
    let t=MotionModule::frame(b);
    if t>=16. {finish(b);return;}
    let d=DamageModule::damage(b,0);
    if SLOTS[i].active && d>SLOTS[i].damage {spark(b);}
    SLOTS[i].damage=d;
    gate(b,i);
}

static mut WEAPONS:[u32;64]=[0;64];
static mut WEAPON_COUNT:usize=0;
// Recheck after attackers update, including those later in the frame than Luigi.
unsafe fn refresh(other:B, weapon:bool) {
    if !(0..8).any(|i| SLOTS[i].id!=u32::MAX){WEAPON_COUNT=0;return;}
    if weapon {
        if !(0..8).any(|i|AttackModule::is_attack(other,i,false)){return;}
        let key=(*other).battle_object_id;
        if WEAPON_COUNT<64 && !WEAPONS[..WEAPON_COUNT].contains(&key) {
            WEAPONS[WEAPON_COUNT]=key; WEAPON_COUNT+=1;
        }
    }
    for i in 0..8{
        let id=SLOTS[i].id;
        if id==u32::MAX {continue;}
        if !app::sv_battle_object::is_active(id){SLOTS[i]=EMPTY;continue;}
        let b=app::sv_battle_object::module_accessor(id);
        if b.is_null() || StatusModule::status_kind(b)!=*FIGHTER_STATUS_KIND_ATTACK_S3 ||
           WorkModule::get_int(b,*FIGHTER_INSTANCE_WORK_ID_INT_COLOR)!=120 {SLOTS[i]=EMPTY;continue;}
        if MotionModule::frame(b)>=16. {finish(b);} else {gate(b,i);}
    }
}
unsafe extern "C" fn update(f:&mut Fighter){refresh(f.module_accessor,false);}
unsafe extern "C" fn projectile(f:&mut smash::lua2cpp::L2CWeaponCommon){refresh(f.module_accessor,true);}
pub fn register(){
    Agent::new("luigi").on_line(smashline::Main,tick).install();
    Agent::new("fighter").on_line(smashline::Main,update).on_line(smashline::MapCorrection,update).install();
    Agent::new("weapon").on_line(smashline::Main,projectile).install();
}
