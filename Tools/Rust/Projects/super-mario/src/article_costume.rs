use crate::config::PairConfig;

// 13.0.5's native weapon resource-owner table, read by game/param animcmd.
// These are RESOURCE owners, not controller owners. No cloned-article claim.
pub const WEAPON_OWNER_TABLE: usize = 0x0455_e7e4;
pub const WEAPON_KIND_COUNT: u32 = 0x267;
pub const OWNER_TABLE_FNV64: u64 = 0xbddb_2841_b3fe_1933;
pub const RESOURCE_MANAGER_GLOBAL: usize = 0x0532_4680;

pub fn fnv64(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &byte| {
        (hash ^ byte as u64).wrapping_mul(0x100_0000_01b3)
    })
}

// Native high bits encode special ownership or an explicit article color.
// Do not reinterpret them as ordinary player IDs, or change their color.
pub fn partner_article_color(
    settings: &PairConfig,
    encoded_entry: u32,
    exact_loader: bool,
    resource_owner: Option<u32>,
) -> Option<u32> {
    if encoded_entry < 8 && exact_loader {
        resource_owner.and_then(|k| settings.alternate_color(k))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::default_pair;

    #[test]
    fn c06_partner_articles_keep_c06_for_all_normal_player_entries() {
        let mut settings = default_pair();
        settings.swap_costume = 6;
        for entry in 0..8 {
            assert_eq!(
                partner_article_color(&settings, entry, true, Some(0x5c)),
                Some(6)
            );
        }
    }

    #[test]
    fn main_shared_element_unrelated_and_standalone_articles_are_untouched() {
        let settings = default_pair();
        for owner in [Some(0x59), Some(0x75), Some(0), Some(0x5d), None] {
            assert_eq!(partner_article_color(&settings, 0, true, owner), None);
        }
        assert_eq!(partner_article_color(&settings, 0, false, Some(0x5c)), None);
    }

    #[test]
    fn explicit_article_colors_and_invalid_entries_are_not_overridden() {
        let settings = default_pair();
        for entry in [8, 9, 0x7ff, 0x2000_0000, 0x4000_0000, 0x8000_0000, u32::MAX] {
            assert_eq!(
                partner_article_color(&settings, entry, true, Some(0x5c)),
                None
            );
        }
    }

    #[test]
    fn every_accepted_costume_is_preserved_without_zero_fallback() {
        let mut settings = default_pair();
        for color in 0..=127 {
            settings.swap_costume = color;
            assert_eq!(
                partner_article_color(&settings, 0, true, Some(0x5c)),
                Some(color as u32)
            );
        }
    }

    #[test]
    fn another_pair_uses_its_configured_owner_not_hard_coded_kazuya() {
        let settings =
            PairConfig::parse("main=\"ike\"\nswap=\"trail\"\nswap_costume=\"c06\"").unwrap();
        assert_eq!(
            partner_article_color(&settings, 1, true, Some(0x5d)),
            Some(6)
        );
        assert_eq!(partner_article_color(&settings, 1, true, Some(0x5c)), None);
        assert_eq!(
            partner_article_color(&settings, 1, true, Some(settings.main.kind)),
            None
        );
    }

    #[test]
    fn owner_table_digest_uses_standard_fnv1a64() {
        assert_eq!(fnv64(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv64(b"hello"), 0xa430_d846_80aa_bd0b);
    }
}
