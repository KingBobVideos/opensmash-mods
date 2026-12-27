//! Value-only, stock-scoped snapshots. Never retain game pointers or effect IDs.
//! Bench time deliberately does not advance these values.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Buff {
    None,
    Wonderwing { remaining: i32 },
    Robot { beam: f32, fuel: f32 },
    Hero { mp: f32, recover: i32 },
    Materials { counts: [i32; 7] },
    Cloud { gauge: f32, active: bool, frames: i32 },
    Joker { gauge: f32, active: bool, life: f32 },
    Revenge { active: bool, rate: f32, damage: f32, frames: i32,
        hit: bool, continued: bool, attack: i32 },
    Rage { active: bool, used: bool, played: bool, ending: bool, frames: i32, count: i32 },
}

impl Buff {
    pub fn valid(self) -> bool {
        match self {
            Self::None | Self::Rage { .. } => true,
            Self::Wonderwing { remaining } => (0..=5).contains(&remaining),
            Self::Robot { beam, fuel } => beam.is_finite() && beam >= 0.0
                && fuel.is_finite() && fuel >= 0.0,
            Self::Hero { mp, .. } => mp.is_finite() && (0.0..=100.0).contains(&mp),
            Self::Materials { counts } => counts.iter().all(|&n| n >= 0),
            Self::Cloud { gauge, .. } | Self::Joker { gauge, .. } if !gauge.is_finite() => false,
            Self::Cloud { gauge, .. } => (0.0..=100.0).contains(&gauge),
            Self::Joker { gauge, life, .. } => (0.0..=100.0).contains(&gauge)
                && life.is_finite() && life >= 0.0,
            Self::Revenge { rate, damage, .. } => rate.is_finite() && rate >= 0.0
                && damage.is_finite() && damage >= 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Saved { pub kind: u32, pub buff: Buff }

#[derive(Clone, Copy, Debug)]
pub struct EntryState {
    owner: usize,
    pub members: [Option<Saved>; 3],
    deaths: Option<i32>,
    dead: bool,
    pub spent_jumps: i32,
    pub recovery: crate::recovery_budget::RecoveryBudget,
}

impl EntryState {
    pub const EMPTY: Self = Self { owner: 0, members: [None; 3], deaths: None,
        dead: false, spent_jumps: 0, recovery: crate::recovery_budget::RecoveryBudget::EMPTY };

    pub fn reset(&mut self, owner: usize) { *self = Self { owner, ..Self::EMPTY }; }

    pub fn owns(&self, owner: usize) -> bool { owner != 0 && self.owner == owner }

    pub fn observe(&mut self, owner: usize, deaths: i32, dead: bool) {
        if self.owner != owner { self.reset(owner); }
        if self.deaths.is_some_and(|n| n != deaths) || dead && !self.dead {
            self.members = [None; 3];
            self.spent_jumps = 0;
            self.recovery = crate::recovery_budget::RecoveryBudget::EMPTY;
        }
        self.deaths = Some(deaths);
        self.dead = dead;
    }

    pub fn jumps(&mut self, grounded_or_cliff: bool, count: i32) {
        if grounded_or_cliff { self.spent_jumps = 0; }
        else { self.spent_jumps = self.spent_jumps.max(count.max(0)); }
    }

    pub fn incoming_jumps(&self, maximum: i32) -> i32 {
        self.spent_jumps.clamp(0, maximum.max(0))
    }

    pub fn save(&mut self, owner: usize, member: usize, saved: Saved) -> bool {
        if !self.owns(owner) || member >= 3 { return false; }
        if !saved.buff.valid() {
            // An invalid new reading must not resurrect an older, spent buff.
            self.members[member] = None;
            return false;
        }
        self.members[member] = Some(saved);
        true
    }

    pub fn load(&self, owner: usize, member: usize, kind: u32) -> Option<Saved> {
        if !self.owns(owner) { return None; }
        self.members.get(member).copied().flatten().filter(|s| s.kind == kind)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bench_time_never_ticks_buffs_and_consumption_replaces_snapshot() {
        let mut s = EntryState::EMPTY;
        s.observe(1, 0, false);
        let full = Saved { kind: 1, buff: Buff::Cloud { gauge: 100.0, active: true, frames: 423 } };
        assert!(s.save(1, 0, full));
        for _ in 0..36000 { s.observe(1, 0, false); }
        assert_eq!(s.load(1, 0, 1), Some(full));
        let spent = Saved { kind: 1, buff: Buff::Cloud { gauge: 0.0, active: false, frames: 0 } };
        s.save(1, 0, spent);
        assert_eq!(s.load(1, 0, 1), Some(spent));
    }
    #[test]
    fn stock_loss_clears_both_bench_and_active_fighter() {
        let mut s = EntryState::EMPTY;
        s.observe(10, 0, false);
        for i in 0..2 { s.save(10, i, Saved { kind: i as u32, buff: Buff::None }); }
        s.jumps(false, 2);
        for m in 0..2 { s.recovery.observe(m, false, true); s.recovery.leave(m); }
        s.observe(10, 1, true);
        assert_eq!(s.members, [None; 3]);
        assert_eq!(s.spent_jumps, 0);
        assert_eq!(s.recovery, crate::recovery_budget::RecoveryBudget::EMPTY);
    }
    #[test]
    fn different_jump_counts_cannot_refresh_on_repeated_swaps() {
        let mut s = EntryState::EMPTY;
        s.jumps(false, 2);
        assert_eq!(s.incoming_jumps(6), 2);
        s.jumps(false, 5);
        assert_eq!(s.incoming_jumps(2), 2);
        s.jumps(false, 2);
        assert_eq!(s.incoming_jumps(6), 5);
        s.jumps(true, 0);
        assert_eq!(s.incoming_jumps(6), 0);
    }
    #[test]
    fn four_players_and_both_members_are_independent() {
        let mut entries = [EntryState::EMPTY; 8];
        for id in [0, 2, 5, 7] {
            entries[id].observe(id + 1, 0, false);
            for member in 0..2 {
                assert!(entries[id].save(id + 1, member, Saved { kind: (id*2+member) as u32,
                    buff: Buff::Cloud { gauge: id as f32, active: false, frames: 0 } }));
            }
        }
        entries[2].observe(3, 1, false);
        assert!(entries[2].members.iter().all(Option::is_none));
        assert!(entries[7].load(8, 1, 15).is_some());
        assert!(entries[7].load(9, 1, 15).is_none());
        assert!(entries[7].load(8, 1, 14).is_none());
        entries[7].observe(99, 0, false);
        assert_eq!(entries[7].members, [None; 3]);
    }
    #[test]
    fn invalid_snapshots_and_unowned_ports_are_rejected() {
        let mut s = EntryState::EMPTY;
        s.reset(1);
        let bad = Saved { kind: 1, buff: Buff::Joker { gauge: f32::NAN, active: true, life: 12.0 } };
        assert!(!s.save(1, 0, bad));
        assert!(!s.save(2, 0, Saved { kind: 1, buff: Buff::None }));
        assert!(!s.save(1, 3, Saved { kind: 1, buff: Buff::None }));
    }
    #[test]
    fn recovery_is_independent_for_four_players_and_resets_for_new_match() {
        let mut entries = [EntryState::EMPTY; 8];
        for id in [0, 2, 5, 7] {
            entries[id].observe(id + 1, 0, false);
            let member = id % 2;
            entries[id].recovery.observe(member, false, true);
            entries[id].recovery.leave(member);
            assert!(!entries[id].recovery.blocked(1 - member));
        }
        entries[2].recovery.observe(0, true, false);
        assert!(!entries[2].recovery.blocked(0));
        for id in [0, 5, 7] { assert!(entries[id].recovery.blocked(id % 2)); }
        entries[7].reset(8); // New match may reuse the same native entry address.
        assert_eq!(entries[7].recovery, crate::recovery_budget::RecoveryBudget::EMPTY);
        entries[5].observe(99, 0, false);
        assert_eq!(entries[5].recovery, crate::recovery_budget::RecoveryBudget::EMPTY);
    }
}
