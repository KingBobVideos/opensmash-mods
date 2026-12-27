use crate::imports::imports_agent::*;
pub unsafe fn get_entry_from_boma(boma:*mut BattleObjectModuleAccessor)->usize { WorkModule::get_int(boma,*FIGHTER_INSTANCE_WORK_ID_INT_ENTRY_ID) as usize }
pub unsafe fn get_article_boma(boma:*mut BattleObjectModuleAccessor,kind:i32)->*mut BattleObjectModuleAccessor {
 let article=ArticleModule::get_article(boma,kind);
 sv_battle_object::module_accessor(smash::app::lua_bind::Article::get_battle_object_id(article) as u32)
}
pub unsafe fn PLAY_VC(agent:&mut L2CAgentBase, sound:Hash40, volume:f32) {
 let handle=SoundModule::play_se(agent.module_accessor,sound,true,false,false,false,smash::app::enSEType(0));
 SoundModule::set_se_vol(agent.module_accessor,handle as i32,volume,0);
}
