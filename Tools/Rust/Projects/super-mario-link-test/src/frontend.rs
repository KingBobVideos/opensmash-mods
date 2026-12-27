//! Frontend-only browser applet. No CSS/match-frame polling or background
//! config mutation. Ultimate S identified this rules-confirmation boundary;
//! instruction bytes were independently checked against local SSBU 13.0.4.
use crate::{config, menu_protocol, menu_settings, trace, CONFIG, FIGHTER_MANAGER};
use skyline::hooks::{getRegionAddress, Region, InlineCtx};
use smash::app::lua_bind::FighterManager;
use std::{fs, path::Path, sync::atomic::{AtomicBool, Ordering}};

static OPEN: AtomicBool = AtomicBool::new(false);
const DIR: &str = "sd:/atmosphere/contents/01006A800016E000/manual_html/html-document/eia_pair_menu.htdocs";
pub const SIGNATURE: (usize, &[u32]) = (0x0179_2db8, &[
    0xd001db8f, 0x911751ef, 0x7840f1ee, 0x79005bee,
    0xb840b1ee, 0x52804011, 0x72a04071, 0x6b11037f,
]);

// Installed Skyline saves integer registers only for inline callbacks. Keep
// *all* vectors and floating-point/control flags around browser/input calls.
// The hook's compiled wrapper must remain a tail branch to this shim (checked
// by verify_build.py), so nothing touches vectors before these stores.
core::arch::global_asm!(r#"
    .text
    .align 2
    .global eia_menu_preserved
    .type eia_menu_preserved, %function
eia_menu_preserved:
    sub sp, sp, #560
    stp q0, q1, [sp, #0]
    stp q2, q3, [sp, #32]
    stp q4, q5, [sp, #64]
    stp q6, q7, [sp, #96]
    stp q8, q9, [sp, #128]
    stp q10, q11, [sp, #160]
    stp q12, q13, [sp, #192]
    stp q14, q15, [sp, #224]
    stp q16, q17, [sp, #256]
    stp q18, q19, [sp, #288]
    stp q20, q21, [sp, #320]
    stp q22, q23, [sp, #352]
    stp q24, q25, [sp, #384]
    stp q26, q27, [sp, #416]
    stp q28, q29, [sp, #448]
    stp q30, q31, [sp, #480]
    mrs x9, fpcr
    mrs x10, fpsr
    str x9, [sp, #512]
    str x10, [sp, #520]
    str x29, [sp, #528]
    str x30, [sp, #536]
    mrs x9, nzcv
    str x9, [sp, #544]
    bl eia_menu_callback
    ldr x9, [sp, #544]
    msr nzcv, x9
    ldr x9, [sp, #512]
    ldr x10, [sp, #520]
    msr fpcr, x9
    msr fpsr, x10
    ldp q0, q1, [sp, #0]
    ldp q2, q3, [sp, #32]
    ldp q4, q5, [sp, #64]
    ldp q6, q7, [sp, #96]
    ldp q8, q9, [sp, #128]
    ldp q10, q11, [sp, #160]
    ldp q12, q13, [sp, #192]
    ldp q14, q15, [sp, #224]
    ldp q16, q17, [sp, #256]
    ldp q18, q19, [sp, #288]
    ldp q20, q21, [sp, #320]
    ldp q22, q23, [sp, #352]
    ldp q24, q25, [sp, #384]
    ldp q26, q27, [sp, #416]
    ldp q28, q29, [sp, #448]
    ldp q30, q31, [sp, #480]
    ldr x29, [sp, #528]
    ldr x30, [sp, #536]
    add sp, sp, #560
    ret
    .size eia_menu_preserved, .-eia_menu_preserved
"#);
extern "C" { fn eia_menu_preserved(); }

#[skyline::hook(offset = 0x0179_2dc0, inline)]
unsafe fn rules_confirmation(_: &InlineCtx) { eia_menu_preserved(); }

unsafe fn no_live_entries() -> bool {
    FIGHTER_MANAGER.is_null() || FighterManager::entry_count(FIGHTER_MANAGER) == 0
}

fn shortcut_held() -> bool {
    let combo = ninput::Buttons::L | ninput::Buttons::R;
    // Both buttons must belong to one controller. Include all eight ports.
    (0..8).chain(std::iter::once(0x20)).any(|id|
        ninput::Controller::get_from_id(id).map_or(false, |c| c.buttons.contains(combo)))
}

fn write_page(settings: &menu_settings::MenuSettings, error: &str) -> Result<(), String> {
    let p = &settings.lineup.primary;
    // Only validated roster names and numeric costume go into script data;
    // arbitrary IO errors are kept out of executable HTML.
    let secondary = settings.remembered.as_ref().map(|p2| format!("{{enabled:{},main:'{}',swap:'{}',costume:{},button:'{}'}}",settings.lineup.secondary.is_some(),p2.main.name,p2.swap.name,p2.swap_costume,p2.swap_button.as_str())).unwrap_or_else(|| "null".into());
    let initial = format!("window.EIA_INITIAL={{primary:{{main:'{}',swap:'{}',costume:{},button:'{}'}},secondary:{},saveError:{}}};", p.main.name, p.swap.name, p.swap_costume, p.swap_button.as_str(), secondary, !error.is_empty());
    let html = include_str!("../ui/index.html").replace("/*EIA_INITIAL*/", &initial);
    let dir = Path::new(DIR);
    fs::create_dir_all(dir).map_err(|e| format!("Cannot create EIA menu directory: {}", e))?;
    for (name, content) in [("index.html", html.as_str()), ("menu.css", include_str!("../ui/menu.css")), ("menu.js", include_str!("../ui/menu.js")), ("model.js", include_str!("../ui/model.js")), ("roster.js", include_str!("../ui/roster.js"))] {
        fs::write(dir.join(name), content).map_err(|e| format!("Cannot prepare EIA menu: {}", e))?;
    }
    Ok(())
}

#[no_mangle]
unsafe extern "C" fn eia_menu_callback() {
    if !shortcut_held() { return; }
    trace("MENU shortcut L+R at rules confirmation");
    if !no_live_entries() {
        trace("MENU skipped: previous fighter entries still exist; pair unchanged");
        return;
    }
    if OPEN.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire).is_err() { return; }
    let result = show();
    if let Err(error) = result { trace(&format!("MENU error: {}; previous pair retained", error)); }
    OPEN.store(false, Ordering::Release);
}

unsafe fn show() -> Result<(), String> {
    let mut last_error = String::new();
    let registry = CONFIG.get().ok_or("EIA not initialized")?;
    let mut draft = registry.settings().clone();
    loop {
        write_page(&draft, &last_error)?;
        trace("MENU opening offline browser");
        // Files are written above with fallible IO; do not use Webpage.file(),
        // whose convenience writer panics on an unwritable SD card.
        let response = skyline_web::Webpage::new()
            .htdocs_dir("eia_pair_menu")
            .start_page("index.html")
            .background(skyline_web::Background::Default)
            .boot_display(skyline_web::BootDisplay::Default)
            .web_audio(false)
            .open().map_err(|e| format!("Browser applet unavailable: {:?}", e))?;
        let url = response.get_last_url().map_err(|_| "Invalid browser return URL")?;
        trace(&format!("MENU returned {}", url));
        let Some(selection) = menu_protocol::parse_lineup_response(url)? else {
            trace("MENU cancelled; pair and settings unchanged");
            return Ok(());
        };
        if !no_live_entries() { return Err("Fighter entries appeared while menu was open".into()); }
        draft = selection.clone();
        let prepared = registry.prepare_settings(selection)?;
        if let Err(error) = menu_settings::save(Path::new(config::CONFIG_PATH), prepared) {
            trace(&format!("MENU save failed: {}", error));
            last_error = error;
            continue;
        }
        registry.publish_at_frontend(prepared);
        trace(&format!("MENU APPLIED primary main={} swap={} costume=c{:02} button={}; secondary_enabled={} remembered={:?}; full lineup saved for next boot", prepared.lineup.primary.main.name, prepared.lineup.primary.swap.name, prepared.lineup.primary.swap_costume, prepared.lineup.primary.swap_button.as_str(), prepared.lineup.secondary.is_some(), prepared.remembered.as_ref().map(|p| (p.main.name,p.swap.name,p.swap_costume,p.swap_button.as_str()))));
        return Ok(());
    }
}

pub unsafe fn install() {
    let base = getRegionAddress(Region::Text) as *const u8;
    for (i, expected) in SIGNATURE.1.iter().enumerate() {
        if std::ptr::read_unaligned(base.add(SIGNATURE.0 + i * 4).cast::<u32>()) != *expected {
            trace("MENU DISABLED: rules-boundary signature mismatch; existing EIA swap remains enabled");
            return;
        }
    }
    skyline::install_hooks!(rules_confirmation);
    trace("MENU ready: hold L+R while confirming a local Smash ruleset");
}
