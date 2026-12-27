//! Startup-only, strictly validated config. No runtime table mutation.
use std::io::Read;

pub const CONFIG_PATH: &str = "sd:/ultimate/aegis_swap.toml";
pub const MAX_CONFIG_BYTES: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fighter {
    pub name: &'static str,
    pub kind: u32,
}

impl Fighter {
    pub fn ui_hash(self) -> u64 {
        hash40(&format!("ui_chara_{}", self.name))
    }
}

// IDs are checked against the pinned skyline-smash lua_const.rs by verify_native.py.
// Membership means selectable for experimentation, NOT runtime certification.
pub const ROSTER: &[Fighter] = &[
    Fighter {
        name: "mario",
        kind: 0x00,
    },
    Fighter {
        name: "donkey",
        kind: 0x01,
    },
    Fighter {
        name: "link",
        kind: 0x02,
    },
    Fighter {
        name: "samus",
        kind: 0x03,
    },
    Fighter {
        name: "samusd",
        kind: 0x04,
    },
    Fighter {
        name: "yoshi",
        kind: 0x05,
    },
    Fighter {
        name: "kirby",
        kind: 0x06,
    },
    Fighter {
        name: "fox",
        kind: 0x07,
    },
    Fighter {
        name: "pikachu",
        kind: 0x08,
    },
    Fighter {
        name: "luigi",
        kind: 0x09,
    },
    Fighter {
        name: "ness",
        kind: 0x0a,
    },
    Fighter {
        name: "captain",
        kind: 0x0b,
    },
    Fighter {
        name: "purin",
        kind: 0x0c,
    },
    Fighter {
        name: "peach",
        kind: 0x0d,
    },
    Fighter {
        name: "daisy",
        kind: 0x0e,
    },
    Fighter {
        name: "koopa",
        kind: 0x0f,
    },
    Fighter {
        name: "sheik",
        kind: 0x10,
    },
    Fighter {
        name: "zelda",
        kind: 0x11,
    },
    Fighter {
        name: "mariod",
        kind: 0x12,
    },
    Fighter {
        name: "pichu",
        kind: 0x13,
    },
    Fighter {
        name: "falco",
        kind: 0x14,
    },
    Fighter {
        name: "marth",
        kind: 0x15,
    },
    Fighter {
        name: "lucina",
        kind: 0x16,
    },
    Fighter {
        name: "younglink",
        kind: 0x17,
    },
    Fighter {
        name: "ganon",
        kind: 0x18,
    },
    Fighter {
        name: "mewtwo",
        kind: 0x19,
    },
    Fighter {
        name: "roy",
        kind: 0x1a,
    },
    Fighter {
        name: "chrom",
        kind: 0x1b,
    },
    Fighter {
        name: "gamewatch",
        kind: 0x1c,
    },
    Fighter {
        name: "metaknight",
        kind: 0x1d,
    },
    Fighter {
        name: "pit",
        kind: 0x1e,
    },
    Fighter {
        name: "pitb",
        kind: 0x1f,
    },
    Fighter {
        name: "szerosuit",
        kind: 0x20,
    },
    Fighter {
        name: "wario",
        kind: 0x21,
    },
    Fighter {
        name: "snake",
        kind: 0x22,
    },
    Fighter {
        name: "ike",
        kind: 0x23,
    },
    Fighter {
        name: "diddy",
        kind: 0x27,
    },
    Fighter {
        name: "lucas",
        kind: 0x28,
    },
    Fighter {
        name: "sonic",
        kind: 0x29,
    },
    Fighter {
        name: "dedede",
        kind: 0x2a,
    },
    Fighter {
        name: "pikmin",
        kind: 0x2b,
    },
    Fighter {
        name: "lucario",
        kind: 0x2c,
    },
    Fighter {
        name: "robot",
        kind: 0x2d,
    },
    Fighter {
        name: "toonlink",
        kind: 0x2e,
    },
    Fighter {
        name: "wolf",
        kind: 0x2f,
    },
    Fighter {
        name: "murabito",
        kind: 0x30,
    },
    Fighter {
        name: "rockman",
        kind: 0x31,
    },
    Fighter {
        name: "wiifit",
        kind: 0x32,
    },
    Fighter {
        name: "rosetta",
        kind: 0x33,
    },
    Fighter {
        name: "littlemac",
        kind: 0x34,
    },
    Fighter {
        name: "gekkouga",
        kind: 0x35,
    },
    Fighter {
        name: "palutena",
        kind: 0x36,
    },
    Fighter {
        name: "pacman",
        kind: 0x37,
    },
    Fighter {
        name: "reflet",
        kind: 0x38,
    },
    Fighter {
        name: "shulk",
        kind: 0x39,
    },
    Fighter {
        name: "koopajr",
        kind: 0x3a,
    },
    Fighter {
        name: "duckhunt",
        kind: 0x3b,
    },
    Fighter {
        name: "ryu",
        kind: 0x3c,
    },
    Fighter {
        name: "ken",
        kind: 0x3d,
    },
    Fighter {
        name: "cloud",
        kind: 0x3e,
    },
    Fighter {
        name: "kamui",
        kind: 0x3f,
    },
    Fighter {
        name: "bayonetta",
        kind: 0x40,
    },
    Fighter {
        name: "inkling",
        kind: 0x41,
    },
    Fighter {
        name: "ridley",
        kind: 0x42,
    },
    Fighter {
        name: "simon",
        kind: 0x43,
    },
    Fighter {
        name: "richter",
        kind: 0x44,
    },
    Fighter {
        name: "krool",
        kind: 0x45,
    },
    Fighter {
        name: "shizue",
        kind: 0x46,
    },
    Fighter {
        name: "gaogaen",
        kind: 0x47,
    },
    Fighter {
        name: "packun",
        kind: 0x51,
    },
    Fighter {
        name: "jack",
        kind: 0x52,
    },
    Fighter {
        name: "brave",
        kind: 0x53,
    },
    Fighter {
        name: "buddy",
        kind: 0x54,
    },
    Fighter {
        name: "dolly",
        kind: 0x55,
    },
    Fighter {
        name: "master",
        kind: 0x56,
    },
    Fighter {
        name: "tantan",
        kind: 0x57,
    },
    Fighter {
        name: "pickel",
        kind: 0x58,
    },
    Fighter {
        name: "edge",
        kind: 0x59,
    },
    Fighter {
        name: "demon",
        kind: 0x5c,
    },
    Fighter {
        name: "trail",
        kind: 0x5d,
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwapButton {
    UpTaunt,
    DownTaunt,
    RightStick,
    LeftStick,
    L,
    R,
    ZL,
    ZR,
    Y,
    X,
}

impl SwapButton {
    pub const ALL: [Self; 10] = [Self::UpTaunt, Self::DownTaunt, Self::RightStick,
        Self::LeftStick, Self::L, Self::R, Self::ZL, Self::ZR, Self::Y, Self::X];

    pub fn next(self) -> Self {
        let index = Self::ALL.iter().position(|&b| b == self).unwrap();
        Self::ALL[(index + 1) % Self::ALL.len()]
    }

    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "up_taunt" => Ok(Self::UpTaunt),
            "down_taunt" => Ok(Self::DownTaunt),
            "right_stick" => Ok(Self::RightStick),
            "left_stick" => Ok(Self::LeftStick),
            "l" | "L" => Ok(Self::L),
            "r" | "R" => Ok(Self::R),
            "zl" | "ZL" => Ok(Self::ZL),
            "zr" | "ZR" => Ok(Self::ZR),
            "y" | "Y" => Ok(Self::Y),
            "x" | "X" => Ok(Self::X),
            _ => Err("swap_button must be up_taunt, down_taunt, right_stick, left_stick, l, r, zl, zr, y or x".into()),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::UpTaunt => "up_taunt",
            Self::DownTaunt => "down_taunt",
            Self::RightStick => "right_stick",
            Self::LeftStick => "left_stick",
            Self::L => "l",
            Self::R => "r",
            Self::ZL => "zl",
            Self::ZR => "zr",
            Self::Y => "y",
            Self::X => "x",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PairConfig {
    pub main: Fighter,
    pub swap: Fighter,
    pub members: [u32; 3],
    pub main_ui_hash: u64,
    pub swap_ui_hash: u64,
    pub swap_costume: u8,
    pub swap_button: SwapButton,
    pub third: Option<(Fighter, u8)>,
    pub direct: bool,
    pub third_button: SwapButton,
}

impl PairConfig {
    pub fn parse(text: &str) -> Result<Self, String> {
        if text.len() > MAX_CONFIG_BYTES {
            return Err("Config exceeds 4096 bytes".into());
        }
        let mut main = None;
        let mut swap = None;
        let mut costume = None;
        let mut button = None;
        for (index, raw) in text.trim_start_matches('\u{feff}').lines().enumerate() {
            let line = raw.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let (key, value) = line
                .split_once('=')
                .ok_or_else(|| format!("Line {}: expected key = \"value\"", index + 1))?;
            let key = key.trim().to_ascii_lowercase();
            let quoted = value.trim();
            let value = quoted
                .strip_prefix('"')
                .and_then(|s| s.strip_suffix('"'))
                .ok_or_else(|| format!("Line {}: value needs double quotes", index + 1))?;
            if value.is_empty()
                || !value
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_')
            {
                return Err(format!("Line {}: invalid value", index + 1));
            }
            let destination = match key.as_str() {
                "main" => &mut main,
                "swap" => &mut swap,
                "swap_costume" => &mut costume,
                "swap_button" => &mut button,
                _ => return Err(format!("Line {}: unknown key {}", index + 1, key)),
            };
            if destination.replace(value.to_ascii_lowercase()).is_some() {
                return Err(format!("Duplicate key: {}", key));
            }
        }
        let main = lookup(&main.ok_or("Missing main")?)?;
        let swap = lookup(&swap.ok_or("Missing swap")?)?;
        if main.kind == swap.kind {
            return Err("Main and swap must be different fighters".into());
        }
        let costume = costume.ok_or("Missing swap_costume (example: \"c06\")")?;
        let digits = costume
            .strip_prefix('c')
            .ok_or("swap_costume must be c00..c127")?;
        if !(2..=3).contains(&digits.len()) || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return Err("swap_costume must be c00..c127".into());
        }
        let swap_costume: u8 = digits
            .parse()
            .map_err(|_| "swap_costume must be c00..c127")?;
        if swap_costume > 127 {
            return Err("swap_costume must be c00..c127".into());
        }
        Ok(Self {
            main,
            swap,
            members: [main.kind, swap.kind, u32::MAX],
            main_ui_hash: main.ui_hash(),
            swap_ui_hash: swap.ui_hash(),
            swap_costume,
            // Existing files and legacy menu URLs retain the confirmed control.
            swap_button: SwapButton::parse(button.as_deref().unwrap_or("up_taunt"))?,
            third: None, direct: false, third_button: SwapButton::DownTaunt,
        })
    }

    pub fn count(&self) -> u32 { if self.third.is_some() { 3 } else { 2 } }
    pub fn alternate_color(&self, kind: u32) -> Option<u32> {
        if kind == self.swap.kind { Some(self.swap_costume as u32) }
        else { self.third.filter(|(f,_)| f.kind == kind).map(|(_,c)| c as u32) }
    }
    pub fn alternate_tag_color(&self, tag: u64) -> Option<u32> {
        if tag >> 56 != 0xc1 { return None; }
        let hash=tag & 0xff_ffff_ffff;
        if hash == self.swap_ui_hash { Some(self.swap_costume as u32) }
        else { self.third.filter(|(f,_)| f.ui_hash() == hash).map(|(_,c)| c as u32) }
    }
    pub fn target(&self, current: u8, first: bool, second: bool) -> Option<u8> {
        if current as u32 >= self.count() || first == second { return None; }
        if !self.direct { return first.then_some((current+1) % self.count() as u8); }
        let target=if first {1} else {2};
        if target >= self.count() as u8 { return None; }
        Some(if current == target {0} else {target})
    }
    // Main's CSS selection is never replaced by the partner setting.
    pub fn costume_for(&self, kind: u32, selected: u32) -> u32 {
        self.alternate_color(kind).unwrap_or(selected)
    }
}

pub fn read_config(reader: impl Read) -> Result<PairConfig, String> {
    let mut text = String::new();
    reader
        .take((MAX_CONFIG_BYTES + 1) as u64)
        .read_to_string(&mut text)
        .map_err(|e| format!("Cannot read UTF-8 config: {}", e))?;
    PairConfig::parse(&text)
}

fn lookup(name: &str) -> Result<Fighter, String> {
    ROSTER
        .iter()
        .copied()
        .find(|f| f.name == name)
        .ok_or_else(|| {
            format!(
                "Unknown or unsupported fighter '{}'; see FIGHTERS.txt",
                name
            )
        })
}

pub fn hash40(text: &str) -> u64 {
    let mut crc = u32::MAX;
    for byte in text.bytes() {
        crc ^= byte as u32;
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & (0u32.wrapping_sub(crc & 1)));
        }
    }
    ((text.len() as u64) << 32) | (!crc as u64)
}

#[cfg(test)]
pub fn default_pair() -> PairConfig {
    PairConfig::parse("main = \"edge\"\nswap = \"demon\"\nswap_costume = \"c00\"").unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn default_matches_confirmed_pair_and_hashes() {
        let p = default_pair();
        assert_eq!(
            PairConfig::parse(include_str!("../package/sd/ultimate/aegis_swap.toml")).unwrap(),
            p
        );
        assert_eq!(p.members, [0x59, 0x5c, u32::MAX]);
        assert_eq!(p.main_ui_hash, 0x0d_6166_8319);
        assert_eq!(p.swap_ui_hash, 0x0e_6ea6_4e18);
    }
    #[test]
    fn ike_css_one_and_sora_six_are_independent() {
        let p =
            PairConfig::parse("Main = \"IKE\"\nSwap = \"TRAIL\"\nswap_costume = \"C06\"").unwrap();
        assert_eq!(p.members, [0x23, 0x5d, u32::MAX]);
        assert_eq!(p.costume_for(0x23, 1), 1);
        assert_eq!(p.costume_for(0x5d, 1), 6);
        assert_eq!(p.costume_for(0x3e, 2), 2);
    }
    #[test]
    fn rejects_bad_names_duplicates_missing_keys_and_self_pairs() {
        for text in [
            "",
            "main=\"ike\"",
            "main=\"ike\"\nswap=\"sora\"\nswap_costume=\"c00\"",
            "main=\"ike\"\nswap=\"ike\"\nswap_costume=\"c00\"",
            "main=\"ike\"\nmain=\"edge\"\nswap=\"trail\"\nswap_costume=\"c00\"",
            "main=\"ike\"\nswap=\"trail\"\nswap_costume=\"c00\"\nextra=\"x\"",
            "main=ike\nswap=\"trail\"\nswap_costume=\"c00\"",
            "main=\"../ike\"\nswap=\"trail\"\nswap_costume=\"c00\"",
        ] {
            assert!(PairConfig::parse(text).is_err(), "{}", text);
        }
    }
    #[test]
    fn rejects_builtin_multi_member_mii_and_invalid_kinds() {
        for name in [
            "popo",
            "nana",
            "ice_climber",
            "ptrainer",
            "pzenigame",
            "pfushigisou",
            "plizardon",
            "element",
            "eflame",
            "elight",
            "miifighter",
            "miiswordsman",
            "miigunner",
            "random",
            "none",
            "all",
        ] {
            assert!(PairConfig::parse(&format!(
                "main=\"ike\"\nswap=\"{}\"\nswap_costume=\"c00\"",
                name
            ))
            .is_err());
        }
    }
    #[test]
    fn costume_bounds_and_syntax_are_strict() {
        for slot in ["c00", "c06", "c08", "c100", "c127"] {
            assert!(PairConfig::parse(&format!(
                "main=\"ike\"\nswap=\"trail\"\nswap_costume=\"{}\"",
                slot
            ))
            .is_ok());
        }
        for slot in ["0", "c1", "c128", "c255", "c999", "c0000", "c-1", "c0x1"] {
            assert!(PairConfig::parse(&format!(
                "main=\"ike\"\nswap=\"trail\"\nswap_costume=\"{}\"",
                slot
            ))
            .is_err());
        }
    }
    #[test]
    fn windows_comments_bom_and_bounded_reads() {
        assert!(PairConfig::parse("\u{feff}# test\r\n main = \"edge\" # Sephiroth\r\nswap=\"demon\"\r\nswap_costume=\"c00\"\r\n").is_ok());
        assert!(read_config(vec![b'#'; MAX_CONFIG_BYTES + 1].as_slice()).is_err());
        assert!(read_config([0xff, 0xfe].as_slice()).is_err());
    }
    #[test]
    fn every_roster_entry_is_unique_and_roundtrips() {
        for (i, f) in ROSTER.iter().enumerate() {
            assert!(f.kind < 128);
            for g in &ROSTER[i + 1..] {
                assert_ne!(f.name, g.name);
                assert_ne!(f.kind, g.kind);
                assert_ne!(f.ui_hash(), g.ui_hash());
            }
            let other = if f.name == "ike" { "trail" } else { "ike" };
            assert!(PairConfig::parse(&format!(
                "main=\"{}\"\nswap=\"{}\"\nswap_costume=\"c06\"",
                f.name, other
            ))
            .is_ok());
        }
    }
}
