//! Game-independent menu editing. All edits round-trip through the strict parser.
use crate::{config::SwapButton, options::Options};
pub const ROWS: u32=8;

pub fn label(row:u32)->&'static str {
    match row {
        0=>"EIA - Enabled", 1=>"EIA - Edit player", 2=>"EIA - Team size",
        3=>"EIA - Swap mode",4=>"EIA - Cycle button",5=>"EIA - Fighter 2 button",
        6=>"EIA - Fighter 3 button",7=>"EIA - Auto-save",_=>"",
    }
}
fn button_name(b:SwapButton)->&'static str {
    match b {
        SwapButton::UpTaunt=>"Up taunt",SwapButton::DownTaunt=>"Down taunt",
        SwapButton::RightStick=>"R Stick",SwapButton::LeftStick=>"L Stick",
        SwapButton::L=>"L",SwapButton::R=>"R",SwapButton::ZL=>"ZL",SwapButton::ZR=>"ZR",
        SwapButton::X=>"X",SwapButton::Y=>"Y",
    }
}
pub fn value(options:&Options,port:usize,row:u32)->String {
    let Some(p)=options.players.get(port) else {return String::new();};
    match row {
        0=>if options.enabled {"ON"}else{"OFF"}.into(),
        1=>format!("Player {}",port+1),2=>format!("{} fighters",p.fighters),
        3=>if p.direct {"Direct"}else{"Cycle"}.into(),
        4=>button_name(p.cycle_button).into(),5=>button_name(p.swap_2_button).into(),
        6=>button_name(p.swap_3_button).into(),7=>"Saved".into(),_=>String::new(),
    }
}
pub fn edit(options:&Options,port:usize,row:u32,step:i32)->Result<Options,String> {
    if port>=8 || row>=ROWS || step==0 {return Err("Invalid menu selection".into());}
    let mut next=options.clone();
    let p=&mut next.players[port];
    let rotate=|button:SwapButton| {
        let i=SwapButton::ALL.iter().position(|&b|b==button).unwrap();
        SwapButton::ALL[(i as i32+step.signum()).rem_euclid(SwapButton::ALL.len() as i32) as usize]
    };
    match row {
        0=>next.enabled=!next.enabled,
        2=>p.fighters=if p.fighters==2 {3}else{2},
        3=>p.direct=!p.direct,
        4=>p.cycle_button=rotate(p.cycle_button),
        5=>{let old=p.swap_2_button;p.swap_2_button=rotate(old);if p.swap_2_button==p.swap_3_button {p.swap_3_button=old;}},
        6=>{let old=p.swap_3_button;p.swap_3_button=rotate(old);if p.swap_3_button==p.swap_2_button {p.swap_2_button=old;}},
        _=>return Err("This row does not change settings".into()),
    }
    if p.direct && p.fighters==3 && p.swap_2_button==p.swap_3_button {p.swap_3_button=p.swap_2_button.next();}
    Ok(next)
}

fn set_value(lines:&mut Vec<String>,section:&str,key:&str,value:&str) {
    let heading=format!("[{}]",section);
    let start=lines.iter().position(|l|l.split('#').next().unwrap_or("").trim()==heading);
    let start=match start {Some(i)=>i,None=>{lines.push(String::new());lines.push(heading);lines.len()-1}};
    let end=(start+1..lines.len()).find(|&i|lines[i].trim_start().starts_with('[')).unwrap_or(lines.len());
    if let Some(i)=(start+1..end).find(|&i|lines[i].split('#').next().unwrap_or("").split_once('=').is_some_and(|(k,_)|k.trim()==key)) {
        let comment=lines[i].split_once('#').map(|(_,s)|format!(" #{}",s)).unwrap_or_default();
        lines[i]=format!("{} = {}{}",key,value,comment);
    }else {lines.insert(end,format!("{} = {}",key,value));}
}
pub fn update_document(text:&str,next:&Options)->Result<String,String> {
    Options::parse(text)?; // Never silently discard a malformed/user-extended file.
    let mut lines:Vec<String>=text.trim_start_matches('\u{feff}').lines().map(str::to_owned).collect();
    set_value(&mut lines,"general","enabled",if next.enabled {"true"}else{"false"});
    for (i,p) in next.players.iter().enumerate() {
        let section=format!("player{}",i+1);
        set_value(&mut lines,&section,"fighters",&p.fighters.to_string());
        set_value(&mut lines,&section,"mode",if p.direct {"\"direct\""}else{"\"cycle\""});
        for (key,b) in [("cycle_button",p.cycle_button),("swap_2_button",p.swap_2_button),("swap_3_button",p.swap_3_button)] {
            set_value(&mut lines,&section,key,&format!("\"{}\"",b.as_str()));
        }
    }
    let result=lines.join("\n")+"\n";
    if Options::parse(&result)?!=*next {return Err("Saved settings did not round-trip".into());}
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn old_config_defaults_on_and_off_roundtrips_preserving_comments() {
        let old="# my controls\n[player1]\nfighters=2 # two only\ncycle_button=\"r\"\n";
        let mut config=Options::parse(old).unwrap();assert!(config.enabled);
        config.enabled=false;config.players[7].direct=true;
        let text=update_document(old,&config).unwrap();
        assert!(text.contains("# my controls"));assert!(text.contains("# two only"));
        assert_eq!(Options::parse(&text).unwrap(),config);
        assert!(Options::parse("[general]\nenabled=\"false\"").is_err());
    }
    #[test] fn every_row_player_and_direction_stays_valid_without_touching_other_players() {
        for port in 0..8 {for row in [0,2,3,4,5,6] {for direction in [-1,1] {
            let mut config=Options::default();
            for _ in 0..25 {
                let next=edit(&config,port,row,direction).unwrap();
                for i in 0..8 {if i!=port {assert_eq!(config.players[i],next.players[i]);}}
                let text=update_document("",&next).unwrap();assert_eq!(Options::parse(&text).unwrap(),next);
                config=next;
            }
        }}}
    }
    #[test] fn direct_button_conflicts_exchange_bindings_and_bad_input_fails() {
        let mut config=Options::default(); config.players[0].direct=true;
        let next=edit(&config,0,5,1).unwrap();
        assert_ne!(next.players[0].swap_2_button,next.players[0].swap_3_button);
        assert!(edit(&config,8,0,1).is_err());assert!(edit(&config,0,40,1).is_err());
        assert!(update_document("[unknown]\nfoo=true",&config).is_err());
    }
}
