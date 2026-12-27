//! Permanent immutable native tables. Publication is permitted only by the
//! synchronous rules-confirmation callback, with no live FighterEntries.
use crate::config::PairConfig;
use crate::lineup::Lineup;
use crate::menu_settings::MenuSettings;
use std::sync::{atomic::{AtomicPtr, Ordering}, Mutex};

pub struct Registry {
    active: AtomicPtr<MenuSettings>,
    retained: Mutex<Vec<&'static MenuSettings>>,
}

impl Registry {
    pub fn new(initial: Lineup) -> Self {
        Self::with_settings(MenuSettings::from_lineup(initial))
    }

    pub fn with_settings(initial: MenuSettings) -> Self {
        let initial = Box::leak(Box::new(initial));
        Self {
            active: AtomicPtr::new(initial),
            retained: Mutex::new(vec![initial]),
        }
    }

    pub fn active(&self) -> &'static Lineup {
        &self.settings().lineup
    }

    pub fn settings(&self) -> &'static MenuSettings {
        // Tables are immutable, initialized before Release publication and
        // never freed: native loaders retain their member pointers.
        unsafe { &*self.active.load(Ordering::Acquire) }
    }

    pub fn prepare(&self, primary: PairConfig) -> Result<&'static MenuSettings, String> {
        // The existing menu edits only the primary. Never drop/reassign the
        // secondary as a side effect of saving P1, and reject overlap first.
        let current = self.settings();
        self.prepare_settings(MenuSettings::new(primary, current.lineup.secondary.is_some(), current.remembered.clone())?)
    }

    pub fn prepare_settings(&self, next: MenuSettings) -> Result<&'static MenuSettings, String> {
        let checked = MenuSettings::new(next.lineup.primary.clone(), next.lineup.secondary.is_some(), next.remembered.clone())?;
        if checked != next { return Err("Inconsistent Player 2 settings".into()); }
        let mut retained = self.retained.lock().map_err(|_| "Pair registry unavailable")?;
        if let Some(&existing) = retained.iter().find(|p| ***p == next) {
            return Ok(existing);
        }
        // Bound session memory even if a menu is driven repeatedly by a tool.
        if retained.len() >= 1024 {
            return Err("Session pair limit reached. Restart the game to select more pairs.".into());
        }
        let next = Box::leak(Box::new(next));
        retained.push(next);
        Ok(next)
    }

    /// Caller must be at the verified, suspended frontend boundary, not CSS,
    /// a worker thread, loading, a match, results, or fighter destruction.
    pub unsafe fn publish_at_frontend(&self, next: &'static MenuSettings) {
        self.active.store(next as *const _ as *mut _, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_native_tables_survive_and_cancel_does_not_publish() {
        let original = crate::config::default_pair();
        let registry = Registry::new(Lineup::new(original.clone(), None).unwrap());
        let old = registry.settings();
        let old_table = old.lineup.primary.members.as_ptr();
        let next = registry.prepare(PairConfig::parse("main=\"ike\"\nswap=\"trail\"\nswap_costume=\"c06\"").unwrap()).unwrap();
        assert_eq!(&registry.active().primary, &original);
        unsafe { registry.publish_at_frontend(next) };
        assert_eq!(registry.active().primary.swap.name, "trail");
        assert_eq!(registry.active().primary.swap_costume, 6);
        assert_eq!(unsafe { *old_table }, original.main.kind);
        let reused = registry.prepare(original).unwrap();
        assert!(std::ptr::eq(reused, old));
    }

    #[test]
    fn p1_menu_retains_p2_and_old_native_pointers() {
        let original = crate::lineup::example();
        let registry = Registry::new(original.clone());
        let old = registry.settings();
        let p2_table = old.lineup.secondary.as_ref().unwrap().members.as_ptr();
        let next = registry.prepare(crate::config::default_pair());
        // edge/demon conflicts with the secondary Kirby/demon.
        assert!(next.is_err());
        assert!(std::ptr::eq(old,registry.settings()));
        let next = registry.prepare(PairConfig::parse("main=\"dolly\"\nswap=\"trail\"\nswap_costume=\"c03\"").unwrap()).unwrap();
        assert_eq!(next.lineup.secondary, original.secondary);
        unsafe { registry.publish_at_frontend(next) };
        assert_eq!(registry.active().primary.main.name,"dolly");
        assert_eq!(registry.active().secondary, original.secondary);
        assert_eq!(unsafe { *p2_table.add(1) },0x5c);
        let reused = registry.prepare(original.primary).unwrap();
        assert!(std::ptr::eq(reused,old));
    }

    #[test]
    fn switching_p2_off_and_on_retains_both_native_tables_and_memory() {
        let both = MenuSettings::from_lineup(crate::lineup::example());
        let registry = Registry::with_settings(both.clone());
        let original = registry.settings();
        let old_p2 = original.lineup.secondary.as_ref().unwrap().members.as_ptr();
        let off = registry.prepare_settings(MenuSettings::new(both.lineup.primary.clone(),false,both.remembered.clone()).unwrap()).unwrap();
        assert!(registry.active().secondary.is_some()); // prepare never publishes
        unsafe { registry.publish_at_frontend(off) };
        assert!(registry.active().secondary.is_none());
        assert_eq!(registry.settings().remembered,both.remembered);
        let on = registry.prepare_settings(both).unwrap();
        assert!(std::ptr::eq(original,on));
        unsafe { registry.publish_at_frontend(on) };
        assert_eq!(unsafe { *old_p2.add(1) },0x5c);
        assert_eq!(registry.active().secondary.as_ref().unwrap().swap.name,"demon");
    }
}
