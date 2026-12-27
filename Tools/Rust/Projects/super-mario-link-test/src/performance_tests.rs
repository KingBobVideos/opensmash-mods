//! Preserve safety ordering when skipping idle-frame work.
#[test]
fn idle_shortcut_preserves_recovery_edges_and_cooldown() {
    let source = include_str!("lib.rs");
    let frame = source.split("unsafe extern \"C\" fn fighter_frame").nth(1).unwrap();
    let idle = frame.find("if !swap_trigger { return; }").unwrap();
    for required in ["state_handoff::observe(", "swap_input::triggered(",
        "swap_feedback::taunt_pressed(", "cooldown.fetch_sub("] {
        assert!(frame.find(required).unwrap() < idle, "{required}");
    }
    let request = frame.find("write(entry, 0x591a, next)").unwrap();
    for guard in ["swap_feedback::combat_locked(", "StatusModule::is_changing(",
        "forbidden_status(", "CaptureModule::is_capture(", "grab_swap::prepare("] {
        let position = frame.find(guard).unwrap();
        assert!(idle < position && position < request, "{guard}");
    }
}
