//! SSBU 13.0.5 native CSS two-step selection frontend.
//!
//! The game keeps ownership of its cursor, token, color controls, and panel.
//! The first confirmation is held open; the second restores the saved main
//! before native code places its token. Only copied values survive a frame.
//! Resource loading/publication is deliberately not performed by this module.
use crate::css_state::{Draft, MatchLineup, Phase, Pick, Selection, PLAYER_COUNT};
use crate::css_ready::{self, Observation};
use crate::config::SwapButton;
use skyline::hooks::{getRegionAddress, InlineCtx, Region};
use std::sync::{atomic::{AtomicUsize, Ordering}, Mutex, OnceLock};

const UPDATE: usize = 0x01a1_2f60;
const PLACE_TOKEN: usize = 0x01a1_c3b0;
const SET_SELECTION: usize = 0x01a0_29b0;
const DRAW_CARD: usize = 0x019f_d290;
const SET_LAYOUT_ACTIVE: usize = 0x0377_60f0;

pub const SIGNATURES: &[(usize, &[u32])] = &[
    (UPDATE, &[0xfc180fea, 0x6d0123e9, 0xa9026ffc, 0xa90367fa]),
    (PLACE_TOKEN, &[0xd10143ff, 0xa9015ff8, 0xa90257f6, 0xa9034ff4]),
    (SET_SELECTION, &[0xd10183ff, 0xf9000bf9, 0xa9025ff8, 0xa90357f6]),
    (DRAW_CARD, &[0xa9ba6ffc, 0xa90167fa, 0xa9025ff8, 0xa90357f6]),
    (SET_LAYOUT_ACTIVE, &[0xd10143ff, 0xf9000bf7, 0xa90257f6, 0xa9034ff4]),
    // CSS action 4 (confirm) and action 5 (cancel) mapping stores.
    (0x01a2_3d20, &[0x321b03e9, 0xb9001109, 0xf8756b68, 0xb900151c]),
    // Ready-banner event ID 6: intercept before native button animation and
    // scene+f89 latch. x28=scene; w8=event. -1 takes the no-event branch.
    (0x01a2_ba00, &[0xb9402ec8, 0x3100051f, 0x54000500, 0x7100191f, 0x54000421, 0xf94043e8]),
    // Start (mapped action 6, fresh mask 2): w8=all-native-panels-ready.
    // Zero takes the normal ignored-Start path BEFORE selecting Ready ID 6.
    (0x01a2_bb38, &[0x3946c108, 0x36080548, 0x397e1f88, 0x34000508,
        0x321f07e1, 0xaa1303e0, 0x2a1f03e2, 0x94751823]),
    (0x01a2_ba8c, &[0x321f07fa, 0x393e2798, 0x8b131328, 0xf9400508]),
    (0x01a2_bbcc, &[0x2a1f03f4, 0x321f07fa, 0x393e2798, 0x14000004]),
];

struct Frontend {
    draft: Draft,
    scene_identity: usize,
    last_frame: u32,
    observations: [Observation; PLAYER_COUNT],
    errors: [Option<&'static str>; PLAYER_COUNT],
    bindings: [SwapButton; PLAYER_COUNT],
    custom_visual: [bool; PLAYER_COUNT],
    custom_label: [bool; PLAYER_COUNT],
    transition_error: Option<String>,
    committed: bool,
    supported: bool,
}

impl Default for Frontend {
    fn default() -> Self {
        Self {
            draft: Draft::default(), scene_identity: 0, last_frame: 0,
            observations: [Observation::default(); PLAYER_COUNT],
            errors: [None; PLAYER_COUNT], supported: false,
            bindings: [SwapButton::UpTaunt; PLAYER_COUNT],
            custom_visual: [false; PLAYER_COUNT], transition_error: None, committed: false,
            custom_label: [false; PLAYER_COUNT],
        }
    }
}

static FRONTEND: OnceLock<Mutex<Frontend>> = OnceLock::new();
// A placement call only belongs to us while the verified scene update is on
// this thread's stack. Native placement also serves non-interactive cleanup.
static LIVE_SCENE: AtomicUsize = AtomicUsize::new(0);
static LAST_UNSUPPORTED_MODE: AtomicUsize = AtomicUsize::new(usize::MAX);
static UNSUPPORTED_LOGS: AtomicUsize = AtomicUsize::new(0);
static LAST_SCENE: AtomicUsize = AtomicUsize::new(0);
static LAST_FRAME: AtomicUsize = AtomicUsize::new(0);
static PLACEMENT_DIAGNOSTICS: AtomicUsize = AtomicUsize::new(0);
static RENDER_DIAGNOSTICS: Mutex<Vec<(usize, usize, u8)>> = Mutex::new(Vec::new());

fn state() -> &'static Mutex<Frontend> { FRONTEND.get_or_init(|| Mutex::new(Frontend::default())) }

/// A copied, validated draft. An unfinished partner choice must never start
/// a match with an old or half-edited pair silently retained.
pub fn snapshot() -> Result<MatchLineup, String> {
    let guard = state().lock().map_err(|_| "CSS state unavailable")?;
    if !guard.supported { return Ok(MatchLineup::default()); }
    css_ready::validate(&guard.draft, &guard.observations)
}

pub fn initialize_defaults(settings: &crate::menu_settings::MenuSettings) {
    let mut defaults = [SwapButton::UpTaunt; PLAYER_COUNT];
    defaults[0] = settings.lineup.primary.swap_button;
    defaults[1] = settings.remembered.as_ref().map_or(SwapButton::UpTaunt, |p| p.swap_button);
    let bindings = crate::css_preferences::read(std::path::Path::new(crate::css_preferences::PATH), defaults)
        .unwrap_or_else(|error| { crate::trace!(&format!("CSS controls: {}; using previous bindings", error)); defaults });
    crate::options::initialize(bindings);
    let bindings=std::array::from_fn(|i|crate::options::current().players[i].primary());
    if let Ok(mut guard) = state().lock() {
        guard.bindings = bindings;
        for (i,(player, button)) in guard.draft.players.iter_mut().zip(bindings).enumerate() {
            crate::options::current().players[i].apply(player); player.button = button; }
    }
}

pub fn bindings() -> [SwapButton; PLAYER_COUNT] {
    state().lock().map(|guard| guard.bindings).unwrap_or([SwapButton::UpTaunt; PLAYER_COUNT])
}

/// True only while executing the verified local CSS frame, not after leaving
/// CSS and not in a loading worker that merely retained a former scene pointer.
pub fn css_active() -> bool { LIVE_SCENE.load(Ordering::Acquire) != 0 }

/// Kept separate from physical input decoding; callers must establish the
/// requesting CSS controller/port, rather than polling every pad globally.
pub fn cycle_binding(port: usize) -> bool {
    let Ok(mut guard) = state().lock() else { return false; };
    if !guard.supported || port >= PLAYER_COUNT { return false; }
    guard.draft.players[port].cycle_button();
    guard.committed = false;
    guard.bindings[port] = guard.draft.players[port].button;
    let buttons = guard.bindings;
    drop(guard);
    if let Err(error) = crate::options::save_binding(port,buttons[port]) {
        crate::trace!(&format!("CSS controls changed for this session, but save failed: {}", error));
    }
    true
}

#[inline] fn shaped(p: usize) -> bool { p >= 0x10000 && p & 7 == 0 }
#[inline] unsafe fn word(p: usize, offset: usize) -> u32 { ((p + offset) as *const u32).read() }
#[inline] unsafe fn pointer(p: usize, offset: usize) -> usize { ((p + offset) as *const usize).read() }
#[inline] unsafe fn byte(p: usize, offset: usize) -> u8 { ((p + offset) as *const u8).read() }

unsafe fn object(shared_ref: usize) -> Option<usize> {
    if !shaped(shared_ref) { return None; }
    let p = pointer(shared_ref, 8);
    shaped(p).then_some(p)
}

unsafe fn input_for_hand(hand: usize) -> Option<usize> {
    let wrapper = pointer(hand, 0x10);
    if !shaped(wrapper) { return None; }
    object(wrapper)
}

unsafe fn selection(panel: usize) -> Option<Selection> {
    Selection::from_native(pointer(panel, 0x200) as u64, pointer(panel, 0x208) as u64,
                           byte(panel, 0x210) as u32)
}

unsafe fn panels(scene: usize) -> Vec<(usize, usize)> {
    let begin = pointer(scene, 0x250);
    let end = pointer(scene, 0x258);
    if !shaped(begin) || end < begin || (end - begin) % 16 != 0 || end - begin > 16 * 10 {
        return Vec::new();
    }
    (begin..end).step_by(16).filter_map(|r| {
        let panel = object(r)?;
        let port = word(panel, 0x150) as usize;
        (port < PLAYER_COUNT).then_some((port, panel))
    }).collect()
}

unsafe fn supported_scene(scene: usize) -> bool {
    // Restrict the prototype to ordinary local Smash. Story, training, online,
    // squad-strike, tournament and special selection scenes are not enabled.
    crate::options::enabled() && shaped(scene) && word(scene, 0x16c) == 0 && word(scene, 0x170) == 0
}

unsafe fn hold_selection_open(panel: usize, hand: usize) {
    ((panel + 0x6bd) as *mut u8).write(0);
    if let Some(input) = input_for_hand(hand) {
        // Native confirm and pickup actions test fresh-press bit 1 (mask 2).
        // These are separate mapped actions, not a held-A field. Do not
        // consume movement, color cycling, or unrelated controller inputs.
        for offset in [0x1a8, 0x1ac] {
            let p = (input + offset) as *mut u32;
            p.write(p.read() & !2);
        }
    }
}

unsafe fn restore_main(panel: usize, main: Selection) {
    let set: unsafe extern "C" fn(usize, u64, u64, u32) =
        core::mem::transmute(getRegionAddress(Region::Text) as usize + SET_SELECTION);
    set(panel, main.tag, main.actual_tag, main.color);
}

unsafe fn reset_card(panel: usize, card: usize) {
    crate::css_display::reset_pair_visual(card);
    let redraw: unsafe extern "C" fn(usize, u64, u64, u32, u32, u32) =
        core::mem::transmute(getRegionAddress(Region::Text) as usize + DRAW_CARD);
    redraw(card, pointer(panel, 0x200) as u64, pointer(panel, 0x208) as u64,
           byte(panel, 0x210) as u32, byte(panel, 0x6c2) as u32, 1);
}

unsafe fn resume_layout(scene: usize) {
    // Mirrors native update entry 1a12f94..1a12fa4. The ready branch disables
    // this layout before queuing state 5; rolling back the queue alone would
    // leave an apparently frozen selection screen after a validation error.
    let holder = pointer(scene, 0x198);
    if !shaped(holder) { return; }
    let wrapper = pointer(holder, 0);
    if !shaped(wrapper) { return; }
    let layout = pointer(wrapper, 0);
    if !shaped(layout) { return; }
    let set_active: unsafe extern "C" fn(usize, u32) =
        core::mem::transmute(getRegionAddress(Region::Text) as usize + SET_LAYOUT_ACTIVE);
    set_active(layout, 1);
}

/// Synchronize removal, native token pickup and native color changes without
/// retaining pointers to UI objects after returning to the game.
unsafe fn synchronize(scene: usize) {
    let current = panels(scene);
    let Ok(mut guard) = state().lock() else { return; };
    let previous_draft = guard.draft.clone();
    let previous_observations = guard.observations;
    let mut present = [false; PLAYER_COUNT];
    for (port, panel) in current {
        present[port] = true;
        let ready = byte(panel, 0x6bd) != 0;
        let old = guard.observations[port];
        if (old.panel_identity != 0 && old.panel_identity != panel) || word(panel, 0x1f8) != 0 {
            guard.draft.clear(port);
            guard.errors[port] = None;
        } else if old.ready && !ready && matches!(guard.draft.players[port].phase, Phase::Ready {..}) {
            guard.draft.cancel(port);
            guard.errors[port] = None;
        }
        // The native card still owns costume cycling after the main token is
        // placed. Keep the saved main costume aligned with that native data.
        if ready {
            if let Some(now) = selection(panel) {
                if let Phase::Ready {main, partner} = guard.draft.players[port].phase {
                    if now.fighter.kind == main.fighter.kind {
                        guard.draft.players[port].phase = Phase::Ready {main: now, partner};
                    } else {
                        // Another native scene operation replaced the token.
                        // Never keep a hidden pair attached to a different main.
                        guard.draft.clear(port);
                    }
                }
            }
        }
        guard.observations[port] = Observation {
            panel_identity: panel, ready, participating: word(panel, 0x1f8) != 3,
            selected_kind: selection(panel).map(|s| s.fighter.kind),
            random: css_ready::random_selection(pointer(panel, 0x200) as u64, pointer(panel, 0x208) as u64),
        };
    }
    for port in 0..PLAYER_COUNT {
        if !present[port] {
            guard.draft.clear(port);
            guard.observations[port] = Observation::default();
            guard.errors[port] = None;
        }
    }
    if guard.draft != previous_draft || guard.observations != previous_observations {
        guard.committed = false;
        // CPU choices do not pass through our human token-placement hook.
        // Refresh an existing warning on edits, including Random -> named.
        let Frontend { transition_error, draft, observations, .. } = &mut *guard;
        css_ready::refresh_warning(transition_error, draft, observations);
    }
}

#[cfg(feature = "ready-trace")]
unsafe fn trace_ready_snapshot(scene: usize, event: &str) {
    // Called only for changed rejection messages or actual queued transitions,
    // never unconditionally from the frequently visited native Start precheck.
    static CAPTURES: AtomicUsize = AtomicUsize::new(0);
    let capture = CAPTURES.fetch_add(1, Ordering::Relaxed);
    if capture >= 24 { return; }
    if !supported_scene(scene) { return; }
    let players = state().lock().ok().map(|guard| guard.draft.players);
    let mut message = format!("READY_DIAG capture={} event={} frame={} state={} ready={} scene={:#x}",
        capture, event, word(scene, 0x13c), word(scene, 0x138), word(scene, 0x174), scene);
    for (port, panel) in panels(scene) {
        let tag = pointer(panel, 0x200) as u64;
        let actual = pointer(panel, 0x208) as u64;
        let name = selection(panel).map_or("unresolved", |s| s.fighter.name);
        message.push_str(&format!("\nREADY_DIAG P{} type={} ready={} selected={} color={} random={} tag={:#x} actual={:#x}",
            port + 1, word(panel, 0x1f8), byte(panel, 0x6bd), name, byte(panel, 0x210),
            css_ready::random_selection(tag, actual), tag, actual));
        if let Some(players) = &players {
            let phase = players[port].phase;
            if let Some(main) = players[port].main() {
                let partner = match phase { Phase::Ready {partner, ..} => partner, _ => None };
                message.push_str(&format!("\nREADY_DIAG P{} main={} c{:02} partner={} c{:02} complete={} button={:?}",
                    port + 1, main.fighter.name, main.color,
                    partner.map_or("none", |p| p.fighter.name), partner.map_or(0, |p| p.color),
                    matches!(phase, Phase::Ready {..}), players[port].button));
            }
        }
    }
    crate::ready_trace!(&message);
}

/// Runs in the common CSS input handler, before UPDATE's queued-state phase.
/// Do not use LIVE_SCENE here: that only covers the separate token handler.
unsafe fn allow_ready_request(scene: usize, source: &str) -> bool {
    if !supported_scene(scene) { return true; }
    let owns_scene = state().lock().map(|g| g.supported && g.scene_identity == scene).unwrap_or(false);
    if !owns_scene {
        // Input can run before our first update. Do not require an EIA draft
        // to reject a live Random slot; keep this early native read-only path.
        return !panels(scene).into_iter().any(|(_, panel)| word(panel, 0x1f8) != 3 &&
            css_ready::random_selection(pointer(panel, 0x200) as u64, pointer(panel, 0x208) as u64));
    }
    synchronize(scene);
    match snapshot() {
        Ok(_) => {
            if let Ok(mut guard) = state().lock() { guard.transition_error = None; }
            true
        }
        Err(error) => {
            let changed = if let Ok(mut guard) = state().lock() {
                let changed = guard.transition_error.as_ref() != Some(&error);
                guard.transition_error = Some(error.clone());
                changed
            } else { true };
            if changed { crate::trace!(&format!("CSS READY PRECHECK blocked source={}: {}", source, error)); }
            #[cfg(feature = "ready-trace")]
            if changed { trace_ready_snapshot(scene, &format!("blocked-{}: {}", source, error)); }
            // No native latch, queue, input-history, token or animation writes.
            false
        }
    }
}

#[skyline::hook(offset = 0x01a2_ba04, inline)]
unsafe fn ready_banner_precheck(ctx: &mut InlineCtx) {
    if ctx.registers[8].w() == 6 && !allow_ready_request(ctx.registers[28].x() as usize, "banner") {
        ctx.registers[8].set_w(u32::MAX);
    }
}

#[skyline::hook(offset = 0x01a2_bb44, inline)]
unsafe fn ready_start_precheck(ctx: &mut InlineCtx) {
    // Even if native readiness is false, report an unfinished EIA partner.
    // Only a fresh Start reaches this instruction; movement and B are untouched.
    if !allow_ready_request(ctx.registers[28].x() as usize, "start") {
        ctx.registers[8].set_w(0);
    }
}

unsafe fn cancel_partner_choice(scene: usize) {
    let begin = pointer(scene, 0x238);
    let end = pointer(scene, 0x240);
    if !shaped(begin) || end < begin || (end - begin) % 16 != 0 || end - begin > 16 * 10 { return; }
    for hand_ref in (begin..end).step_by(16) {
        let Some(hand) = object(hand_ref) else { continue; };
        let port = word(hand, 0x28) as usize;
        if port >= PLAYER_COUNT || word(hand, 0x30) as usize != port || byte(hand, 0x36) == 0 { continue; }
        let Some(input) = input_for_hand(hand) else { continue; };
        if byte(input, 0x4aa) == 0 || word(input, 0x1ac) & 2 == 0 { continue; }
        let consumed = {
            let Ok(mut guard) = state().lock() else { continue; };
            if !matches!(guard.draft.players[port].phase, Phase::Partner {..} | Phase::Third {..}) { false }
            else {
                guard.draft.cancel(port);
                guard.errors[port] = None;
                guard.transition_error = None;
                guard.committed = false;
                true
            }
        };
        if consumed {
            // CSS ctor 1a23d2c binds action 5 to native cancel. 37638a0's
            // per-action output starts at +198; its fresh-press mask is 2.
            // Preserve held/history bits so keeping B down does not create a
            // second fresh press next frame and leave the selection screen.
            let cancel = (input + 0x1ac) as *mut u32;
            cancel.write(cancel.read() & !2);
            crate::trace!(&format!("CSS P{} partner cancelled; choosing a new main", port + 1));
        }
    }
}

unsafe fn render(scene: usize) {
    let (draft, errors, mut custom_visual, mut custom_label, transition_error) = {
        let Ok(guard) = state().lock() else { return; };
        (guard.draft.clone(), guard.errors, guard.custom_visual, guard.custom_label, guard.transition_error.clone())
    };
    for (port, panel) in panels(scene) {
        if word(panel, 0x1f8) != 0 { continue; }
        let card = pointer(panel, 0x5e8);
        if !shaped(card) { continue; }
        let player = draft.players[port];
        let mut pair_status = None;
        let mut label_status = None;
        if crate::css_labels::native_solo_name(player.phase, byte(panel, 0x6bd) != 0) {
            // The native/CSK draw path knows the actual added fighter and
            // costume name. Restore once after EIA wrote any prompt or pair;
            // then leave native naming alone instead of guessing a base name.
            if custom_visual[port] || custom_label[port] {
                reset_card(panel, card);
                custom_visual[port] = false;
                custom_label[port] = false;
            }
        } else { match player.phase {
            Phase::Main => {
                if custom_visual[port] { reset_card(panel, card); custom_visual[port] = false; }
                label_status = Some(crate::css_display::render_label(card, "Choose main fighter"));
            }
            Phase::Partner {main} => {
                let hint = errors[port].map(str::to_owned).unwrap_or_else(||
                    format!("{} / Choose partner", crate::css_display::fighter_label(main.fighter)));
                if let Some(hover) = selection(panel).filter(|s| s.fighter.kind != main.fighter.kind) {
                    pair_status = Some(crate::css_display::render_pair(card, 0xc100_0000_0000_0000 | main.fighter.ui_hash(), main.color,
                                                   0xc100_0000_0000_0000 | hover.fighter.ui_hash(), hover.color, &hint));
                    custom_visual[port] = true;
                } else {
                    if custom_visual[port] { reset_card(panel, card); custom_visual[port] = false; }
                    label_status = Some(crate::css_display::render_label(card, &hint));
                }
            }
            Phase::Third {main,partner} => {
                let hint=errors[port].unwrap_or("Choose fighter 3 (repeat 2 to finish)");
                let hover=selection(panel).filter(|s|
                    s.fighter.kind != main.fighter.kind && s.fighter.kind != partner.fighter.kind);
                pair_status=Some(if let Some(third)=hover {
                    crate::css_display::render_trio(card,
                        0xc100_0000_0000_0000 | main.fighter.ui_hash(),main.color,
                        0xc100_0000_0000_0000 | partner.fighter.ui_hash(),partner.color,
                        0xc100_0000_0000_0000 | third.fighter.ui_hash(),third.color,hint)
                } else {
                    crate::css_display::render_pair(card,
                        0xc100_0000_0000_0000 | main.fighter.ui_hash(),main.color,
                        0xc100_0000_0000_0000 | partner.fighter.ui_hash(),partner.color,hint)
                });
                custom_visual[port]=true;
            }
            Phase::Ready {main, partner: Some(partner)} => {
                let mut label = format!("{} / {}", crate::css_display::fighter_label(main.fighter),
                                    crate::css_display::fighter_label(partner.fighter));
                if let Some(third)=player.third {label.push_str(&format!(" / {}",crate::css_display::fighter_label(third.fighter)));}
                pair_status = Some(if let Some(third)=player.third {
                    crate::css_display::render_trio(card,
                        0xc100_0000_0000_0000 | main.fighter.ui_hash(),main.color,
                        0xc100_0000_0000_0000 | partner.fighter.ui_hash(),partner.color,
                        0xc100_0000_0000_0000 | third.fighter.ui_hash(),third.color,&label)
                } else {
                    crate::css_display::render_pair(card, 0xc100_0000_0000_0000 | main.fighter.ui_hash(), main.color,
                        0xc100_0000_0000_0000 | partner.fighter.ui_hash(), partner.color, &label)
                });
                custom_visual[port] = true;
            }
            Phase::Ready {partner: None, ..} => {} // Native-name branch above.
        } }
        if let Some(error) = &transition_error {
            label_status = Some(crate::css_display::render_label(card, error));
        }
        custom_label[port] |= label_status == Some(true)
            || pair_status.as_ref().map_or(false, |status| status.label);
        // Once per newly encountered scene/panel/phase, at most 24 summaries.
        // These are returned results of calls already made above; no extra
        // layout/pane dereferences or native rendering calls are introduced.
        let phase = match player.phase {
            Phase::Main => 0,
            Phase::Partner {..} => 1,
            Phase::Third {..} => 4,
            Phase::Ready {partner: Some(_), ..} => 2,
            Phase::Ready {partner: None, ..} => 3,
        };
        let report = if let Ok(mut seen) = RENDER_DIAGNOSTICS.lock() {
            let key = (scene, panel, phase);
            if seen.len() < 24 && !seen.contains(&key) { seen.push(key); true } else { false }
        } else { false };
        if report {
            crate::trace!(&format!("CSS RENDER P{} phase={} panel={:#x} card={:#x} pair={:?} label={:?}",
                port + 1, phase, panel, card, pair_status, label_status));
        }
    }
    if let Ok(mut guard) = state().lock() {
        guard.custom_visual = custom_visual;
        guard.custom_label = custom_label;
    }
}

#[skyline::hook(offset = 0x01a1_2f60)]
unsafe fn update_css(scene: usize) {
    if shaped(scene) {
        let frame = word(scene, 0x13c) as usize;
        let new_scene = LAST_SCENE.swap(scene, Ordering::Relaxed) != scene;
        let restarted = frame < LAST_FRAME.swap(frame, Ordering::Relaxed);
        if new_scene || restarted {
            if let Err(error) = crate::css_loading::retire_for_css_entry() {
                crate::trace!(&format!("CSS previous match retirement deferred: {}", error));
            }
        }
    }
    if !supported_scene(scene) {
        if let Ok(mut guard) = state().lock() { guard.supported = false; }
        crate::css_match::set_expansion_enabled(false);
        if shaped(scene) {
            let mode = word(scene, 0x16c) as usize;
            let variant = word(scene, 0x170) as usize;
            let key = mode | (variant << 32);
            if LAST_UNSUPPORTED_MODE.swap(key, Ordering::Relaxed) != key &&
                UNSUPPORTED_LOGS.fetch_add(1, Ordering::Relaxed) < 8 {
                crate::trace!(&format!("CSS untouched mode={} variant={} state={}", mode, variant, word(scene, 0x138)));
            }
        }
        original!()(scene);
        return;
    }
    let frame = word(scene, 0x13c);
    let mut entered = false;
    if let Ok(mut guard) = state().lock() {
        if guard.scene_identity != scene || frame < guard.last_frame || !guard.supported {
            let bindings = std::array::from_fn(|i|crate::options::current().players[i].primary());
            *guard = Frontend::default();
            guard.bindings = bindings;
            for (i,(player, button)) in guard.draft.players.iter_mut().zip(bindings).enumerate() {
            crate::options::current().players[i].apply(player); player.button = button; }
            guard.scene_identity = scene;
            entered = true;
        }
        guard.last_frame = frame;
        guard.supported = true;
    }
    if entered {
        crate::exit_trace::event("css-return entered supported scene");
        crate::css_match::set_expansion_enabled(false);
        crate::trace!("CSS entered local Smash: choose main, then partner; same fighter selects solo");
    }
    synchronize(scene);
    cancel_partner_choice(scene);
    let state_index = word(scene, 0x134) as usize;
    let prior_queued_state = if state_index <= 0x12 { Some(word(scene, 0xe8 + state_index * 4)) } else { None };
    let previous = LIVE_SCENE.swap(scene, Ordering::AcqRel);
    original!()(scene);
    LIVE_SCENE.store(previous, Ordering::Release);
    synchronize(scene);
    if word(scene, 0x174) != 1 {
        if let Ok(mut guard) = state().lock() { guard.committed = false; }
    }
    if word(scene, 0x174) == 1 && prior_queued_state.is_some() &&
        !state().lock().map(|g| g.committed).unwrap_or(true) {
        #[cfg(feature = "ready-trace")]
        trace_ready_snapshot(scene, "native-ready-before-commit");
        let result = snapshot().and_then(|lineup| crate::css_loading::commit(lineup));
        #[cfg(feature = "ready-trace")]
        crate::ready_trace!(&format!("READY_DIAG commit-return {:?}", result));
        match result {
            Ok(()) => { if let Ok(mut guard) = state().lock() { guard.committed = true; guard.transition_error = None; } }
            Err(error) => {
                crate::trace!(&format!("CSS ready blocked: {}", error));
                // UPDATE only queues state 5; it has not destroyed the scene.
                // Restore the exact pre-update queue slot, not a guessed ID.
                if let Some(prior) = prior_queued_state.filter(|_| word(scene, 0x134) as usize == state_index) {
                    ((scene + 0xe8 + state_index * 4) as *mut u32).write(prior);
                    ((scene + 0x174) as *mut u32).write(0);
                    resume_layout(scene);
                }
                if let Ok(mut guard) = state().lock() { guard.transition_error = Some(error); }
            }
        }
    }
    // Native update owns all frame mutations first; display overrides are
    // applied afterwards so hover/ready rendering cannot immediately erase them.
    render(scene);
}

#[skyline::hook(offset = 0x01a1_c3b0)]
unsafe fn place_token(scene: usize, hand_ref: usize, panel_ref: usize, snap: usize) {
    let diagnostic = PLACEMENT_DIAGNOSTICS.fetch_add(1, Ordering::Relaxed) < 24;
    let live_scene = LIVE_SCENE.load(Ordering::Acquire);
    if live_scene != scene || snap != 0 {
        if diagnostic {
            crate::trace!(&format!("CSS PLACE native reason=scope-or-snap scene={:#x} live={:#x} snap={} hand_ref={:#x} panel_ref={:#x}",
                scene, live_scene, snap, hand_ref, panel_ref));
        }
        original!()(scene, hand_ref, panel_ref, snap);
        return;
    }
    let (Some(hand), Some(panel)) = (object(hand_ref), object(panel_ref)) else {
        if diagnostic {
            crate::trace!(&format!("CSS PLACE native reason=shared-reference hand_ref={:#x} panel_ref={:#x}", hand_ref, panel_ref));
        }
        original!()(scene, hand_ref, panel_ref, snap);
        return;
    };
    let port = word(panel, 0x150) as usize;
    if port >= PLAYER_COUNT {
        if diagnostic { crate::trace!(&format!("CSS PLACE native reason=port port={} panel={:#x}", port, panel)); }
        original!()(scene, hand_ref, panel_ref, snap);
        return;
    }
    let panel_type = word(panel, 0x1f8);
    if panel_type != 0 {
        if diagnostic { crate::trace!(&format!("CSS PLACE native reason=panel-type port={} type={}", port, panel_type)); }
        original!()(scene, hand_ref, panel_ref, snap);
        return;
    }
    let hand_port = word(hand, 0x28) as usize;
    if hand_port != port {
        if diagnostic { crate::trace!(&format!("CSS PLACE native reason=hand-owner port={} hand_port={}", port, hand_port)); }
        original!()(scene, hand_ref, panel_ref, snap);
        return;
    }
    let tag = pointer(panel, 0x200) as u64;
    let actual_tag = pointer(panel, 0x208) as u64;
    let color = byte(panel, 0x210) as u32;
    let selected = Selection::from_native(tag, actual_tag, color);
    if diagnostic {
        crate::trace!(&format!("CSS PLACE eligible port={} type={} hand_port={} tag={:#x} actual={:#x} color={} decoded={:?}",
            port, panel_type, hand_port, tag, actual_tag, color, selected.map(|s| s.fighter.name)));
    }
    let current_panels = panels(scene);
    enum Action { Native, Hold, Ready(Selection) }
    let action = {
        let Ok(mut guard) = state().lock() else {
            original!()(scene, hand_ref, panel_ref, snap);
            return;
        };
        let phase = guard.draft.players[port].phase;
        guard.transition_error = None;
        guard.committed = false;
        // CPU and vanilla solo panels are not represented by a stored duo,
        // but native runtime matching is kind-based, so their main must count.
        if let Phase::Partner {main} | Phase::Third {main,..} = phase {
            let solo_pick = selected.map_or(false, |pick| pick.fighter.kind == main.fighter.kind);
            if !solo_pick && current_panels.iter().any(|(other, p)| *other != port && word(*p, 0x1f8) != 3 &&
                byte(*p, 0x6bd) != 0 && selection(*p).map_or(false, |s| s.fighter.kind == main.fighter.kind)) {
                guard.errors[port] = Some("Main also selected by another player");
                drop(guard);
                hold_selection_open(panel, hand);
                return;
            }
        }
        match (phase, selected) {
            (Phase::Partner {main}, Some(pick)) if main.fighter.kind == pick.fighter.kind => {
                // No invented input mask: select the same fighter again for a
                // vanilla solo token. Preserve its original main costume.
                guard.draft.solo(port);
                guard.errors[port] = None;
                Action::Ready(main)
            }
            (_, Some(pick)) => match guard.draft.select(port, pick) {
                Ok(Pick::MainSaved | Pick::PartnerSaved) => {
                    guard.errors[port] = None;
                    Action::Hold
                }
                Ok(Pick::PairReady) => {
                    guard.errors[port] = None;
                    Action::Ready(guard.draft.players[port].main().unwrap())
                }
                Err(error) => {
                    guard.errors[port] = Some(error);
                    // A third player can remain a normal solo selection.
                    if matches!(phase, Phase::Main) { Action::Native } else { Action::Hold }
                }
            },
            (Phase::Partner {..} | Phase::Third {..}, None) => {
                guard.errors[port] = Some("This fighter cannot be a partner");
                Action::Hold
            }
            (_, None) => {
                guard.draft.clear(port);
                guard.errors[port] = None;
                Action::Native
            }
        }
    };
    match action {
        Action::Native => original!()(scene, hand_ref, panel_ref, snap),
        Action::Hold => {
            hold_selection_open(panel, hand);
            crate::trace!(&format!("CSS P{} main/partner pick kept open", port + 1));
        }
        Action::Ready(main) => {
            restore_main(panel, main);
            ((panel + 0x6bd) as *mut u8).write(1);
            original!()(scene, hand_ref, panel_ref, snap);
            crate::trace!(&format!("CSS P{} ready main={} costume=c{:02}", port + 1, main.fighter.name, main.color));
        }
    }
}

pub unsafe fn install() -> bool {
    let base = getRegionAddress(Region::Text) as usize;
    for (offset, words) in SIGNATURES {
        if matches!(crate::native_compat::check(*offset,words,base as u64,
            |at|((base+at) as *const u32).read()),crate::native_compat::Check::Mismatch {..}) {
            crate::trace!(&format!("CSS disabled: native signature mismatch at {:#x}", offset));
            return false;
        }
    }
    skyline::install_hooks!(update_css, place_token, ready_banner_precheck, ready_start_precheck);
    crate::trace!("CSS frontend hooks installed (SSBU 13.0.5; early Ready guards)");
    true
}
