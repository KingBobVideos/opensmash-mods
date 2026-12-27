use crate::{config::*, css_state::*, options::*, retained_state::{EntryState as Slot,Saved,Buff}, recovery_budget::RecoveryBudget};
fn pick(name:&str,color:u32)->Selection {
    let fighter=*ROSTER.iter().find(|f|f.name==name).unwrap();
    let tag=0xc100_0000_0000_0000|fighter.ui_hash();
    Selection::from_native(tag,tag,color).unwrap()
}
fn trio()->PairConfig {
    let mut d=Draft::default();d.players[0].team_size=3;
    assert_eq!(d.select(0,pick("buddy",1)),Ok(Pick::MainSaved));
    assert_eq!(d.select(0,pick("robot",104)),Ok(Pick::PartnerSaved));
    assert!(d.match_lineup().unwrap().pairs.is_empty());
    assert_eq!(d.select(0,pick("brave",127)),Ok(Pick::PairReady));
    d.players[0].pair().unwrap()
}
#[test] fn three_members_cycle_and_direct_reach_every_form_without_self_swaps() {
    let mut p=trio();assert_eq!(p.count(),3);
    for (old,new) in [(0,1),(1,2),(2,0)] {assert_eq!(p.target(old,true,false),Some(new));}
    p.direct=true;
    for (old,first,second,wanted) in [(0,true,false,1),(1,true,false,0),(2,true,false,1),
        (0,false,true,2),(2,false,true,0),(1,false,true,2)] {
        assert_eq!(p.target(old,first,second),Some(wanted));
    }
    for old in 0..3 {assert_eq!(p.target(old,true,true),None);assert_eq!(p.target(old,false,false),None);}
    for old in 3..=255 {assert_eq!(p.target(old,true,false),None);}
    p.third=None;p.members[2]=u32::MAX;
    assert_eq!(p.target(0,false,true),None);assert_eq!(p.target(1,true,false),Some(0));
}
#[test] fn third_member_has_its_own_costume_articles_hud_and_winner_identity() {
    let p=trio();let (third,color)=p.third.unwrap();
    assert_eq!(color,127);assert_eq!(p.costume_for(third.kind,1),127);
    assert_eq!(p.costume_for(p.swap.kind,1),104);assert_eq!(p.costume_for(p.main.kind,1),1);
    assert!(crate::policy::is_pair(&p,p.members,3,1));
    assert!(!crate::policy::is_pair(&p,p.members,2,1));
    let tag=0xc100_0000_0000_0000|third.ui_hash();
    assert_eq!(crate::hud_costume::corrected_color(&p,true,tag,1),Some(127));
    assert_eq!(crate::hud_costume::corrected_color(&p,false,tag,1),None);
    assert_eq!(crate::article_costume::partner_article_color(&p,0,true,Some(third.kind)),Some(127));
    assert_eq!(crate::result_costume::corrected_color(&p,2,third.kind,1,1),Some(127));
    assert_eq!(crate::result_costume::corrected_color(&p,1,third.kind,1,1),None);
    let main=0xc100_0000_0000_0000|p.main_ui_hash;
    assert!(crate::policy::needs_result_member_identity(&p,0,0,main,main,third.kind as i8));
}
#[test] fn third_pick_is_transactional_and_cancel_does_not_leave_a_hidden_fighter() {
    let mut d=Draft::default();d.players[0].team_size=3;
    d.select(0,pick("mario",0)).unwrap();d.select(0,pick("luigi",1)).unwrap();
    let before=d.clone();assert!(d.select(0,pick("mario",2)).is_err());assert_eq!(d,before);
    assert!(crate::css_ready::validate(&d,&[crate::css_ready::Observation::default();8]).is_err());
    d.select(0,pick("ike",127)).unwrap();d.cancel(0);
    assert!(matches!(d.players[0].phase,Phase::Third{..}));assert!(d.players[0].third.is_none());
    d.select(0,pick("luigi",1)).unwrap();assert_eq!(d.players[0].pair().unwrap().count(),2);
    d.clear(0);assert!(d.match_lineup().unwrap().pairs.is_empty());assert!(d.players[0].third.is_none());
}
#[test] fn third_fighter_cannot_overlap_another_team() {
    let mut d=Draft::default();d.players[0].team_size=3;d.players[1].team_size=3;
    for (port,names) in [(0,["mario","luigi","ike"]),(1,["brave","robot","ike"])] {
        d.select(port,pick(names[0],0)).unwrap();d.select(port,pick(names[1],0)).unwrap();
        let before=d.clone();let result=d.select(port,pick(names[2],0));
        if port==0 {assert!(result.is_ok());} else {assert!(result.is_err());assert_eq!(d,before);}
    }
}
#[test] fn all_three_resource_records_and_recoveries_survive_round_trips() {
    let mut s=Slot::EMPTY;s.reset(123);let mut recovery=RecoveryBudget::EMPTY;
    for member in 0..3 {
        let saved=Saved{kind:member as u32,buff:Buff::Materials{counts:[member as i32+1;7]}};
        assert!(s.save(123,member,saved));
        recovery.observe(member,false,true);recovery.leave(member);
    }
    for member in [0,1,2,0,2,1] {
        assert_eq!(s.load(123,member,member as u32).unwrap().buff,Buff::Materials{counts:[member as i32+1;7]});
        assert!(recovery.blocked(member));
    }
    assert!(s.load(124,2,2).is_none());recovery.observe(2,true,false);
    for member in 0..3 {assert!(!recovery.blocked(member));}
    s.reset(124);assert!(s.load(124,2,2).is_none());
}
#[test] fn neat_config_validates_controls_and_preserves_other_settings_on_css_change() {
    let text="[feedback]\nvisual = \"smoke\"\nsound = \"magic\"\n[player1]\nfighters = 3\nmode = \"direct\"\nswap_2_button = \"R\"\nswap_3_button = \"ZR\"\n# keep this comment\n[player2]\nfighters = 2\n";
    let p=Options::parse(text).unwrap();
    assert!(p.players[0].direct);assert_eq!(p.players[1].fighters,2);
    let saved=update_binding(text,0,SwapButton::X).unwrap();assert!(saved.contains("# keep this comment"));
    let updated=Options::parse(&saved).unwrap();assert_eq!(updated.players[0].primary(),SwapButton::X);
    assert_eq!(updated.players[1],p.players[1]);
    assert!(update_binding(text,0,SwapButton::ZR).is_err());
    for bad in ["[player1]\nfighters=4","[player1]\nmode=\"whatever\"","[player9]",
        "[feedback]\nvisual=\"sys_invalid\"","[feedback]\nsound=\"unknown\"",
        "[player1]\nmode=\"direct\"\nswap_3_button=\"up_taunt\"",
        "[player1]\nfighters=2\nfighters=3","[player1]\n[player1]",
        "[player1]\ncycle_button=\"A\""] {assert!(Options::parse(bad).is_err(),"{bad}");}
}

#[test] fn every_three_member_transition_requires_matching_pending_transaction() {
    use crate::policy::*;
    for old in 0..3 { for new in 0..3 {
        let t=SwapTransition{state:3,phase:12,reason:7,current:new,previous:old,
            request:255,transfer_saved:true,retiring:false,ready_go:true,result_mode:false};
        assert_eq!(can_release_swap(new as u32+1,t),old!=new);
        assert_eq!(can_apply_swap_pose(new as u32+1,SwapTransition{state:5,phase:13,..t}),old!=new);
        assert_eq!(can_finish_swap_vitals(new as u32+1,SwapTransition{state:6,phase:13,..t}),old!=new);
        assert!(!can_release_swap(0,t));
        assert!(!can_release_swap(new as u32+1,SwapTransition{previous:3,..t}));
        assert!(!can_release_swap(new as u32+1,SwapTransition{retiring:true,..t}));
    }}
}
#[test] fn third_preload_uses_real_kind_without_replacing_shared_loader_members() {
    let source=include_str!("lib.rs");
    let load=source.split("unsafe fn prepare_resources(").nth(1).unwrap().split("unsafe fn shared_element_preload_costume").next().unwrap();
    assert!(load.contains("preload(loader, cfg.members[2])"));
    assert!(load.contains("filter(|p| p.count() == 3)"));
    assert!(!load.contains("write(loader, 0x58"));assert!(!load.contains("write(loader, 0x64"));
    assert!(source.contains("return cfg.count();"));
}
#[test] fn both_direct_buttons_consume_edges_without_rearming_each_other() {
    let mut physical=[crate::swap_input::ClickGate::new();2];
    let mut taunts=[crate::swap_feedback::PressGate::new();2];
    let buttons=[SwapButton::R,SwapButton::ZR];
    for ch in 0..2 {physical[ch].sample(123,buttons[ch],Some((10,0)));taunts[ch].sample(123,ch as i32,false,false);}
    for frame in 0..90 { for ch in 0..2 {
        let start=if ch==0 {0}else{30};let held=frame>=start;
        let mask=if held {crate::swap_input::click_mask(buttons[ch])}else{0};
        assert_eq!(physical[ch].sample(123,buttons[ch],Some((10,mask))),frame==start);
        assert_eq!(taunts[ch].sample(123,ch as i32,held,held),frame==start);
    }}
}
#[test] fn example_config_has_all_players_and_legacy_feedback_cannot_change_options() {
    let example=include_str!("../eia_config.example.toml");
    assert!(!example.contains("[feedback]"));
    let p=Options::parse(example).unwrap();
    for player in p.players {assert_eq!(player.fighters,3);assert!(!player.direct);}
    for visual in ["assist","flash","smoke"] {for sound in ["assist","magic","swing"] {
        assert!(Options::parse(&format!("[feedback]\nvisual=\"{visual}\"\nsound=\"{sound}\"")).is_ok());
    }}
}
