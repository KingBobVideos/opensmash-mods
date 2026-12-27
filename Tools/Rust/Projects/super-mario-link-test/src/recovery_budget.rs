//! Per-member Up-B use: swapping cannot refresh the outgoing member's recovery.
//! A native multi-part recovery remains intact; only starting a new one after
//! returning to a spent member is blocked. No forced helpless/fall status.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RecoveryBudget { pub used: [bool; 3], locked: [bool; 3] }

impl RecoveryBudget {
    pub const EMPTY: Self = Self { used: [false; 3], locked: [false; 3] };
    pub fn observe(&mut self, member: usize, grounded_or_cliff: bool, in_up_b: bool) {
        if grounded_or_cliff { *self = Self::EMPTY; }
        else if member < 3 && in_up_b { self.used[member] = true; }
    }
    // Mario is the main member, Elephant is the swap member.
    pub fn observe_pair(&mut self, member: usize, grounded: bool, in_up_b: bool, hit: bool) {
        const ELEPHANT: usize = 1;
        self.observe(member, grounded, in_up_b);
        if hit {
            self.used[ELEPHANT] = false;
            self.locked[ELEPHANT] = false;
        } else if member == ELEPHANT && in_up_b && !grounded {
            self.locked[ELEPHANT] = true;
        }
    }
    pub fn leave(&mut self, member: usize) {
        if member < 3 { self.locked[member] |= self.used[member]; }
    }
    pub fn blocked(&self, member: usize) -> bool {
        self.locked.get(member).copied().unwrap_or(false)
    }
}

// From the pinned skyline-smash 315e4e8 lua_const.rs. Extended status IDs
// are fighter-specific: never classify 0x1f4 (etc.) across the whole roster.
// These include charge/rush/end phases to catch same-frame status dispatches.
pub fn in_up_b(kind: u32, status: i32) -> bool {
    if status == 0x1de { return true; } // FIGHTER_STATUS_KIND_SPECIAL_HI
    match kind {
        0x40 => status == 0x1ed, // Bayonetta
        0x53 => (0x1eb..=0x1ec).contains(&status), // Hero
        0x54 => status == 0x1f2, // Banjo
        0x0b => (0x1e3..=0x1e4).contains(&status), // Captain Falcon
        0x3e => (0x1e3..=0x1e5).contains(&status), // Cloud
        0x2a => (0x1f6..=0x1fa).contains(&status), // Dedede
        0x5c => (0x20b..=0x20c).contains(&status), // Kazuya
        0x27 => (0x1f0..=0x1f5).contains(&status), // Diddy
        0x55 => (0x1f2..=0x1f5).contains(&status), // Terry, including command Up-B
        0x3b => (0x1e1..=0x1e2).contains(&status), // Duck Hunt
        0x59 => (0x1ea..=0x1ed).contains(&status), // Sephiroth
        0x5a => (0x1eb..=0x1ed).contains(&status),
        0x5b => (0x1eb..=0x1ee).contains(&status),
        0x14 => (0x1e2..=0x1e4).contains(&status), // Falco
        0x07 | 0x2f => (0x1e1..=0x1e3).contains(&status), // Fox/Wolf
        0x1c => (0x1e1..=0x1e2).contains(&status),
        0x18 => (0x1e6..=0x1e7).contains(&status),
        0x47 => (0x1e6..=0x1ea).contains(&status),
        0x35 => (0x1e7..=0x1e9).contains(&status),
        0x23 => (0x1e9..=0x1eb).contains(&status),
        0x41 => (0x1eb..=0x1ee).contains(&status),
        0x52 => (0x1ef..=0x1f4).contains(&status), // Joker tether + Arsene
        0x06 => (0x1fc..=0x1fe).contains(&status),
        0x0f => (0x1e1..=0x1e2).contains(&status),
        0x3a => (0x1e7..=0x1ec).contains(&status),
        0x45 => (0x1ea..=0x1ee).contains(&status),
        0x02 => (0x1e2..=0x1e3).contains(&status),
        0x34 => (0x1ec..=0x1ed).contains(&status),
        0x2c => (0x1e6..=0x1e8).contains(&status),
        0x0a | 0x28 => (0x1e4..=0x1e8).contains(&status),
        0x09 => (0x1e6..=0x1e8).contains(&status),
        0x56 => (0x1ea..=0x1ed).contains(&status),
        0x1d => status == 0x1e8,
        0x19 => (0x1e6..=0x1e7).contains(&status),
        0x30 => (0x1e9..=0x1ef).contains(&status),
        0x51 => (0x1ec..=0x1ed).contains(&status),
        0x37 => (0x1ec..=0x1ed).contains(&status),
        0x36 => (0x1e1..=0x1e2).contains(&status),
        0x0d | 0x0e => (0x1e4..=0x1e6).contains(&status),
        0x58 => (0x20a..=0x20f).contains(&status),
        0x08 | 0x13 => (0x1e1..=0x1e2).contains(&status),
        0x2b => (0x1e5..=0x1e7).contains(&status),
        0x1e | 0x1f => (0x1e7..=0x1e8).contains(&status),
        0x38 => (0x1e8..=0x1e9).contains(&status),
        0x42 => (0x1ee..=0x1f7).contains(&status),
        0x2d => (0x1e3..=0x1e6).contains(&status),
        0x31 => status == 0x1e2,
        0x33 => (0x1e4..=0x1e5).contains(&status),
        0x1a | 0x1b => (0x1ea..=0x1ec).contains(&status), // Roy/Chrom
        0x3c | 0x3d => (0x1f0..=0x1f2).contains(&status) || status == 0x1f4,
        0x10 => (0x1e7..=0x1e8).contains(&status),
        0x39 => status == 0x1e5,
        0x22 => (0x1f4..=0x1f5).contains(&status),
        0x29 => status == 0x1ef,
        0x57 => (0x1f4..=0x1f9).contains(&status),
        0x21 => status == 0x1f9,
        0x32 => (0x1e8..=0x1e9).contains(&status),
        0x11 => (0x1e3..=0x1e4).contains(&status),
        _ => false,
    }
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn a_then_b_is_allowed_but_return_to_a_is_not_refreshed() {
        let mut r = RecoveryBudget::EMPTY;
        r.observe(0, false, true);
        assert!(!r.blocked(0)); // Let the current recovery finish naturally.
        r.leave(0);
        assert!(!r.blocked(1));
        r.observe(1, false, true);
        r.leave(1);
        assert!(r.blocked(0) && r.blocked(1));
        for _ in 0..100 { r.leave(0); r.observe(1, false, false); r.leave(1); }
        assert!(r.blocked(0) && r.blocked(1));
    }
    #[test] fn swapping_without_recovering_does_not_spend_either_move() {
        let mut r = RecoveryBudget::EMPTY;
        for m in [0,1,0,1] { r.observe(m, false, false); r.leave(m); }
        assert_eq!(r, RecoveryBudget::EMPTY);
    }
    #[test] fn landing_or_ledge_resets_both_but_midair_damage_does_not() {
        let mut r = RecoveryBudget::EMPTY;
        for m in [0,1] { r.observe(m, false, true); r.leave(m); }
        r.observe(0, false, false);
        assert!(r.blocked(0) && r.blocked(1));
        r.observe(1, true, false);
        assert_eq!(r, RecoveryBudget::EMPTY);
    }
    #[test] fn extended_status_numbers_are_not_global_recovery_identifiers() {
        assert!(in_up_b(0x55, 0x1f5)); // Terry command
        assert!(in_up_b(0x3d, 0x1f4)); // Ken command
        assert!(!in_up_b(0x00, 0x1f4));
        assert!(!in_up_b(0x3e, 0x1f5));
        assert!(in_up_b(0x3e, 0x1e3)); // Cloud second input
        assert!(in_up_b(0x5c, 0x20b));
        assert!(in_up_b(0x52, 0x1f3));
    }
}

#[test]
fn elephant_glide_is_single_use_even_without_swapping() {
    let mut b = RecoveryBudget::EMPTY;
    b.observe_pair(0, false, true, false);
    assert!(!b.blocked(0));
    b.leave(0);
    for hit in [true, false] {
        b.observe_pair(1, false, true, false);
        b.observe_pair(1, false, false, false);
        assert!(b.blocked(1));
        b.leave(1);
        b.observe_pair(0, false, false, false);
        assert!(b.blocked(1));
        b.observe_pair(0, !hit, false, hit);
        assert!(!b.blocked(1));
        assert_eq!(b.blocked(0), hit);
    }
}
