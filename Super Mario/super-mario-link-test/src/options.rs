//! Startup and live configuration. Bounded, strict, independent of game pointers.
use crate::config::SwapButton;
pub const PATH: &str = "sd:/ultimate/eia_config.toml";
pub const MAX_BYTES: usize = 16384;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerOptions {
    pub fighters: u8,
    pub direct: bool,
    pub cycle_button: SwapButton,
    pub swap_2_button: SwapButton,
    pub swap_3_button: SwapButton,
}
impl Default for PlayerOptions {
    fn default() -> Self { Self { fighters: 3, direct: false, cycle_button: SwapButton::UpTaunt,
        swap_2_button: SwapButton::UpTaunt, swap_3_button: SwapButton::DownTaunt } }
}
impl PlayerOptions {
    pub fn primary(self) -> SwapButton { if self.direct {self.swap_2_button} else {self.cycle_button} }
    pub fn apply(self, player: &mut crate::css_state::Player) {
        player.team_size=self.fighters; player.direct=self.direct;
        player.button=self.primary(); player.third_button=self.swap_3_button;
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options { pub enabled: bool, pub players: [PlayerOptions;8] }
impl Default for Options {
    fn default() -> Self { Self { enabled: true, players:[PlayerOptions::default();8] } }
}
impl Options {
    pub fn parse(text: &str) -> Result<Self,String> {
        if text.len()>MAX_BYTES {return Err("Config exceeds 16 KiB".into());}
        let mut result=Self::default();
        let mut section=String::new();
        let mut seen=Vec::new();
        for (n,raw) in text.trim_start_matches('\u{feff}').lines().enumerate() {
            let line=raw.split('#').next().unwrap_or("").trim();
            if line.is_empty() {continue;}
            let error=|s:&str|format!("Line {}: {}",n+1,s);
            if line.starts_with('[') {
                section=line.strip_prefix('[').and_then(|x|x.strip_suffix(']')).ok_or_else(||error("Invalid section"))?.to_owned();
                if section!="general" && section!="feedback" && player_index(&section).is_none() {return Err(error("Use [general] or [player1] through [player8]"));}
                let identity=format!("[{}]",section);
                if seen.contains(&identity) {return Err(error("Duplicate section"));}
                seen.push(identity);
                continue;
            }
            let (key,value)=line.split_once('=').ok_or_else(||error("Expected setting = value"))?;
            let key=key.trim();let raw=value.trim();
            let identity=format!("{}.{}",section,key);
            if seen.contains(&identity) {return Err(error("Duplicate setting"));}
            seen.push(identity);
            if section=="general" {
                if key!="enabled" {return Err(error("Unknown general setting"));}
                result.enabled=match raw {"true"=>true,"false"=>false,_=>return Err(error("enabled must be true or false"))};
                continue;
            }
            if key=="fighters" {
                let p=player_index(&section).ok_or_else(||error("fighters belongs in a player section"))?;
                result.players[p].fighters=match raw {"2"=>2,"3"=>3,_=>return Err(error("fighters must be 2 or 3"))};
                continue;
            }
            let value=raw.strip_prefix('"').and_then(|x|x.strip_suffix('"')).ok_or_else(||error("This value needs double quotes"))?;
            if section=="feedback" {
                // Compatibility with the early 3.0 test config: accept its old
                // keys without letting them alter feedback or reset controls.
                match (key, value) {
                    ("visual", "assist" | "flash" | "smoke") => {},
                    ("sound", "assist" | "magic" | "swing") => {},
                    _ => return Err(error("Unknown legacy feedback setting")),
                }
            } else {
                let p=player_index(&section).ok_or_else(||error("Add a [player1] section first"))?;
                match key {
                    "mode"=>result.players[p].direct=match value {"cycle"=>false,"direct"=>true,_=>return Err(error("mode: cycle or direct"))},
                    "cycle_button"=>result.players[p].cycle_button=SwapButton::parse(value).map_err(|s|error(&s))?,
                    "swap_2_button"=>result.players[p].swap_2_button=SwapButton::parse(value).map_err(|s|error(&s))?,
                    "swap_3_button"=>result.players[p].swap_3_button=SwapButton::parse(value).map_err(|s|error(&s))?,
                    _=>return Err(error("Unknown player setting")),
                }
            }
        }
        for (i,p) in result.players.iter().enumerate() {
            if p.direct && p.fighters==3 && p.swap_2_button==p.swap_3_button {
                return Err(format!("Player {}: direct mode needs two different swap buttons",i+1));
            }
        }
        Ok(result)
    }
}
fn player_index(section:&str)->Option<usize> {
    let index=section.strip_prefix("player")?.parse::<usize>().ok()?;
    (1..=8).contains(&index).then(||index-1)
}

#[cfg(not(test))]
static OPTIONS: std::sync::OnceLock<std::sync::Mutex<Options>> = std::sync::OnceLock::new();
#[cfg(not(test))]
static ENABLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
#[cfg(not(test))]
pub fn enabled()->bool { ENABLED.load(std::sync::atomic::Ordering::Acquire) }
#[cfg(not(test))]
pub fn current()->Options { OPTIONS.get_or_init(||std::sync::Mutex::new(Options::default())).lock().unwrap().clone() }
#[cfg(not(test))]
pub fn save_live(next: Options)->Result<(),String> {
    let mut guard=OPTIONS.get_or_init(||std::sync::Mutex::new(Options::default())).lock().map_err(|_|"Settings unavailable")?;
    let path=std::path::Path::new(PATH);
    let old=match std::fs::read_to_string(path) {
        Ok(text)=>text,
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>String::new(),
        Err(e)=>return Err(e.to_string()),
    };
    let text=crate::live_settings::update_document(&old,&next)?;
    crate::menu_protocol::save_text(path,&text)?;
    ENABLED.store(next.enabled,std::sync::atomic::Ordering::Release);
    *guard=next;
    Ok(())
}
#[cfg(not(test))]
pub fn initialize(legacy:[SwapButton;8]) {
    use std::io::Read;
    let mut fallback=Options::default();
    for (p,b) in fallback.players.iter_mut().zip(legacy) { p.cycle_button=b; p.swap_2_button=b;
        if b==p.swap_3_button {p.swap_3_button=SwapButton::UpTaunt;} }
    let loaded=(||->Result<Options,String> {
        let path=std::path::Path::new(PATH);
        let selected=if path.exists() {path.to_path_buf()} else {path.with_extension("toml.eia-previous")};
        let file=match std::fs::File::open(selected) {
            Ok(f)=>f,Err(e) if e.kind()==std::io::ErrorKind::NotFound=>return Ok(fallback.clone()),
            Err(e)=>return Err(e.to_string()),
        };
        let mut text=String::new();file.take((MAX_BYTES+1)as u64).read_to_string(&mut text).map_err(|e|e.to_string())?;
        Options::parse(&text)
    })();
    let config=loaded.unwrap_or_else(|e|{skyline::println!("[EIA 3.0] Config error: {}. Using saved controls and defaults.",e);fallback});
    ENABLED.store(config.enabled,std::sync::atomic::Ordering::Release);
    let _=OPTIONS.set(std::sync::Mutex::new(config));
}

// Preserve comments and every other setting when the CSS shortcut changes a binding.
pub fn update_binding(text:&str,port:usize,button:SwapButton)->Result<String,String> {
    let config=Options::parse(text)?;
    let p=config.players.get(port).ok_or("Unknown player")?;
    if p.direct && p.fighters==3 && button==p.swap_3_button {return Err("That button is assigned to fighter 3".into());}
    let key=if p.direct {"swap_2_button"}else{"cycle_button"};
    let section=format!("player{}",port+1);
    let mut lines:Vec<String>=text.lines().map(str::to_owned).collect();
    let start=lines.iter().position(|l|l.split('#').next().unwrap_or("").trim()==format!("[{}]",section));
    if let Some(start)=start {
        let end=(start+1..lines.len()).find(|&i|lines[i].trim_start().starts_with('[')).unwrap_or(lines.len());
        let replacement=format!("{} = \"{}\"",key,button.as_str());
        if let Some(i)=(start+1..end).find(|&i|lines[i].split('=').next().unwrap_or("").trim()==key) {lines[i]=replacement;}
        else {lines.insert(end,replacement);}
    }else { lines.extend([format!("\n[{}]",section),format!("{} = \"{}\"",key,button.as_str())]); }
    let result=lines.join("\n")+"\n";Options::parse(&result)?;Ok(result)
}
#[cfg(not(test))]
pub fn save_binding(port:usize,button:SwapButton)->Result<(),String> {
    let text=std::fs::read_to_string(PATH).map_err(|e|e.to_string())?;
    let next=update_binding(&text,port,button)?;
    std::fs::write(PATH,next).map_err(|e|e.to_string())
}
