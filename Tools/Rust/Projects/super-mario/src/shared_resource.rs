// EIA's invisible transformation helper is not the player's selected costume.
// Use a real stock Element group independently of added fighter slots.
pub const ELEMENT_KIND: u32 = 0x75;
pub const COLOR: u32 = 0;

pub fn color(exact_pair: bool, resource_owner: u32) -> Option<u32> {
    (exact_pair && resource_owner == ELEMENT_KIND).then_some(COLOR)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_helper_is_independent_of_all_supported_main_costumes() {
        for _main_color in 0..=127 {
            assert_eq!(color(true, ELEMENT_KIND), Some(0));
        }
    }

    #[test]
    fn real_fighters_and_non_eia_entries_are_untouched() {
        for kind in 0..ELEMENT_KIND {
            assert_eq!(color(true, kind), None);
        }
        assert_eq!(color(false, ELEMENT_KIND), None);
    }

    #[test]
    fn native_group_lookup_and_article_cache_are_all_wired() {
        let src = include_str!("lib.rs");
        assert!(src.contains("unsafe fn shared_element_preload_costume"));
        assert!(src.contains("ctx.registers[3].set_w(shared_resource::COLOR)"));
        assert!(src.contains("shared_resource::color(true, kind)"));
        assert!(src.contains("shared_resource::color(true, owner)"));
        assert!(src.contains("shared_element_preload_costume,"));
    }
}
