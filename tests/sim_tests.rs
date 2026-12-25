use rust_marksmen_build_calculator::champions::{find_champion, MARKSMEN};
use rust_marksmen_build_calculator::items::{excl, ItemId, ITEMS};
use rust_marksmen_build_calculator::optimizer::{find_best_builds, optimize_build_order, RankBy};
use rust_marksmen_build_calculator::simulator::{
    simulate_build, simulate_build_detailed, RunePreset, SimConfig, TargetHpMode, TargetProfile,
};

#[test]
fn all_33_marksmen_present_and_lookup_works() {
    assert_eq!(MARKSMEN.len(), 33);
    for c in MARKSMEN {
        assert!(find_champion(c.id).is_some(), "Missing by id: {}", c.id);
        assert!(find_champion(c.name).is_some(), "Missing by name: {}", c.name);
        assert!(c.base_ad > 40.0);
        assert!(c.base_as > 0.4);
    }
    assert_eq!(find_champion("mf").unwrap().id, "MissFortune");
    assert_eq!(find_champion("tf").unwrap().id, "TwistedFate");
    assert_eq!(find_champion("kai'sa").unwrap().id, "Kaisa");
    assert_eq!(find_champion("yunara").unwrap().id, "Yunara");
}

#[test]
fn dps_and_10s_total_invariant() {
    let jinx = find_champion("Jinx").unwrap();
    let cfg = SimConfig::default();
    let mask = ItemId::InfinityEdge.bit()
        | ItemId::YunTalWildarrows.bit()
        | ItemId::LordDominiksRegards.bit();
    let m = simulate_build(jinx, mask, &cfg);
    assert!((m.dmg_10s - m.dps_10s * 10.0).abs() < 1e-6);
    assert!(m.dmg_10s > 0.0);
    assert!(m.dmg_10_attacks > 0.0);
    assert!(m.attacks_in_10s >= 10);
}

#[test]
fn actives_and_ult_passives_increase_damage() {
    let twitch = find_champion("Twitch").unwrap();
    let mask = ItemId::ProfaneHydra.bit()
        | ItemId::FiendhunterBolts.bit()
        | ItemId::InfinityEdge.bit();

    let cfg_all_on = SimConfig::default();
    let mut cfg_no_actives = cfg_all_on;
    cfg_no_actives.use_actives = false;
    let mut cfg_no_ult = cfg_all_on;
    cfg_no_ult.use_ult = false;

    let d_on = simulate_build_detailed(twitch, mask, &cfg_all_on);
    let d_no_act = simulate_build_detailed(twitch, mask, &cfg_no_actives);
    let d_no_ult = simulate_build_detailed(twitch, mask, &cfg_no_ult);

    assert!(d_on.active_casts_10s >= 1);
    assert_eq!(d_no_act.active_casts_10s, 0);
    assert!(d_on.metrics.dmg_10s > d_no_act.metrics.dmg_10s);
    assert!(d_on.metrics.dmg_10s > d_no_ult.metrics.dmg_10s);
}

#[test]
fn rageblade_increases_vayne_silver_bolts_true_damage() {
    let vayne = find_champion("Vayne").unwrap();
    let cfg = SimConfig {
        target: TargetProfile::TANK,
        ..SimConfig::default()
    };

    let mask_no_rb = ItemId::KrakenSlayer.bit() | ItemId::BladeOfTheRuinedKing.bit();
    let mask_with_rb = mask_no_rb | ItemId::GuinsoosRageblade.bit();

    let d_no = simulate_build_detailed(vayne, mask_no_rb, &cfg);
    let d_yes = simulate_build_detailed(vayne, mask_with_rb, &cfg);

    assert!(d_yes.true_10s > d_no.true_10s);
    assert!(d_yes.kraken_procs_10s > d_no.kraken_procs_10s);
}

#[test]
fn spellblade_procs_when_abilities_enabled() {
    let ez = find_champion("Ezreal").unwrap();
    let mask = ItemId::TrinityForce.bit() | ItemId::Muramana.bit() | ItemId::SeryldasGrudge.bit();

    let cfg_on = SimConfig::default();
    let cfg_off = SimConfig {
        ability_base_cd: None,
        ..SimConfig::default()
    };

    let d_on = simulate_build_detailed(ez, mask, &cfg_on);
    let d_off = simulate_build_detailed(ez, mask, &cfg_off);

    assert!(d_on.spellblade_procs_10s >= 4);
    assert_eq!(d_off.spellblade_procs_10s, 0);
    assert!(d_on.metrics.dmg_10s > d_off.metrics.dmg_10s);
}

#[test]
fn jhin_reload_and_zeri_as_cap() {
    let jhin = find_champion("Jhin").unwrap();
    let zeri = find_champion("Zeri").unwrap();
    let mask = ItemId::PhantomDancer.bit()
        | ItemId::YunTalWildarrows.bit()
        | ItemId::FiendhunterBolts.bit();
    let cfg = SimConfig::default();

    let d_jhin = simulate_build_detailed(jhin, mask, &cfg);
    assert!(d_jhin.metrics.attacks_in_10s <= 8);
    assert!(d_jhin.metrics.time_for_10_attacks > 10.0);

    let d_zeri = simulate_build_detailed(zeri, mask, &cfg);
    assert!((d_zeri.peak_as - 1.50).abs() < 1e-6);
}

#[test]
fn dummy_mode_and_exclusivity_enforced() {
    let ashe = find_champion("Ashe").unwrap();
    let cfg = SimConfig {
        level: 13,
        hp_mode: TargetHpMode::Dummy(50),
        ..SimConfig::default()
    };

    let res = find_best_builds(ashe, &cfg, 3, &[], 5, RankBy::Dps10s);
    assert_eq!(res.top_ranked.len(), 5);

    for b in &res.top_ranked {
        let mut lw = 0;
        let mut ll = 0;
        let mut hy = 0;
        let mut m = b.mask;
        while m != 0 {
            let idx = m.trailing_zeros() as usize;
            m &= m - 1;
            let g = ITEMS[idx].excl_group;
            if (g & excl::LAST_WHISPER) != 0 {
                lw += 1;
            }
            if (g & excl::LIFELINE) != 0 {
                ll += 1;
            }
            if (g & excl::HYDRA) != 0 {
                hy += 1;
            }
        }
        assert!(lw <= 1, "Multiple LastWhisper items in build");
        assert!(ll <= 1, "Multiple Lifeline items in build");
        assert!(hy <= 1, "Multiple Hydra items in build");
    }
}

#[test]
fn bot_lane_7th_boot_slot_and_build_order() {
    let jinx = find_champion("Jinx").unwrap();
    let cfg = SimConfig::default();
    let mask_7 = ItemId::InfinityEdge.bit()
        | ItemId::YunTalWildarrows.bit()
        | ItemId::LordDominiksRegards.bit()
        | ItemId::HexopticsC44.bit()
        | ItemId::KrakenSlayer.bit()
        | ItemId::VoltaicCyclosword.bit()
        | ItemId::GunmetalGreaves.bit();

    let gold_plan = optimize_build_order(jinx, &cfg, mask_7, RankBy::Dps10s, 0.0);
    let bal_plan = optimize_build_order(jinx, &cfg, mask_7, RankBy::Dps10s, 0.5);
    let slot_plan = optimize_build_order(jinx, &cfg, mask_7, RankBy::Dps10s, 1.0);

    assert_eq!(bal_plan.steps.len(), 7);
    assert_eq!(bal_plan.steps.last().unwrap().legendary_slots_used, 6);

    // Every item appears exactly once
    let mut reconstructed = 0u64;
    for s in &bal_plan.steps {
        reconstructed |= s.item_id.bit();
    }
    assert_eq!(reconstructed, mask_7);

    // Pure Gold Efficiency AUC >= Pure Slot Efficiency's Gold AUC, and vice versa
    assert!(gold_plan.auc_gold >= slot_plan.auc_gold);
    assert!(slot_plan.auc_slot >= gold_plan.auc_slot);

    // 3-item build order should not buy Infinity Edge 1st on Jinx when Yun Tal is in the core
    let mask_3 = ItemId::InfinityEdge.bit()
        | ItemId::YunTalWildarrows.bit()
        | ItemId::LordDominiksRegards.bit();
    let plan_3 = optimize_build_order(jinx, &SimConfig { level: 13, ..cfg }, mask_3, RankBy::Dps10s, 0.5);
    assert_eq!(plan_3.steps.len(), 3);
    assert_ne!(plan_3.steps[0].item_id, ItemId::InfinityEdge);
}

#[test]
fn lethal_tempo_alacrity_and_as_shard_ramp_over_10s_and_10_autos() {
    let cait = find_champion("Caitlyn").unwrap();
    let mask = ItemId::InfinityEdge.bit()
        | ItemId::YunTalWildarrows.bit()
        | ItemId::LordDominiksRegards.bit();

    let cfg_none = SimConfig {
        level: 13,
        runes: RunePreset::None,
        ..SimConfig::default()
    };
    let cfg_lt = SimConfig {
        level: 13,
        runes: RunePreset::LethalTempoAlacrity,
        ..SimConfig::default()
    };

    let d_none = simulate_build_detailed(cait, mask, &cfg_none);
    let d_lt = simulate_build_detailed(cait, mask, &cfg_lt);

    // Initial AS includes Legend: Alacrity (+18%) + AS Shard (+10%) = +28% AS -> +0.28 * 0.625 = +0.175/s
    assert!(d_lt.initial_as > d_none.initial_as + 0.15);
    // Peak AS also includes Lethal Tempo 6 stacks (+24% AS)
    assert!(d_lt.peak_as > d_lt.initial_as + 0.10);
    // Attacks 7..10+ trigger Lethal Tempo adaptive damage on-attack
    assert!(d_lt.lethal_tempo_procs_10s >= 4);
    assert!(d_lt.lethal_tempo_raw_10s > 0.0);
    // Both 10s DPS/Total and 10-attack Total increase
    assert!(d_lt.metrics.dmg_10s > d_none.metrics.dmg_10s);
    assert!(d_lt.metrics.dmg_10_attacks > d_none.metrics.dmg_10_attacks);
}
