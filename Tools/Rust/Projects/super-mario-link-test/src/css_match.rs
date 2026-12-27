//! Match tables remain immutable until native loader retirement is complete.
use crate::css_state::MatchLineup;
use std::sync::{atomic::{AtomicBool, AtomicPtr, Ordering}, Mutex, OnceLock};

static EXPANSION_ENABLED: AtomicBool = AtomicBool::new(false);
pub fn expansion_enabled() -> bool { EXPANSION_ENABLED.load(Ordering::Acquire) }
pub fn set_expansion_enabled(enabled:bool) { EXPANSION_ENABLED.store(enabled,Ordering::Release); }

pub struct MatchRegistry {
    current: AtomicPtr<MatchLineup>,
    retained: Mutex<Vec<&'static MatchLineup>>,
}

impl MatchRegistry {
    pub fn new() -> Self {
        let empty = Box::leak(Box::new(MatchLineup::default()));
        Self { current: AtomicPtr::new(empty), retained: Mutex::new(vec![empty]) }
    }
    pub fn active(&self) -> &'static MatchLineup {
        // Every pointee is retained permanently, even after publication.
        unsafe { &*self.current.load(Ordering::Acquire) }
    }
    pub fn prepare(&self, next: MatchLineup) -> Result<&'static MatchLineup, String> {
        let mut retained = self.retained.lock().map_err(|_| "CSS registry unavailable")?;
        if let Some(&same) = retained.iter().find(|p| ***p == next) { return Ok(same); }
        if retained.len() >= 1024 { return Err("Restart Smash to select more duos in this session".into()); }
        let next = Box::leak(Box::new(next));
        retained.push(next);
        Ok(next)
    }
    /// Call ONLY after native manager loaders have been retired, queued jobs
    /// joined, and no FighterEntries remain. Old cleanup must run under the
    /// old snapshot so costume-release hooks use the resources actually owned.
    pub unsafe fn publish_after_loader_reset(&self, next: &'static MatchLineup) {
        self.current.store(next as *const _ as *mut _,Ordering::Release);
    }
}

fn registry() -> &'static MatchRegistry {
    static REGISTRY: OnceLock<MatchRegistry> = OnceLock::new();
    REGISTRY.get_or_init(MatchRegistry::new)
}
pub fn active() -> &'static MatchLineup { registry().active() }
pub fn prepare(next: MatchLineup) -> Result<&'static MatchLineup,String> { registry().prepare(next) }
pub unsafe fn publish_after_loader_reset(next: &'static MatchLineup) {
    registry().publish_after_loader_reset(next);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn boot_is_vanilla_and_publication_is_explicit() {
        let registry = MatchRegistry::new();
        assert!(registry.active().pairs.is_empty());
        let p = crate::config::default_pair();
        let next = registry.prepare(MatchLineup {pairs:vec![(0,p.clone())]}).unwrap();
        assert!(registry.active().pairs.is_empty());
        unsafe {registry.publish_after_loader_reset(next)};
        let pointer = registry.active().pairs[0].1.members.as_ptr();
        let mut revised = p.clone(); revised.swap_costume = 8;
        let later = registry.prepare(MatchLineup {pairs:vec![(0,revised)]}).unwrap();
        assert_eq!(registry.active().pairs[0].1.swap_costume,p.swap_costume);
        unsafe {registry.publish_after_loader_reset(later)};
        assert_eq!(unsafe {*pointer.add(1)},p.swap.kind);
        assert_eq!(next.pairs[0].1.swap_costume,p.swap_costume);
        let reused = registry.prepare(MatchLineup {pairs:vec![(0,p)]}).unwrap();
        assert!(std::ptr::eq(next,reused));
        let empty = registry.prepare(MatchLineup::default()).unwrap();
        unsafe {registry.publish_after_loader_reset(empty)};
        assert!(registry.active().pairs.is_empty());
    }
}
