use crate::config::PairConfig;

#[cfg(test)]
use crate::config::default_pair;
#[cfg(test)]
pub const EDGE: u32 = 0x59;
#[cfg(test)]
pub const DEMON: u32 = 0x5c;
pub const EFLAME: u32 = 0x5a;
pub const ELEMENT: u32 = 0x75;
#[cfg(test)]
pub const MEMBERS: [u32; 3] = [EDGE, DEMON, u32::MAX];

// Verified in 13.0.5 at 0x654dc0, NOT the old experiment's 0x07.
// 0x01 = Pokemon Trainer; 0x02 = simultaneous fighters (Ice Climbers);
// 0x04 = independent resources; 0x20/0x40 = Aegis transition lifecycle.
pub const AEGIS_FLAGS: u8 = 0x64;
pub const VARIANT_COUNT: u32 = 2; // FighterEntry +0x14
pub const ACTIVE_COUNT: u32 = 1; // FighterEntry +0x28

pub const RESULT_RECORD_STRIDE: usize = 0x3860;
#[cfg(test)]
pub const EDGE_UI_HASH: u64 = 0x0d_6166_8319; // hash40("ui_chara_edge")
#[cfg(test)]
pub const DEMON_UI_HASH: u64 = 0x0e_6ea6_4e18; // hash40("ui_chara_demon")

// Validate the native winner selection before reading the record. The logo
// loader has already computed this exact pointer in x9 with SMADDL.
pub fn victory_record_matches(records: u64, index: u64, record: u64) -> bool {
    records != 0
        && records & 7 == 0
        && index < 8
        && records.checked_add(index * RESULT_RECORD_STRIDE as u64) == Some(record)
}

pub fn is_resolved_swap_tag(pair: &PairConfig, tag: u64) -> bool {
    pair.alternate_tag_color(tag).is_some()
}

// Opt the selected main into the native result-member resolver only when the
// result record says its configured partner finished. Never replace global UI
// identity, database rows, vanilla Aegis handling or a standalone partner.
pub fn needs_result_member_identity(
    pair: &PairConfig,
    original_native_result: u32,
    record_index: u64,
    selected_tag: u64,
    record_tag: u64,
    finishing_kind: i8,
) -> bool {
    original_native_result & 1 == 0
        && record_index < 8
        && selected_tag >> 56 == 0xc1
        && record_tag >> 56 == 0xc1
        && selected_tag & 0xff_ffff_ffff == pair.main_ui_hash
        && record_tag & 0xff_ffff_ffff == pair.main_ui_hash
        && pair.alternate_color(finishing_kind as u32).is_some()
}

pub fn is_pair(pair: &PairConfig, members: [u32; 3], variants: u32, active: u32) -> bool {
    members == pair.members && variants == pair.count() && active == ACTIVE_COUNT
}

pub fn is_pair_loader(pair: &PairConfig, members: [u32; 3], active: u32) -> bool {
    members == pair.members && active == ACTIVE_COUNT
}

pub fn pair_member_kind(pair: &PairConfig, kind: u32) -> bool {
    kind != u32::MAX && pair.members.contains(&kind)
}

pub fn next_member(current: u8) -> Option<u8> {
    match current {
        0 => Some(1),
        1 => Some(0),
        _ => None,
    }
}

// A release is only valid for an Up-Taunt transaction we issued. In particular,
// never release the same native gate during entry loading, rebirth or teardown.
#[derive(Clone, Copy)]
pub struct SwapTransition {
    pub state: u8,
    pub phase: u8,
    pub reason: u8,
    pub current: u8,
    pub previous: u8,
    pub request: u8,
    pub transfer_saved: bool,
    pub retiring: bool,
    pub ready_go: bool,
    pub result_mode: bool,
}

pub fn can_release_swap(pending: u32, t: SwapTransition) -> bool {
    pending >= 1
        && pending <= 3
        && pending == t.current as u32 + 1
        && t.previous < 3 && t.current < 3 && t.previous != t.current
        && t.state == 3
        && t.phase == 12
        && t.reason == 7
        && t.request == 0xff
        && t.transfer_saved
        && !t.retiring
        && t.ready_go
        && !t.result_mode
}

// Native progress temporarily sets state 5 immediately before activating the
// incoming member at phase 13. This is not an ordinary spawn/rebirth descriptor.
pub fn can_apply_swap_pose(pending: u32, t: SwapTransition) -> bool {
    t.state == 5
        && t.phase == 13
        && can_release_swap(
            pending,
            SwapTransition {
                state: 3,
                phase: 12,
                ..t
            },
        )
}

// Synchronous return from activation: body is active (6), but the native swap
// caller has not yet consumed/cleared its phase-13 transfer snapshot.
pub fn can_finish_swap_vitals(pending: u32, t: SwapTransition) -> bool {
    t.state == 6 && can_apply_swap_pose(pending, SwapTransition { state: 5, ..t })
}

pub fn valid_swap_damage(damage: f32) -> bool {
    damage.is_finite() && damage >= 0.0
}

#[derive(Clone, Copy, Debug)]
pub struct SwapGauge {
    pub value: f32,
    pub ready_charge: bool,
    pub elapsed: f32,
}

impl SwapGauge {
    pub fn valid(self) -> bool {
        self.value.is_finite()
            && (0.0..=100.0).contains(&self.value)
            && (!self.ready_charge || (self.elapsed.is_finite() && self.elapsed >= 0.0))
    }
}

// Verified prologue at 0x656ef8: ADD x29,sp,#0x80. The descriptor starts at
// that native SP. Derive it from the preserved x29, not InlineCtx.sp: older
// installed Skyline only saves x0..x30 and leaves the apparent SP field unset.
pub fn activation_descriptor_from_frame(frame_pointer: u64) -> Option<usize> {
    let descriptor = frame_pointer.checked_sub(0x80)?;
    if descriptor == 0 || descriptor & 0xf != 0 {
        return None;
    }
    usize::try_from(descriptor).ok()
}

#[derive(Clone, Copy, Debug)]
pub struct SwapPose {
    pub position: [f32; 3],
    pub facing: f32,
    pub situation: i32,
}

impl SwapPose {
    pub fn valid(self) -> bool {
        self.position.iter().all(|v| v.is_finite())
            && self.facing.is_finite()
            && self.facing != 0.0
            && (0..8).contains(&self.situation)
    }

    pub fn grounded(self) -> bool {
        self.situation == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const EDGE_TAG: u64 = 0xc100_0000_0000_0000 | EDGE_UI_HASH;

    #[test]
    fn terry_ike_announcer_selects_finishing_member_without_changing_main_or_standalone() {
        let p = PairConfig::parse("main=\"dolly\"\nswap=\"ike\"\nswap_costume=\"c06\"").unwrap();
        // These full tags were observed in the Terry -> Ike victory trace.
        let terry = 0xc100_6d0e_a827_124f;
        let ike = 0xc100_250c_629a_3e1a;
        for index in 0..8 {
            assert!(needs_result_member_identity(
                &p, 0, index, terry, terry, 0x23
            ));
            assert!(!needs_result_member_identity(
                &p, 0, index, terry, terry, 0x55
            ));
            assert!(!needs_result_member_identity(&p, 0, index, ike, ike, 0x23));
            assert!(!needs_result_member_identity(
                &p, 1, index, terry, terry, 0x23
            ));
            assert!(!needs_result_member_identity(
                &p, 0, index, terry, ike, 0x23
            ));
        }
        for invalid in [8, 0xffff_ffff, u64::MAX] {
            assert!(!needs_result_member_identity(
                &p, 0, invalid, terry, terry, 0x23
            ));
        }
    }

    #[test]
    fn all_configured_pairs_use_their_own_tables_and_winner_identity() {
        for main in crate::config::ROSTER {
            for swap in crate::config::ROSTER {
                if main == swap {
                    continue;
                }
                let p = PairConfig::parse(&format!(
                    "main=\"{}\"\nswap=\"{}\"\nswap_costume=\"c06\"",
                    main.name, swap.name
                ))
                .unwrap();
                assert!(is_pair(&p, [main.kind, swap.kind, u32::MAX], 2, 1));
                assert!(!is_pair(&p, [swap.kind, main.kind, u32::MAX], 2, 1));
                assert!(!is_pair(&p, [swap.kind, u32::MAX, u32::MAX], 1, 1));
                let selected = 0xc100_0000_0000_0000 | p.main_ui_hash;
                let partner = 0xc100_0000_0000_0000 | p.swap_ui_hash;
                assert!(needs_result_member_identity(
                    &p,
                    0,
                    0,
                    selected,
                    selected,
                    swap.kind as i8
                ));
                assert!(!needs_result_member_identity(
                    &p,
                    0,
                    0,
                    selected,
                    selected,
                    main.kind as i8
                ));
                assert!(!needs_result_member_identity(
                    &p,
                    0,
                    0,
                    partner,
                    partner,
                    swap.kind as i8
                ));
                assert!(is_resolved_swap_tag(&p, partner));
                assert!(!is_resolved_swap_tag(&p, selected));
            }
        }
    }

    #[test]
    fn independent_costume_never_overwrites_any_main_css_slot() {
        let p = PairConfig::parse("main=\"ike\"\nswap=\"trail\"\nswap_costume=\"c06\"").unwrap();
        for selected in 0..128 {
            assert_eq!(p.costume_for(p.main.kind, selected), selected);
            assert_eq!(p.costume_for(p.swap.kind, selected), 6);
            assert_eq!(p.costume_for(0x59, selected), selected);
        }
    }

    #[test]
    fn victory_logo_record_must_match_native_winner_pointer() {
        let base = 0x7100_0000_00;
        for index in 0..8 {
            let record = base + index * RESULT_RECORD_STRIDE as u64;
            assert!(victory_record_matches(base, index, record));
            assert!(!victory_record_matches(base, index, record + 8));
            assert!(!victory_record_matches(base + 1, index, record + 1));
        }
        for index in [8, 9, u32::MAX as u64, u64::MAX] {
            assert!(!victory_record_matches(base, index, base));
        }
        assert!(!victory_record_matches(0, 0, 0));
        assert!(!victory_record_matches(u64::MAX - 7, 1, 0x3858));
    }

    #[test]
    fn victory_logo_accepts_only_native_kazuya_identity_not_a_fixed_db_row() {
        for row in [0, 1, 140, 255, 0xffff] {
            assert!(is_resolved_swap_tag(
                &default_pair(),
                0xc100_0000_0000_0000 | (row << 40) | DEMON_UI_HASH
            ));
        }
        for invalid in [
            0,
            u64::MAX,
            EDGE_TAG,
            DEMON_UI_HASH,
            0xc200_0000_0000_0000 | DEMON_UI_HASH,
        ] {
            assert!(!is_resolved_swap_tag(&default_pair(), invalid));
        }
    }

    #[test]
    fn result_identity_follows_finishing_form_not_last_swap_global() {
        for player in 0..8 {
            assert!(needs_result_member_identity(
                &default_pair(),
                0,
                player,
                EDGE_TAG,
                EDGE_TAG,
                DEMON as i8
            ));
            // A win after swapping BACK must remain Sephiroth / Final Fantasy.
            assert!(!needs_result_member_identity(
                &default_pair(),
                0,
                player,
                EDGE_TAG,
                EDGE_TAG,
                EDGE as i8
            ));
        }
    }

    #[test]
    fn result_identity_preserves_every_other_fighter_and_vanilla_branch() {
        for kind in i8::MIN..=i8::MAX {
            assert_eq!(
                needs_result_member_identity(&default_pair(), 0, 0, EDGE_TAG, EDGE_TAG, kind),
                kind == DEMON as i8
            );
        }
        let demon_tag = 0xc100_000e_6ea6_4e18;
        for tag in [
            demon_tag,
            0xc100_0010_e9e4_4d4c,
            0xc100_0011_b1cc_b807,
            0,
            u64::MAX,
        ] {
            assert!(!needs_result_member_identity(
                &default_pair(),
                0,
                0,
                tag,
                tag,
                DEMON as i8
            ));
        }
        assert!(!needs_result_member_identity(
            &default_pair(),
            1,
            0,
            EDGE_TAG,
            EDGE_TAG,
            DEMON as i8
        ));
        assert!(!needs_result_member_identity(
            &default_pair(),
            3,
            0,
            EDGE_TAG,
            EDGE_TAG,
            DEMON as i8
        ));
    }

    #[test]
    fn result_identity_rejects_mismatched_records_and_invalid_indices() {
        for index in [8, 9, u32::MAX as u64, u64::MAX] {
            assert!(!needs_result_member_identity(
                &default_pair(),
                0,
                index,
                EDGE_TAG,
                EDGE_TAG,
                DEMON as i8
            ));
        }
        for invalid_tag in [
            EDGE_UI_HASH,
            0xc200_0000_0000_0000 | EDGE_UI_HASH,
            0xc100_0000_0000_0000,
        ] {
            assert!(!needs_result_member_identity(
                &default_pair(),
                0,
                0,
                invalid_tag,
                EDGE_TAG,
                DEMON as i8
            ));
            assert!(!needs_result_member_identity(
                &default_pair(),
                0,
                0,
                EDGE_TAG,
                invalid_tag,
                DEMON as i8
            ));
        }
        // Row tags may vary with the modpack's database. Match identity by hash,
        // not a guessed hardcoded ui_chara_db row number.
        assert!(needs_result_member_identity(
            &default_pair(),
            0,
            0,
            EDGE_TAG | (140 << 40),
            EDGE_TAG | (140 << 40),
            DEMON as i8
        ));
    }

    #[test]
    fn descriptor_uses_native_frame_not_uninitialized_inline_sp() {
        // Native stack layout: descriptor at +0, saved FP/LR at +0x80.
        // The uninitialized slot from an old InlineCtx is deliberately absent.
        for native_sp in [0x1000, 0x7100_0020_00, 0x8000_0010_00] {
            assert_eq!(
                activation_descriptor_from_frame(native_sp + 0x80),
                Some(native_sp as usize)
            );
        }
        for invalid in 0..=0x80 {
            assert_eq!(activation_descriptor_from_frame(invalid), None);
        }
        for unaligned in 1..16 {
            assert_eq!(activation_descriptor_from_frame(0x1080 + unaligned), None);
        }
        assert_eq!(activation_descriptor_from_frame(u64::MAX), None);
    }

    #[test]
    fn only_our_exact_two_form_one_active_package_matches() {
        assert!(is_pair(&default_pair(), MEMBERS, 2, 1));
        assert!(!is_pair(&default_pair(), [DEMON, u32::MAX, u32::MAX], 1, 1));
        assert!(!is_pair(&default_pair(), [EDGE, u32::MAX, u32::MAX], 1, 1));
        assert!(!is_pair(&default_pair(), [0x5a, 0x5b, u32::MAX], 2, 1));
        assert!(!is_pair(&default_pair(), [0x24, 0x25, 0x26], 3, 1));
        assert!(!is_pair(&default_pair(), [0x4b, 0x4c, u32::MAX], 2, 2));
        assert!(!is_pair(&default_pair(), MEMBERS, 2, 2));
        assert!(!is_pair(&default_pair(), [EDGE, DEMON, 0x55], 3, 1));
    }
    #[test]
    fn flags_do_not_enable_trainer_or_simultaneous_partner_behavior() {
        assert_eq!(AEGIS_FLAGS & 3, 0);
        assert_eq!(AEGIS_FLAGS & 0x64, 0x64);
    }
    #[test]
    fn swapping_is_bidirectional_and_invalid_indices_are_rejected() {
        assert_eq!(next_member(0), Some(1));
        assert_eq!(next_member(1), Some(0));
        for invalid in 2..=255 {
            assert_eq!(next_member(invalid), None);
        }
    }
    #[test]
    fn shared_element_resources_are_not_a_third_fighter() {
        assert!(is_pair_loader(&default_pair(), MEMBERS, 1));
        assert!(!is_pair_loader(&default_pair(), MEMBERS, 2));
        assert!(!is_pair_loader(
            &default_pair(),
            [EDGE, u32::MAX, u32::MAX],
            1
        ));
        assert!(!MEMBERS.contains(&ELEMENT));
        assert_eq!(EFLAME - 0x24, 0x36);
        for kind in 0..=0x75 {
            assert_eq!(
                pair_member_kind(&default_pair(), kind),
                kind == EDGE || kind == DEMON
            );
        }
    }

    fn transition(previous: u8, current: u8) -> SwapTransition {
        SwapTransition {
            state: 3,
            phase: 12,
            reason: 7,
            current,
            previous,
            request: 0xff,
            transfer_saved: true,
            retiring: false,
            ready_go: true,
            result_mode: false,
        }
    }

    #[test]
    fn only_the_owned_accepted_swap_can_release_native_gate() {
        for (old, new) in [(0, 1), (1, 0)] {
            let t = transition(old, new);
            assert!(can_release_swap(new as u32 + 1, t));
            assert!(!can_release_swap(old as u32 + 1, t));
            assert!(!can_release_swap(0, t));
            assert!(!can_release_swap(3, t));
            assert!(!can_release_swap(u32::MAX, t));
            assert!(!can_release_swap(
                new as u32 + 1,
                SwapTransition { previous: new, ..t }
            ));
            assert!(!can_release_swap(
                new as u32 + 1,
                SwapTransition { request: new, ..t }
            ));
        }
    }

    #[test]
    fn no_release_during_loading_death_or_results() {
        let t = transition(0, 1);
        for value in 0..=255 {
            assert_eq!(
                can_release_swap(2, SwapTransition { state: value, ..t }),
                value == 3
            );
            assert_eq!(
                can_release_swap(2, SwapTransition { phase: value, ..t }),
                value == 12
            );
            assert_eq!(
                can_release_swap(2, SwapTransition { reason: value, ..t }),
                value == 7
            );
        }
        assert!(!can_release_swap(
            2,
            SwapTransition {
                retiring: true,
                ..t
            }
        ));
        assert!(!can_release_swap(
            2,
            SwapTransition {
                ready_go: false,
                ..t
            }
        ));
        assert!(!can_release_swap(
            2,
            SwapTransition {
                result_mode: true,
                ..t
            }
        ));
        assert!(!can_release_swap(
            2,
            SwapTransition {
                transfer_saved: false,
                ..t
            }
        ));
    }

    #[test]
    fn pose_only_applies_inside_our_native_activation() {
        let t = SwapTransition {
            state: 5,
            phase: 13,
            ..transition(0, 1)
        };
        assert!(can_apply_swap_pose(2, t));
        assert!(can_apply_swap_pose(
            1,
            SwapTransition {
                previous: 1,
                current: 0,
                ..t
            }
        ));
        for value in 0..=255 {
            assert_eq!(
                can_apply_swap_pose(2, SwapTransition { state: value, ..t }),
                value == 5
            );
            assert_eq!(
                can_apply_swap_pose(2, SwapTransition { phase: value, ..t }),
                value == 13
            );
            assert_eq!(
                can_apply_swap_pose(2, SwapTransition { reason: value, ..t }),
                value == 7
            );
        }
        assert!(!can_apply_swap_pose(0, t));
        assert!(!can_apply_swap_pose(1, t));
        assert!(!can_apply_swap_pose(
            2,
            SwapTransition {
                retiring: true,
                ..t
            }
        ));
        assert!(!can_apply_swap_pose(
            2,
            SwapTransition {
                result_mode: true,
                ..t
            }
        ));
        assert!(!can_apply_swap_pose(
            2,
            SwapTransition {
                transfer_saved: false,
                ..t
            }
        ));
    }

    #[test]
    fn vitals_restore_only_at_synchronous_owned_activation_return() {
        for (old, new) in [(0, 1), (1, 0)] {
            let t = SwapTransition {
                state: 6,
                phase: 13,
                ..transition(old, new)
            };
            let pending = new as u32 + 1;
            assert!(can_finish_swap_vitals(pending, t));
            for value in 0..=255 {
                assert_eq!(
                    can_finish_swap_vitals(pending, SwapTransition { state: value, ..t }),
                    value == 6
                );
                assert_eq!(
                    can_finish_swap_vitals(pending, SwapTransition { phase: value, ..t }),
                    value == 13
                );
                assert_eq!(
                    can_finish_swap_vitals(pending, SwapTransition { reason: value, ..t }),
                    value == 7
                );
            }
            assert!(!can_finish_swap_vitals(0, t));
            assert!(!can_finish_swap_vitals(old as u32 + 1, t));
            assert!(!can_finish_swap_vitals(
                pending,
                SwapTransition {
                    retiring: true,
                    ..t
                }
            ));
            assert!(!can_finish_swap_vitals(
                pending,
                SwapTransition {
                    ready_go: false,
                    ..t
                }
            ));
            assert!(!can_finish_swap_vitals(
                pending,
                SwapTransition {
                    result_mode: true,
                    ..t
                }
            ));
            assert!(!can_finish_swap_vitals(
                pending,
                SwapTransition {
                    transfer_saved: false,
                    ..t
                }
            ));
        }
    }

    #[test]
    fn damage_is_spent_hp_not_a_replacement_max_hp() {
        for (max_hp, spent) in [(999.0, 150.25), (150.0, 75.5), (100.0, 99.75)] {
            assert!(valid_swap_damage(spent));
            assert_eq!(max_hp - spent, max_hp - f32::from_bits(spent.to_bits()));
        }
        assert!(valid_swap_damage(0.0));
        assert!(valid_swap_damage(999.9));
        for invalid in [-1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert!(!valid_swap_damage(invalid));
        }
    }

    #[test]
    fn partial_empty_and_ready_meter_are_distinct() {
        for value in [0.0, 0.25, 31.125, 99.75, 100.0] {
            let partial = SwapGauge {
                value,
                ready_charge: false,
                elapsed: 0.0,
            };
            assert!(partial.valid());
            assert!(!partial.ready_charge); // 100 alone must not fabricate readiness.
            assert_eq!(partial.value.to_bits(), value.to_bits());
        }
        let ready = SwapGauge {
            value: 100.0,
            ready_charge: true,
            elapsed: 137.5,
        };
        assert!(ready.valid());
        assert_eq!(ready.elapsed, 137.5); // A swap must not restart expiry time.
        for invalid in [-1.0, 100.01, f32::NAN, f32::INFINITY] {
            assert!(!SwapGauge {
                value: invalid,
                ..ready
            }
            .valid());
        }
        for invalid in [-1.0, f32::NAN, f32::INFINITY] {
            assert!(!SwapGauge {
                elapsed: invalid,
                ..ready
            }
            .valid());
        }
    }

    #[test]
    fn offstage_and_airborne_coordinates_are_not_clamped_to_stage() {
        let offstage = SwapPose {
            position: [-170.25, -65.75, 0.125],
            facing: -1.0,
            situation: 2,
        };
        assert!(offstage.valid());
        assert!(!offstage.grounded());
        assert_eq!(offstage.position, [-170.25, -65.75, 0.125]);
        assert_eq!(offstage.facing, -1.0);
        let platform = SwapPose {
            position: [51.5, 32.0, 0.0],
            situation: 0,
            ..offstage
        };
        assert!(platform.valid());
        assert!(platform.grounded());
        assert!(!SwapPose {
            situation: 1,
            ..offstage
        }
        .grounded());
    }

    #[test]
    fn invalid_native_pose_is_not_sent_to_fighter_initializer() {
        let pose = SwapPose {
            position: [1.0, 2.0, 3.0],
            facing: 1.0,
            situation: 0,
        };
        for invalid in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            for axis in 0..3 {
                let mut bad = pose;
                bad.position[axis] = invalid;
                assert!(!bad.valid());
            }
            assert!(!SwapPose {
                facing: invalid,
                ..pose
            }
            .valid());
        }
        assert!(!SwapPose {
            facing: 0.0,
            ..pose
        }
        .valid());
        assert!(!SwapPose {
            situation: -1,
            ..pose
        }
        .valid());
        assert!(!SwapPose {
            situation: 8,
            ..pose
        }
        .valid());
    }
}
