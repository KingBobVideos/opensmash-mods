//! Pointer-free Ready validation shared by early input gates and final loading.
use crate::css_state::{Draft, MatchLineup, Phase, PLAYER_COUNT};

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Observation {
    /// Identity comparison only; never dereferenced by validation.
    pub panel_identity: usize,
    pub ready: bool,
    pub participating: bool,
    pub selected_kind: Option<u32>,
    pub random: bool,
}

/// Random may be visible while the actual tag is already resolved, or vice versa.
pub fn random_selection(tag: u64, actual_tag: u64) -> bool {
    [tag, actual_tag].into_iter().any(|value|
        value >> 56 == 0xc1 && value & 0xff_ffff_ffff == 0x0f_d5f7_fa78)
}

/// Read-only: a rejected Start must not discard either player's selections.
pub fn validate(draft: &Draft, slots: &[Observation; PLAYER_COUNT]) -> Result<MatchLineup, String> {
    // CPUs need not share the human token-ready bit. Block solo Random too.
    if slots.iter().any(|p| p.participating && p.random) {
        return Err("Choose a fighter for Random slots".into());
    }
    if draft.players.iter().any(|p| matches!(p.phase, Phase::Partner {..} | Phase::Third {..})) {
        return Err("Finish choosing each partner before starting".into());
    }
    let lineup = draft.match_lineup().map_err(str::to_owned)?;
    for (port, pair) in &lineup.pairs {
        if slots.iter().enumerate().any(|(other, slot)|
            other != *port && slot.participating && slot.ready &&
            slot.selected_kind == Some(pair.main.kind)) {
            return Err(format!("Player {}'s main is also selected by another player or CPU", port + 1));
        }
    }
    Ok(lineup)
}

/// Editing a CPU bypasses human token placement. Clear/update a warning on
/// those edits too, but do not show a new warning before a Ready attempt.
pub fn refresh_warning(warning: &mut Option<String>, draft: &Draft, slots: &[Observation; PLAYER_COUNT]) {
    if warning.is_some() { *warning = validate(draft, slots).err(); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ROSTER;
    use crate::css_state::Selection;

    fn pick(name: &str) -> Selection {
        let fighter = ROSTER.iter().find(|f| f.name == name).unwrap();
        let tag = 0xc100_0000_0000_0000 | fighter.ui_hash();
        Selection::from_native(tag, tag, 0).unwrap()
    }
    fn duo(draft: &mut Draft, port: usize, main: &str, partner: &str) {
        draft.select(port, pick(main)).unwrap();
        draft.select(port, pick(partner)).unwrap();
    }
    fn named(name: &str) -> Observation {
        Observation { ready: true, participating: true,
            selected_kind: Some(pick(name).fighter.kind), ..Observation::default() }
    }
    fn random() -> Observation {
        Observation { ready: true, participating: true, random: true, ..Observation::default() }
    }

    #[test]
    fn reported_duos_reject_random_without_changing_the_draft() {
        for (main, partner) in [("mario", "metaknight"), ("marth", "ike"), ("sonic", "demon")] {
            let mut draft = Draft::default();
            duo(&mut draft, 0, main, partner);
            let before = draft.clone();
            let mut slots = [Observation::default(); PLAYER_COUNT];
            slots[0] = named(main);
            slots[1] = random();
            for _ in 0..5 {
                assert_eq!(validate(&draft, &slots).unwrap_err(), "Choose a fighter for Random slots");
                assert_eq!(draft, before);
            }
            slots[1] = named("kirby");
            assert_eq!(validate(&draft, &slots).unwrap(), before.match_lineup().unwrap());
        }
    }

    #[test]
    fn random_blocks_solo_and_empty_eia_drafts_too() {
        let mut draft = Draft::default();
        draft.select(0, pick("mario")).unwrap();
        draft.solo(0);
        let mut slots = [random(); PLAYER_COUNT];
        slots[0] = named("mario");
        assert!(validate(&draft, &slots).is_err());
        assert!(validate(&Draft::default(), &slots).is_err());
        slots = [Observation::default(); PLAYER_COUNT];
        slots[0] = named("mario");
        assert!(validate(&draft, &slots).unwrap().pairs.is_empty());
    }

    #[test]
    fn p2_duo_and_random_in_any_other_slot_are_guarded() {
        for port in 0..PLAYER_COUNT {
            if port == 1 { continue; }
            let mut draft = Draft::default();
            duo(&mut draft, 1, "ike", "marth");
            let mut slots = [Observation::default(); PLAYER_COUNT];
            slots[1] = named("ike");
            slots[port] = random();
            assert!(validate(&draft, &slots).is_err());
            slots[port].participating = false;
            assert!(validate(&draft, &slots).is_ok());
            slots[port].participating = true;
            slots[port].ready = false;
            assert!(validate(&draft, &slots).is_err());
        }
    }

    #[test]
    fn random_checks_both_tags_but_does_not_block_named_or_empty_slots() {
        let random = 0xc100_0000_0000_0000 | crate::config::hash40("ui_chara_random");
        let mario = pick("mario").tag;
        assert!(random_selection(random, mario));
        assert!(random_selection(mario, random));
        assert!(random_selection(random | 0x0012_3400_0000_0000, mario));
        assert!(!random_selection(mario, mario));
        assert!(!random_selection(0, 0));
        assert!(!random_selection(random & 0xff_ffff_ffff, mario));
    }

    #[test]
    fn cancelling_after_rejected_start_still_edits_only_that_player() {
        let mut draft = Draft::default();
        duo(&mut draft, 0, "ike", "marth");
        duo(&mut draft, 1, "kirby", "demon");
        let p2 = draft.players[1];
        let mut slots = [Observation::default(); PLAYER_COUNT];
        slots[2] = random();
        assert!(validate(&draft, &slots).is_err());
        draft.cancel(0);
        assert!(matches!(draft.players[0].phase, Phase::Partner {..}));
        assert_eq!(draft.players[1], p2);
        draft.cancel(0);
        assert_eq!(draft.players[0].phase, Phase::Main);
        assert_eq!(draft.players[1], p2);
    }

    #[test]
    fn incomplete_partner_blocks_start_but_completing_it_recovers() {
        let mut draft = Draft::default();
        draft.select(0, pick("mario")).unwrap();
        let slots = [Observation::default(); PLAYER_COUNT];
        assert_eq!(validate(&draft, &slots).unwrap_err(), "Finish choosing each partner before starting");
        draft.select(0, pick("metaknight")).unwrap();
        assert!(validate(&draft, &slots).is_ok());
    }

    #[test]
    fn duplicate_main_on_cpu_rejects_and_recovers_without_rebuilding_duo() {
        let mut draft = Draft::default();
        duo(&mut draft, 0, "mario", "metaknight");
        let mut slots = [Observation::default(); PLAYER_COUNT];
        slots[0] = named("mario");
        slots[1] = named("mario");
        assert!(validate(&draft, &slots).unwrap_err().contains("also selected"));
        slots[1] = named("luigi");
        assert_eq!(validate(&draft, &slots).unwrap(), draft.match_lineup().unwrap());
    }

    #[test]
    fn overlapping_duos_are_rejected_even_if_the_draft_was_loaded_directly() {
        let mut draft = Draft::default();
        duo(&mut draft, 0, "ike", "marth");
        draft.players[1].phase = Phase::Ready { main: pick("kirby"), partner: Some(pick("marth")) };
        assert!(validate(&draft, &[Observation::default(); PLAYER_COUNT]).is_err());
        draft.players[1].phase = Phase::Ready { main: pick("kirby"), partner: Some(pick("demon")) };
        assert_eq!(validate(&draft, &[Observation::default(); PLAYER_COUNT]).unwrap().pairs.len(), 2);
    }

    #[test]
    fn warning_clears_on_cpu_edit_and_does_not_appear_before_start() {
        let mut draft = Draft::default();
        duo(&mut draft, 0, "mario", "metaknight");
        let mut slots = [Observation::default(); PLAYER_COUNT];
        slots[1] = random();
        let mut warning = None;
        refresh_warning(&mut warning, &draft, &slots);
        assert!(warning.is_none());
        warning = validate(&draft, &slots).err();
        assert!(warning.is_some());
        slots[1] = named("mario");
        refresh_warning(&mut warning, &draft, &slots);
        assert!(warning.as_ref().unwrap().contains("also selected"));
        slots[1] = named("luigi");
        refresh_warning(&mut warning, &draft, &slots);
        assert!(warning.is_none());
    }

    #[test]
    fn native_wiring_keeps_both_early_gates_and_final_validation() {
        let source = include_str!("css_frontend.rs");
        assert!(source.contains("#[skyline::hook(offset = 0x01a2_ba04, inline)]"));
        assert!(source.contains("#[skyline::hook(offset = 0x01a2_bb44, inline)]"));
        assert!(source.contains("skyline::install_hooks!(update_css, place_token, ready_banner_precheck, ready_start_precheck)"));
        assert!(source.contains("css_ready::validate(&guard.draft, &guard.observations)"));
        assert!(source.contains("snapshot().and_then(|lineup| crate::css_loading::commit(lineup))"));
        let early = source.split("unsafe fn allow_ready_request").nth(1).unwrap()
            .split("unsafe fn cancel_partner_choice").next().unwrap();
        assert!(!early.contains(".write("), "Early guard must not rewrite native queues/latches/inputs");
        assert!(!early.contains("css_loading::commit"), "Keep loader publication at its existing boundary");
        assert!(early.contains("ctx.registers[8].set_w(u32::MAX)"));
        assert!(early.contains("ctx.registers[8].set_w(0)"));
    }
}
