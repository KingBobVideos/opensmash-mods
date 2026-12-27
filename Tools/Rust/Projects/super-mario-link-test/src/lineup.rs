//! Local-duos phase 1: two non-overlapping native packages. A package is owned
//! by its exact FighterEntry/ResourceLoader member tuple, never a last-swap
//! global, active fighter kind alone, HUD panel index, or controller index.
//!
//! Generic CSS preload APIs receive kind only. Until those callers have a
//! verified player identity, reject overlapping packages instead of guessing
//! which player's costume/table to return. Either package can occupy any port.
use crate::config::{PairConfig, MAX_CONFIG_BYTES};
use std::{io::Read, path::Path};

pub const PLAYER2_PATH: &str = "sd:/ultimate/aegis_swap_p2.toml";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lineup {
    pub primary: PairConfig,
    pub secondary: Option<PairConfig>,
}

impl Lineup {
    pub fn new(primary: PairConfig, secondary: Option<PairConfig>) -> Result<Self, String> {
        if let Some(p2) = &secondary {
            if [primary.main.kind, primary.swap.kind].iter().any(|k|
                *k == p2.main.kind || *k == p2.swap.kind) {
                return Err("Local-duos test requires four different fighters. Existing pairs unchanged.".into());
            }
        }
        Ok(Self { primary, secondary })
    }

    pub fn pairs(&self) -> impl Iterator<Item = &PairConfig> {
        std::iter::once(&self.primary).chain(self.secondary.iter())
    }

    pub fn for_main(&self, kind: u32) -> Option<&PairConfig> {
        self.pairs().find(|p| p.main.kind == kind)
    }

    pub fn for_entry(&self, members: [u32; 3], variants: u32, active: u32) -> Option<&PairConfig> {
        self.pairs().find(|p| crate::policy::is_pair(p, members, variants, active))
    }

    pub fn for_loader(&self, members: [u32; 3], active: u32) -> Option<&PairConfig> {
        self.pairs().find(|p| crate::policy::is_pair_loader(p, members, active))
    }

    pub fn for_result(&self, selected_tag: u64) -> Option<&PairConfig> {
        if selected_tag >> 56 != 0xc1 { return None; }
        self.pairs().find(|p| p.main_ui_hash == selected_tag & 0xff_ffff_ffff)
    }
}

pub fn parse_secondary(text: &str) -> Result<Option<PairConfig>, String> {
    if text.len() > MAX_CONFIG_BYTES { return Err("Player 2 config exceeds 4096 bytes".into()); }
    let mut enabled = None;
    let mut fields = String::new();
    for (index, raw) in text.trim_start_matches('\u{feff}').lines().enumerate() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() { continue; }
        let (key, value) = line.split_once('=').ok_or_else(|| format!("Player 2 line {}: expected key = value", index + 1))?;
        if key.trim().eq_ignore_ascii_case("enabled") {
            let flag = match value.trim() {
                "true" => true,
                "false" => false,
                _ => return Err("Player 2 enabled must be true or false".into()),
            };
            if enabled.replace(flag).is_some() { return Err("Duplicate Player 2 enabled key".into()); }
        } else {
            fields.push_str(line);
            fields.push('\n');
        }
    }
    match enabled {
        Some(false) => Ok(None),
        Some(true) => PairConfig::parse(&fields).map(Some),
        None => Err("Player 2 config requires enabled = true or false".into()),
    }
}

pub fn read_secondary(path: &Path) -> Result<Option<PairConfig>, String> {
    let file = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("Cannot open Player 2 settings: {}", e)),
    };
    let mut text = String::new();
    file.take((MAX_CONFIG_BYTES + 1) as u64).read_to_string(&mut text)
        .map_err(|e| format!("Cannot read Player 2 settings: {}", e))?;
    parse_secondary(&text)
}

#[cfg(test)]
pub(crate) fn example() -> Lineup {
    Lineup::new(
        PairConfig::parse("main=\"ike\"\nswap=\"marth\"\nswap_costume=\"c01\"").unwrap(),
        Some(PairConfig::parse("main=\"kirby\"\nswap=\"demon\"\nswap_costume=\"c06\"").unwrap()),
    ).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn optional_p2_does_not_change_single_pair_behavior() {
        let p = crate::config::default_pair();
        let single = Lineup::new(p.clone(), None).unwrap();
        assert_eq!(single.pairs().count(), 1);
        assert_eq!(single.for_main(p.main.kind), Some(&p));
        assert_eq!(single.for_main(p.swap.kind), None);
        assert_eq!(parse_secondary("enabled = false").unwrap(), None);
        assert_eq!(parse_secondary("enabled=false\nmain=\"old\"\nswap=\"unused\"").unwrap(), None);
    }
    #[test]
    fn independent_entry_and_loader_tables_never_choose_last_active_pair() {
        let l = example();
        for p in l.pairs() {
            for _ in 0..16 {
                assert_eq!(l.for_entry(p.members, 2, 1), Some(p));
                assert_eq!(l.for_loader(p.members, 1), Some(p));
                assert_eq!(l.for_main(p.main.kind), Some(p));
                assert_eq!(l.for_entry(p.members, 2, 2), None);
                assert_eq!(l.for_loader([p.swap.kind, u32::MAX, u32::MAX], 1), None);
                assert_eq!(l.for_main(p.swap.kind), None);
            }
        }
        assert_eq!(l.for_entry([0x23, 0x5c, u32::MAX], 2, 1), None);
        assert_eq!(l.for_entry([0x5a, 0x5b, u32::MAX], 2, 1), None);
        assert_eq!(l.for_entry([0x4b, 0x4c, u32::MAX], 2, 2), None);
    }
    #[test]
    fn secondary_file_is_explicit_bounded_and_validated() {
        let text = "enabled=true\nmain=\"kirby\"\nswap=\"demon\"\nswap_costume=\"c06\"";
        assert_eq!(parse_secondary(text).unwrap(), example().secondary);
        for bad in [text.replace("true", "yes"), text.replace("enabled=true", ""),
            format!("{}\nenabled=false", text), text.replace("demon", "kirby"),
            text.replace("c06", "c128"), "#".repeat(4097)] {
            assert!(parse_secondary(&bad).is_err(), "{}", bad);
        }
    }
    #[test]
    fn all_overlap_forms_fail_before_publication() {
        let first = example().primary;
        for (main, swap) in [("ike","demon"),("kirby","marth"),("marth","ike"),("marth","demon"),("kirby","ike")] {
            let second = PairConfig::parse(&format!("main=\"{}\"\nswap=\"{}\"\nswap_costume=\"c00\"",main,swap)).unwrap();
            assert!(Lineup::new(first.clone(),Some(second)).is_err());
        }
    }
    #[test]
    fn both_costumes_hud_articles_and_results_use_their_own_pair() {
        let l = example();
        for p in l.pairs() {
            let main_tag = 0xc100_0000_0000_0000 | p.main_ui_hash;
            let swap_tag = 0xc100_0000_0000_0000 | p.swap_ui_hash;
            for index in 0..8 {
                assert_eq!(l.for_result(main_tag | (123 << 40)), Some(p));
                assert_eq!(l.for_result(swap_tag), None); // standalone partner unchanged
                assert!(crate::policy::needs_result_member_identity(p,0,index,main_tag,main_tag,p.swap.kind as i8));
                assert!(!crate::policy::needs_result_member_identity(p,0,index,main_tag,main_tag,p.main.kind as i8));
                assert_eq!(crate::hud_costume::corrected_color(p,true,swap_tag,0),Some(p.swap_costume as u32));
                assert_eq!(crate::article_costume::partner_article_color(p,index as u32,true,Some(p.swap.kind)),Some(p.swap_costume as u32));
            }
            for color in 0..128 {
                assert_eq!(p.costume_for(p.main.kind,color),color);
                assert_eq!(p.costume_for(p.swap.kind,color),p.swap_costume as u32);
            }
        }
        assert_eq!(l.for_result(0),None);
        assert_eq!(l.for_result(l.primary.main_ui_hash),None);
    }
}
