use std::env;
use std::process;
use std::time::Instant;

use rust_marksmen_build_calculator::champions::{find_champion, Champion, MARKSMEN};
use rust_marksmen_build_calculator::items::{ItemId, ITEMS};
use rust_marksmen_build_calculator::optimizer::{
    collect_legendary_masks, find_best_builds_from_masks, optimize_build_order, RankBy,
    ScoredBuild, SearchResult,
};
use rust_marksmen_build_calculator::simulator::{RunePreset, SimConfig, TargetHpMode, TargetProfile};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RunesMode {
    /// Run both Base (No Runes) and With Runes (Lethal Tempo + Legend: Alacrity + AS Shard).
    Both,
    /// Only run With Runes (Lethal Tempo + Legend: Alacrity + AS Shard).
    LethalTempo,
    /// Only run Base (No Runes).
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BootsSlotMode {
    /// Season 16 Bottom Lane Role Quest: 6 Legendaries + Boots as 7th item.
    BotLane7th,
    /// 6 Legendaries only (no boots).
    NoBoots,
    /// Legacy 6-slot total: 5 Legendaries + Boots.
    FivePlusBoots,
}

struct CliArgs {
    champion: Option<String>,
    all: bool,
    list_champions: bool,
    list_items: bool,
    level3: u8,
    level6: u8,
    target: TargetProfile,
    hp_mode: TargetHpMode,
    rank_by: RankBy,
    boots_slot: BootsSlotMode,
    standard_boots: bool,
    include_boots_in_3: bool,
    order_balance: f64,
    runes_mode: RunesMode,
    top_k: usize,
    use_ult: bool,
    use_actives: bool,
    use_champ_kit: bool,
    ability_base_cd: Option<f64>,
    yuntal_stacked: bool,
    targets_count: u8,
    senna_mist: Option<u32>,
}

impl Default for CliArgs {
    fn default() -> Self {
        Self {
            champion: None,
            all: false,
            list_champions: false,
            list_items: false,
            level3: 13,
            level6: 18,
            target: TargetProfile::BRUISER,
            hp_mode: TargetHpMode::Teamfight,
            rank_by: RankBy::Dps10s,
            boots_slot: BootsSlotMode::BotLane7th,
            standard_boots: false,
            include_boots_in_3: false,
            order_balance: 0.5,
            runes_mode: RunesMode::Both,
            top_k: 5,
            use_ult: true,
            use_actives: true,
            use_champ_kit: true,
            ability_base_cd: Some(4.0),
            yuntal_stacked: true,
            targets_count: 1,
            senna_mist: None,
        }
    }
}

fn print_help() {
    println!(
        r#"rust-marksmen-build-calculator - League of Legends Marksman Build Optimizer (Patch 16.24.1)

USAGE:
  rust-marksmen-build-calculator [CHAMPION] [OPTIONS]

OPTIONS:
  -c, --champion <NAME>       Marksman name or alias (e.g. Jinx, Kai'Sa, mf, tf, Yunara)
      --all                   Compute best 3-item & 7-item bot-lane builds for ALL 33 marksmen
      --list-champions        List all supported marksmen and base stats
      --list-items            List all modeled items, gold costs, and passives/actives

  -l, --level <1..18>         Override level for both 3-item and 6-item simulations
      --level3 <1..18>        Champion level for 3-item core (default: 13)
      --level6 <1..18>        Champion level for 6-item + Boots build (default: 18)

  -t, --target <PRESET>       squishy | bruiser (default) | tank
      --hp <VAL>              Custom target Max HP
      --bonus-hp <VAL>        Custom target Bonus HP (for LDR Giant Slayer)
      --armor <VAL>           Custom target Armor
      --mr <VAL>              Custom target Magic Resist

      --mode <MODE>           teamfight (default: target HP drains & resets on kill/execute)
                              dummy     (Practice Tool dummy held at --dummy-hp-pct)
      --dummy-hp-pct <1..100> Target HP% in dummy mode (default: 60)

      --rank-by <METRIC>      dps | 10s | 10aa | gold (default: dps)
      --boots-slot <MODE>     bot-lane (default: 6 Legendaries + Boots as 7th item)
                              5-plus-boots (5 Legendaries + Boots) | no-boots (6 Legendaries)
      --standard-boots        Use Tier-2 Berserker's Greaves instead of Gunmetal Greaves
      --boots-in-3            Also include Boots as a 4th (boot-slot) item in the 3-item search
      --order-balance <0..1>  Build order weight: 0.0 = Gold Efficiency, 0.5 = Balanced (default),
                              1.0 = Slot Efficiency
      --runes <MODE>          both (default: compares No Runes vs Lethal Tempo + Alacrity + AS Shard)
                              lt (Lethal Tempo + Alacrity 10/10 + 10% AS Shard only) | none
      --top <N>               Number of top builds to display per category (default: 5)

      --no-ult                Disable ultimate at t=0 (Fiendhunter, Hexplate, Twitch/Vayne R)
      --no-actives            Disable item actives (Hydras, Stridebreaker, Gunblade)
      --pure-aa               Disable champion-specific kits/steroids (pure item comparison)
      --ability-cd <SEC|none> Base ability cadence for Spellblade/Lucian/Muramana (default: 4.0)
      --targets <N>           Enemy targets in range for Runaan's/Hydra AoE (default: 1)
      --unstacked-yuntal      Simulate Yun Tal Wildarrows starting at 0% crit
      --senna-mist <N>        Override Senna Absolution Mist stacks
  -h, --help                  Show this help message"#
    );
}

fn parse_args() -> Result<CliArgs, String> {
    let mut args = CliArgs::default();
    let raw: Vec<String> = env::args().skip(1).collect();
    let mut i = 0;

    while i < raw.len() {
        let arg = &raw[i];
        let next = |idx: &mut usize, flag: &str| -> Result<String, String> {
            *idx += 1;
            raw.get(*idx)
                .cloned()
                .ok_or_else(|| format!("Missing value for {flag}"))
        };

        match arg.as_str() {
            "-h" | "--help" => {
                print_help();
                process::exit(0);
            }
            "--all" => args.all = true,
            "--list-champions" => args.list_champions = true,
            "--list-items" => args.list_items = true,
            "--standard-boots" => args.standard_boots = true,
            "--boots-in-3" => args.include_boots_in_3 = true,
            "--no-ult" => args.use_ult = false,
            "--no-actives" => args.use_actives = false,
            "--pure-aa" => args.use_champ_kit = false,
            "--unstacked-yuntal" => args.yuntal_stacked = false,
            "-c" | "--champion" => {
                args.champion = Some(next(&mut i, arg)?);
            }
            "-l" | "--level" => {
                let v: u8 = next(&mut i, arg)?
                    .parse()
                    .map_err(|_| "Invalid --level")?;
                args.level3 = v.clamp(1, 18);
                args.level6 = v.clamp(1, 18);
            }
            "--level3" => {
                let v: u8 = next(&mut i, arg)?
                    .parse()
                    .map_err(|_| "Invalid --level3")?;
                args.level3 = v.clamp(1, 18);
            }
            "--level6" => {
                let v: u8 = next(&mut i, arg)?
                    .parse()
                    .map_err(|_| "Invalid --level6")?;
                args.level6 = v.clamp(1, 18);
            }
            "-t" | "--target" => {
                let val = next(&mut i, arg)?.to_lowercase();
                args.target = match val.as_str() {
                    "squishy" => TargetProfile::SQUISHY,
                    "bruiser" => TargetProfile::BRUISER,
                    "tank" => TargetProfile::TANK,
                    _ => return Err(format!("Unknown target preset: {val}")),
                };
            }
            "--hp" => {
                let v: f64 = next(&mut i, arg)?.parse().map_err(|_| "Invalid --hp")?;
                args.target.max_hp = v.max(100.0);
                args.target.name = "Custom Target";
            }
            "--bonus-hp" => {
                let v: f64 = next(&mut i, arg)?
                    .parse()
                    .map_err(|_| "Invalid --bonus-hp")?;
                args.target.bonus_hp = v.max(0.0);
                args.target.name = "Custom Target";
            }
            "--armor" => {
                let v: f64 = next(&mut i, arg)?.parse().map_err(|_| "Invalid --armor")?;
                args.target.armor = v.max(0.0);
                args.target.name = "Custom Target";
            }
            "--mr" => {
                let v: f64 = next(&mut i, arg)?.parse().map_err(|_| "Invalid --mr")?;
                args.target.mr = v.max(0.0);
                args.target.name = "Custom Target";
            }
            "--mode" => {
                let val = next(&mut i, arg)?.to_lowercase();
                args.hp_mode = match val.as_str() {
                    "teamfight" => TargetHpMode::Teamfight,
                    "dummy" => TargetHpMode::Dummy(60),
                    _ => return Err(format!("Unknown --mode: {val}")),
                };
            }
            "--dummy-hp-pct" => {
                let v: u8 = next(&mut i, arg)?
                    .parse()
                    .map_err(|_| "Invalid --dummy-hp-pct")?;
                args.hp_mode = TargetHpMode::Dummy(v.clamp(1, 100));
            }
            "--rank-by" => {
                let val = next(&mut i, arg)?.to_lowercase();
                args.rank_by = match val.as_str() {
                    "dps" | "10s" => RankBy::Dps10s,
                    "10aa" | "attacks" => RankBy::Dmg10Attacks,
                    "gold" | "efficiency" => RankBy::GoldEfficiency,
                    _ => return Err(format!("Unknown --rank-by: {val}")),
                };
            }
            "--boots-slot" | "--boots" => {
                let val = next(&mut i, arg)?.to_lowercase();
                args.boots_slot = match val.as_str() {
                    "bot-lane" | "bot" | "7th" => BootsSlotMode::BotLane7th,
                    "5-plus-boots" | "with-boots" | "5+1" => BootsSlotMode::FivePlusBoots,
                    "no-boots" | "none" => BootsSlotMode::NoBoots,
                    _ => return Err(format!("Unknown --boots-slot: {val}")),
                };
            }
            "--order-balance" => {
                let v: f64 = next(&mut i, arg)?
                    .parse()
                    .map_err(|_| "Invalid --order-balance")?;
                args.order_balance = v.clamp(0.0, 1.0);
            }
            "--runes" => {
                let val = next(&mut i, arg)?.to_lowercase();
                args.runes_mode = match val.as_str() {
                    "both" => RunesMode::Both,
                    "lt" | "lethal" | "lethal-tempo" | "on" => RunesMode::LethalTempo,
                    "none" | "off" => RunesMode::None,
                    _ => return Err(format!("Unknown --runes: {val}")),
                };
            }
            "--top" => {
                args.top_k = next(&mut i, arg)?
                    .parse()
                    .map_err(|_| "Invalid --top")?;
            }
            "--ability-cd" => {
                let val = next(&mut i, arg)?.to_lowercase();
                args.ability_base_cd = if val == "none" || val == "0" {
                    None
                } else {
                    Some(val.parse::<f64>().map_err(|_| "Invalid --ability-cd")?.max(0.5))
                };
            }
            "--targets" => {
                let v: u8 = next(&mut i, arg)?
                    .parse()
                    .map_err(|_| "Invalid --targets")?;
                args.targets_count = v.max(1);
            }
            "--senna-mist" => {
                let v: u32 = next(&mut i, arg)?
                    .parse()
                    .map_err(|_| "Invalid --senna-mist")?;
                args.senna_mist = Some(v);
            }
            other if !other.starts_with('-') && args.champion.is_none() => {
                args.champion = Some(other.to_string());
            }
            unknown => return Err(format!("Unknown argument: {unknown}")),
        }
        i += 1;
    }

    Ok(args)
}

fn make_sim_config(args: &CliArgs, level: u8, runes: RunePreset) -> SimConfig {
    SimConfig {
        level,
        target: args.target,
        hp_mode: args.hp_mode,
        use_ult: args.use_ult,
        use_actives: args.use_actives,
        ability_base_cd: args.ability_base_cd,
        use_champ_kit: args.use_champ_kit,
        yuntal_stacked: args.yuntal_stacked,
        kiting_energized_per_sec: 12.0,
        senna_mist_override: args.senna_mist,
        targets_count: args.targets_count,
        runes,
    }
}

fn boots_pool_for(args: &CliArgs) -> Vec<ItemId> {
    if args.standard_boots {
        vec![
            ItemId::BerserkersGreaves,
            ItemId::IonianBoots,
            ItemId::SorcerersShoes,
        ]
    } else {
        vec![
            ItemId::GunmetalGreaves,
            ItemId::IonianBoots,
            ItemId::SorcerersShoes,
            ItemId::Zephyr,
        ]
    }
}

fn print_build_row(rank: usize, build: &ScoredBuild) {
    let m = &build.metrics;
    println!(
        "  #{:<2} {:<78} | {:>5}g",
        rank,
        build.item_names().join(" + "),
        m.total_gold
    );
    println!(
        "      DPS (10s): {:>8.1}   |   Dmg Total (10s): {:>9.1} ({} AAs)   |   Dmg Total (10 AAs): {:>9.1} ({:.2}s)",
        m.dps_10s, m.dmg_10s, m.attacks_in_10s, m.dmg_10_attacks, m.time_for_10_attacks
    );
}

fn print_detailed_winner(label: &str, champ: &Champion, build: &ScoredBuild, cfg: &SimConfig) {
    let d = build.detailed(champ, cfg);
    let total = d.metrics.dmg_10s.max(1.0);
    println!("\n  [{} Detail]", label);
    println!("    Items: {}", build.item_names().join(" + "));
    println!(
        "    Stats: AD={:.1}, AP={:.1}, Crit={:.0}%, AS={:.2}->{:.2}/s, Lethality={:.0}, ArmorPen={:.0}%, AH={:.0}",
        d.total_ad,
        d.total_ap,
        d.effective_crit * 100.0,
        d.initial_as,
        d.peak_as,
        d.lethality,
        d.max_armor_pen_pct * 100.0,
        d.ability_haste
    );
    println!(
        "    10s Split: Phys={:.1} ({:.1}%) | Magic={:.1} ({:.1}%) | True={:.1} ({:.1}%)",
        d.physical_10s,
        d.physical_10s / total * 100.0,
        d.magic_10s,
        d.magic_10s / total * 100.0,
        d.true_10s,
        d.true_10s / total * 100.0
    );
    let lt_info = if cfg.runes == RunePreset::LethalTempoAlacrity {
        format!(
            " | LethalTempo={} ({:.0} raw)",
            d.lethal_tempo_procs_10s, d.lethal_tempo_raw_10s
        )
    } else {
        String::new()
    };
    println!(
        "    Procs/10s: Spellblade={} | Energized={} | Kraken={} | Actives={} | Kills={} (Collector={}){}",
        d.spellblade_procs_10s,
        d.energized_procs_10s,
        d.kraken_procs_10s,
        d.active_casts_10s,
        d.kills_10s,
        d.collector_executes,
        lt_info
    );
}

fn print_build_order(
    champ: &Champion,
    build: &ScoredBuild,
    cfg: &SimConfig,
    rank_by: RankBy,
    balance: f64,
) {
    let plan = optimize_build_order(champ, cfg, build.mask, rank_by, balance);
    let unit = match rank_by {
        RankBy::Dmg10Attacks => "10AA",
        RankBy::Dps10s | RankBy::GoldEfficiency => "DPS",
    };
    println!(
        "\n  [Recommended Build Order (Balance: {:.0}% Gold Eff / {:.0}% Slot Eff)]",
        (1.0 - plan.balance_weight) * 100.0,
        plan.balance_weight * 100.0
    );
    for s in &plan.steps {
        let slot_tag = if s.is_boots {
            if s.legendary_slots_used >= 1 {
                "Boot7".to_string()
            } else {
                "Slot1*".to_string()
            }
        } else {
            format!("Leg#{}", s.legendary_slots_used)
        };
        println!(
            "    {}. {:<25} [{:<6}] {:>4}g (Total {:>5}g, Lvl {:>2}) | DPS {:>6.1} | 10s {:>7.0} | 10AA {:>7.0} | +{:>5.1} {} ({:>5.1}/1k g, {:>6.1}/slot)",
            s.step,
            s.item_name,
            slot_tag,
            s.item_gold,
            s.cumulative_gold,
            s.level,
            s.metrics.dps_10s,
            s.metrics.dmg_10s,
            s.metrics.dmg_10_attacks,
            s.delta_power,
            unit,
            s.gold_efficiency,
            s.slot_efficiency
        );
    }
}

fn print_section(
    title: &str,
    champ: &Champion,
    res: &SearchResult,
    cfg: &SimConfig,
    rank_by: RankBy,
    order_balance: f64,
    elapsed_ms: f64,
) {
    println!(
        "\n=== {} (Lvl {}, evaluated {} valid builds in {:.1} ms) ===",
        title, cfg.level, res.evaluated_builds, elapsed_ms
    );
    for (idx, b) in res.top_ranked.iter().enumerate() {
        print_build_row(idx + 1, b);
    }

    if let Some(winner) = res.top_ranked.first() {
        print_detailed_winner("Top Ranked Build", champ, winner, cfg);
        print_build_order(champ, winner, cfg, rank_by, order_balance);
    }

    if let (Some(best_dps), Some(best_10aa)) = (&res.best_10s_dps, &res.best_10_attacks) {
        if best_10aa.mask != best_dps.mask {
            println!("\n  [Best 10-Attack Burst Winner (Differs from 10s DPS)]");
            print_build_row(1, best_10aa);
            print_detailed_winner("Best 10-Attack Burst", champ, best_10aa, cfg);
            print_build_order(champ, best_10aa, cfg, RankBy::Dmg10Attacks, order_balance);
        } else {
            println!("\n  (Same build also wins Damage Total over 10 attacks!)");
        }
    }
}

fn run_pass_for_runes(
    champ: &Champion,
    args: &CliArgs,
    boots_pool: &[ItemId],
    masks3: &[u64],
    masks6: &[u64],
    runes: RunePreset,
) -> (Option<ScoredBuild>, Option<ScoredBuild>) {
    let rune_tag = match runes {
        RunePreset::None => "No Runes",
        RunePreset::LethalTempoAlacrity => {
            "With Runes: Lethal Tempo (ramping 4%x6 AS + 6-24 adaptive) + Legend: Alacrity (18% AS) + AS Shard (10% AS)"
        }
    };
    println!("\n--------------------------------------------------------------------------------");
    println!("CALCULATION PASS: {}", rune_tag);
    println!("--------------------------------------------------------------------------------");

    // 1. Best 3-Item Core Build
    let cfg3 = make_sim_config(args, args.level3, runes);
    let t0 = Instant::now();
    let boots3: &[ItemId] = if args.include_boots_in_3 {
        boots_pool
    } else {
        &[]
    };
    let res3 = find_best_builds_from_masks(champ, &cfg3, masks3, boots3, args.top_k, args.rank_by);
    let title3 = if args.include_boots_in_3 {
        "Best 3-Item Core Build (+ Boots in Boot Slot)"
    } else {
        "Best 3-Item Core Build"
    };
    print_section(
        title3,
        champ,
        &res3,
        &cfg3,
        args.rank_by,
        args.order_balance,
        t0.elapsed().as_secs_f64() * 1000.0,
    );

    // 2. Best 6-Item Build (default: 6 Legendaries + Boots as 7th Bottom-Lane Item)
    let cfg6 = make_sim_config(args, args.level6, runes);
    let t1 = Instant::now();
    let (title6, res6) = match args.boots_slot {
        BootsSlotMode::BotLane7th => (
            "Best 6-Item Bot-Lane Build (6 Legendaries + Boots as 7th Item)",
            find_best_builds_from_masks(champ, &cfg6, masks6, boots_pool, args.top_k, args.rank_by),
        ),
        BootsSlotMode::NoBoots => (
            "Best 6-Item Build (6 Legendaries, No Boots)",
            find_best_builds_from_masks(champ, &cfg6, masks6, &[], args.top_k, args.rank_by),
        ),
        BootsSlotMode::FivePlusBoots => (
            "Best 6-Item Build (5 Legendaries + Boots)",
            find_best_builds_from_masks(champ, &cfg6, masks6, boots_pool, args.top_k, args.rank_by),
        ),
    };
    print_section(
        title6,
        champ,
        &res6,
        &cfg6,
        args.rank_by,
        args.order_balance,
        t1.elapsed().as_secs_f64() * 1000.0,
    );

    (
        res3.top_ranked.into_iter().next(),
        res6.top_ranked.into_iter().next(),
    )
}

fn run_single_champion(champ: &Champion, args: &CliArgs) {
    let boots_pool = boots_pool_for(args);
    let masks3 = collect_legendary_masks(3);
    let k6_legs = match args.boots_slot {
        BootsSlotMode::BotLane7th | BootsSlotMode::NoBoots => 6,
        BootsSlotMode::FivePlusBoots => 5,
    };
    let masks6 = collect_legendary_masks(k6_legs);

    println!("================================================================================");
    println!("Champion: {} ({}) | Range: {:.0}", champ.name, champ.id, champ.attack_range);
    println!(
        "Kit Model: {} ({})",
        if args.use_champ_kit { champ.notes } else { "Pure AA Baseline (--pure-aa)" },
        if args.use_ult { "Ult ON" } else { "Ult OFF" }
    );
    println!(
        "Target: {} | Mode: {:?} | Actives: {} | Ability CD: {:?}",
        args.target.name, args.hp_mode, args.use_actives, args.ability_base_cd
    );
    println!("================================================================================");

    let base_res = if args.runes_mode == RunesMode::Both || args.runes_mode == RunesMode::None {
        Some(run_pass_for_runes(
            champ,
            args,
            &boots_pool,
            &masks3,
            &masks6,
            RunePreset::None,
        ))
    } else {
        None
    };

    let rune_res = if args.runes_mode == RunesMode::Both || args.runes_mode == RunesMode::LethalTempo {
        Some(run_pass_for_runes(
            champ,
            args,
            &boots_pool,
            &masks3,
            &masks6,
            RunePreset::LethalTempoAlacrity,
        ))
    } else {
        None
    };

    if let (Some((Some(b3_no), Some(b6_no))), Some((Some(b3_lt), Some(b6_lt)))) =
        (&base_res, &rune_res)
    {
        println!("\n================================================================================");
        println!("RUNE IMPACT SUMMARY (No Runes vs Lethal Tempo + Legend: Alacrity + AS Shard)");
        println!("================================================================================");
        println!(
            "  3-Item Core | No Runes: DPS {:>7.1} | 10s {:>8.1} | 10AA {:>8.1} -> {}",
            b3_no.metrics.dps_10s,
            b3_no.metrics.dmg_10s,
            b3_no.metrics.dmg_10_attacks,
            b3_no.item_names().join(" + ")
        );
        println!(
            "              | Runes ON: DPS {:>7.1} ({:+.1}%) | 10s {:>8.1} | 10AA {:>8.1} ({:+.1}%) -> {}",
            b3_lt.metrics.dps_10s,
            (b3_lt.metrics.dps_10s / b3_no.metrics.dps_10s - 1.0) * 100.0,
            b3_lt.metrics.dmg_10s,
            b3_lt.metrics.dmg_10_attacks,
            (b3_lt.metrics.dmg_10_attacks / b3_no.metrics.dmg_10_attacks - 1.0) * 100.0,
            b3_lt.item_names().join(" + ")
        );
        println!(
            "  7-Item Bot  | No Runes: DPS {:>7.1} | 10s {:>8.1} | 10AA {:>8.1} -> {}",
            b6_no.metrics.dps_10s,
            b6_no.metrics.dmg_10s,
            b6_no.metrics.dmg_10_attacks,
            b6_no.item_names().join(" + ")
        );
        println!(
            "              | Runes ON: DPS {:>7.1} ({:+.1}%) | 10s {:>8.1} | 10AA {:>8.1} ({:+.1}%) -> {}",
            b6_lt.metrics.dps_10s,
            (b6_lt.metrics.dps_10s / b6_no.metrics.dps_10s - 1.0) * 100.0,
            b6_lt.metrics.dmg_10s,
            b6_lt.metrics.dmg_10_attacks,
            (b6_lt.metrics.dmg_10_attacks / b6_no.metrics.dmg_10_attacks - 1.0) * 100.0,
            b6_lt.item_names().join(" + ")
        );
    }
}

fn run_all_marksmen(args: &CliArgs) {
    let t_start = Instant::now();
    let boots_pool = boots_pool_for(args);
    let masks3 = collect_legendary_masks(3);
    let (k6_legs, boots6): (usize, Vec<ItemId>) = match args.boots_slot {
        BootsSlotMode::BotLane7th => (6, boots_pool.clone()),
        BootsSlotMode::NoBoots => (6, Vec::new()),
        BootsSlotMode::FivePlusBoots => (5, boots_pool.clone()),
    };
    let masks6 = collect_legendary_masks(k6_legs);
    let runes = match args.runes_mode {
        RunesMode::None => RunePreset::None,
        RunesMode::LethalTempo | RunesMode::Both => RunePreset::LethalTempoAlacrity,
    };

    println!(
        "Calculating optimal 3-item (Lvl {}) & 6-item+Boots (Lvl {}) builds + build orders for all {} marksmen...",
        args.level3,
        args.level6,
        MARKSMEN.len()
    );
    println!(
        "Target: {} | Mode: {:?} | BootsSlot: {:?} | Runes: {:?} | OrderBalance: {:.0}% Gold / {:.0}% Slot\n",
        args.target.name,
        args.hp_mode,
        args.boots_slot,
        runes,
        (1.0 - args.order_balance) * 100.0,
        args.order_balance * 100.0
    );

    let cfg3 = make_sim_config(args, args.level3, runes);
    let cfg6 = make_sim_config(args, args.level6, runes);
    let boots3: &[ItemId] = if args.include_boots_in_3 {
        &boots_pool
    } else {
        &[]
    };

    for champ in MARKSMEN {
        let r3 = find_best_builds_from_masks(champ, &cfg3, &masks3, boots3, 1, args.rank_by);
        let r6 = find_best_builds_from_masks(champ, &cfg6, &masks6, &boots6, 1, args.rank_by);
        let b3 = r3.top_ranked.first().unwrap();
        let b6 = r6.top_ranked.first().unwrap();
        let o3 = optimize_build_order(champ, &cfg3, b3.mask, args.rank_by, args.order_balance);
        let o6 = optimize_build_order(champ, &cfg6, b6.mask, args.rank_by, args.order_balance);

        let ord3: Vec<&str> = o3.steps.iter().map(|s| s.item_name).collect();
        let ord6: Vec<&str> = o6.steps.iter().map(|s| s.item_name).collect();

        println!(
            "{:<13} | 3-Item Order: {} [DPS {:>6.1} | 10s {:>7.0} | 10AA {:>7.0}]",
            champ.name,
            ord3.join(" -> "),
            b3.metrics.dps_10s,
            b3.metrics.dmg_10s,
            b3.metrics.dmg_10_attacks
        );
        println!(
            "{:<13} | 7-Item Order: {} [DPS {:>6.1} | 10s {:>7.0} | 10AA {:>7.0}]",
            "",
            ord6.join(" -> "),
            b6.metrics.dps_10s,
            b6.metrics.dmg_10s,
            b6.metrics.dmg_10_attacks
        );
        println!("{}", "-".repeat(120));
    }

    println!(
        "\nCompleted all {} marksmen in {:.2}s.",
        MARKSMEN.len(),
        t_start.elapsed().as_secs_f64()
    );
}

fn main() {
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("Error: {e}\nRun with --help for usage.");
            process::exit(1);
        }
    };

    if args.list_champions {
        println!("Supported Marksmen ({}):", MARKSMEN.len());
        for c in MARKSMEN {
            println!(
                "  {:<13} | AD {:>4.0}+{:<4.2} | AS {:>5.3} (ratio {:>5.3}) +{:<4.2}% | Range {:>3.0} | {}",
                c.name, c.base_ad, c.ad_per_level, c.base_as, c.as_ratio, c.as_per_level, c.attack_range, c.notes
            );
        }
        return;
    }

    if args.list_items {
        println!("Modeled Items ({}):", ITEMS.len());
        for it in ITEMS {
            println!(
                "  {:<25} | {:>4}g | AD={:>2.0} AP={:>3.0} AS={:>2.0}% Crit={:>2.0}% | {}",
                it.name, it.gold, it.ad, it.ap, it.as_pct, it.crit_chance * 100.0, it.summary
            );
        }
        return;
    }

    if args.all {
        run_all_marksmen(&args);
        return;
    }

    let champ_query = args.champion.as_deref().unwrap_or_else(|| {
        println!("No --champion specified; defaulting to Jinx (use --champion <NAME> or --all).\n");
        "Jinx"
    });

    let Some(champ) = find_champion(champ_query) else {
        eprintln!(
            "Unknown marksman '{champ_query}'. Run with --list-champions to see all supported marksmen."
        );
        process::exit(1);
    };

    run_single_champion(champ, &args);
}
