#![allow(non_snake_case)]
use smash::app::lua_bind::*;
use smash::lib::lua_const::*;
use smash::lua2cpp::L2CAgentBase;
use smashline::{Agent, Priority};

unsafe fn taunt(agent: &mut L2CAgentBase) {
    // Animation, sound and effects run independently of this gameplay script.
    if smash_script::macros::is_excute(agent) {
        let costume = WorkModule::get_int(agent.module_accessor, *FIGHTER_INSTANCE_WORK_ID_INT_COLOR);
        // The user's regular Mario costumes are c00-c26. Exclude custom fighters.
        if (0..27).contains(&costume) {
            DamageModule::add_damage(agent.module_accessor, 20.0, 0);
        }
    }
}

unsafe extern "C" fn down_left(agent: &mut L2CAgentBase) { taunt(agent); }
unsafe extern "C" fn down_right(agent: &mut L2CAgentBase) { taunt(agent); }

#[skyline::main(name = "mario_taunt_test")]
pub fn main() {
    Agent::new("mario")
        .game_acmd("game_appeallwl", down_left, Priority::High)
        .game_acmd("game_appeallwr", down_right, Priority::High)
        .install();
}
