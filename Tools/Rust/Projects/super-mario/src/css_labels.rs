//! Solo names belong to the native card renderer (including CSK overrides).
//! An added fighter can be natively confirmed while EIA's draft stays Main.
use crate::css_state::Phase;

pub fn native_solo_name(phase: Phase, native_ready: bool) -> bool {
    match phase {
        Phase::Main => native_ready,
        Phase::Ready { partner: None, .. } => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::css_state::Selection;
    use crate::config::ROSTER;

    fn pick(index: usize) -> Selection {
        let fighter = ROSTER[index];
        let tag = 0xc100_0000_0000_0000 | fighter.ui_hash();
        Selection { tag, actual_tag: tag, color: 104, fighter }
    }

    #[test]
    fn confirmed_native_added_fighter_keeps_its_name_without_stock_roster_lookup() {
        assert!(native_solo_name(Phase::Main, true));
    }

    #[test]
    fn unconfirmed_main_keeps_selection_prompt() {
        assert!(!native_solo_name(Phase::Main, false));
    }

    #[test]
    fn same_fighter_solo_uses_native_name_including_costume_overrides() {
        for ready in [false, true] {
            assert!(native_solo_name(Phase::Ready { main: pick(0), partner: None }, ready));
        }
    }

    #[test]
    fn partner_and_duo_labels_remain_owned_by_eia() {
        for ready in [false, true] {
            assert!(!native_solo_name(Phase::Partner { main: pick(0) }, ready));
            assert!(!native_solo_name(Phase::Ready { main: pick(0), partner: Some(pick(1)) }, ready));
        }
    }

    #[test]
    fn frontend_restores_label_only_prompts_using_exact_native_selection() {
        let source = include_str!("css_frontend.rs");
        assert!(source.contains("custom_visual[port] || custom_label[port]"));
        assert!(source.contains("crate::css_labels::native_solo_name(player.phase, byte(panel, 0x6bd) != 0)"));
        assert!(source.contains("redraw(card, pointer(panel, 0x200) as u64, pointer(panel, 0x208) as u64,"));
        assert!(source.contains("byte(panel, 0x210) as u32, byte(panel, 0x6c2) as u32, 1)"));
    }
}
