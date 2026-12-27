//! One complete persisted menu transaction: active lineup + remembered P2.
//! Legacy two-file settings are imported read-only until the first menu save.
//! After that, [player2] in aegis_swap.toml is authoritative, so a crash cannot
//! combine a new P1 file with an old P2 file.
use crate::{config::{PairConfig, MAX_CONFIG_BYTES}, lineup::Lineup};
use std::{io::Read, path::Path};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuSettings {
    pub lineup: Lineup,
    pub remembered: Option<PairConfig>,
}

impl MenuSettings {
    pub fn new(primary: PairConfig, enabled: bool, remembered: Option<PairConfig>) -> Result<Self, String> {
        if enabled && remembered.is_none() { return Err("Choose a Player 2 duo before enabling it".into()); }
        let lineup = Lineup::new(primary, if enabled { remembered.clone() } else { None })?;
        Ok(Self { lineup, remembered })
    }
    pub fn from_lineup(lineup: Lineup) -> Self {
        Self { remembered: lineup.secondary.clone(), lineup }
    }
}

fn parse_p2(text: &str) -> Result<(bool, Option<PairConfig>), String> {
    let mut enabled = None;
    let mut fields = String::new();
    for raw in text.trim_start_matches('\u{feff}').lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() { continue; }
        let (key, value) = line.split_once('=').ok_or("Invalid Player 2 setting")?;
        if key.trim().eq_ignore_ascii_case("enabled") {
            let value = match value.trim() {
                "true" => true, "false" => false,
                _ => return Err("Player 2 enabled must be true or false".into()),
            };
            if enabled.replace(value).is_some() { return Err("Duplicate Player 2 enabled".into()); }
        } else { fields.push_str(line); fields.push('\n'); }
    }
    let enabled = enabled.ok_or("Missing Player 2 enabled setting")?;
    let remembered = if fields.is_empty() { None } else { Some(PairConfig::parse(&fields)?) };
    if enabled && remembered.is_none() { return Err("Enabled Player 2 requires a complete duo".into()); }
    Ok((enabled, remembered))
}

pub fn parse_document(text: &str) -> Result<(MenuSettings, bool), String> {
    if text.len() > MAX_CONFIG_BYTES { return Err("Menu settings exceed 4096 bytes".into()); }
    let mut primary = String::new();
    let mut secondary = String::new();
    let mut section = false;
    for raw in text.trim_start_matches('\u{feff}').lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() { continue; }
        if line.starts_with('[') {
            if line != "[player2]" || section { return Err("Only one [player2] section is supported".into()); }
            section = true;
        } else {
            let out = if section { &mut secondary } else { &mut primary };
            out.push_str(line); out.push('\n');
        }
    }
    let primary = PairConfig::parse(&primary)?;
    let (enabled, remembered) = if section { parse_p2(&secondary)? } else { (false, None) };
    MenuSettings::new(primary, enabled, remembered).map(|s| (s, section))
}

fn read_text(path: &Path) -> Result<String, String> {
    let mut text = String::new();
    std::fs::File::open(path).map_err(|e| format!("Cannot open menu settings: {}",e))?
        .take((MAX_CONFIG_BYTES+1) as u64).read_to_string(&mut text)
        .map_err(|e| format!("Cannot read menu settings: {}",e))?;
    if text.len() > MAX_CONFIG_BYTES { return Err("Menu settings exceed 4096 bytes".into()); }
    Ok(text)
}

pub fn read_startup(primary_path: &Path, legacy_p2_path: &Path) -> Result<MenuSettings, String> {
    let selected = if primary_path.exists() { primary_path.to_path_buf() } else { primary_path.with_extension("toml.eia-previous") };
    let (settings, has_section) = parse_document(&read_text(&selected)?)?;
    if has_section || !legacy_p2_path.exists() { return Ok(settings); }
    let (enabled, remembered) = parse_p2(&read_text(legacy_p2_path)?)?;
    MenuSettings::new(settings.lineup.primary, enabled, remembered)
}

pub fn serialize(settings: &MenuSettings) -> String {
    let mut text = crate::menu_protocol::serialize(&settings.lineup.primary);
    text.push_str("\n# Player 2 is optional. Off keeps the saved duo for later.\n[player2]\n");
    text.push_str(if settings.lineup.secondary.is_some() { "enabled = true\n" } else { "enabled = false\n" });
    if let Some(p2) = &settings.remembered {
        text.push_str(&format!("main = \"{}\"\nswap = \"{}\"\nswap_costume = \"c{:02}\"\nswap_button = \"{}\"\n",p2.main.name,p2.swap.name,p2.swap_costume,p2.swap_button.as_str()));
    }
    text
}

pub fn save(path: &Path, settings: &MenuSettings) -> Result<(), String> {
    crate::menu_protocol::save_text(path, &serialize(settings))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn two_pairs_and_disabled_memory_roundtrip() {
        let active = MenuSettings::from_lineup(crate::lineup::example());
        let off = MenuSettings::new(active.lineup.primary.clone(),false,active.remembered.clone()).unwrap();
        for value in [active.clone(),off.clone(),MenuSettings::new(crate::config::default_pair(),false,None).unwrap()] {
            assert_eq!(parse_document(&serialize(&value)).unwrap(),(value,true));
        }
        assert_eq!(off.lineup.pairs().count(),1);
        assert_eq!(off.remembered,active.remembered);
        assert!(MenuSettings::new(crate::config::default_pair(),true,off.remembered.clone()).is_err());
        assert!(MenuSettings::new(crate::config::default_pair(),false,off.remembered).is_ok());
    }
    #[test]
    fn invalid_combined_documents_fail_closed() {
        let text = serialize(&MenuSettings::from_lineup(crate::lineup::example()));
        for bad in [text.replace("[player2]","[player3]"),format!("{}\n[player2]\nenabled=false",text),
            text.replace("enabled = true","enabled = yes"),text.replace("main = \"kirby\"","main = \"ike\""),
            text.replace("enabled = true","enabled = true\nenabled = false"),"#".repeat(4097)] {
            assert!(parse_document(&bad).is_err());
        }
    }
    #[test]
    fn migrates_legacy_without_writing_then_section_becomes_authority() {
        let dir = std::env::temp_dir().join(format!("eia-p2-migrate-{}",std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p1 = dir.join("aegis_swap.toml"); let p2 = dir.join("aegis_swap_p2.toml");
        let both = MenuSettings::from_lineup(crate::lineup::example());
        std::fs::write(&p1,crate::menu_protocol::serialize(&both.lineup.primary)).unwrap();
        std::fs::write(&p2,"enabled=true\nmain=\"kirby\"\nswap=\"demon\"\nswap_costume=\"c06\"").unwrap();
        let prior = std::fs::read(&p1).unwrap();
        assert_eq!(read_startup(&p1,&p2).unwrap(),both);
        assert_eq!(std::fs::read(&p1).unwrap(),prior);
        let off = MenuSettings::new(both.lineup.primary.clone(),false,both.remembered.clone()).unwrap();
        save(&p1,&off).unwrap();
        // Still-enabled legacy sidecar cannot resurrect disabled Player 2.
        assert_eq!(read_startup(&p1,&p2).unwrap(),off);
        save(&p1,&both).unwrap();
        std::fs::remove_file(&p1).unwrap(); // interrupted promotion: recover entire old lineup
        assert_eq!(read_startup(&p1,&p2).unwrap(),off);
        for file in [p2,p1.with_extension("toml.eia-previous")] { std::fs::remove_file(file).unwrap(); }
        std::fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn failed_save_does_not_replace_either_pair() {
        let dir = std::env::temp_dir().join(format!("eia-p2-save-failure-{}",std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("aegis_swap.toml");
        let old = MenuSettings::from_lineup(crate::lineup::example());
        save(&path,&old).unwrap();
        let pending = path.with_extension("toml.eia-pending");
        std::fs::create_dir(&pending).unwrap();
        let off = MenuSettings::new(old.lineup.primary.clone(),false,old.remembered.clone()).unwrap();
        assert!(save(&path,&off).is_err());
        assert_eq!(parse_document(&std::fs::read_to_string(&path).unwrap()).unwrap().0,old);
        std::fs::remove_file(path).unwrap();std::fs::remove_dir(pending).unwrap();std::fs::remove_dir(dir).unwrap();
    }
}
