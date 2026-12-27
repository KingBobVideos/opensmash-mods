//! Host-only release checks, also run against the packaged 2.5 source.
//! The Skyline entrypoint cannot run on the host, so this harness executes its
//! actual settings readers and mirrors only the short fallback/assignment glue.
//! A source-wiring check makes drift in that glue an explicit test failure.

use crate::{config::{PairConfig, SwapButton, ROSTER}, css_preferences,
    css_state::{Draft, Selection}, lineup::Lineup, menu_settings::{self, MenuSettings}};
use std::path::{Path, PathBuf};

const RELEASE_CONTROLS: &str = include_str!("../release/ultimate/aegis_css_controls.toml");

struct Fixture { directory: PathBuf }
impl Fixture {
    fn new() -> Self {
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let directory = std::env::temp_dir().join(format!("eia-release-startup-{}-{stamp}", std::process::id()));
        std::fs::create_dir(&directory).unwrap();
        Self { directory }
    }
    fn file(&self, name: &str) -> PathBuf { self.directory.join(name) }
    fn write(&self, name: &str, text: &str) { std::fs::write(self.file(name), text).unwrap(); }
    fn boot(&self) -> (bool, [SwapButton; 8]) {
        startup(&self.file("aegis_swap.toml"), &self.file("aegis_swap_p2.toml"),
            &self.file("aegis_css_controls.toml"))
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        // Only files created in this uniquely named fixture are removed.
        for entry in std::fs::read_dir(&self.directory).unwrap() {
            std::fs::remove_file(entry.unwrap().path()).unwrap();
        }
        std::fs::remove_dir(&self.directory).unwrap();
    }
}

fn startup(primary: &Path, secondary: &Path, controls: &Path) -> (bool, [SwapButton; 8]) {
    let read = menu_settings::read_startup(primary, secondary);
    let fallback = read.is_err();
    // Exact built-in fallback from lib.rs::main, not a new production loader.
    let settings = read.unwrap_or_else(|_| MenuSettings::from_lineup(
        Lineup::new(PairConfig::parse("main=\"edge\"\nswap=\"demon\"\nswap_costume=\"c00\"")
            .expect("valid built-in control defaults"), None).expect("valid built-in defaults")));
    // Exact defaults and override order from css_frontend::initialize_defaults.
    let mut defaults = [SwapButton::UpTaunt; 8];
    defaults[0] = settings.lineup.primary.swap_button;
    defaults[1] = settings.remembered.as_ref().map_or(SwapButton::UpTaunt, |p| p.swap_button);
    (fallback, css_preferences::read(controls, defaults).unwrap_or(defaults))
}

fn legacy_settings(enabled: bool) -> MenuSettings {
    let p1 = PairConfig::parse("main=\"ike\"\nswap=\"marth\"\nswap_costume=\"c01\"\nswap_button=\"down_taunt\"").unwrap();
    let p2 = PairConfig::parse("main=\"kirby\"\nswap=\"demon\"\nswap_costume=\"c08\"\nswap_button=\"right_stick\"").unwrap();
    MenuSettings::new(p1, enabled, Some(p2)).unwrap()
}

fn selection(name: &str, color: u32) -> Selection {
    let fighter = ROSTER.iter().find(|f| f.name == name).unwrap();
    let tag = 0xc100_0000_0000_0000 | fighter.ui_hash();
    Selection::from_native(tag, tag, color).unwrap()
}

#[test]
fn fixed_elephant_startup_matches_the_shipped_production_sources() {
    let library = include_str!("lib.rs");
    for snippet in [r#"swap_costume="c120""#, r#"swap_button="down_taunt""#,
        "(40..=47).contains(&color)", "kind == *FIGHTER_KIND_LUIGI && color == 120",
        r#"Agent::new("fighter").on_line(Main, fighter_frame).install();"#,
        "css_match::publish_after_loader_reset(fixed)", "css_match::set_expansion_enabled(true)"] {
        assert!(library.contains(snippet), "Fixed form wiring changed: {snippet}");
    }
    assert!(!library.contains("css_frontend::initialize_defaults(&settings);"));
    let pair=PairConfig::parse("main=\"mario\"\nswap=\"luigi\"\nswap_costume=\"c120\"\nswap_button=\"down_taunt\"").unwrap();
    assert_eq!(pair.swap_costume,120);
    assert_eq!(pair.swap_button,SwapButton::DownTaunt);
}

#[test]
fn release_clean_install_only_needs_new_controls_file() {
    let fixture = Fixture::new();
    fixture.write("aegis_css_controls.toml", RELEASE_CONTROLS);
    let (fallback, buttons) = fixture.boot();
    assert!(fallback);
    assert!(!fixture.file("aegis_swap.toml").exists());
    assert!(!fixture.file("aegis_swap_p2.toml").exists());
    assert_eq!(buttons[0], SwapButton::UpTaunt);
    assert_eq!(buttons[1], SwapButton::UpTaunt);
    assert!(buttons[2..].iter().all(|b| *b == SwapButton::UpTaunt));
    // The compatibility fallback does not select or publish its dummy pair.
    assert!(crate::css_match::MatchRegistry::new().active().pairs.is_empty());
    assert!(Draft::default().match_lineup().unwrap().pairs.is_empty());
}

#[test]
fn release_malformed_legacy_files_do_not_block_explicit_controls() {
    let fixture = Fixture::new();
    fixture.write("aegis_css_controls.toml", RELEASE_CONTROLS);
    for bad in ["main=\"not_a_fighter\"".to_owned(),
        "player1_swap_button=\"left_stick\"".to_owned(), "#".repeat(4097)] {
        fixture.write("aegis_swap.toml", &bad);
        let (fallback, buttons) = fixture.boot();
        assert!(fallback);
        assert_eq!(&buttons[..2], &[SwapButton::UpTaunt, SwapButton::UpTaunt]);
        assert_eq!(std::fs::read_to_string(fixture.file("aegis_swap.toml")).unwrap(), bad);
    }
}

#[test]
fn release_new_file_overrides_both_legacy_bindings_without_rewriting_legacy() {
    let fixture = Fixture::new();
    fixture.write("aegis_css_controls.toml", RELEASE_CONTROLS);
    // A remembered but disabled P2 must also lose its stale binding to the
    // explicit controls-only value; enabling a duo still happens on CSS.
    for enabled in [false, true] {
        let legacy = menu_settings::serialize(&legacy_settings(enabled));
        fixture.write("aegis_swap.toml", &legacy);
        let (fallback, buttons) = fixture.boot();
        assert!(!fallback);
        assert_eq!(&buttons[..2], &[SwapButton::UpTaunt, SwapButton::UpTaunt]);
        assert_eq!(std::fs::read_to_string(fixture.file("aegis_swap.toml")).unwrap(), legacy);
    }
}

#[test]
fn release_controls_override_a_recovered_legacy_backup_too() {
    let fixture = Fixture::new();
    fixture.write("aegis_css_controls.toml", RELEASE_CONTROLS);
    fixture.write("aegis_swap.toml.eia-previous", &menu_settings::serialize(&legacy_settings(true)));
    let (fallback, buttons) = fixture.boot();
    assert!(!fallback);
    assert_eq!(&buttons[..2], &[SwapButton::UpTaunt, SwapButton::UpTaunt]);
}

#[test]
fn release_missing_controls_and_legacy_default_to_up_taunt() {
    let fixture = Fixture::new();
    assert_eq!(fixture.boot(), (true, [SwapButton::UpTaunt; 8]));
}

#[test]
fn release_all_ten_controls_reach_independent_p1_and_p2_match_pairs() {
    let fixture = Fixture::new();
    let choices = SwapButton::ALL;
    for p1 in choices { for p2 in choices {
        fixture.write("aegis_css_controls.toml", &format!(
            "player1_swap_button = \"{}\"\nplayer2_swap_button = \"{}\"\n", p1.as_str(), p2.as_str()));
        let (_, buttons) = fixture.boot();
        let mut draft = Draft::default();
        for (player, button) in draft.players.iter_mut().zip(buttons) { player.button = button; }
        draft.select(0, selection("ike", 1)).unwrap();
        draft.select(0, selection("marth", 6)).unwrap();
        draft.select(1, selection("kirby", 2)).unwrap();
        draft.select(1, selection("demon", 8)).unwrap();
        let lineup = draft.match_lineup().unwrap();
        assert_eq!(lineup.pairs.len(), 2);
        assert_eq!(lineup.pairs[0].1.swap_button, p1);
        assert_eq!(lineup.pairs[1].1.swap_button, p2);
        assert_eq!(lineup.pairs[0].1.swap_costume, 6);
        assert_eq!(lineup.pairs[1].1.swap_costume, 8);
    }}
}

#[test]
fn release_partial_or_invalid_controls_have_documented_fallback_behavior() {
    let fixture = Fixture::new();
    fixture.write("aegis_swap.toml", &menu_settings::serialize(&legacy_settings(true)));
    fixture.write("aegis_css_controls.toml", "player1_swap_button=\"left_stick\"");
    assert_eq!(&fixture.boot().1[..2], &[SwapButton::LeftStick, SwapButton::RightStick]);
    // One invalid value rejects the full new document, not only that line.
    fixture.write("aegis_css_controls.toml", "player1_swap_button=\"left_stick\"\nplayer2_swap_button=\"A\"");
    assert_eq!(&fixture.boot().1[..2], &[SwapButton::DownTaunt, SwapButton::RightStick]);
}
