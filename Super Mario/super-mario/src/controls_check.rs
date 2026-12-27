//! Read-only diagnostic using the actual plugin's settings parser.
#![allow(dead_code)]
mod config;
mod css_preferences;
mod menu_protocol;
mod menu_settings;
mod lineup;
mod policy;
fn main() {
    let path = std::env::args().nth(1).expect("Pass the controls TOML path");
    let buttons = css_preferences::read(std::path::Path::new(&path),
        [config::SwapButton::UpTaunt; 8]).expect("Valid controls file");
    for (port, button) in buttons.into_iter().enumerate() {
        println!("player{}={}", port + 1, button.as_str());
    }
}
