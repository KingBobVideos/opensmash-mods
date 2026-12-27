//! Pointer-free CSS draft. Nothing here changes the running match's tables.
use crate::config::{Fighter, PairConfig, SwapButton, ROSTER};

pub const PLAYER_COUNT: usize = 8;
pub const MAX_DUOS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selection {
    pub tag: u64,
    pub actual_tag: u64,
    pub color: u32,
    pub fighter: Fighter,
}

impl Selection {
    pub fn from_native(tag: u64, actual_tag: u64, color: u32) -> Option<Self> {
        if tag >> 56 != 0xc1 || actual_tag >> 56 != 0xc1 || color > 127 { return None; }
        let fighter = ROSTER.iter().copied().find(|f| f.ui_hash() == actual_tag & 0xff_ffff_ffff)?;
        Some(Self { tag, actual_tag, color, fighter })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Main,
    Partner { main: Selection },
    Third { main: Selection, partner: Selection },
    Ready { main: Selection, partner: Option<Selection> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Player {
    pub phase: Phase,
    pub button: SwapButton,
    pub third_button: SwapButton,
    pub direct: bool,
    pub team_size: u8,
    pub third: Option<Selection>,
}

impl Default for Player {
    fn default() -> Self { Self { phase: Phase::Main, button: SwapButton::UpTaunt, third_button: SwapButton::DownTaunt, direct: false, team_size: 2, third: None } }
}

impl Player {
    pub fn main(&self) -> Option<Selection> {
        match self.phase { Phase::Main => None, Phase::Partner {main} | Phase::Third {main,..} | Phase::Ready {main,..} => Some(main) }
    }
    pub fn pair(&self) -> Option<PairConfig> {
        let Phase::Ready {main, partner: Some(swap)} = self.phase else { return None; };
        Some(PairConfig {
            main: main.fighter, swap: swap.fighter,
            members: [main.fighter.kind, swap.fighter.kind, self.third.map_or(u32::MAX, |s|s.fighter.kind)],
            main_ui_hash: main.fighter.ui_hash(), swap_ui_hash: swap.fighter.ui_hash(),
            swap_costume: swap.color as u8, swap_button: self.button,
            third: self.third.map(|s|(s.fighter,s.color as u8)), direct: self.direct, third_button: self.third_button,
        })
    }
    pub fn cycle_button(&mut self) {
        self.button = self.button.next();
        if self.direct && self.team_size==3 && self.button==self.third_button {self.button=self.button.next();}
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draft { pub players: [Player; PLAYER_COUNT] }

impl Default for Draft {
    fn default() -> Self { Self { players: [Player::default(); PLAYER_COUNT] } }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick { MainSaved, PartnerSaved, PairReady }

impl Draft {
    /// First A stores main; second A validates a complete duo. Failed picks
    /// leave the entire draft untouched, including the other player's duo.
    pub fn select(&mut self, port: usize, selection: Selection) -> Result<Pick, &'static str> {
        if port >= PLAYER_COUNT { return Err("Unknown player"); }
        match self.players[port].phase {
            Phase::Main => {
                if self.players.iter().enumerate().filter(|(i,_)| *i != port).filter(|(_,p)| p.pair().is_some()).count() >= MAX_DUOS {
                    return Err("Four duos maximum");
                }
                self.players[port].phase = Phase::Partner {main: selection};
                Ok(Pick::MainSaved)
            }
            Phase::Partner {main} => {
                if main.fighter.kind == selection.fighter.kind { return Err("Choose a different partner"); }
                let mut candidate = self.clone();
                candidate.players[port].phase = Phase::Ready {main, partner: Some(selection)};
                candidate.match_lineup()?;
                if candidate.players[port].team_size == 3 {
                    candidate.players[port].phase = Phase::Third {main,partner:selection};
                    *self = candidate;
                    return Ok(Pick::PartnerSaved);
                }
                *self = candidate;
                Ok(Pick::PairReady)
            }
            Phase::Third {main,partner} => {
                if selection.fighter.kind == main.fighter.kind {
                    return Err("Choose a different third fighter");
                }
                let mut candidate=self.clone();
                candidate.players[port].third=if selection.fighter.kind==partner.fighter.kind {None} else {Some(selection)};
                candidate.players[port].phase=Phase::Ready {main,partner:Some(partner)};
                candidate.match_lineup()?;
                *self=candidate;
                Ok(Pick::PairReady)
            }
            Phase::Ready {..} => Err("Pick up the token to edit this duo"),
        }
    }

    pub fn solo(&mut self, port: usize) -> Option<Selection> {
        let player = self.players.get_mut(port)?;
        let main = player.main()?;
        player.third = None;
        player.phase = Phase::Ready {main, partner: None};
        Some(main)
    }

    pub fn clear(&mut self, port: usize) {
        if let Some(p) = self.players.get_mut(port) { p.phase = Phase::Main; p.third = None; }
    }

    pub fn cancel(&mut self, port: usize) {
        if let Some(p) = self.players.get_mut(port) {
            p.phase = match p.phase {
                Phase::Ready {main, partner: Some(partner)} if p.third.is_some() => Phase::Third {main,partner},
                Phase::Ready {main, partner: Some(_)} | Phase::Third {main,..} => Phase::Partner {main},
                _ => Phase::Main,
            };
            p.third = None;
        }
    }

    pub fn match_lineup(&self) -> Result<MatchLineup, &'static str> {
        let mut pairs = Vec::new();
        for (port, player) in self.players.iter().enumerate() {
            let Some(pair) = player.pair() else { continue; };
            for (_, other) in &pairs {
                let other: &PairConfig = other;
                if pair.members.iter().any(|k| *k != u32::MAX && other.members.contains(k)) {
                    return Err("Each duo needs fighters not used by another duo");
                }
            }
            if self.players.iter().enumerate().any(|(i,p)| i != port && p.main().map_or(false, |m| m.fighter.kind == pair.main.kind)) {
                return Err("This main is already selected by another player");
            }
            pairs.push((port, pair));
        }
        if pairs.len() > MAX_DUOS { return Err("Four duos maximum"); }
        Ok(MatchLineup { pairs })
    }
}

/// An empty match is genuinely vanilla; no hidden saved pair is active.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MatchLineup { pub pairs: Vec<(usize, PairConfig)> }

impl MatchLineup {
    pub fn pairs(&self) -> impl Iterator<Item = &PairConfig> { self.pairs.iter().map(|(_,p)| p) }
    pub fn for_main(&self, kind: u32) -> Option<&PairConfig> { self.pairs().find(|p| p.main.kind == kind) }
    pub fn for_entry(&self, members: [u32;3], variants: u32, active: u32) -> Option<&PairConfig> {
        self.pairs().find(|p| crate::policy::is_pair(p,members,variants,active))
    }
    pub fn for_loader(&self, members: [u32;3], active: u32) -> Option<&PairConfig> {
        self.pairs().find(|p| crate::policy::is_pair_loader(p,members,active))
    }
    pub fn for_result(&self, tag: u64) -> Option<&PairConfig> {
        if tag >> 56 != 0xc1 { return None; }
        self.pairs().find(|p| p.main_ui_hash == tag & 0xff_ffff_ffff)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn selection(name: &str, color: u32) -> Selection {
        let f = ROSTER.iter().find(|f| f.name == name).unwrap();
        let tag = 0xc100_0000_0000_0000 | f.ui_hash();
        Selection::from_native(tag,tag,color).unwrap()
    }
    fn duo(d: &mut Draft, port: usize, main: &str, swap: &str) {
        assert_eq!(d.select(port,selection(main,1)),Ok(Pick::MainSaved));
        assert_eq!(d.select(port,selection(swap,6)),Ok(Pick::PairReady));
    }
    #[test] fn two_picks_preserve_main_and_exact_partner_costume() {
        let mut d = Draft::default(); duo(&mut d,0,"ike","trail");
        assert_eq!(d.players[0].main().unwrap().color,1);
        let l = d.match_lineup().unwrap();
        assert_eq!(l.for_main(0x23).unwrap().swap_costume,6);
        assert_eq!(l.for_main(0x23).unwrap().swap.name,"trail");
    }
    #[test] fn two_players_are_independent_and_p2_only_is_supported() {
        let mut d = Draft::default(); duo(&mut d,1,"kirby","demon");
        assert_eq!(d.match_lineup().unwrap().pairs.len(),1);
        duo(&mut d,0,"ike","marth");
        d.players[1].cycle_button(); d.players[1].cycle_button();
        assert_eq!(d.players[1].pair().unwrap().swap_button,SwapButton::RightStick);
        assert_eq!(d.players[0].pair().unwrap().swap_button,SwapButton::UpTaunt);
        d.clear(0);
        assert_eq!(d.match_lineup().unwrap().pairs[0].0,1);
    }
    #[test] fn four_duos_in_any_ports_keep_all_native_ownership_independent() {
        let mut d=Draft::default();
        for (port,a,b) in [(0,"ike","marth"),(2,"jack","cloud"),(5,"gaogaen","demon"),(7,"mario","luigi")] {
            duo(&mut d,port,a,b);
        }
        let m=d.match_lineup().unwrap();
        assert_eq!(m.pairs.len(),4);
        assert_eq!(m.pairs.iter().map(|p|p.0).collect::<Vec<_>>(),vec![0,2,5,7]);
        for (_,p) in &m.pairs {
            // active is the native simultaneous-body COUNT, not member index.
            assert_eq!(m.for_entry(p.members,2,1),Some(p));
            assert_eq!(m.for_loader(p.members,1),Some(p));
            assert_eq!(m.for_entry(p.members,2,2),None);
            assert_eq!(m.for_loader(p.members,0),None);
        }
        let before=d.clone();
        assert_eq!(d.select(1,selection("kirby",0)),Err("Four duos maximum"));
        assert_eq!(d,before);
        d.clear(2);
        duo(&mut d,1,"kirby","trail");
        assert_eq!(d.match_lineup().unwrap().pairs.len(),4);
    }
    #[test] fn overlap_rejection_is_transactional() {
        let mut d = Draft::default(); duo(&mut d,0,"ike","marth");
        d.select(1,selection("kirby",0)).unwrap();
        let before = d.clone();
        assert!(d.select(1,selection("marth",0)).is_err());
        assert_eq!(d,before);
        assert!(d.select(1,selection("kirby",0)).is_err());
        assert_eq!(d,before);
        assert!(d.select(1,selection("demon",127)).is_ok());
    }
    #[test] fn cancelling_and_solo_never_leave_hidden_pairs() {
        let mut d = Draft::default(); duo(&mut d,0,"ike","trail");
        d.cancel(0); assert!(matches!(d.players[0].phase,Phase::Partner {..}));
        assert_eq!(d.match_lineup().unwrap(),MatchLineup::default());
        d.solo(0); assert!(d.players[0].main().is_some());
        assert_eq!(d.match_lineup().unwrap(),MatchLineup::default());
        d.cancel(0); assert_eq!(d.players[0].phase,Phase::Main);
    }
    #[test] fn solo_confirmation_preserves_fighter_and_costume_for_each_player() {
        for port in [0,1] {
            let mut d = Draft::default();
            let main = selection("demon",20);
            d.select(port,main).unwrap();
            assert_eq!(d.solo(port),Some(main));
            assert_eq!(d.players[port].phase,Phase::Ready {main,partner:None});
            assert!(d.players[port].pair().is_none());
            assert_eq!(d.match_lineup().unwrap(),MatchLineup::default());
        }
    }
    #[test] fn solo_render_always_replaces_partner_prompt_with_fighter_name() {
        let source = include_str!("css_frontend.rs");
        let solo = source.split("if crate::css_labels::native_solo_name(").nth(1).unwrap()
            .split("} else { match player.phase").next().unwrap();
        assert!(solo.contains("custom_visual[port] || custom_label[port]"));
        assert!(solo.contains("reset_card(panel, card)"));
        assert!(solo.contains("custom_label[port] = false"));
        assert!(!solo.contains("fighter_label("));
        assert!(!solo.contains("Choose partner"));
        assert!(!solo.contains("render_pair("));
    }
    #[test] fn tags_random_multiform_and_bad_colors_are_not_guessed() {
        let s = selection("demon",0);
        for tag in [0,0xc100_0000_0000_0000,0xc100_0000_0000_0000 | crate::config::hash40("ui_chara_element")] {
            assert!(Selection::from_native(tag,tag,0).is_none());
        }
        assert!(Selection::from_native(s.tag,s.actual_tag,128).is_none());
    }
    #[test] fn old_snapshot_is_not_mutated_by_next_css_edit() {
        let mut d = Draft::default(); duo(&mut d,0,"ike","trail");
        let old = d.match_lineup().unwrap();
        d.cancel(0); d.select(0,selection("demon",8)).unwrap();
        assert_eq!(old.pairs[0].1.swap.name,"trail");
        assert_eq!(d.match_lineup().unwrap().pairs[0].1.swap_costume,8);
    }
}
