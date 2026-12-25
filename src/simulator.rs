//! Discrete-event combat simulator computing:
//! - Damage Total over 10 seconds (`dmg_10s`)
//! - DPS over 10 seconds (`dps_10s`)
//! - Damage Total over 10 attacks (`dmg_10_attacks`)
//! taking item passives, item actives, Spellblade/Energized cooldowns,
//! stacking mechanics, armor shred/penetration, and champion kits into account.

use crate::champions::{Champion, ChampionKit};
use crate::items::{ItemId, ITEMS};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetHpMode {
    /// Target HP drains as damage is dealt; when killed (or executed by Collector),
    /// transitions to the next target at 100% HP.
    Teamfight,
    /// Infinite-HP Practice Tool dummy held at a fixed HP fraction (`0.0..=1.0`).
    Dummy(u8),
}

#[derive(Debug, Clone, Copy)]
pub struct TargetProfile {
    pub name: &'static str,
    pub max_hp: f64,
    pub bonus_hp: f64,
    pub armor: f64,
    pub mr: f64,
}

impl TargetProfile {
    pub const SQUISHY: Self = Self {
        name: "Squishy (2100 HP / 75 Armor / 45 MR)",
        max_hp: 2100.0,
        bonus_hp: 0.0,
        armor: 75.0,
        mr: 45.0,
    };

    pub const BRUISER: Self = Self {
        name: "Bruiser (2800 HP / 900 Bonus HP / 115 Armor / 65 MR)",
        max_hp: 2800.0,
        bonus_hp: 900.0,
        armor: 115.0,
        mr: 65.0,
    };

    pub const TANK: Self = Self {
        name: "Tank (4400 HP / 2400 Bonus HP / 220 Armor / 140 MR)",
        max_hp: 4400.0,
        bonus_hp: 2400.0,
        armor: 220.0,
        mr: 140.0,
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunePreset {
    None,
    /// Lethal Tempo (ramping 4% AS x6 stacks, max-stack 6-24 adaptive dmg * (1 + bonus_AS))
    /// + Legend: Alacrity complete (18% AS) + Attack Speed minor shard (10% AS).
    LethalTempoAlacrity,
}

#[derive(Debug, Clone, Copy)]
pub struct SimConfig {
    pub level: u8,
    pub target: TargetProfile,
    pub hp_mode: TargetHpMode,
    pub use_ult: bool,
    pub use_actives: bool,
    /// Base cooldown (seconds) between ability casts for Spellblade / Muramana / Lucian / Shojin.
    /// Scaled by Ability Haste and Navori Flickerblade. `None` disables ability casts.
    pub ability_base_cd: Option<f64>,
    pub use_champ_kit: bool,
    pub yuntal_stacked: bool,
    /// Extra Energized stacks gained per second from kiting/moving.
    pub kiting_energized_per_sec: f64,
    /// Senna Mist stacks override (`None` uses a realistic level-scaled estimate).
    pub senna_mist_override: Option<u32>,
    /// Number of enemy targets in range (1 = single target; >1 enables Runaan's bolts & Hydra cleave).
    pub targets_count: u8,
    /// Rune setup (e.g. None vs Lethal Tempo + Legend: Alacrity + AS Shard).
    pub runes: RunePreset,
}

impl Default for SimConfig {
    fn default() -> Self {
        Self {
            level: 18,
            target: TargetProfile::BRUISER,
            hp_mode: TargetHpMode::Teamfight,
            use_ult: true,
            use_actives: true,
            ability_base_cd: Some(4.0),
            use_champ_kit: true,
            yuntal_stacked: true,
            kiting_energized_per_sec: 12.0,
            senna_mist_override: None,
            targets_count: 1,
            runes: RunePreset::None,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct BuildMetrics {
    pub dps_10s: f64,
    pub dmg_10s: f64,
    pub dmg_10_attacks: f64,
    pub attacks_in_10s: u32,
    pub time_for_10_attacks: f64,
    pub total_gold: u32,
}

#[derive(Debug, Clone, Default)]
pub struct DetailedSimReport {
    pub metrics: BuildMetrics,
    pub physical_10s: f64,
    pub magic_10s: f64,
    pub true_10s: f64,
    pub total_ad: f64,
    pub total_ap: f64,
    pub effective_crit: f64,
    pub initial_as: f64,
    pub peak_as: f64,
    pub lethality: f64,
    pub max_armor_pen_pct: f64,
    pub ability_haste: f64,
    pub kills_10s: u32,
    pub collector_executes: u32,
    pub spellblade_procs_10s: u32,
    pub energized_procs_10s: u32,
    pub kraken_procs_10s: u32,
    pub active_casts_10s: u32,
    pub lethal_tempo_procs_10s: u32,
    pub lethal_tempo_raw_10s: f64,
}

#[inline]
fn has(mask: u64, id: ItemId) -> bool {
    (mask & id.bit()) != 0
}

#[inline]
fn dmg_mult(resist: f64) -> f64 {
    if resist >= 0.0 {
        100.0 / (100.0 + resist)
    } else {
        2.0 - (100.0 / (100.0 - resist))
    }
}

struct AggregatedStats {
    gold: u32,
    base_ad: f64,
    bonus_ad: f64,
    ap: f64,
    item_as_pct: f64,
    crit_chance: f64,
    bonus_crit_dmg: f64,
    lethality: f64,
    armor_pen_pct: f64,
    flat_magic_pen: f64,
    magic_pen_pct: f64,
    ability_haste: f64,
    max_hp: f64,
    max_mp: f64,
}

fn aggregate_stats(champ: &Champion, mask: u64, cfg: &SimConfig) -> AggregatedStats {
    let lvl = cfg.level.clamp(1, 18);
    let base_ad = champ.base_ad_at(lvl);
    let base_mp = champ.mp_at(lvl);
    let base_hp = champ.hp_at(lvl);

    let mut gold = 0u32;
    let mut item_ad = 0.0;
    let mut item_ap = 0.0;
    let mut item_as_pct = 0.0;
    let mut crit_chance = 0.0;
    let mut bonus_crit_dmg = 0.0;
    let mut lethality = 0.0;
    let mut armor_pen_mult = 1.0;
    let mut flat_magic_pen = 0.0;
    let mut magic_pen_mult = 1.0;
    let mut ability_haste = 0.0;
    let mut item_mana = 0.0;
    let mut item_hp = 0.0;

    let mut m = mask;
    while m != 0 {
        let idx = m.trailing_zeros() as usize;
        m &= m - 1;
        let it = &ITEMS[idx];
        gold += it.gold;
        item_ad += it.ad;
        item_ap += it.ap;
        item_as_pct += it.as_pct;
        if it.id == ItemId::YunTalWildarrows && !cfg.yuntal_stacked {
            // Starts at 0% crit and builds 0.2% per attack when unstacked
        } else {
            crit_chance += it.crit_chance;
        }
        bonus_crit_dmg += it.crit_dmg;
        lethality += it.lethality;
        if it.armor_pen_pct > 0.0 {
            armor_pen_mult *= 1.0 - it.armor_pen_pct;
        }
        flat_magic_pen += it.flat_magic_pen;
        if it.magic_pen_pct > 0.0 {
            magic_pen_mult *= 1.0 - it.magic_pen_pct;
        }
        ability_haste += it.ability_haste;
        item_mana += it.mana;
        item_hp += it.hp;
    }

    // Spear of Shojin grants +25 Basic Ability Haste
    if has(mask, ItemId::SpearOfShojin) {
        ability_haste += 25.0;
    }

    let max_mp = base_mp + item_mana;
    let max_hp = base_hp + item_hp;

    // Muramana Awe: +2% max Mana as bonus AD
    let mut bonus_ad = item_ad;
    if has(mask, ItemId::Muramana) {
        bonus_ad += 0.02 * max_mp;
    }

    // Rabadon's Deathcap: +30% total AP
    let ap = if has(mask, ItemId::RabadonsDeathcap) {
        item_ap * 1.30
    } else {
        item_ap
    };

    // Champion passive stat conversions
    if cfg.use_champ_kit {
        match champ.kit {
            ChampionKit::ApheliosPassive => {
                // Realistic rank distribution scaled by level (AD + AS + Lethality)
                let frac = (lvl as f64 / 18.0).clamp(0.1, 1.0);
                bonus_ad += 27.0 * frac;
                item_as_pct += 36.0 * frac;
                lethality += 18.0 * frac;
            }
            ChampionKit::SennaAbsolution => {
                let mist = cfg.senna_mist_override.unwrap_or_else(|| match lvl {
                    1..=6 => 20,
                    7..=11 => 60,
                    12..=15 => 100,
                    _ => 140,
                });
                bonus_ad += 0.75 * (mist as f64);
                crit_chance += 0.08 * ((mist / 20) as f64);
            }
            ChampionKit::TwitchSprayAndPray if cfg.use_ult => {
                let r_ad = match lvl {
                    1..=10 => 30.0,
                    11..=15 => 45.0,
                    _ => 60.0,
                };
                bonus_ad += r_ad;
            }
            ChampionKit::VayneSilverBolts if cfg.use_ult => {
                let r_ad = match lvl {
                    1..=10 => 25.0,
                    11..=15 => 40.0,
                    _ => 55.0,
                };
                bonus_ad += r_ad;
            }
            _ => {}
        }
    }

    AggregatedStats {
        gold,
        base_ad,
        bonus_ad,
        ap,
        item_as_pct,
        crit_chance: crit_chance.min(1.0),
        bonus_crit_dmg,
        lethality,
        armor_pen_pct: 1.0 - armor_pen_mult,
        flat_magic_pen,
        magic_pen_pct: 1.0 - magic_pen_mult,
        ability_haste,
        max_hp,
        max_mp,
    }
}

/// Fast simulation returning core metrics (zero heap allocations).
#[inline]
pub fn simulate_build(champ: &Champion, mask: u64, cfg: &SimConfig) -> BuildMetrics {
    simulate_inner::<false>(champ, mask, cfg).metrics
}

/// Detailed simulation returning damage breakdown and stats for display.
pub fn simulate_build_detailed(
    champ: &Champion,
    mask: u64,
    cfg: &SimConfig,
) -> DetailedSimReport {
    simulate_inner::<true>(champ, mask, cfg)
}

fn simulate_inner<const DETAILED: bool>(
    champ: &Champion,
    mask: u64,
    cfg: &SimConfig,
) -> DetailedSimReport {
    let lvl = cfg.level.clamp(1, 18);
    let stats = aggregate_stats(champ, mask, cfg);
    let level_as_pct = champ.level_bonus_as_pct(lvl);

    // Item presence bit flags
    let _has_ie = has(mask, ItemId::InfinityEdge);
    let has_yuntal = has(mask, ItemId::YunTalWildarrows);
    let has_collector = has(mask, ItemId::TheCollector);
    let has_er = has(mask, ItemId::EssenceReaver);
    let has_navori = has(mask, ItemId::NavoriFlickerblade);
    let has_runaan = has(mask, ItemId::RunaansHurricane);
    let has_rfc = has(mask, ItemId::RapidFirecannon);
    let has_stormrazor = has(mask, ItemId::Stormrazor);
    let has_ldr = has(mask, ItemId::LordDominiksRegards);
    let has_fiend = has(mask, ItemId::FiendhunterBolts);
    let has_hexoptics = has(mask, ItemId::HexopticsC44);
    let has_kraken = has(mask, ItemId::KrakenSlayer);
    let has_botrk = has(mask, ItemId::BladeOfTheRuinedKing);
    let has_rageblade = has(mask, ItemId::GuinsoosRageblade);
    let has_terminus = has(mask, ItemId::Terminus);
    let has_wits = has(mask, ItemId::WitsEnd);
    let has_shiv = has(mask, ItemId::StatikkShiv);
    let has_nashors = has(mask, ItemId::NashorsTooth);
    let has_dusk = has(mask, ItemId::DuskAndDawn);
    let has_muramana = has(mask, ItemId::Muramana);
    let has_triforce = has(mask, ItemId::TrinityForce);
    let has_cleaver = has(mask, ItemId::BlackCleaver);
    let has_hexplate = has(mask, ItemId::ExperimentalHexplate);
    let has_voltaic = has(mask, ItemId::VoltaicCyclosword);
    let has_profane = has(mask, ItemId::ProfaneHydra);
    let has_ravenous = has(mask, ItemId::RavenousHydra);
    let has_stride = has(mask, ItemId::Stridebreaker);
    let has_titanic = has(mask, ItemId::TitanicHydra);
    let has_eclipse = has(mask, ItemId::Eclipse);
    let has_sundered = has(mask, ItemId::SunderedSky);
    let has_hull = has(mask, ItemId::Hullbreaker);
    let has_gunblade = has(mask, ItemId::HextechGunblade);
    let has_shojin = has(mask, ItemId::SpearOfShojin);
    let has_lich = has(mask, ItemId::LichBane);

    let has_energized_item = has_rfc || has_stormrazor || has_shiv || has_voltaic;
    let has_spellblade = has_er || has_triforce || has_dusk || has_lich;

    // Giant Slayer (LDR) & Hexoptics C44 multipliers
    let giant_slayer_mult = if has_ldr {
        1.0 + 0.15 * (cfg.target.bonus_hp / 1500.0).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let hexoptics_mult = if has_hexoptics {
        1.0 + 0.10 * (champ.attack_range / 500.0).clamp(0.0, 1.0)
    } else {
        1.0
    };

    // Champion passive base AS steroids (static over the 10s all-in or ramped)
    let champ_static_as_pct = if cfg.use_champ_kit {
        match champ.kit {
            ChampionKit::EzrealSpellWeave => 50.0,
            ChampionKit::KogMawBioArcane => match lvl {
                1..=7 => 15.0,
                8..=12 => 25.0,
                _ => 30.0,
            },
            ChampionKit::MissFortuneStrut => match lvl {
                1..=8 => 55.0,
                9..=13 => 85.0,
                _ => 100.0,
            },
            ChampionKit::QuinnHarrier => match lvl {
                1..=8 => 36.0,
                9..=13 => 52.0,
                _ => 60.0,
            },
            ChampionKit::SivirRicochet => match lvl {
                1..=8 => 25.0,
                9..=13 => 35.0,
                _ => 40.0,
            },
            ChampionKit::TwistedFateDeck => match lvl {
                1..=8 => 25.0,
                9..=13 => 45.0,
                _ => 55.0,
            },
            ChampionKit::VarusBlight => 20.0,
            ChampionKit::DravenAxes => 30.0,
            _ => 0.0,
        }
    } else {
        0.0
    };

    // Determine effective ability cast interval (for Spellblade, Lucian, Muramana ability shock)
    let effective_ability_cd = cfg.ability_base_cd.map(|cd| {
        let base = if cfg.use_champ_kit && champ.kit == ChampionKit::EzrealSpellWeave {
            cd.min(1.8)
        } else {
            cd
        };
        base * (100.0 / (100.0 + stats.ability_haste))
    });

    // Dynamic combat state
    let mut t = 0.0_f64;
    let mut attack_idx = 0_u32;

    let mut dmg_10s = 0.0_f64;
    let mut dmg_10_attacks = 0.0_f64;
    let mut physical_10s = 0.0_f64;
    let mut magic_10s = 0.0_f64;
    let mut true_10s = 0.0_f64;
    let mut attacks_in_10s = 0_u32;
    let mut time_for_10_attacks = 0.0_f64;

    let mut target_hp = match cfg.hp_mode {
        TargetHpMode::Teamfight => cfg.target.max_hp,
        TargetHpMode::Dummy(pct) => cfg.target.max_hp * (pct as f64 / 100.0).clamp(0.01, 1.0),
    };

    // Item & champ state
    let mut yuntal_crit_bonus = 0.0_f64;
    let mut yuntal_flurry_end = -1.0_f64;
    let mut yuntal_cd_ready = 0.0_f64;

    let mut rageblade_stacks = 0_u8;
    let mut rageblade_phantom_counter = 0_u8;

    let mut terminus_hits = 0_u32;
    let mut terminus_dark_stacks = 0_u8;

    let mut cleaver_stacks = 0_u8;

    let mut kraken_stacks = 0_u8;
    let mut hull_stacks = 0_u8;
    let mut botrk_3hit_stacks = 0_u8;
    let mut botrk_3hit_cd_ready = 0.0_f64;

    let mut energized_stacks = if has_energized_item { 100.0 } else { 0.0 };
    let mut voltaic_lethality_end = -1.0_f64;

    let mut spellblade_cd_ready = 0.0_f64;
    let mut next_ability_ready = if effective_ability_cd.is_some() { 0.0 } else { f64::INFINITY };
    let mut spellblade_primed = effective_ability_cd.is_some() && has_spellblade;

    let mut eclipse_hits_in_window = 0_u8;
    let mut eclipse_cd_ready = 0.0_f64;
    let mut sundered_cd_ready = 0.0_f64;

    let mut fiend_barrage_remaining = if cfg.use_ult && has_fiend { 3_u8 } else { 0_u8 };
    let fiend_barrage_end = 8.0_f64;
    let hexplate_end = if cfg.use_ult && has_hexplate { 8.0 } else { -1.0 };

    // Actives cooldowns (starting ready at t = 0.0)
    let mut hydra_active_ready = 0.0_f64;
    let mut gunblade_active_ready = 0.0_f64;
    let mut titanic_active_ready = 0.0_f64;

    // Champion kit counters
    let mut ashe_q_stacks = 0_u8;
    let mut ashe_q_end = -1.0_f64;
    let mut vayne_w_stacks = 0_u8;
    let mut kaisa_stacks = 0_u8;
    let mut akshan_3hit = 0_u8;
    let mut jinx_pow_stacks = 0_u8;
    let mut tf_deck_stacks = 0_u8;
    let mut graves_ammo = 2_u8;
    let mut jhin_ammo = 4_u8;
    let mut lucian_passive_primed = effective_ability_cd.is_some()
        && cfg.use_champ_kit
        && champ.kit == ChampionKit::LucianLightslinger;

    // Detailed counters
    let mut initial_as = 0.0_f64;
    let mut peak_as = 0.0_f64;
    let mut kills_10s = 0_u32;
    let mut collector_executes = 0_u32;
    let mut spellblade_procs_10s = 0_u32;
    let mut energized_procs_10s = 0_u32;
    let mut kraken_procs_10s = 0_u32;
    let mut active_casts_10s = 0_u32;
    let mut lethal_tempo_procs_10s = 0_u32;
    let mut lethal_tempo_raw_10s = 0.0_f64;

    // Runes: Lethal Tempo (ramping 4% AS x6, max-stack 6-24 adaptive * (1 + bonus AS))
    // + Legend: Alacrity complete (18% AS) + AS minor shard (10% AS).
    let has_lethal_tempo = cfg.runes == RunePreset::LethalTempoAlacrity;
    let rune_static_as_pct = match cfg.runes {
        RunePreset::None => 0.0,
        RunePreset::LethalTempoAlacrity => 28.0,
    };
    let mut lt_stacks = 0_u8;
    let lt_base_dmg = 6.0 + 18.0 * ((lvl - 1) as f64 / 17.0);
    let lt_adaptive_is_magic = stats.ap > stats.bonus_ad;

    // Precompute level-scaled constants
    let kraken_base = (150.0 + 5.0 * (lvl.saturating_sub(8) as f64)) * 0.80;
    let botrk_siphon = 40.0 + 7.0 * (lvl.saturating_sub(9) as f64);
    let gunblade_base = 175.0 + (78.0 * ((lvl - 1) as f64 / 17.0));
    let mut shojin_stacks = 0_u8;

    let extra_targets = cfg.targets_count.saturating_sub(1) as f64;

    // Helper closure-style macro/block for applying mitigated damage and updating target HP
    let mut apply_damage = |phys_raw: f64,
                            magic_raw: f64,
                            true_raw: f64,
                            time_now: f64,
                            atk_num: u32,
                            cur_cleaver: &mut u8,
                            cur_terminus_dark: u8,
                            cur_voltaic_end: f64,
                            cur_target_hp: &mut f64| {
        let mut p_raw = phys_raw;
        let mut m_raw = magic_raw;
        let mut t_raw = true_raw;

        if has_ldr && giant_slayer_mult > 1.0 {
            p_raw *= giant_slayer_mult;
            m_raw *= giant_slayer_mult;
            t_raw *= giant_slayer_mult;
        }

        // Physical mitigation
        let shred = (*cur_cleaver as f64) * 0.06;
        let term_pen = (cur_terminus_dark as f64) * 0.10;
        let total_armor_pen = 1.0 - (1.0 - stats.armor_pen_pct) * (1.0 - term_pen);
        let extra_lethality = if time_now <= cur_voltaic_end { 12.0 } else { 0.0 };
        let eff_armor = (cfg.target.armor * (1.0 - shred) * (1.0 - total_armor_pen)
            - (stats.lethality + extra_lethality))
            .max(0.0);

        // Magic mitigation
        let total_magic_pen = 1.0 - (1.0 - stats.magic_pen_pct) * (1.0 - term_pen);
        let eff_mr = (cfg.target.mr * (1.0 - total_magic_pen) - stats.flat_magic_pen).max(0.0);

        let p_dmg = p_raw * dmg_mult(eff_armor);
        let m_dmg = m_raw * dmg_mult(eff_mr);
        let mut total_hit = p_dmg + m_dmg + t_raw;

        if has_cleaver && phys_raw > 0.0 && *cur_cleaver < 5 {
            *cur_cleaver += 1;
        }

        let in_10s = time_now < 10.0 - 1e-9;
        let in_10aa = atk_num <= 10;

        let mut exec_bonus = 0.0;
        match cfg.hp_mode {
            TargetHpMode::Teamfight => {
                *cur_target_hp -= total_hit;
                if has_collector && *cur_target_hp > 0.0 && *cur_target_hp < 0.05 * cfg.target.max_hp
                {
                    exec_bonus = *cur_target_hp;
                    *cur_target_hp = 0.0;
                    if DETAILED && in_10s {
                        collector_executes += 1;
                    }
                }
                if *cur_target_hp <= 0.0 {
                    *cur_target_hp = cfg.target.max_hp;
                    if DETAILED && in_10s {
                        kills_10s += 1;
                    }
                }
            }
            TargetHpMode::Dummy(_) => {}
        }

        total_hit += exec_bonus;
        if in_10s {
            dmg_10s += total_hit;
            if DETAILED {
                physical_10s += p_dmg;
                magic_10s += m_dmg;
                true_10s += t_raw + exec_bonus;
            }
        }
        if in_10aa {
            dmg_10_attacks += total_hit;
        }
    };

    // Main discrete attack loop: run until BOTH 10s elapsed AND 10 attacks completed
    loop {
        if t >= 10.0 - 1e-9 && attack_idx >= 10 {
            break;
        }
        attack_idx += 1;

        if t < 10.0 - 1e-9 {
            attacks_in_10s += 1;
        }
        if attack_idx == 10 {
            time_for_10_attacks = t;
        }

        // Check ability cast cadence before this attack
        if let Some(ab_cd) = effective_ability_cd {
            if t >= next_ability_ready {
                next_ability_ready = t + ab_cd;
                if has_spellblade {
                    spellblade_primed = true;
                }
                if cfg.use_champ_kit && champ.kit == ChampionKit::LucianLightslinger {
                    lucian_passive_primed = true;
                }
                if has_shojin && shojin_stacks < 4 {
                    shojin_stacks += 1;
                }
                // Muramana Shock on ability hit (3% max Mana)
                if has_muramana {
                    let shojin_amp = if has_shojin {
                        1.0 + 0.03 * (shojin_stacks as f64)
                    } else {
                        1.0
                    };
                    apply_damage(
                        0.03 * stats.max_mp * shojin_amp,
                        0.0,
                        0.0,
                        t,
                        attack_idx,
                        &mut cleaver_stacks,
                        terminus_dark_stacks,
                        voltaic_lethality_end,
                        &mut target_hp,
                    );
                }
            }
        }

        // Compute current dynamic Attack Speed & Total AD for this attack
        let mut dyn_as_pct =
            level_as_pct + stats.item_as_pct + champ_static_as_pct + rune_static_as_pct;
        if has_lethal_tempo {
            dyn_as_pct += 4.0 * (lt_stacks as f64);
        }
        if has_rageblade {
            dyn_as_pct += 8.0 * (rageblade_stacks as f64);
        }
        if has_yuntal && t < yuntal_flurry_end {
            dyn_as_pct += 30.0;
        }
        if t < hexplate_end {
            dyn_as_pct += 25.0;
        }
        if fiend_barrage_remaining > 0 && t < fiend_barrage_end {
            dyn_as_pct += 50.0;
        }

        let mut champ_bonus_ad = 0.0;
        if cfg.use_champ_kit {
            match champ.kit {
                ChampionKit::AsheFrostShot if t < ashe_q_end => {
                    dyn_as_pct += match lvl {
                        1..=5 => 25.0,
                        6..=8 => 45.0,
                        _ => 65.0,
                    };
                }
                ChampionKit::JinxPowPow => {
                    let max_pow = match lvl {
                        1..=4 => 30.0,
                        5..=8 => 80.0,
                        _ => 130.0,
                    };
                    dyn_as_pct += max_pow * (jinx_pow_stacks as f64 / 3.0);
                }
                ChampionKit::KaisaPlasma if t < 4.0 => {
                    dyn_as_pct += match lvl {
                        1..=8 => 40.0,
                        9..=13 => 60.0,
                        _ => 80.0,
                    };
                }
                ChampionKit::TristanaRapidFire if t < 7.0 => {
                    dyn_as_pct += match lvl {
                        1..=8 => 65.0,
                        9..=13 => 95.0,
                        _ => 110.0,
                    };
                }
                ChampionKit::TwitchSprayAndPray if t < 6.0 => {
                    dyn_as_pct += match lvl {
                        1..=8 => 40.0,
                        9..=13 => 50.0,
                        _ => 60.0,
                    };
                }
                ChampionKit::XayahDeadlyPlumage if t < 4.0 => {
                    dyn_as_pct += match lvl {
                        1..=8 => 40.0,
                        9..=13 => 50.0,
                        _ => 55.0,
                    };
                }
                ChampionKit::YunaraVow if t < 6.0 => {
                    dyn_as_pct += match lvl {
                        1..=5 => 25.0,
                        6..=8 => 45.0,
                        _ => 65.0,
                    };
                }
                _ => {}
            }
        }

        let eff_crit = (stats.crit_chance + yuntal_crit_bonus).min(1.0);

        // Compute current Attack Speed
        let current_as = if cfg.use_champ_kit && champ.kit == ChampionKit::JhinWhisper {
            // Jhin fixed AS: 0.625 at lvl 1 up to 0.94 at lvl 18
            0.625 + 0.0185 * ((lvl - 1) as f64)
        } else {
            let raw_as = champ.base_as + champ.as_ratio * (dyn_as_pct / 100.0);
            if cfg.use_champ_kit && champ.kit == ChampionKit::ZeriBurstFire {
                if raw_as > 1.50 {
                    // Zeri converts 70% of excess AS above 1.50 into bonus AD
                    let excess_pct = ((raw_as - 1.50) / champ.as_ratio) * 100.0;
                    champ_bonus_ad += 0.70 * excess_pct;
                }
                raw_as.min(1.50)
            } else {
                raw_as.min(3.003)
            }
        };

        // Jhin Whisper AD multiplier: (4%..44% by level) + 40% * crit + 25% * bonusAS
        let total_ad = if cfg.use_champ_kit && champ.kit == ChampionKit::JhinWhisper {
            let lvl_pct = 0.04 + 0.40 * ((lvl - 1) as f64 / 17.0);
            let whisper_mult = 1.0 + lvl_pct + 0.40 * eff_crit + 0.25 * (dyn_as_pct / 100.0);
            (stats.base_ad + stats.bonus_ad + champ_bonus_ad) * whisper_mult
        } else {
            stats.base_ad + stats.bonus_ad + champ_bonus_ad
        };

        if DETAILED {
            if attack_idx == 1 {
                initial_as = current_as;
            }
            if current_as > peak_as {
                peak_as = current_as;
            }
        }

        // Trigger Item Actives when ready
        if cfg.use_actives {
            if (has_profane || has_ravenous || has_stride) && t >= hydra_active_ready {
                let cd = if has_stride { 15.0 } else { 10.0 };
                hydra_active_ready = t + cd;
                if DETAILED && t < 10.0 - 1e-9 {
                    active_casts_10s += 1;
                }
                let cleave_dmg = 0.80 * total_ad;
                apply_damage(
                    cleave_dmg * (1.0 + extra_targets),
                    0.0,
                    0.0,
                    t,
                    attack_idx,
                    &mut cleaver_stacks,
                    terminus_dark_stacks,
                    voltaic_lethality_end,
                    &mut target_hp,
                );
            }
            if has_gunblade && t >= gunblade_active_ready {
                gunblade_active_ready = t + 60.0;
                if DETAILED && t < 10.0 - 1e-9 {
                    active_casts_10s += 1;
                }
                let gb_dmg = gunblade_base + 0.30 * stats.ap;
                apply_damage(
                    0.0,
                    gb_dmg,
                    0.0,
                    t,
                    attack_idx,
                    &mut cleaver_stacks,
                    terminus_dark_stacks,
                    voltaic_lethality_end,
                    &mut target_hp,
                );
            }
        }

        // Check Titanic Hydra Active empower
        let titanic_empowered = if cfg.use_actives && has_titanic && t >= titanic_active_ready {
            titanic_active_ready = t + 10.0;
            if DETAILED && t < 10.0 - 1e-9 {
                active_casts_10s += 1;
            }
            true
        } else {
            false
        };

        // Trigger Yun Tal Flurry on attack if off CD
        if has_yuntal && t >= yuntal_cd_ready {
            yuntal_flurry_end = t + 6.0;
            yuntal_cd_ready = t + 30.0;
        } else if has_yuntal {
            // Attacks reduce Flurry CD by 1s (2s on Crit)
            yuntal_cd_ready = (yuntal_cd_ready - (1.0 + eff_crit)).max(t);
        }

        // Determine if Fiendhunter Opening Barrage applies to this attack
        let fiend_active = fiend_barrage_remaining > 0 && t < fiend_barrage_end;
        if fiend_active {
            fiend_barrage_remaining -= 1;
        }

        // Sundered Sky guaranteed crit on first attack / 8s CD
        let sundered_crit = has_sundered && t >= sundered_cd_ready;
        if sundered_crit {
            sundered_cd_ready = t + 8.0;
        }

        // Check Jhin 4th shot
        let is_jhin_4th =
            cfg.use_champ_kit && champ.kit == ChampionKit::JhinWhisper && jhin_ammo == 1;

        let effective_p_crit = if sundered_crit || is_jhin_4th {
            1.0
        } else {
            eff_crit
        };

        // Calculate Basic Attack Physical + Bonus Magic + Bonus True Damage
        let crit_mult = if cfg.use_champ_kit && champ.kit == ChampionKit::JhinWhisper {
            1.50 + stats.bonus_crit_dmg * 0.75
        } else {
            champ.base_crit_mult + stats.bonus_crit_dmg
        };

        let (mut aa_phys, mut aa_magic, mut aa_true) =
            if cfg.use_champ_kit && champ.kit == ChampionKit::AsheFrostShot {
                // Ashe Frost Shot: 1.0 + crit * (1.0 + bonus_crit_dmg); IE adds +30%
                let frost_mult = 1.0 + effective_p_crit * (1.0 + stats.bonus_crit_dmg);
                let q_mult = if t < ashe_q_end {
                    match lvl {
                        1..=5 => 1.05,
                        6..=8 => 1.15,
                        _ => 1.25,
                    }
                } else {
                    1.0
                };
                (total_ad * frost_mult * q_mult * hexoptics_mult, 0.0, 0.0)
            } else if fiend_active {
                // Fiendhunter: non-crits crit for 80% normal crit dmg; crits deal +15% bonus true dmg
                let phys_mult = (1.0 - effective_p_crit) * (0.80 * crit_mult)
                    + effective_p_crit * crit_mult;
                let true_mult = effective_p_crit * crit_mult * 0.15;
                (
                    total_ad * phys_mult * hexoptics_mult,
                    0.0,
                    total_ad * true_mult * hexoptics_mult,
                )
            } else {
                let avg_mult = 1.0 + effective_p_crit * (crit_mult - 1.0);
                (total_ad * avg_mult * hexoptics_mult, 0.0, 0.0)
            };

        // Graves shotgun pellet scaling
        if cfg.use_champ_kit && champ.kit == ChampionKit::GravesShotgun {
            // ~1.02x avg single-target multiplier (4 pellets = 102% on non-crit, 6 pellets on crit)
            aa_phys *= 1.05;
        }

        // Champion basic attack modifiers (Corki true dmg, Yunara crit magic, Caitlyn Headshot, Draven Axes, Xayah W)
        if cfg.use_champ_kit {
            match champ.kit {
                ChampionKit::CorkiTrueDamage => {
                    aa_true += 0.20 * aa_phys;
                }
                ChampionKit::YunaraVow => {
                    let vow_ratio = 0.10 + 0.10 * (stats.ap / 100.0);
                    let crit_portion = effective_p_crit * crit_mult * total_ad;
                    aa_magic += crit_portion * vow_ratio;
                }
                ChampionKit::CaitlynHeadshot if attack_idx % 6 == 0 => {
                    let base_hs = match lvl {
                        1..=6 => 0.60,
                        7..=12 => 0.90,
                        _ => 1.20,
                    };
                    let crit_hs = 1.4875 * effective_p_crit * (1.0 + stats.bonus_crit_dmg);
                    aa_phys += total_ad * (base_hs + crit_hs);
                }
                ChampionKit::DravenAxes => {
                    let q_flat = match lvl {
                        1..=5 => 45.0,
                        6..=8 => 55.0,
                        _ => 60.0,
                    };
                    let q_ratio = match lvl {
                        1..=5 => 0.85,
                        6..=8 => 1.05,
                        _ => 1.15,
                    };
                    aa_phys += q_flat + q_ratio * stats.bonus_ad;
                }
                ChampionKit::XayahDeadlyPlumage if t < 4.0 => {
                    aa_phys *= 1.20;
                }
                _ => {}
            }
        }

        // Jhin 4th shot execute
        if is_jhin_4th {
            let missing_hp = (cfg.target.max_hp - target_hp).max(0.0);
            let exec_pct = match lvl {
                1..=5 => 0.15,
                6..=10 => 0.20,
                _ => 0.25,
            };
            aa_phys += exec_pct * missing_hp;
        }

        // Multi-target Runaan's Hurricane bolts (40% Total AD physical) + Hydra Cleave splash (20% Total AD)
        if extra_targets > 0.0 {
            let bolts = extra_targets.min(2.0);
            if has_runaan {
                let bolt_mult = 1.0 + effective_p_crit * (crit_mult - 1.0);
                aa_phys += bolts * 0.40 * total_ad * bolt_mult;
            }
            if has_profane || has_ravenous || has_stride {
                aa_phys += extra_targets * 0.20 * total_ad;
            }
            if has_titanic {
                aa_phys += extra_targets * 0.015 * stats.max_hp;
            }
        }

        // Spellblade proc (Unique Passive: highest damage Spellblade wins)
        let mut dusk_double_onhit = false;
        if spellblade_primed && t >= spellblade_cd_ready {
            spellblade_primed = false;
            spellblade_cd_ready = t + 1.5;
            if DETAILED && t < 10.0 - 1e-9 {
                spellblade_procs_10s += 1;
            }
            let er_dmg = if has_er {
                1.25 * stats.base_ad + 50.0 * eff_crit
            } else {
                0.0
            };
            let tri_dmg = if has_triforce {
                2.0 * stats.base_ad
            } else {
                0.0
            };
            let lich_dmg = if has_lich {
                0.75 * stats.base_ad + 0.40 * stats.ap
            } else {
                0.0
            };
            let dusk_dmg = if has_dusk {
                0.75 * stats.base_ad + 0.10 * stats.ap
            } else {
                0.0
            };

            // Pick strongest Spellblade proc
            if tri_dmg >= er_dmg && tri_dmg >= lich_dmg && tri_dmg >= dusk_dmg {
                aa_phys += tri_dmg;
                if cfg.use_champ_kit && champ.kit == ChampionKit::CorkiTrueDamage {
                    aa_true += 0.20 * tri_dmg;
                }
            } else if er_dmg >= lich_dmg && er_dmg >= dusk_dmg {
                aa_phys += er_dmg;
                if cfg.use_champ_kit && champ.kit == ChampionKit::CorkiTrueDamage {
                    aa_true += 0.20 * er_dmg;
                }
            } else if lich_dmg >= dusk_dmg {
                aa_magic += lich_dmg;
            } else {
                aa_magic += dusk_dmg;
            }
            if has_dusk {
                dusk_double_onhit = true;
            }
        }

        // Energized proc check
        if has_energized_item {
            if energized_stacks >= 100.0 {
                energized_stacks = 0.0;
                if DETAILED && t < 10.0 - 1e-9 {
                    energized_procs_10s += 1;
                }
                if has_rfc {
                    aa_magic += 40.0;
                }
                if has_stormrazor {
                    aa_magic += 100.0;
                }
                if has_shiv {
                    aa_magic += 60.0 * (1.0 + extra_targets.min(2.0));
                }
                if has_voltaic {
                    aa_phys += 0.06 * target_hp;
                    voltaic_lethality_end = t + 4.0;
                }
            }
            let gain: f64 = if has_shiv { 15.0 } else { 6.0 };
            energized_stacks = (energized_stacks + gain).min(100.0);
        }

        // Eclipse 2-hit proc (5% target max HP physical, 6s CD)
        if has_eclipse && t >= eclipse_cd_ready {
            eclipse_hits_in_window += 1;
            if eclipse_hits_in_window >= 2 {
                eclipse_hits_in_window = 0;
                eclipse_cd_ready = t + 6.0;
                aa_phys += 0.05 * cfg.target.max_hp;
            }
        }

        // On-hit trigger count: 1 base + Phantom Hit (Rageblade every 3rd AA at 4 stacks) + Dusk & Dawn
        let mut on_hit_triggers = 1_u8;
        if has_rageblade {
            if rageblade_stacks >= 4 {
                rageblade_phantom_counter += 1;
                if rageblade_phantom_counter >= 3 {
                    rageblade_phantom_counter = 0;
                    on_hit_triggers += 1;
                }
            } else {
                rageblade_stacks += 1;
            }
        }
        if dusk_double_onhit {
            on_hit_triggers += 1;
        }
        // Akshan double shot & Lucian Lightslinger fire a 2nd shot (50-60% AD + 1x on-hits!)
        let extra_shot_ratio = if cfg.use_champ_kit {
            match champ.kit {
                ChampionKit::AkshanDoubleShot => 0.50,
                ChampionKit::LucianLightslinger if lucian_passive_primed => {
                    lucian_passive_primed = false;
                    match lvl {
                        1..=6 => 0.50,
                        7..=12 => 0.55,
                        _ => 0.60,
                    }
                }
                _ => 0.0,
            }
        } else {
            0.0
        };
        if extra_shot_ratio > 0.0 {
            let second_shot_mult = 1.0 + eff_crit * (crit_mult - 1.0);
            aa_phys += total_ad * extra_shot_ratio * second_shot_mult * hexoptics_mult;
            on_hit_triggers += 1;
        }

        // Lethal Tempo On-Attack: 1 trigger for primary AA (+1 for Akshan/Lucian 2nd shot)
        if has_lethal_tempo {
            let lt_shots = if extra_shot_ratio > 0.0 { 2 } else { 1 };
            for _ in 0..lt_shots {
                if lt_stacks >= 6 {
                    let lt_dmg = lt_base_dmg * (1.0 + dyn_as_pct / 100.0);
                    if lt_adaptive_is_magic {
                        aa_magic += lt_dmg;
                    } else {
                        aa_phys += lt_dmg;
                    }
                    if DETAILED && t < 10.0 - 1e-9 {
                        lethal_tempo_procs_10s += 1;
                        lethal_tempo_raw_10s += lt_dmg;
                    }
                } else {
                    lt_stacks += 1;
                }
            }
        }

        // Runaan's Hurricane bolts also apply On-Hit effects to extra targets
        let bolt_on_hit_mult = if has_runaan && extra_targets > 0.0 {
            1.0 + extra_targets.min(2.0)
        } else {
            1.0
        };

        // Evaluate On-Hit effects
        let mut onhit_phys = 0.0_f64;
        let mut onhit_magic = 0.0_f64;
        let mut onhit_true = 0.0_f64;

        // First apply Titanic active if primed (once per attack)
        if titanic_empowered {
            onhit_phys += 0.02 * stats.max_hp;
        }

        for _ in 0..on_hit_triggers {
            if has_botrk {
                onhit_phys += 0.06 * target_hp * bolt_on_hit_mult;
                botrk_3hit_stacks += 1;
                if botrk_3hit_stacks >= 3 {
                    botrk_3hit_stacks = 0;
                    if t >= botrk_3hit_cd_ready {
                        botrk_3hit_cd_ready = t + 15.0;
                        onhit_magic += botrk_siphon;
                    }
                }
            }
            if has_kraken {
                kraken_stacks += 1;
                if kraken_stacks >= 3 {
                    kraken_stacks = 0;
                    if DETAILED && t < 10.0 - 1e-9 {
                        kraken_procs_10s += 1;
                    }
                    let missing_frac =
                        ((cfg.target.max_hp - target_hp) / cfg.target.max_hp).clamp(0.0, 1.0);
                    let amp = 1.0 + 0.75 * missing_frac;
                    onhit_phys += kraken_base * amp * bolt_on_hit_mult;
                }
            }
            if has_rageblade {
                onhit_magic += 30.0 * bolt_on_hit_mult;
            }
            if has_terminus {
                onhit_magic +=
                    (30.0 + 0.10 * stats.bonus_ad + 0.10 * stats.ap) * bolt_on_hit_mult;
            }
            if has_wits {
                onhit_magic += 45.0 * bolt_on_hit_mult;
            }
            if has_nashors {
                onhit_magic += (15.0 + 0.15 * stats.ap) * bolt_on_hit_mult;
            }
            if has_muramana {
                onhit_phys += 0.012 * stats.max_mp * bolt_on_hit_mult;
            }
            if has_titanic {
                onhit_phys += 0.005 * stats.max_hp * bolt_on_hit_mult;
            }
            if has_hull {
                hull_stacks += 1;
                if hull_stacks >= 5 {
                    hull_stacks = 0;
                    onhit_phys += (1.20 * stats.base_ad + 0.05 * stats.max_hp) * 0.70;
                }
            }

            // Champion On-Hit kits
            if cfg.use_champ_kit {
                match champ.kit {
                    ChampionKit::VayneSilverBolts => {
                        vayne_w_stacks += 1;
                        if vayne_w_stacks >= 3 {
                            vayne_w_stacks = 0;
                            let w_pct = match lvl {
                                1..=5 => 0.06,
                                6..=9 => 0.08,
                                _ => 0.10,
                            };
                            onhit_true += w_pct * cfg.target.max_hp;
                        }
                    }
                    ChampionKit::KogMawBioArcane if t < 8.0 => {
                        let w_pct = match lvl {
                            1..=4 => 0.0375,
                            5..=8 => 0.0525,
                            _ => 0.06,
                        } + 0.01 * (stats.ap / 100.0);
                        onhit_magic += w_pct * cfg.target.max_hp * bolt_on_hit_mult;
                    }
                    ChampionKit::KaisaPlasma => {
                        let base_plasma = 5.0 + (18.0 * ((lvl - 1) as f64 / 17.0));
                        onhit_magic +=
                            (base_plasma + 2.5 + 0.15 * stats.ap) * bolt_on_hit_mult;
                        kaisa_stacks += 1;
                        if kaisa_stacks >= 5 {
                            kaisa_stacks = 0;
                            let missing_hp = (cfg.target.max_hp - target_hp).max(0.0);
                            let exec_pct = 0.15 + 0.06 * (stats.ap / 100.0);
                            onhit_magic += exec_pct * missing_hp;
                        }
                    }
                    ChampionKit::VarusBlight => {
                        let w_base = match lvl {
                            1..=5 => 12.0,
                            6..=9 => 24.0,
                            _ => 30.0,
                        };
                        onhit_magic += (w_base + 0.35 * stats.ap) * bolt_on_hit_mult;
                    }
                    ChampionKit::TeemoToxicShot => {
                        let e_base = match lvl {
                            1..=5 => 23.0,
                            6..=9 => 41.0,
                            _ => 50.0,
                        };
                        onhit_magic += (e_base + 0.30 * stats.ap) * bolt_on_hit_mult;
                    }
                    ChampionKit::SennaAbsolution => {
                        onhit_phys += 0.20 * total_ad;
                    }
                    ChampionKit::YunaraVow if t < 6.0 => {
                        let q_base = match lvl {
                            1..=5 => 25.0,
                            6..=8 => 45.0,
                            _ => 55.0,
                        };
                        onhit_magic += (q_base + 0.20 * stats.ap) * bolt_on_hit_mult;
                    }
                    ChampionKit::AkshanDoubleShot => {
                        akshan_3hit += 1;
                        if akshan_3hit >= 3 {
                            akshan_3hit = 0;
                            onhit_magic += 10.0 + 9.1 * ((lvl - 1) as f64);
                        }
                    }
                    ChampionKit::TwistedFateDeck => {
                        tf_deck_stacks += 1;
                        if tf_deck_stacks >= 4 {
                            tf_deck_stacks = 0;
                            let e_base = match lvl {
                                1..=5 => 90.0,
                                6..=9 => 140.0,
                                _ => 165.0,
                            };
                            onhit_magic += e_base + 0.75 * stats.bonus_ad + 0.40 * stats.ap;
                        }
                    }
                    _ => {}
                }
            }
        }

        // Terminus Light/Dark alternation (even attacks = Dark -> +10% pen up to 3 stacks)
        if has_terminus {
            terminus_hits += 1;
            if terminus_hits % 2 == 0 && terminus_dark_stacks < 3 {
                terminus_dark_stacks += 1;
            }
        }

        // Apply all damage from this attack
        apply_damage(
            aa_phys + onhit_phys,
            aa_magic + onhit_magic,
            aa_true + onhit_true,
            t,
            attack_idx,
            &mut cleaver_stacks,
            terminus_dark_stacks,
            voltaic_lethality_end,
            &mut target_hp,
        );

        // Post-attack updates: Yun Tal stacking, Ashe Q stacks, Jinx Pow-Pow, Navori CD refund
        if has_yuntal && !cfg.yuntal_stacked {
            yuntal_crit_bonus = (yuntal_crit_bonus + 0.002).min(0.25);
        }
        if has_navori && effective_ability_cd.is_some() && next_ability_ready > t {
            let rem = next_ability_ready - t;
            next_ability_ready = t + rem * 0.85;
        }
        if cfg.use_champ_kit {
            match champ.kit {
                ChampionKit::AsheFrostShot => {
                    if t >= ashe_q_end {
                        ashe_q_stacks += 1;
                        if ashe_q_stacks >= 4 {
                            ashe_q_stacks = 0;
                            ashe_q_end = t + 6.0;
                        }
                    }
                }
                ChampionKit::JinxPowPow if jinx_pow_stacks < 3 => {
                    jinx_pow_stacks += 1;
                }
                _ => {}
            }
        }

        // Advance simulation clock to next attack
        let mut dt = 1.0 / current_as;

        // Reload times for Jhin (after 4th shot) and Graves (after 2nd shell)
        if cfg.use_champ_kit {
            if champ.kit == ChampionKit::JhinWhisper {
                jhin_ammo -= 1;
                if jhin_ammo == 0 {
                    jhin_ammo = 4;
                    dt += 2.5;
                }
            } else if champ.kit == ChampionKit::GravesShotgun {
                graves_ammo -= 1;
                if graves_ammo == 0 {
                    graves_ammo = 2;
                    let reload = (2.0 - 0.30 * (dyn_as_pct / 100.0)).max(1.15);
                    dt += reload;
                }
            }
        }

        if has_energized_item {
            energized_stacks = (energized_stacks + cfg.kiting_energized_per_sec * dt).min(100.0);
        }

        t += dt;
    }

    DetailedSimReport {
        metrics: BuildMetrics {
            dps_10s: dmg_10s / 10.0,
            dmg_10s,
            dmg_10_attacks,
            attacks_in_10s,
            time_for_10_attacks,
            total_gold: stats.gold,
        },
        physical_10s,
        magic_10s,
        true_10s,
        total_ad: stats.base_ad + stats.bonus_ad,
        total_ap: stats.ap,
        effective_crit: stats.crit_chance,
        initial_as,
        peak_as,
        lethality: stats.lethality,
        max_armor_pen_pct: 1.0 - (1.0 - stats.armor_pen_pct) * (1.0 - (terminus_dark_stacks as f64) * 0.10),
        ability_haste: stats.ability_haste,
        kills_10s,
        collector_executes,
        spellblade_procs_10s,
        energized_procs_10s,
        kraken_procs_10s,
        active_casts_10s,
        lethal_tempo_procs_10s,
        lethal_tempo_raw_10s,
    }
}
