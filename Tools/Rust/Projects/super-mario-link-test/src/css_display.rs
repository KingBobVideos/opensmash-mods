//! Native CSS card rendering for SSBU 13.0.5.
//!
//! Reuses the small echo portrait (`set_rep_dash_chara`) beside the normal
//! character portrait. All pointers are borrowed for this call. The game's
//! accessor owns requested images and its picture setter copies the texture's
//! shared reference. The text setter copies UTF-16 into the game's text box.
//! No card, pane, texture, or caller label pointer is retained here.
use skyline::hooks::{getRegionAddress, Region};
use std::sync::atomic::{AtomicU8, Ordering};
use crate::config::{Fighter, SwapButton};

/// Display names from the existing pair-builder roster, kept independent of
/// the internal fighter names used for resources and configuration.
pub fn fighter_label(fighter: Fighter) -> &'static str {
    match fighter.name {
        "buddy" => "Banjo & Kazooie",
        "bayonetta" => "Bayonetta",
        "koopa" => "Bowser",
        "koopajr" => "Bowser Jr.",
        "master" => "Byleth",
        "captain" => "Captain Falcon",
        "chrom" => "Chrom",
        "cloud" => "Cloud",
        "kamui" => "Corrin",
        "daisy" => "Daisy",
        "pitb" => "Dark Pit",
        "samusd" => "Dark Samus",
        "diddy" => "Diddy Kong",
        "donkey" => "Donkey Kong",
        "mariod" => "Dr. Mario",
        "duckhunt" => "Duck Hunt",
        "falco" => "Falco",
        "fox" => "Fox",
        "ganon" => "Ganondorf",
        "gekkouga" => "Greninja",
        "brave" => "Hero",
        "ike" => "Ike",
        "gaogaen" => "Incineroar",
        "inkling" => "Inkling",
        "shizue" => "Isabelle",
        "purin" => "Jigglypuff",
        "jack" => "Joker",
        "demon" => "Kazuya",
        "ken" => "Ken",
        "dedede" => "King Dedede",
        "krool" => "King K. Rool",
        "kirby" => "Kirby",
        "link" => "Link",
        "littlemac" => "Little Mac",
        "lucario" => "Lucario",
        "lucas" => "Lucas",
        "lucina" => "Lucina",
        "luigi" => "Luigi",
        "mario" => "Mario",
        "marth" => "Marth",
        "rockman" => "Mega Man",
        "metaknight" => "Meta Knight",
        "mewtwo" => "Mewtwo",
        "tantan" => "Min Min",
        "gamewatch" => "Mr. Game & Watch",
        "ness" => "Ness",
        "pikmin" => "Olimar",
        "pacman" => "Pac-Man",
        "palutena" => "Palutena",
        "peach" => "Peach",
        "pichu" => "Pichu",
        "pikachu" => "Pikachu",
        "packun" => "Piranha Plant",
        "pit" => "Pit",
        "robot" => "R.O.B.",
        "richter" => "Richter",
        "ridley" => "Ridley",
        "reflet" => "Robin",
        "rosetta" => "Rosalina & Luma",
        "roy" => "Roy",
        "ryu" => "Ryu",
        "samus" => "Samus",
        "edge" => "Sephiroth",
        "sheik" => "Sheik",
        "shulk" => "Shulk",
        "simon" => "Simon",
        "snake" => "Snake",
        "sonic" => "Sonic",
        "trail" => "Sora",
        "pickel" => "Steve",
        "dolly" => "Terry",
        "toonlink" => "Toon Link",
        "murabito" => "Villager",
        "wario" => "Wario",
        "wiifit" => "Wii Fit Trainer",
        "wolf" => "Wolf",
        "yoshi" => "Yoshi",
        "younglink" => "Young Link",
        "zelda" => "Zelda",
        "szerosuit" => "Zero Suit Samus",
        _ => fighter.name,
    }
}

pub fn button_label(button: SwapButton) -> &'static str {
    match button {
        SwapButton::UpTaunt => "Up Taunt",
        SwapButton::DownTaunt => "Down Taunt",
        SwapButton::RightStick => "Right Stick Click",
        SwapButton::LeftStick => "Left Stick Click",
        SwapButton::L => "L",
        SwapButton::R => "R",
        SwapButton::ZL => "ZL",
        SwapButton::ZR => "ZR",
        SwapButton::Y => "Y",
        SwapButton::X => "X",
    }
}

const PATH_FOR_PORTRAIT: usize = 0x0323_8a70;
const LOAD_BY_HASH: usize = 0x0323_c4e0;
const LOOKUP_PORTRAIT: usize = 0x0323_f330;
const CAST_PICTURE: usize = 0x0377_2ed0;
const CAST_TEXTBOX: usize = 0x0377_2fe0;
const APPLY_ANIMATION: usize = 0x0377_8300;
const BIND_PICTURE: usize = 0x0377_8b80;
const SET_TEXT: usize = 0x037a_2270;

// Includes the native call sites establishing the layout traversal and
// request arguments, as well as the function entries called below.
pub const SIGNATURES: &[(usize, &[u32])] = &[
    (PATH_FOR_PORTRAIT, &[0xd106c3ff, 0xa91667fc, 0xa9175ff8, 0xa91857f6]),
    (LOAD_BY_HASH, &[0xd10243ff, 0xf9001bfb, 0xa90467fa, 0xa9055ff8]),
    (LOOKUP_PORTRAIT, &[0xd100c3ff, 0xf9000bf3, 0xa9027bfd, 0x910083fd]),
    (CAST_PICTURE, &[0xf81e0ff3, 0xa9017bfd, 0x910043fd, 0xb0010e48]),
    (CAST_TEXTBOX, &[0xf81e0ff3, 0xa9017bfd, 0x910043fd, 0xb0010e48]),
    (APPLY_ANIMATION, &[0xfc1d0fe8, 0xf90007f5, 0xa9014ff4, 0xa9027bfd]),
    (BIND_PICTURE, &[0xd100c3ff, 0xa9014ff4, 0xa9027bfd, 0x910083fd]),
    (SET_TEXT, &[0xa9bd57fc, 0xa9014ff4, 0xa9027bfd, 0x910083fd]),
    (0x0377_6a6c, &[0xf9400668, 0xf9400508, 0xb4000208, 0xf9400d00]),
    (0x019e_8100, &[0xf9400660, 0xb9807002, 0xb9406803, 0x910023e1]),
];

static VERIFIED: AtomicU8 = AtomicU8::new(0);

#[derive(Clone, Copy, Debug, Default)]
pub struct RenderStatus {
    pub card_valid: bool,
    pub main_portrait: bool,
    pub partner_portrait: bool,
    pub third_portrait: bool,
    pub label: bool,
}

#[repr(C)]
struct PanePayload {
    pane: usize,
    picture: usize,
    textbox: usize,
    window: usize,
}

#[inline]
fn pointer_shaped(value: usize) -> bool {
    value >= 0x10000 && value & 7 == 0
}

#[inline]
fn valid_tag(tag: u64) -> bool {
    tag >> 56 == 0xc1 && tag & 0xff_ffff_ffff != 0
}

/// Call only from the native CSS thread with live game objects. Signature
/// checks protect version compatibility; they cannot validate stale pointers.
unsafe fn verified_base() -> Option<usize> {
    let base = getRegionAddress(Region::Text) as usize;
    match VERIFIED.load(Ordering::Acquire) {
        1 => Some(base),
        2 => None,
        _ => {
            let valid = SIGNATURES.iter().all(|(offset, words)| {
                !matches!(crate::native_compat::check(*offset,words,base as u64,
                    |at| ((base+at) as *const u32).read()),crate::native_compat::Check::Mismatch {..})
            });
            VERIFIED.store(if valid { 1 } else { 2 }, Ordering::Release);
            if valid { Some(base) } else { None }
        }
    }
}

unsafe fn read_pointer(object: usize, offset: usize) -> Option<usize> {
    if !pointer_shaped(object) { return None; }
    let value = ((object + offset) as *const usize).read();
    if pointer_shaped(value) { Some(value) } else { None }
}

// Native 0x3776360 receives x19=card+8, then at 0x3776a6c reads
// [x19+8] -> layout payload, [payload+8] -> internal, [internal+0x18]
// -> root pane. This helper receives the payload, i.e. [card+0x10].
// It dispatches root_pane->FindPaneByName(name, true) through vtable +0x60.
// Do it directly to avoid its nontrivial C++ return ABI (sret in x8) and
// temporary heap allocation. Cast helpers use the game's runtime type info.
unsafe fn find_pane(base: usize, layout: usize, name: &'static [u8], text: bool) -> Option<PanePayload> {
    let internal = read_pointer(layout, 8)?;
    let root = read_pointer(internal, 0x18)?;
    let vtable = read_pointer(root, 0)?;
    let address = read_pointer(vtable, 0x60)?;
    if address < base || address >= base + 0x0400_0000 { return None; }
    let find: unsafe extern "C" fn(usize, *const u8, bool) -> usize = std::mem::transmute(address);
    let pane = find(root, name.as_ptr(), true);
    if !pointer_shaped(pane) { return None; }
    let cast: unsafe extern "C" fn(usize) -> usize =
        std::mem::transmute(base + if text { CAST_TEXTBOX } else { CAST_PICTURE });
    let typed = cast(pane);
    if !pointer_shaped(typed) { return None; }
    Some(PanePayload {
        pane,
        picture: if text { 0 } else { typed },
        textbox: if text { typed } else { 0 },
        window: 0,
    })
}

unsafe fn request_portrait(base: usize, accessor: usize, tag: u64, color: u32) {
    let manager = match read_pointer(accessor, 0) { Some(p) => p, None => return };
    let path_for: unsafe extern "C" fn(u64, u32, u32) -> u64 =
        std::mem::transmute(base + PATH_FOR_PORTRAIT);
    let path = path_for(tag, color, 1);
    if path & 0xff_ffff_ffff == 0 { return; }
    // This is the same invocation used by native CSS at 0x19e8100.
    // LOAD_BY_HASH deduplicates both loaded and queued paths. The queue copies
    // the hash value (0x323bb8c), so this stack reference is not retained.
    let request: unsafe extern "C" fn(usize, *const u64, i64, u32) =
        std::mem::transmute(base + LOAD_BY_HASH);
    let priority = ((manager + 0x70) as *const i32).read() as i64;
    let flags = ((manager + 0x68) as *const u32).read();
    request(manager, &path, priority, flags);
}

unsafe fn portrait(base: usize, accessor: usize, tag: u64, color: u32) -> Option<usize> {
    let lookup: unsafe extern "C" fn(usize, u64, u32, u32) -> usize =
        std::mem::transmute(base + LOOKUP_PORTRAIT);
    let handle = lookup(accessor, tag, color, 1);
    let payload = read_pointer(handle, 8)?;
    // The missing-image sentinel has an allocated payload containing zeros.
    read_pointer(payload, 0)?;
    Some(handle)
}

unsafe fn bind(base: usize, pane: &PanePayload, texture: usize) {
    let setter: unsafe extern "C" fn(*const PanePayload, usize) =
        std::mem::transmute(base + BIND_PICTURE);
    setter(pane, texture);
}

unsafe fn set_label(base: usize, layout: usize, label: &str) -> bool {
    let pane = match find_pane(base, layout, b"set_txt_chara_name\0", true) {
        Some(pane) => pane,
        None => return false,
    };
    let mut utf16 = [0u16; 128];
    let mut count = 0;
    for character in label.chars() {
        let units = character.len_utf16();
        if count + units >= utf16.len() { break; }
        character.encode_utf16(&mut utf16[count..count + units]);
        count += units;
    }
    let set_text: unsafe extern "C" fn(usize, *const u16, i32, bool) =
        std::mem::transmute(base + SET_TEXT);
    set_text(pane.textbox, utf16.as_ptr(), count as i32, false);
    true
}

/// Set only the card label, for selection prompts and validation errors.
///
/// # Safety
/// `card` must be live x0 of 0x19fd290, used on the CSS thread after the
/// native card update. The label is copied before this function returns.
pub unsafe fn render_label(card: usize, label: &str) -> bool {
    let base = match verified_base() { Some(p) => p, None => return false };
    let layout = match read_pointer(card, 0x10) { Some(p) => p, None => return false };
    set_label(base, layout, label)
}

/// Remove EIA's small partner pane before restoring the ordinary native card.
/// This also hides the native grouped-fighter controls, so the caller must
/// follow with a forced native 0x19fd290 update to restore genuine echo,
/// Pokemon Trainer, or Pyra/Mythra presentation where appropriate.
///
/// # Safety
/// Same live-card/thread requirements as `render_label`. Only call at the
/// native card-update boundary; never use it from match or teardown hooks.
pub unsafe fn reset_pair_visual(card: usize) -> bool {
    let base = match verified_base() { Some(p) => p, None => return false };
    let layout = match read_pointer(card, 0x10) { Some(p) => p, None => return false };
    if find_pane(base, layout, b"set_rep_dash_chara\0", false).is_none() { return false; }
    let animate: unsafe extern "C" fn(usize, *const u8, f32) =
        std::mem::transmute(base + APPLY_ANIMATION);
    animate(layout, b"dash_pokemon_off\0".as_ptr(), 1.0);
    third_window(base, layout, false);
    true
}

/// The resource callback adds the pane and native alpha tags to the selected
/// CSS in memory. Unsupported layouts keep the original two-portrait card, without touching
/// unknown native memory or attempting to animate an unregistered tag.
unsafe fn third_window(base: usize, layout: usize, visible: bool) {
    if find_pane(base, layout, b"set_rep_eia3_chara\0", false).is_none() { return; }
    let animate: unsafe extern "C" fn(usize, *const u8, f32) =
        std::mem::transmute(base + APPLY_ANIMATION);
    let tag: &[u8] = if visible { b"eia3_on\0" } else { b"eia3_off\0" };
    animate(layout, tag.as_ptr(), 1.0);
}

/// Queue both portraits in the card's native image manager, preserving each
/// fighter's exact selected costume (including c08 and higher).
///
/// # Safety
/// `card` must be the live x0 of 0x19fd290 on the CSS thread. Do not retain it
/// across CSS destruction. Both tags must come from the CSS character DB.
pub unsafe fn request_pair_portraits(
    card: usize, main_tag: u64, main_color: u32, partner_tag: u64, partner_color: u32,
) -> bool {
    if !valid_tag(main_tag) || !valid_tag(partner_tag) { return false; }
    let base = match verified_base() { Some(p) => p, None => return false };
    let accessor = match read_pointer(card, 0) { Some(p) => p, None => return false };
    request_portrait(base, accessor, main_tag, main_color);
    request_portrait(base, accessor, partner_tag, partner_color);
    true
}

/// Refresh the main portrait, small echo portrait, and combined name after
/// the native card updater. Call again on later CSS frames while either image
/// is pending. Requests are native and deduplicated, and no frame is blocked
/// waiting for an asynchronous image to finish.
///
/// # Safety
/// Same live-card/thread requirements as `request_pair_portraits`. This must
/// run after native rendering, which can otherwise overwrite the same panes.
pub unsafe fn render_pair(
    card: usize, main_tag: u64, main_color: u32, partner_tag: u64, partner_color: u32,
    label: &str,
) -> RenderStatus {
    let mut status = RenderStatus::default();
    if !valid_tag(main_tag) || !valid_tag(partner_tag) { return status; }
    let base = match verified_base() { Some(p) => p, None => return status };
    let accessor = match read_pointer(card, 0) { Some(p) => p, None => return status };
    // card+8 is the native layout handle; card+0x10 is its payload.
    let layout = match read_pointer(card, 0x10) { Some(p) => p, None => return status };
    // Also clears the third frame on trio -> duo, backtracking and image waits.
    third_window(base, layout, false);
    let small = match find_pane(base, layout, b"set_rep_dash_chara\0", false) {
        Some(p) => p,
        None => return status,
    };
    status.card_valid = true;
    request_portrait(base, accessor, main_tag, main_color);
    request_portrait(base, accessor, partner_tag, partner_color);

    if let Some(image) = portrait(base, accessor, main_tag, main_color) {
        for name in [b"set_rep_chara\0".as_slice(), b"set_rep_chara_sd\0", b"set_rep_chara_decide\0"] {
            if let Some(pane) = find_pane(base, layout, name, false) {
                bind(base, &pane, image);
                status.main_portrait = true;
            }
        }
    }
    if let Some(image) = portrait(base, accessor, partner_tag, partner_color) {
        let animate: unsafe extern "C" fn(usize, *const u8, f32) =
            std::mem::transmute(base + APPLY_ANIMATION);
        animate(layout, b"dash_on\0".as_ptr(), 1.0);
        bind(base, &small, image);
        status.partner_portrait = true;
    }
    status.label = set_label(base, layout, label);
    status
}

/// Keep fighter 2 in the upper echo frame and show fighter 3 directly below it.
/// Uses the same native costume-aware image manager and copied texture handles
/// as render_pair. The lower frame remains hidden until its image is available.
///
/// # Safety
/// Same live-card/CSS-thread requirements as render_pair; retain no pointers.
pub unsafe fn render_trio(
    card: usize, main_tag: u64, main_color: u32, partner_tag: u64, partner_color: u32,
    third_tag: u64, third_color: u32, label: &str,
) -> RenderStatus {
    let mut status = render_pair(card, main_tag, main_color, partner_tag, partner_color, label);
    if !status.card_valid || !valid_tag(third_tag) { return status; }
    let base = match verified_base() { Some(p) => p, None => return status };
    let layout = match read_pointer(card, 0x10) { Some(p) => p, None => return status };
    let accessor = match read_pointer(card, 0) { Some(p) => p, None => return status };
    let pane = match find_pane(base, layout, b"set_rep_eia3_chara\0", false) {
        Some(p) => p, None => return status,
    };
    request_portrait(base, accessor, third_tag, third_color);
    if let Some(image) = portrait(base, accessor, third_tag, third_color) {
        bind(base, &pane, image);
        // dash_pos is the shared scaling/visibility parent for both windows.
        // Wait for the upper portrait too, avoiding a stale upper image.
        third_window(base, layout, status.partner_portrait);
        status.third_portrait = status.partner_portrait;
    }
    status
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_supported_fighter_has_a_display_name() {
        assert_eq!(crate::config::ROSTER.len(), 80);
        for fighter in crate::config::ROSTER {
            assert_ne!(fighter_label(*fighter), fighter.name, "{} has no display name", fighter.name);
        }
    }

    #[test]
    fn stick_controls_are_explicitly_clicks() {
        assert_eq!(button_label(SwapButton::RightStick), "Right Stick Click");
        assert_eq!(button_label(SwapButton::LeftStick), "Left Stick Click");
        assert_eq!(button_label(SwapButton::UpTaunt), "Up Taunt");
        assert_eq!(button_label(SwapButton::DownTaunt), "Down Taunt");
    }
}
