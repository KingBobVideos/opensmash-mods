use crate::imports::imports_agent::*;
unsafe extern "C" fn start(f:&mut L2CFighterCommon) {
 let e=get_entry_from_boma(f.module_accessor);
 if e<8 { BARREL_TIMER[e]=0; BARREL_ANGLE[e]=0.0; }
}
pub fn install(){Agent::new("donkey").set_costume((32..40).collect()).on_start(start).install();}
