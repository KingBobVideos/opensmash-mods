use super::*;
const DOTS:usize=12;
const HORIZON:usize=14;
static mut AGES:[[u8;DOTS];8]=[[0;DOTS];8];
static mut LOGS:[u8;8]=[0;8];
static mut HANDLES:[[u32;DOTS];8]=[[0;DOTS];8];
pub unsafe fn clear(b:*mut BattleObjectModuleAccessor){
 if let Some(i)=index(b){for h in HANDLES[i].iter_mut(){if *h!=0{EffectModule::kill(b,*h,true,true);*h=0;}}}
}
pub unsafe fn update(b:*mut BattleObjectModuleAccessor,i:usize,mut pos:Vector3f){
 let (vx,mut vy)=ball_weapon::launch_velocity(b);
 let zero=Vector3f{x:0.0,y:0.0,z:0.0};
 // Shorter prediction horizon; floor/wall clipping still redistributes all dots.
 let mut path=[pos;HORIZON+1];
 let mut end_time=HORIZON as f32;
 for step in 1..=HORIZON{
  let old=pos;vy=(vy-0.08).max(-4.5);pos.x+=vx;pos.y+=vy;
  let origin=smash::phx::Vector2f{x:old.x,y:old.y};
  let ray=smash::phx::Vector2f{x:pos.x-old.x,y:pos.y-old.y};
  let mut hit=smash::phx::Vector2f{x:f32::NAN,y:f32::NAN};
  let mut normal=smash::phx::Vector2f{x:0.0,y:0.0};
  path[step]=pos;
  if GroundModule::ray_check_hit_pos_normal(b,&origin,&ray,&mut hit,&mut normal,true)!=0 && hit.x.is_finite() && hit.y.is_finite(){
   let len2=ray.x*ray.x+ray.y*ray.y;
   let fraction=if len2>0.000001{((hit.x-old.x)*ray.x+(hit.y-old.y)*ray.y)/len2}else{0.0};
   if fraction>=-0.001 && fraction<=1.001{
    end_time=(step-1) as f32+fraction.clamp(0.0,1.0);
    break;
   }
  }
 }
 let mut count=0;
 for dot in 0..DOTS{
  let t=end_time*(dot+1) as f32/DOTS as f32;
  let lo=(t.floor() as usize).min(HORIZON-1);
  let f=(t-lo as f32).clamp(0.0,1.0);
  let a=path[lo];let next=path[lo+1];
  let pos=Vector3f{x:a.x+(next.x-a.x)*f,y:a.y+(next.y-a.y)*f,z:a.z+(next.z-a.z)*f};
  let h=&mut HANDLES[i][count];
  if *h==0 || !EffectModule::is_exist_effect(b,*h){
   *h=EffectModule::req(b,Hash40::new("waluigi_aim_dot"),&pos,&zero,0.0715,0,-1,false,0) as u32;
   if *h!=0{AGES[i][count]=0;EffectModule::set_rate(b,*h,0.0);EffectModule::set_billboard(b,*h,true);EffectModule::set_rgb(b,*h,1.0,1.0,1.0);}
  }
  if *h!=0{
   EffectModule::set_pos(b,*h,&pos);
   if AGES[i][count]<4{AGES[i][count]+=1;}else{EffectModule::set_rate(b,*h,0.0);}
   let progress=count as f32/(DOTS-1) as f32;
   let size=0.0715+(0.0572-0.0715)*progress;
   EffectModule::set_alpha(b,*h,0.75-0.55*progress);
   EffectModule::set_scale(b,*h,&Vector3f{x:size,y:size,z:size});
  }
  count+=1;
 }
 if LOGS[i]<8{skyline::println!("[AimGuide] entry={} dots={} first_handle={} pos=({}, {})",i,count,HANDLES[i][0],pos.x,pos.y);LOGS[i]+=1;}
 for h in HANDLES[i][count..].iter_mut(){if *h!=0{EffectModule::kill(b,*h,true,true);*h=0;}}
}
