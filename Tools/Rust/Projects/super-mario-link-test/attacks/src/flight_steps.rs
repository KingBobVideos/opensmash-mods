#[derive(Debug,PartialEq)]
pub enum Step { Launch, Glide, Close, Land, Fall, Continue }
pub fn recovery_step(t:f32,closing:bool,ground:bool,launched:bool,down:bool,ended:bool)->Step{
    if !closing && (5.0..7.0).contains(&t) && !launched{return Step::Launch;}
    if ground && (closing || t>=7.){return Step::Land;}
    if closing{return if ended{Step::Fall}else{Step::Continue};}
    if t>=28. && (down||ended||t>=114.){return Step::Close;}
    if (28.0..29.0).contains(&t){return Step::Glide;}
    Step::Continue
}
pub fn can_glide_cancel(t: f32, closing: bool, grounded: bool) -> bool {
    !grounded && !closing && (28.0..114.0).contains(&t)
}
#[test]
fn cancel_only_in_open_glide() {
    for t in [27.99, 28., 46., 113., 114.] {
        assert_eq!(can_glide_cancel(t,false,false), t >= 28. && t < 114.);
        assert!(!can_glide_cancel(t,true,false));
        assert!(!can_glide_cancel(t,false,true));
    }
}
#[cfg(test)]
mod tests {
    use super::{recovery_step as step,Step::*};
    #[test] fn launch_once_and_glide(){
        for grounded in [true,false] {
            let mut actions=Vec::new();
            for i in 0..115 {
                let v=step(i as f32,false,grounded&&i<=5,i>5,false,false);
                if v!=Continue{actions.push((i,v));}
            }
            assert_eq!(actions,[(5,Launch),(28,Glide),(114,Close)]);
        }
    }
    #[test] fn manual_collapse_and_landing(){
        assert_eq!(step(25.,false,false,true,true,false),Continue);
        for i in 28..114{assert_eq!(step(i as f32,false,false,true,true,false),Close);}
        assert_eq!(step(50.,false,true,true,true,false),Land);
        assert_eq!(step(1.,true,true,true,false,false),Land);
        assert_eq!(step(5.,true,false,false,true,false),Continue);
        assert_eq!(step(20.,true,false,true,false,true),Fall);
    }
}
