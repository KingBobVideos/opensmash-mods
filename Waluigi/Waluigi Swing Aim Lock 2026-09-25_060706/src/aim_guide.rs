use super::*;
const DOTS:usize=12;
static mut AGES:[[u8;DOTS];8]=[[0;DOTS];8];
static mut LOGS:[u8;8]=[0;8];
static mut HANDLES:[[u32;DOTS];8]=[[0;DOTS];8];
pub unsafe fn clear(b:*mut BattleObjectModuleAccessor){
 if let Some(i)=index(b){for h in HANDLES[i].iter_mut(){if *h!=0{EffectModule::kill(b,*h,true,true);*h=0;}}}
}
pub unsafe fn update(b:*mut BattleObjectModuleAccessor,i:usize,mut pos:Vector3f){
 let (vx,mut vy)=ball_weapon::launch_velocity(b);
 let zero=Vector3f{x:0.0,y:0.0,z:0.0};
 let mut count=0;
 for step in 1..=36{
  let old=pos;vy=(vy-0.08).max(-4.5);pos.x+=vx;pos.y+=vy;
  let origin=smash::phx::Vector2f{x:old.x,y:old.y};
  let ray=smash::phx::Vector2f{x:pos.x-old.x,y:pos.y-old.y};
  let mut hit=smash::phx::Vector2f{x:0.0,y:0.0};
  let mut normal=smash::phx::Vector2f{x:0.0,y:0.0};
  if GroundModule::ray_check_hit_pos_normal(b,&origin,&ray,&mut hit,&mut normal,true)!=0{break;}
  if step%3!=0{continue;}
  let h=&mut HANDLES[i][count];
  if *h==0 || !EffectModule::is_exist_effect(b,*h){
   *h=EffectModule::req(b,Hash40::new("sys_flash"),&pos,&zero,0.22,0,-1,false,0) as u32;
   if *h!=0{AGES[i][count]=0;EffectModule::set_rgb(b,*h,0.8,1.0,0.12);}
  }
  if *h!=0{
   EffectModule::set_pos(b,*h,&pos);
   if AGES[i][count]<4{AGES[i][count]+=1;}else{EffectModule::set_rate(b,*h,0.0);}
   let size=0.22*(1.0-0.5*count as f32/DOTS as f32);
   EffectModule::set_scale(b,*h,&Vector3f{x:size,y:size,z:size});
  }
  count+=1;
 }
 if LOGS[i]<8{skyline::println!("[AimGuide] entry={} dots={} first_handle={} pos=({}, {})",i,count,HANDLES[i][0],pos.x,pos.y);LOGS[i]+=1;}
 for h in HANDLES[i][count..].iter_mut(){if *h!=0{EffectModule::kill(b,*h,true,true);*h=0;}}
}
