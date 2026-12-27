//! CSS-only preferences; the last stable web-menu configuration is untouched.
use crate::config::SwapButton;
use std::{io::Read, path::Path};
pub const PATH: &str = "sd:/ultimate/aegis_css_controls.toml";

pub fn parse(text: &str, mut defaults: [SwapButton; 8]) -> Result<[SwapButton; 8], String> {
    if text.len() > 4096 { return Err("CSS controls file exceeds 4096 bytes".into()); }
    let mut seen = [false; 8];
    for raw in text.trim_start_matches('\u{feff}').lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() { continue; }
        let (key,value) = line.split_once('=').ok_or("Invalid CSS control setting")?;
        let key = key.trim();
        let number = key.strip_prefix("player").and_then(|s| s.strip_suffix("_swap_button"))
            .ok_or("Unknown CSS control setting")?;
        if number.len()!=1 { return Err("Player must be 1..8".into()); }
        let port:usize = number.parse().map_err(|_| "Player must be 1..8")?;
        if !(1..=8).contains(&port) || seen[port-1] { return Err("Invalid or duplicate CSS player setting".into()); }
        let value = value.trim().strip_prefix('"').and_then(|s|s.strip_suffix('"'))
            .ok_or("CSS control values need double quotes")?;
        defaults[port-1] = SwapButton::parse(value)?;
        seen[port-1] = true;
    }
    Ok(defaults)
}

pub fn read(path:&Path, defaults:[SwapButton;8]) -> Result<[SwapButton;8],String> {
    // Same backup naming as the existing verified FAT-safe settings writer.
    let backup = path.with_extension("toml.eia-previous");
    let source = if path.exists() {path} else if backup.exists() {&backup} else {return Ok(defaults)};
    let file=std::fs::File::open(source).map_err(|e|format!("Cannot read CSS controls: {e}"))?;
    let mut text=String::new();
    file.take(4097).read_to_string(&mut text).map_err(|e|format!("Cannot read CSS controls: {e}"))?;
    parse(&text,defaults)
}

pub fn save(path:&Path, buttons:[SwapButton;8]) -> Result<(),String> {
    let mut text = String::from("# Everyone is Aegis: native CSS swap controls\n# Fighter and costume choices are made on the character-select screen.\n");
    for (port,button) in buttons.into_iter().enumerate() {
        text.push_str(&format!("player{}_swap_button = \"{}\"\n",port+1,button.as_str()));
    }
    crate::menu_protocol::save_text(path,&text)
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn settings_are_per_player_and_omissions_preserve_defaults() {
        let defaults=[SwapButton::UpTaunt;8];
        let result=parse("player2_swap_button = \"right_stick\"\n",defaults).unwrap();
        assert_eq!(result[0],SwapButton::UpTaunt);
        assert_eq!(result[1],SwapButton::RightStick);
        for bad in ["player0_swap_button=\"up_taunt\"","player9_swap_button=\"up_taunt\"",
            "player1_swap_button=\"A\"","player1_swap_button=\"up_taunt\"\nplayer1_swap_button=\"down_taunt\"",
            "main=\"ike\"","player01_swap_button=\"up_taunt\""] {
            assert!(parse(bad,defaults).is_err());
        }
    }
    #[test] fn full_controls_roundtrip_without_touching_legacy_config() {
        let directory=std::env::temp_dir().join(format!("eia_css_controls_{}",std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let path=directory.join("controls.toml");
        let mut buttons=[SwapButton::UpTaunt;8]; buttons[1]=SwapButton::LeftStick;
        save(&path,buttons).unwrap();
        assert_eq!(read(&path,[SwapButton::DownTaunt;8]).unwrap(),buttons);
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(directory).unwrap();
    }
}
