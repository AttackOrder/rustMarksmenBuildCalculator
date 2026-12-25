//! Exhaustive parallel build optimizer over valid item combinations
//! (including the Season 16 Bottom Lane 7th Boot Slot) and global
//! build-order optimization balancing Gold Efficiency and Slot Efficiency.

use std::cmp::Ordering;
use std::thread;

use crate::champions::Champion;
use crate::items::{item, ItemId, ITEMS, NUM_LEGENDARIES};
use crate::simulator::{
    simulate_build, simulate_build_detailed, BuildMetrics, DetailedSimReport, SimConfig,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RankBy {
    Dps10s,
    Dmg10Attacks,
    GoldEfficiency,
}

#[derive(Debug, Clone)]
pub struct ScoredBuild {
    pub mask: u64,
    pub metrics: BuildMetrics,
}

#[derive(Debug, Clone)]
pub struct SearchResult {
    pub evaluated_builds: usize,
    pub top_ranked: Vec<ScoredBuild>,
    pub best_10s_dps: Option<ScoredBuild>,
    pub best_10_attacks: Option<ScoredBuild>,
}

#[derive(Debug, Clone)]
pub struct BuildOrderStep {
    pub step: usize,
    pub item_id: ItemId,
    pub item_name: &'static str,
    pub is_boots: bool,
    pub item_gold: u32,
    pub cumulative_gold: u32,
    pub level: u8,
    pub metrics: BuildMetrics,
    pub delta_power: f64,
    /// Marginal power gained per 1,000 gold spent on this purchase.
    pub gold_efficiency: f64,
    /// Power per occupied Legendary slot (with Boots in the 7th Boot Slot once quest unlocks).
    pub slot_efficiency: f64,
    pub legendary_slots_used: usize,
}

#[derive(Debug, Clone)]
pub struct BuildOrderPlan {
    pub steps: Vec<BuildOrderStep>,
    pub auc_gold: f64,
    pub auc_slot: f64,
    pub balance_weight: f64,
}

impl ScoredBuild {
    pub fn item_names(&self) -> Vec<&'static str> {
        let mut names = Vec::new();
        let mut m = self.mask;
        while m != 0 {
            let idx = m.trailing_zeros() as usize;
            m &= m - 1;
            names.push(ITEMS[idx].name);
        }
        names
    }

    pub fn detailed(&self, champ: &Champion, cfg: &SimConfig) -> DetailedSimReport {
        simulate_build_detailed(champ, self.mask, cfg)
    }
}

#[inline]
pub fn metric_value(m: &BuildMetrics, rank_by: RankBy) -> f64 {
    match rank_by {
        RankBy::Dps10s | RankBy::GoldEfficiency => m.dps_10s,
        RankBy::Dmg10Attacks => m.dmg_10_attacks,
    }
}

#[inline]
fn score_of(m: &BuildMetrics, rank_by: RankBy) -> f64 {
    match rank_by {
        RankBy::Dps10s => m.dps_10s,
        RankBy::Dmg10Attacks => m.dmg_10_attacks,
        RankBy::GoldEfficiency => {
            if m.total_gold > 0 {
                m.dmg_10s / (m.total_gold as f64 / 1000.0)
            } else {
                0.0
            }
        }
    }
}

fn push_top_k(heap: &mut Vec<ScoredBuild>, cand: ScoredBuild, k: usize, rank_by: RankBy) {
    let cand_score = score_of(&cand.metrics, rank_by);
    if heap.len() < k {
        heap.push(cand);
        if heap.len() == k {
            heap.sort_by(|a, b| {
                score_of(&b.metrics, rank_by)
                    .partial_cmp(&score_of(&a.metrics, rank_by))
                    .unwrap_or(Ordering::Equal)
            });
        }
        return;
    }
    if let Some(last) = heap.last() {
        if cand_score > score_of(&last.metrics, rank_by) {
            heap.pop();
            heap.push(cand);
            heap.sort_by(|a, b| {
                score_of(&b.metrics, rank_by)
                    .partial_cmp(&score_of(&a.metrics, rank_by))
                    .unwrap_or(Ordering::Equal)
            });
        }
    }
}

/// Generate all valid `k`-item combinations from `[0..NUM_LEGENDARIES]` respecting exclusivity groups.
pub fn collect_legendary_masks(k_legendaries: usize) -> Vec<u64> {
    let mut masks = Vec::new();
    let mut chosen = [0usize; 6];

    fn dfs(
        start: usize,
        depth: usize,
        target: usize,
        used_excl: u8,
        cur_mask: u64,
        chosen: &mut [usize; 6],
        out: &mut Vec<u64>,
    ) {
        if depth == target {
            out.push(cur_mask);
            return;
        }
        let max_i = NUM_LEGENDARIES - (target - depth);
        for i in start..=max_i {
            let it = &ITEMS[i];
            if it.excl_group != 0 && (used_excl & it.excl_group) != 0 {
                continue;
            }
            chosen[depth] = i;
            dfs(
                i + 1,
                depth + 1,
                target,
                used_excl | it.excl_group,
                cur_mask | it.id.bit(),
                chosen,
                out,
            );
        }
    }

    dfs(0, 0, k_legendaries, 0, 0, &mut chosen, &mut masks);
    masks
}

/// Exhaustively evaluate all valid legendary combinations (optionally paired with a set of
/// candidate boots for the 7th Boot Slot) in parallel across CPU threads.
pub fn find_best_builds(
    champ: &Champion,
    cfg: &SimConfig,
    k_legendaries: usize,
    boots_pool: &[ItemId],
    top_k: usize,
    rank_by: RankBy,
) -> SearchResult {
    let leg_masks = collect_legendary_masks(k_legendaries);
    find_best_builds_from_masks(champ, cfg, &leg_masks, boots_pool, top_k, rank_by)
}

/// Same as `find_best_builds`, reusing a precomputed slice of legendary masks.
pub fn find_best_builds_from_masks(
    champ: &Champion,
    cfg: &SimConfig,
    leg_masks: &[u64],
    boots_pool: &[ItemId],
    top_k: usize,
    rank_by: RankBy,
) -> SearchResult {
    let boot_bits: Vec<u64> = if boots_pool.is_empty() {
        vec![0u64]
    } else {
        boots_pool.iter().map(|b| b.bit()).collect()
    };

    let total = leg_masks.len() * boot_bits.len();
    let threads = thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .min(leg_masks.len().max(1));

    let chunk_size = (leg_masks.len() + threads - 1) / threads;

    let partials: Vec<(Vec<ScoredBuild>, Option<ScoredBuild>, Option<ScoredBuild>)> =
        thread::scope(|s| {
            let mut handles = Vec::with_capacity(threads);
            for chunk in leg_masks.chunks(chunk_size.max(1)) {
                let boot_bits_ref = &boot_bits;
                handles.push(s.spawn(move || {
                    let mut top = Vec::with_capacity(top_k + 1);
                    let mut best_dps: Option<ScoredBuild> = None;
                    let mut best_10aa: Option<ScoredBuild> = None;

                    for &base_mask in chunk {
                        for &b_bit in boot_bits_ref {
                            let mask = base_mask | b_bit;
                            let metrics = simulate_build(champ, mask, cfg);
                            let cand = ScoredBuild { mask, metrics };

                            if best_dps
                                .as_ref()
                                .map_or(true, |b| cand.metrics.dps_10s > b.metrics.dps_10s)
                            {
                                best_dps = Some(cand.clone());
                            }
                            if best_10aa.as_ref().map_or(true, |b| {
                                cand.metrics.dmg_10_attacks > b.metrics.dmg_10_attacks
                            }) {
                                best_10aa = Some(cand.clone());
                            }
                            if top_k > 0 {
                                push_top_k(&mut top, cand, top_k, rank_by);
                            }
                        }
                    }

                    (top, best_dps, best_10aa)
                }));
            }

            handles
                .into_iter()
                .map(|h| h.join().expect("optimizer worker panicked"))
                .collect()
        });

    let mut merged_top = Vec::with_capacity(top_k * threads);
    let mut best_10s_dps: Option<ScoredBuild> = None;
    let mut best_10_attacks: Option<ScoredBuild> = None;

    for (top, dps, aa) in partials {
        merged_top.extend(top);
        if let Some(d) = dps {
            if best_10s_dps
                .as_ref()
                .map_or(true, |b| d.metrics.dps_10s > b.metrics.dps_10s)
            {
                best_10s_dps = Some(d);
            }
        }
        if let Some(a) = aa {
            if best_10_attacks
                .as_ref()
                .map_or(true, |b| a.metrics.dmg_10_attacks > b.metrics.dmg_10_attacks)
            {
                best_10_attacks = Some(a);
            }
        }
    }

    merged_top.sort_by(|a, b| {
        score_of(&b.metrics, rank_by)
            .partial_cmp(&score_of(&a.metrics, rank_by))
            .unwrap_or(Ordering::Equal)
    });
    merged_top.truncate(top_k);

    SearchResult {
        evaluated_builds: total,
        top_ranked: merged_top,
        best_10s_dps,
        best_10_attacks,
    }
}

/// Realistic champion level curve across `n` item completions ending at `final_level`.
fn stage_levels(n: usize, final_level: u8) -> Vec<u8> {
    if n <= 1 {
        return vec![final_level];
    }
    let start = if n <= 3 {
        final_level.min(8)
    } else {
        final_level.min(7)
    };
    (0..n)
        .map(|k| {
            let frac = (k as f64) / ((n - 1) as f64);
            (start as f64 + (final_level as f64 - start as f64) * frac).round() as u8
        })
        .collect()
}

/// Determine the globally optimal build order for a fixed item set `mask` by
/// evaluating all `N!` permutations (`N <= 7`, `<= 5,040`) and balancing:
/// - **Gold Efficiency** (trapezoidal Power-vs-Gold AUC across `0..total_gold`)
/// - **Slot Efficiency** (Power-vs-Slot sum across all item completions)
/// `balance` in `0.0..=1.0`: `0.0` = pure Gold Efficiency, `0.5` = 50/50 balanced, `1.0` = pure Slot Efficiency.
pub fn optimize_build_order(
    champ: &Champion,
    cfg: &SimConfig,
    mask: u64,
    rank_by: RankBy,
    balance: f64,
) -> BuildOrderPlan {
    let mut item_ids = Vec::new();
    let mut m = mask;
    while m != 0 {
        let idx = m.trailing_zeros() as usize;
        m &= m - 1;
        item_ids.push(ITEMS[idx].id);
    }

    let n = item_ids.len();
    assert!(n <= 8, "build order supports up to 8 items");
    if n == 0 {
        return BuildOrderPlan {
            steps: Vec::new(),
            auc_gold: 0.0,
            auc_slot: 0.0,
            balance_weight: balance,
        };
    }

    let levels = stage_levels(n, cfg.level);
    let sub_count = 1usize << n;

    // Precompute BuildMetrics for every (stage_index, subset_mask) pair (`<= 7 * 128 = 896` sims).
    let mut table = vec![vec![BuildMetrics::default(); sub_count]; n];
    for (stage_idx, &lvl) in levels.iter().enumerate() {
        let mut stage_cfg = *cfg;
        stage_cfg.level = lvl;
        for sub in 0..sub_count {
            let mut full_mask = 0u64;
            for (bit_i, &id) in item_ids.iter().enumerate() {
                if (sub & (1 << bit_i)) != 0 {
                    full_mask |= id.bit();
                }
            }
            table[stage_idx][sub] = simulate_build(champ, full_mask, &stage_cfg);
        }
    }

    // Generate all N! permutations and record (perm, auc_gold, auc_slot).
    let mut perms: Vec<(Vec<usize>, f64, f64)> = Vec::new();
    let mut current = Vec::with_capacity(n);
    let mut used = vec![false; n];

    fn gen_perms(
        depth: usize,
        n: usize,
        cur_sub: usize,
        used: &mut [bool],
        current: &mut Vec<usize>,
        item_ids: &[ItemId],
        table: &[Vec<BuildMetrics>],
        rank_by: RankBy,
        leg_slots: usize,
        auc_gold: f64,
        auc_slot: f64,
        out: &mut Vec<(Vec<usize>, f64, f64)>,
    ) {
        if depth == n {
            out.push((current.clone(), auc_gold, auc_slot));
            return;
        }
        for i in 0..n {
            if used[i] {
                continue;
            }
            let next_sub = cur_sub | (1 << i);
            let p_prev = metric_value(&table[depth][cur_sub], rank_by);
            let p_next = metric_value(&table[depth][next_sub], rank_by);
            let it = item(item_ids[i]);
            let gold = it.gold as f64;
            let step_gold_auc = gold * 0.5 * (p_prev + p_next);
            let next_leg_slots = if it.is_boots { leg_slots } else { leg_slots + 1 };
            let eff_slots = next_leg_slots.max(1) as f64;

            used[i] = true;
            current.push(i);
            gen_perms(
                depth + 1,
                n,
                next_sub,
                used,
                current,
                item_ids,
                table,
                rank_by,
                next_leg_slots,
                auc_gold + step_gold_auc,
                auc_slot + (p_next / eff_slots),
                out,
            );
            current.pop();
            used[i] = false;
        }
    }

    gen_perms(
        0,
        n,
        0,
        &mut used,
        &mut current,
        &item_ids,
        &table,
        rank_by,
        0,
        0.0,
        0.0,
        &mut perms,
    );

    let (min_g, max_g) = perms.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(mn, mx), p| {
        (mn.min(p.1), mx.max(p.1))
    });
    let (min_s, max_s) = perms.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(mn, mx), p| {
        (mn.min(p.2), mx.max(p.2))
    });

    let span_g = (max_g - min_g).max(1e-9);
    let span_s = (max_s - min_s).max(1e-9);
    let bal = balance.clamp(0.0, 1.0);

    let best = perms
        .iter()
        .max_by(|a, b| {
            let sa = (1.0 - bal) * ((a.1 - min_g) / span_g) + bal * ((a.2 - min_s) / span_s);
            let sb = (1.0 - bal) * ((b.1 - min_g) / span_g) + bal * ((b.2 - min_s) / span_s);
            sa.partial_cmp(&sb).unwrap_or(Ordering::Equal)
        })
        .expect("at least one permutation");

    // Reconstruct detailed step-by-step trajectory for the winning order.
    let mut steps = Vec::with_capacity(n);
    let mut cur_sub = 0usize;
    let mut cum_gold = 0u32;
    let mut leg_slots = 0usize;

    for (step_idx, &item_pos) in best.0.iter().enumerate() {
        let it = item(item_ids[item_pos]);
        let next_sub = cur_sub | (1 << item_pos);
        let prev_m = &table[step_idx][cur_sub];
        let next_m = &table[step_idx][next_sub];

        let p_prev = metric_value(prev_m, rank_by);
        let p_next = metric_value(next_m, rank_by);
        let delta_power = p_next - p_prev;
        let gold_efficiency = if it.gold > 0 {
            delta_power / (it.gold as f64 / 1000.0)
        } else {
            0.0
        };

        if !it.is_boots {
            leg_slots += 1;
        }
        // Bottom Lane Role Quest puts Boots in the dedicated 7th Boot Slot once quest unlocks
        // (by 1st+ Legendary). Before 1st Legendary, Boots temporarily occupy 1 slot.
        let effective_slots = leg_slots.max(1);
        let slot_efficiency = p_next / (effective_slots as f64);

        cum_gold += it.gold;
        steps.push(BuildOrderStep {
            step: step_idx + 1,
            item_id: it.id,
            item_name: it.name,
            is_boots: it.is_boots,
            item_gold: it.gold,
            cumulative_gold: cum_gold,
            level: levels[step_idx],
            metrics: *next_m,
            delta_power,
            gold_efficiency,
            slot_efficiency,
            legendary_slots_used: leg_slots,
        });

        cur_sub = next_sub;
    }

    BuildOrderPlan {
        steps,
        auc_gold: best.1,
        auc_slot: best.2,
        balance_weight: bal,
    }
}
