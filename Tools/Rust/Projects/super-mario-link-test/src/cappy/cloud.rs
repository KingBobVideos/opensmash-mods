use super::*;
use elephant_attacks::pipe::{spawn_cloud,move_solid,retire_solid};
const NONE:u32=u32::MAX;
const Z:Vector3f=Vector3f{x:0.,y:0.,z:0.};
#[derive(Clone,Copy)]
struct Puff{deck:u32,id:u32,t:i32,start:Vector3f,goal:Vector3f,land:i32,riders:u8}
const EMPTY:Puff=Puff{deck:NONE,id:INVALID,t:-1,start:Z,goal:Z,land:55,riders:0};
static mut C:[[Puff;3];8]=[[EMPTY;3];8];
static mut OWNER:[u32;8]=[INVALID;8];
static mut REMAIN:[usize;8]=[0;8];
static mut REQUEST:[usize;8]=[0;8];
static mut SPENT:[bool;8]=[false;8];
static mut SPIN:[i32;8]=[0;8];
static mut RECHARGE:[[u8;3];8]=[[0;3];8];
static mut RETRY:[i32;8]=[0;8];
static mut PATHS:[[(Vector3f,f32);16];8]=[[(Z,1.);16];8];
const MINI_SCALE:f32=0.84;
const SPACING:f32=4.2;
const MAX_FLOOR_Y:f32=80.;
const POSES:&[u8;41800]=include_bytes!("puff.bin");
fn pose(index:usize)->[f32;10]{
 let mut a=[0.;10];let i=index*40;
 for n in 0..9{let p=i+n*4;a[n]=f32::from_le_bytes(POSES[p..p+4].try_into().unwrap());}
 a[9]=POSES[i+36] as f32;a
}
unsafe fn reset(n:usize){
 for k in 0..3{retire_solid(&mut C[n][k].deck);C[n][k]=EMPTY;}
 RECHARGE[n]=[0;3];OWNER[n]=INVALID;REMAIN[n]=0;RETRY[n]=0;
}
pub(crate) unsafe fn dress(b:B,n:usize,on:bool){
 let owner=(*b).battle_object_id;
 if !on || OWNER[n]!=owner{
  if OWNER[n]!=INVALID{reset(n);}
  if !on{return}
  OWNER[n]=owner;REMAIN[n]=3;
  PATHS[n]=[(*PostureModule::pos(b),PostureModule::lr(b));16];
 }
 if StopModule::is_stop(b){return}
 // Delay each follower along the same route, including changes of facing.
 PATHS[n].copy_within(0..15,1);
 PATHS[n][0]=(*PostureModule::pos(b),PostureModule::lr(b));
 if RETRY[n]>0{RETRY[n]-=1;return}
 for k in 0..3{
  let c=C[n][k];
  if RECHARGE[n][k]>0 {RECHARGE[n][k]-=1;continue}
  if c.id!=INVALID && app::sv_battle_object::is_active(c.id){continue}
  if let Some(j)=(0..16).find(|&j|BALLS[j].owner==INVALID||!app::sv_battle_object::is_active(BALLS[j].id)){
   let mut pos=*PostureModule::pos(b);pos.x-=PostureModule::lr(b)*(8.+k as f32*SPACING);pos.y+=12.;
   BALLS[j]=Ball{owner,kind:7,pos,..NIL};REQUEST[n]=k;
   ArticleModule::generate_article(b,*FIGHTER_MARIO_GENERATE_ARTICLE_FIREBALL,false,-1);
   skyline::println!("[gal] follow {} id {}",k,BALLS[j].id);
   if BALLS[j].id==INVALID{BALLS[j]=NIL;RETRY[n]=45;return}
  }
 }
}
pub(super) unsafe fn launch(n:usize,id:u32){C[n][REQUEST[n]]=Puff{id,..EMPTY};}
pub(super) unsafe fn end(id:u32){
 if id==INVALID{return}
 for n in 0..8{for k in 0..3{if C[n][k].id==id{retire_solid(&mut C[n][k].deck);C[n][k]=EMPTY;return}}}
}
pub(super) unsafe fn begin(f:&mut L2CFighterCommon,n:usize)->L2CValue{
 let b=f.module_accessor;
 let air=StatusModule::situation_kind(b)==*SITUATION_KIND_AIR;
 SPIN[n]=0;SPENT[n]=false;
 throw::physics(b,false,f.lua_state_agent);
 if air {
  let vx=KineticModule::get_sum_speed_x(b,*KINETIC_ENERGY_RESERVE_ATTRIBUTE_MAIN);
  KineticModule::mul_speed(b,&Vector3f{x:0.35,y:1.,z:1.},-1);
  skyline::println!("[gal] drift {} to {}",vx,KineticModule::get_sum_speed_x(b,*KINETIC_ENERGY_RESERVE_ATTRIBUTE_MAIN));
 }
 // Check the proposed surface before spending a follower or applying lift.
 let bounds=app::sv_camera_manager::dead_range(f.lua_state_agent);
 let ceiling=MAX_FLOOR_Y.min(bounds.z.max(bounds.w)-40.);
 let floor_y=PostureModule::pos_y(b)+if air{0.}else{6.};
 if let Some(k)=(0..3).rev().find(|&k|C[n][k].t<0 && C[n][k].id!=INVALID){let mut c=C[n][k];
  if let Some(j)=(0..16).find(|&j|c.id!=INVALID && BALLS[j].id==c.id && BALLS[j].owner==(*b).battle_object_id){
   c.t=0;c.start=BALLS[j].pos;c.goal=*PostureModule::pos(b);
   c.goal.y=floor_y.min(ceiling);
   if !air{
    GroundModule::set_attach_ground(b,false);
    StatusModule::set_situation_kind(b,app::SituationKind(*SITUATION_KIND_AIR),true);
    GroundModule::correct(b,app::GroundCorrectKind(*GROUND_CORRECT_KIND_AIR));
    KineticModule::change_kinetic(b,*FIGHTER_KINETIC_TYPE_FALL);
    KineticModule::clear_speed_all(b);
   }
   C[n][k]=c;REMAIN[n]=C[n].iter().filter(|p|p.t<0 && p.id!=INVALID).count();SPENT[n]=true;
   let g=KineticModule::get_energy(b,*FIGHTER_KINETIC_ENERGY_ID_GRAVITY) as *mut app::FighterKineticEnergyGravity;
   if !g.is_null() && (!air || floor_y<=ceiling){FighterKineticEnergyGravity::set_speed(g,if air{1.02}else{1.56});}
  }
 }
 MotionModule::change_motion(b,Hash40::new(if air{"cloud_spin_air"}else{"cloud_spin"}),0.,1.,false,3.,false,false);
 sound(b,"se_common_swing_s");
 skyline::println!("[gal] spin air {} spent {} left {} frames {}",air,SPENT[n],REMAIN[n],MotionModule::end_frame(b));
 f.sub_shift_status_main(L2CValue::Ptr(step as *const () as _))
}
unsafe extern "C" fn step(f:&mut L2CFighterCommon)->L2CValue{
 let b=f.module_accessor;let Some(n)=entry(b) else{return 0.into()};
 if StopModule::is_stop(b){return 0.into()}
 SPIN[n]+=1;
 if SPIN[n]==5 {skyline::println!("[gal] drift after {}",KineticModule::get_sum_speed_x(b,*KINETIC_ENERGY_RESERVE_ATTRIBUTE_MAIN));}
 if SPENT[n] && SPIN[n]<=10 {
  KineticModule::mul_speed(b,&Vector3f{x:0.74,y:1.,z:1.},-1);
 }
 let air=StatusModule::situation_kind(b)==*SITUATION_KIND_AIR;

 if (!air && SPIN[n]>3) || SPIN[n]>=20 || MotionModule::is_end(b){idle(b);}
 0.into()
}
unsafe fn draw(b:B,a:[f32;10],flip:bool,sz:f32){
 for (k,name) in ["puffsmile","puffrest","cloudpad"].iter().enumerate(){ModelModule::set_mesh_visibility(b,Hash40::new(name),a[9] as usize==k);}
 PostureModule::set_scale(b,sz,false);
 ModelModule::set_joint_scale(b,Hash40::new("rot"),&Vector3f{x:a[0],y:a[1],z:a[2]});
 ModelModule::set_joint_rotate(b,Hash40::new("rot"),&Vector3f{x:a[3].to_degrees(),y:a[4].to_degrees()+if flip{-90.}else{90.},z:a[5].to_degrees()},app::MotionNodeRotateCompose{_address:*MOTION_NODE_ROTATE_COMPOSE_NONE as u8},app::MotionNodeRotateOrder{_address:*MOTION_NODE_ROTATE_ORDER_XYZ as u8});
}
pub(super) unsafe fn tick(w:&mut Weapon,j:usize)->L2CValue{
 let b=w.module_accessor;let mut s=BALLS[j];
 let Some(o)=object(s.owner) else{end(s.id);return pop(w,j)};
 let Some(n)=entry(o) else{end(s.id);return pop(w,j)};
 let Some(k)=(0..3).find(|&k|C[n][k].id==s.id) else{return pop(w,j)};
 if StopModule::is_stop(o){return 0.into()}
 let mut c=C[n][k];let mut sz=1.;
 let a;
 if c.t<0{
  sz=MINI_SCALE;

  let k=C[n][..k].iter().filter(|p|p.t<0 && p.id!=INVALID).count();
  let phase=(s.age as usize+47*k)%240;
  a=pose(if k==0{phase}else{240+phase});
  let (p,dir)=PATHS[n][3+4*k];
  let lag=0.24;
  s.pos.x+=(p.x-dir*(8.0+SPACING*k as f32)+a[6]*0.04-s.pos.x)*lag;
  s.pos.y+=(p.y+11.2+a[7]*0.04-k as f32*0.75-s.pos.y)*lag;
  s.pos.z=p.z+a[8]*0.04;
 }else{
  let t=c.t as usize;
  if t==10{
   if PostureModule::pos_y(o)>=c.goal.y-0.1{
    c.deck=spawn_cloud(s.owner,c.goal.x,c.goal.y,9.5);
    fx(o,"sys_smash_flash_s",&c.goal,0.44);
   }
   skyline::println!("[gal] surface {} y {}",c.deck,c.goal.y);
  }
  if t>=10{
   if c.deck==NONE || !app::sv_battle_object::is_active(c.deck) || t>=175{
    RECHARGE[n][k]=30;
    end(s.id);return pop(w,j)
   }
   move_solid(c.deck,c.goal.x,c.goal.y);
   let mut riders=0u8;
   for r in 0..app::Fighter_get_fighter_entry_count().min(8) as usize{
    let id=app::Fighter_get_id_from_entry_id(r as i32);
    if id==NONE{continue}
    if let Some(f)=object(id){
     if StatusModule::situation_kind(f)==*SITUATION_KIND_GROUND && (PostureModule::pos_x(f)-c.goal.x).abs()<10. && (PostureModule::pos_y(f)-c.goal.y).abs()<0.25{if c.riders & (1<<r)==0 {skyline::println!("[gal] passable {}",GroundModule::is_passable_ground(f));} riders|=1<<r;}
    }
   }
   if riders & !c.riders!=0{
    c.land=0;
    skyline::println!("[gal] land {} age {} riders {}",k,t,riders);
   }
   c.riders=riders;
  }
  a=if t<30{pose(480+t)}else if c.land<55{pose(750+c.land as usize)}else{pose(510+(t-30)%240)};
  if c.land<55{c.land+=1;}
  let x=(t as f32/10.).min(1.);let mix=x*x*(3.-2.*x);
  s.pos.x=c.start.x+(c.goal.x-c.start.x)*mix;
  s.pos.y=c.start.y+(c.goal.y+a[7]*0.04-0.95-c.start.y)*mix;
  s.pos.z=c.start.z+(c.goal.z-c.start.z)*mix;
  if t<10 {sz=if t<4{MINI_SCALE-(MINI_SCALE-0.28)*t as f32/4.}else{0.28+0.72*((t-4) as f32/6.).powi(2)};}
  if t>=155{sz=1.-0.16*((t-155) as f32*0.46).sin().abs();}
  c.t+=1;
 }
 draw(b,a,PostureModule::lr(b)<0.,sz);PostureModule::set_pos(b,&s.pos);
 s.age=s.age.wrapping_add(1);C[n][k]=c;BALLS[j]=s;0.into()
}
