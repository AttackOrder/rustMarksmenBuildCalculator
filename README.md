# rustMarksmenBuildCalculator

A fast, zero-dependency Rust CLI and discrete-event combat simulator that exhaustively searches optimal **3-item** and **6/7-item** League of Legends marksman builds (Patch 16.24.1), modeling champion kits, item passives/actives, runes, exclusivity rules, and purchase order.

Evaluates **22M+ valid 7-item builds in ~2.6 seconds** using multithreaded `std::thread` bitmask search (LTO release build).

## Highlights

- **33 Modeled Marksmen**: Includes champion-specific kits and mechanics (Jhin 4-shot reload & AS/Crit-to-AD conversion, Zeri 1.50 AS cap & excess-AS conversion, Vayne Silver Bolts + Rageblade Phantom Hit, Ashe Frost Shot, Caitlyn Headshots, Kai'Sa Plasma, Lucian Lightslinger, Senna Absolution Mist, Twitch/Draven/Kog'Maw/Varus/Yunara, etc.).
- **49 Modeled Items (44 Legendaries + 5 Boots)**: Enforces shop exclusivity groups (Last Whisper, Lifeline, Hydra, Spellblade, Boots) and models item passives, actives, Energized/Spellblade cooldowns, armor shred/penetration, and on-hit effects.
- **Discrete-Event Combat Simulator**: Computes **10-second DPS**, **10-second total damage**, and **10-attack burst damage** in either **Teamfight** mode (target HP drains and resets on kill/execute) or **Practice Tool Dummy** mode (fixed HP%).
- **Season 16 Bot-Lane 7th Boot Slot**: Supports `bot-lane` (6 Legendaries + Boots as 7th item), `5-plus-boots`, and `no-boots` layouts, plus Tier-2 vs. Tier-3 boots (`Gunmetal Greaves` / `Berserker's Greaves`).
- **Global Build-Order Optimizer**: Computes optimal item purchase order balancing **Gold Efficiency** vs. **Slot Efficiency** (`--order-balance 0.0..1.0`).
- **Rune Comparison**: Compares **No Runes** against **Lethal Tempo + Legend: Alacrity + Attack Speed Shard** side-by-side by default.
- **Zero External Dependencies**: Pure Rust standard library (`edition = "2021"`).

## Quick Start

Requires [Rust](https://www.rust-lang.org/tools/install) (2021 edition or newer). Always use `--release` for exhaustive 6/7-item searches.

```bash
# Build release binary
cargo build --release

# Optimize builds for a single champion (default target: Bruiser, Teamfight mode)
cargo run --release -- Jinx

# Optimize for Kai'Sa against a Tank, Lethal Tempo only, top 3 builds
cargo run --release -- "Kai'Sa" --target tank --runes lt --top 3

# Run across all 33 marksmen
cargo run --release -- --all

# Inspect supported champions and modeled items
cargo run --release -- --list-champions
cargo run --release -- --list-items
```

## Example Output

```text
$ cargo run --release -- Jinx --top 3 --runes lt

================================================================================
Champion: Jinx (Jinx) | Range: 525
Kit Model: Pow-Pow ramping Attack Speed (up to +130% AS at 3 stacks) (Ult ON)
Target: Bruiser (2800 HP / 900 Bonus HP / 115 Armor / 65 MR) | Mode: Teamfight | Actives: true | Ability CD: Some(4.0)
================================================================================

=== Best 3-Item Core Build (Lvl 13, evaluated 12600 valid builds in 2.0 ms) ===
  #1  Infinity Edge + Yun Tal Wildarrows + Lord Dominik's Regards                    |  9800g
      DPS (10s):    750.2   |   Dmg Total (10s):    7502.0 (22 AAs)   |   Dmg Total (10 AAs):    3274.3 (4.64s)

  [Recommended Build Order (Balance: 50% Gold Eff / 50% Slot Eff)]
    1. Yun Tal Wildarrows        [Leg#1 ] 3000g (Total  3000g, Lvl  8) | DPS  154.3 | 10s    1543 | 10AA     812
    2. Lord Dominik's Regards    [Leg#2 ] 3300g (Total  6300g, Lvl 11) | DPS  390.2 | 10s    3902 | 10AA    1745
    3. Infinity Edge             [Leg#3 ] 3500g (Total  9800g, Lvl 13) | DPS  750.2 | 10s    7502 | 10AA    3274

=== Best 6-Item Bot-Lane Build (6 Legendaries + Boots as 7th Item) (Lvl 18, evaluated 22368192 valid builds in 2629.3 ms) ===
  #1  Infinity Edge + Yun Tal Wildarrows + Lord Dominik's Regards + Hexoptics C44 + Kraken Slayer + Voltaic Cyclosword + Gunmetal Greaves | 19700g
      DPS (10s):   2489.4   |   Dmg Total (10s):   24893.7 (28 AAs)   |   Dmg Total (10 AAs):    8523.7 (3.55s)
```

## CLI Options

| Flag | Description |
| --- | --- |
| `-c, --champion <NAME>` | Marksman name or alias (e.g. `Jinx`, `Kai'Sa`, `mf`, `tf`, `Yunara`) |
| `--all` | Compute best 3-item & 7-item builds for all 33 marksmen |
| `--list-champions` / `--list-items` | Print modeled champions or items with stats |
| `-l, --level <1..18>` | Override champion level (`--level3` default `13`, `--level6` default `18`) |
| `-t, --target <PRESET>` | `squishy` \| `bruiser` (default) \| `tank` |
| `--hp`, `--bonus-hp`, `--armor`, `--mr` | Custom target profile stats |
| `--mode <MODE>` | `teamfight` (default) \| `dummy` (`--dummy-hp-pct`, default `60`) |
| `--rank-by <METRIC>` | `dps` (default) \| `10s` \| `10aa` \| `gold` |
| `--boots-slot <MODE>` | `bot-lane` (default, 6+1) \| `5-plus-boots` \| `no-boots` |
| `--standard-boots` | Use Tier-2 Berserker's Greaves instead of Gunmetal Greaves |
| `--boots-in-3` | Include Boots as a 4th (boot-slot) item in the 3-item search |
| `--order-balance <0..1>` | Build order weighting: `0.0` Gold Eff, `0.5` Balanced (default), `1.0` Slot Eff |
| `--runes <MODE>` | `both` (default) \| `lt` \| `none` |
| `--top <N>` | Number of top builds to display per category (default `5`) |
| `--no-ult` / `--no-actives` / `--pure-aa` | Toggle ultimate at `t=0`, item actives, or champion kit modeling |
| `--ability-cd <SEC\|none>` | Base ability cadence for Spellblade/Lucian/Muramana (default `4.0`) |
| `--targets <N>` | Enemy targets in range for Runaan's/Hydra AoE (default `1`) |
| `--unstacked-yuntal` | Simulate Yun Tal Wildarrows starting at 0% crit |
| `--senna-mist <N>` | Override Senna Absolution Mist stacks |

## Project Structure

```text
src/
├── main.rs        # CLI argument parsing, output formatting, and --all runner
├── lib.rs         # Library crate root
├── champions.rs   # 33 marksmen base stats, growth curves, and kit definitions
├── items.rs       # 49 items, bitmask IDs, gold costs, and exclusivity groups
├── simulator.rs   # Discrete-event combat simulator (10s DPS & 10-AA burst)
└── optimizer.rs   # Parallel bitmask combination search & build-order optimizer
tests/
└── sim_tests.rs   # Integration tests covering mechanics, exclusivity, runes, and ordering
```

## Testing

```bash
cargo test
```
