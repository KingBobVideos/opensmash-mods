//! Costume correction for the native battle-HUD request state machine.
use crate::config::PairConfig;

// Diagnostic deduplication only, never an ownership/resource key.
pub fn report_key(tag: u64, color: u32, ours: bool, member: u32) -> u64 {
    (tag & 0xff_ffff_ffff)
        | (((color & 0xffff) as u64) << 40)
        | (((member & 0x7f) as u64) << 56)
        | ((ours as u64) << 63)
}

// Never infer ownership from the portrait's character alone: a standalone
// copy of the partner must keep its own CSS costume. Main portraits and native
// special identities also remain untouched. Added slots are not folded to 0..7.
pub fn corrected_color(
    pair: &PairConfig,
    custom_two_body_entry: bool,
    resolved_tag: u64,
    native_color: u32,
) -> Option<u32> {
    let wanted = pair.alternate_tag_color(resolved_tag)?;
    (custom_two_body_entry
        && resolved_tag >> 56 == 0xc1
        && native_color != wanted)
        .then_some(wanted)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::default_pair;

    #[test]
    fn diagnostics_distinguish_rejection_equal_color_and_member_changes() {
        let tag = 0xc100_740e_6ea6_4e18;
        let key = report_key(tag, 0, false, u32::MAX);
        assert_ne!(key, report_key(tag, 8, false, u32::MAX));
        assert_ne!(key, report_key(tag, 0, true, u32::MAX));
        assert_ne!(report_key(tag, 8, true, 0), report_key(tag, 8, true, 1));
        assert_ne!(report_key(tag, 8, true, 1), report_key(tag + 1, 8, true, 1));
    }

    #[test]
    fn uses_exact_configured_slot_including_added_slots() {
        let mut pair = default_pair();
        let tag = 0xc123_4500_0000_0000 | pair.swap_ui_hash;
        for color in [0, 1, 6, 8, 9, 15, 100, 255] {
            pair.swap_costume = color;
            assert_eq!(corrected_color(&pair, true, tag, 999), Some(color as u32));
            assert_eq!(corrected_color(&pair, true, tag, color as u32), None);
        }
    }

    #[test]
    fn leaves_main_standalone_partner_and_other_ui_domains_alone() {
        let mut pair = default_pair();
        pair.swap_costume = 8;
        let tag = 0xc100_0000_0000_0000 | pair.swap_ui_hash;
        assert_eq!(corrected_color(&pair, false, tag, 0), None);
        assert_eq!(
            corrected_color(&pair, true, 0xc100_0000_0000_0000 | pair.main_ui_hash, 6),
            None
        );
        assert_eq!(corrected_color(&pair, true, pair.swap_ui_hash, 0), None);
        assert_eq!(
            corrected_color(&pair, true, 0x7f00_0000_0000_0000 | pair.swap_ui_hash, 0),
            None
        );
    }

    #[test]
    fn requested_correction_is_idempotent_and_does_not_depend_on_active_member() {
        let mut pair = default_pair();
        pair.swap_costume = 8;
        let tag = 0xc100_7400_0000_0000 | pair.swap_ui_hash;
        let corrected = corrected_color(&pair, true, tag, 0).unwrap();
        assert_eq!(corrected, 8);
        assert_eq!(corrected_color(&pair, true, tag, corrected), None);
        // UI can queue the incoming partner before gameplay changes members.
        // Its resolved tag (not frame timing) determines which costume to use.
    }
}
