//! Small strict bridge shared by the native menu and host tests.
use crate::config::PairConfig;
use std::{fs, io::Write, path::Path};

pub fn parse_response(url: &str) -> Result<Option<PairConfig>, String> {
    if url == "http://localhost/eia/cancel" { return Ok(None); }
    let payload = url.strip_prefix("http://localhost/eia/apply/")
        .ok_or("Menu closed without a valid EIA confirmation")?;
    let parts: Vec<_> = payload.split('/').collect();
    if parts.len() != 3 || parts.iter().any(|s| s.is_empty() || !s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')) {
        return Err("Invalid selection returned by menu".into());
    }
    PairConfig::parse(&format!("main=\"{}\"\nswap=\"{}\"\nswap_costume=\"{}\"", parts[0], parts[1], parts[2])).map(Some)
}

pub fn serialize(pair: &PairConfig) -> String {
    format!("# Everyone is Aegis - saved by the in-game pair menu\n# Main costume is selected normally at CSS.\nmain = \"{}\"\nswap = \"{}\"\nswap_costume = \"c{:02}\"\nswap_button = \"{}\"\n# Added costumes (c08+) require an installed, working slot.\n", pair.main.name, pair.swap.name, pair.swap_costume, pair.swap_button.as_str())
}

// Switch/FAT rename can reject an existing destination. Keep the previous
// complete file until the pending file is promoted; restore on failure.
pub fn save(path: &Path, pair: &PairConfig) -> Result<(), String> {
    save_text(path, &serialize(pair))
}

pub(crate) fn save_text(path: &Path, text: &str) -> Result<(), String> {
    let pending = path.with_extension("toml.eia-pending");
    let previous = path.with_extension("toml.eia-previous");
    let mut file = fs::File::create(&pending).map_err(|e| format!("Cannot save selection: {}", e))?;
    file.write_all(text.as_bytes()).and_then(|_| file.flush())
        .map_err(|e| format!("Cannot write selection: {}", e))?;
    drop(file);
    if previous.exists() && path.exists() {
        fs::remove_file(&previous).map_err(|e| format!("Cannot rotate settings backup: {}", e))?;
    }
    let had_current = path.exists();
    if had_current {
        fs::rename(path, &previous).map_err(|e| format!("Cannot back up settings: {}", e))?;
    }
    if let Err(error) = fs::rename(&pending, path) {
        if had_current { let _ = fs::rename(&previous, path); }
        return Err(format!("Cannot finish saving selection: {}", error));
    }
    Ok(())
}

pub fn read_startup(path: &Path) -> Result<PairConfig, String> {
    let selected = if path.exists() { path.to_path_buf() } else { path.with_extension("toml.eia-previous") };
    let file = fs::File::open(selected).map_err(|e| format!("Cannot open EIA settings: {}", e))?;
    crate::config::read_config(file)
}

pub fn parse_lineup_response(url: &str) -> Result<Option<crate::menu_settings::MenuSettings>, String> {
    if url == "http://localhost/eia/cancel" { return Ok(None); }
    if let Some(payload) = url.strip_prefix("http://localhost/eia/lineup_v2/") {
        if payload.len() > 256 { return Err("Menu selection is too long".into()); }
        let parts: Vec<_> = payload.split('/').collect();
        if parts.len() != 9 || parts.iter().any(|s| s.is_empty() || !s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')) {
            return Err("Invalid local lineup or swap binding returned by menu".into());
        }
        let pair = |p: &[&str]| PairConfig::parse(&format!("main=\"{}\"\nswap=\"{}\"\nswap_costume=\"{}\"\nswap_button=\"{}\"",p[0],p[1],p[2],p[3]));
        let primary = pair(&parts[..4])?;
        let enabled = match parts[4] { "on" => true, "off" => false, _ => return Err("Invalid Player 2 enable flag".into()) };
        let remembered = if parts[5..] == ["none","none","none","none"] { None } else { Some(pair(&parts[5..])?) };
        return crate::menu_settings::MenuSettings::new(primary,enabled,remembered).map(Some);
    }
    let payload = url.strip_prefix("http://localhost/eia/lineup/").ok_or("Menu closed without a valid EIA confirmation")?;
    if payload.len() > 256 { return Err("Menu selection is too long".into()); }
    let parts: Vec<_> = payload.split('/').collect();
    if parts.len() != 7 || parts.iter().any(|s| s.is_empty() || !s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')) {
        return Err("Invalid local lineup returned by menu".into());
    }
    let pair = |p: &[&str]| PairConfig::parse(&format!("main=\"{}\"\nswap=\"{}\"\nswap_costume=\"{}\"",p[0],p[1],p[2]));
    let primary = pair(&parts[..3])?;
    let enabled = match parts[3] { "on" => true, "off" => false, _ => return Err("Invalid Player 2 enable flag".into()) };
    let remembered = if parts[4..] == ["none","none","none"] { None } else { Some(pair(&parts[4..])?) };
    crate::menu_settings::MenuSettings::new(primary,enabled,remembered).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn full_lineup_protocol_validates_disabled_memory_and_active_overlap() {
        let prefix = "http://localhost/eia/lineup/ike/marth/c01/";
        let both = parse_lineup_response(&format!("{}on/kirby/demon/c06",prefix)).unwrap().unwrap();
        assert_eq!(both.lineup,crate::lineup::example());
        let off = parse_lineup_response(&format!("{}off/kirby/demon/c06",prefix)).unwrap().unwrap();
        assert_eq!(off.lineup.secondary,None); assert_eq!(off.remembered,both.remembered);
        assert!(parse_lineup_response(&format!("{}off/none/none/none",prefix)).unwrap().unwrap().remembered.is_none());
        for suffix in ["on/none/none/none","on/ike/demon/c00","on/kirby/marth/c00","yes/kirby/demon/c00",
            "off/kirby/demon/c128","off/none/demon/none","on/kirby/demon/c00?x=1","on/kirby/demon/c00/extra"] {
            assert!(parse_lineup_response(&format!("{}{}",prefix,suffix)).is_err(),"{}",suffix);
        }
        assert!(parse_lineup_response("http://localhost/eia/cancel").unwrap().is_none());
    }
    #[test]
    fn bridge_validates_all_fields_and_rejects_other_urls() {
        assert!(parse_response("http://localhost/eia/cancel").unwrap().is_none());
        let p = parse_response("http://localhost/eia/apply/ike/trail/c06").unwrap().unwrap();
        assert_eq!(p.swap_costume, 6);
        assert_eq!(PairConfig::parse(&serialize(&p)).unwrap(), p);
        for url in ["", "https://localhost/eia/apply/ike/trail/c06", "http://localhost/eia/apply/ike/ike/c00", "http://localhost/eia/apply/ike/eflame/c00", "http://localhost/eia/apply/ike/trail/c128", "http://localhost/eia/apply/ike/trail/c06/extra", "http://localhost/eia/apply/ike/trail/c06?x=1", "http://localhost/eia/apply/../trail/c06"] {
            assert!(parse_response(url).is_err(), "{}", url);
        }
    }
    #[test]
    fn save_preserves_previous_and_recovers_interrupted_promotion() {
        let dir = std::env::temp_dir().join(format!("eia-menu-tests-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("aegis_swap.toml");
        let p = crate::config::default_pair();
        save(&path, &p).unwrap();
        let q = PairConfig::parse("main=\"ike\"\nswap=\"trail\"\nswap_costume=\"c06\"").unwrap();
        save(&path, &q).unwrap();
        assert_eq!(read_startup(&path).unwrap(), q);
        let previous = path.with_extension("toml.eia-previous");
        assert_eq!(PairConfig::parse(&fs::read_to_string(&previous).unwrap()).unwrap(), p);
        fs::remove_file(&path).unwrap();
        assert_eq!(read_startup(&path).unwrap(), p);
        fs::remove_file(previous).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
