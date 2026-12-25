//! Marksman item catalog (Patch 16.24.1 Data Dragon / CommunityDragon values),
//! including flat stats, exclusivity groups, passives, and actives.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ItemId {
    InfinityEdge = 0,
    YunTalWildarrows = 1,
    TheCollector = 2,
    EssenceReaver = 3,
    NavoriFlickerblade = 4,
    PhantomDancer = 5,
    RunaansHurricane = 6,
    RapidFirecannon = 7,
    Stormrazor = 8,
    LordDominiksRegards = 9,
    MortalReminder = 10,
    ImmortalShieldbow = 11,
    FiendhunterBolts = 12,
    HexopticsC44 = 13,
    KrakenSlayer = 14,
    BladeOfTheRuinedKing = 15,
    GuinsoosRageblade = 16,
    Terminus = 17,
    WitsEnd = 18,
    StatikkShiv = 19,
    NashorsTooth = 20,
    DuskAndDawn = 21,
    Bloodthirster = 22,
    Muramana = 23,
    TrinityForce = 24,
    SeryldasGrudge = 25,
    BlackCleaver = 26,
    ExperimentalHexplate = 27,
    Hubris = 28,
    VoltaicCyclosword = 29,
    ProfaneHydra = 30,
    RavenousHydra = 31,
    Stridebreaker = 32,
    TitanicHydra = 33,
    Eclipse = 34,
    SunderedSky = 35,
    Hullbreaker = 36,
    HextechGunblade = 37,
    RabadonsDeathcap = 38,
    SpearOfShojin = 39,
    GuardianAngel = 40,
    MercurialScimitar = 41,
    YoumuusGhostblade = 42,
    LichBane = 43,
    // Boots (indices 44..48)
    BerserkersGreaves = 44,
    GunmetalGreaves = 45,
    IonianBoots = 46,
    SorcerersShoes = 47,
    Zephyr = 48,
}

impl ItemId {
    #[inline]
    pub const fn bit(self) -> u64 {
        1u64 << (self as u8)
    }
}

/// Exclusivity bitmask flags (an item build may contain at most one item from each non-zero group).
pub mod excl {
    pub const NONE: u8 = 0;
    pub const LAST_WHISPER: u8 = 1 << 0;
    pub const LIFELINE: u8 = 1 << 1;
    pub const HYDRA: u8 = 1 << 2;
    pub const BOOTS: u8 = 1 << 3;
}

#[derive(Debug, Clone, Copy)]
pub struct Item {
    pub id: ItemId,
    pub ddragon_id: u32,
    pub name: &'static str,
    pub short: &'static str,
    pub gold: u32,
    pub ad: f64,
    pub ap: f64,
    pub as_pct: f64,
    pub crit_chance: f64,
    pub crit_dmg: f64,
    pub lethality: f64,
    pub armor_pen_pct: f64,
    pub flat_magic_pen: f64,
    pub magic_pen_pct: f64,
    pub ability_haste: f64,
    pub ult_haste: f64,
    pub mana: f64,
    pub hp: f64,
    pub life_steal: f64,
    pub excl_group: u8,
    pub is_boots: bool,
    pub summary: &'static str,
}

impl Item {
    const fn base(id: ItemId, ddragon_id: u32, name: &'static str, short: &'static str, gold: u32) -> Self {
        Self {
            id,
            ddragon_id,
            name,
            short,
            gold,
            ad: 0.0,
            ap: 0.0,
            as_pct: 0.0,
            crit_chance: 0.0,
            crit_dmg: 0.0,
            lethality: 0.0,
            armor_pen_pct: 0.0,
            flat_magic_pen: 0.0,
            magic_pen_pct: 0.0,
            ability_haste: 0.0,
            ult_haste: 0.0,
            mana: 0.0,
            hp: 0.0,
            life_steal: 0.0,
            excl_group: excl::NONE,
            is_boots: false,
            summary: "",
        }
    }
}

pub static ITEMS: &[Item] = &[
    Item {
        ad: 75.0,
        crit_chance: 0.25,
        crit_dmg: 0.30,
        summary: "+30% Critical Strike Damage",
        ..Item::base(ItemId::InfinityEdge, 3031, "Infinity Edge", "IE", 3500)
    },
    Item {
        ad: 50.0,
        as_pct: 45.0,
        crit_chance: 0.25, // Stacked Practice Makes Lethal
        summary: "Practice Makes Lethal (stacks to 25% Crit); Flurry (+30% AS 6s, 30s CD -1s/hit -2s/crit)",
        ..Item::base(ItemId::YunTalWildarrows, 3032, "Yun Tal Wildarrows", "YunTal", 3000)
    },
    Item {
        ad: 50.0,
        lethality: 10.0,
        crit_chance: 0.25,
        summary: "Death: Executes champions below 5% HP",
        ..Item::base(ItemId::TheCollector, 6676, "The Collector", "Collector", 3000)
    },
    Item {
        ad: 50.0,
        ability_haste: 20.0,
        crit_chance: 0.25,
        summary: "Spellblade (1.5s CD): 125% BaseAD + 50*Crit physical on-hit",
        ..Item::base(ItemId::EssenceReaver, 3508, "Essence Reaver", "ER", 3050)
    },
    Item {
        as_pct: 40.0,
        crit_chance: 0.25,
        summary: "Transcendence: Attacks reduce basic ability CDs by 15% remaining",
        ..Item::base(ItemId::NavoriFlickerblade, 6675, "Navori Flickerblade", "Navori", 2650)
    },
    Item {
        as_pct: 65.0,
        crit_chance: 0.25,
        summary: "Spectral Waltz: Ghosted + 10% MS",
        ..Item::base(ItemId::PhantomDancer, 3046, "Phantom Dancer", "PD", 2650)
    },
    Item {
        as_pct: 40.0,
        crit_chance: 0.25,
        summary: "Wind's Fury: Fires 2 bolts (40% AD + on-hits) at nearby targets",
        ..Item::base(ItemId::RunaansHurricane, 3085, "Runaan's Hurricane", "Runaan", 2650)
    },
    Item {
        as_pct: 35.0,
        crit_chance: 0.25,
        summary: "Sharpshooter (Energized): +40 magic dmg + 35% range",
        ..Item::base(ItemId::RapidFirecannon, 3094, "Rapid Firecannon", "RFC", 2650)
    },
    Item {
        ad: 50.0,
        as_pct: 25.0,
        crit_chance: 0.25,
        summary: "Bolt (Energized): +100 magic dmg + 45% MS for 1.5s",
        ..Item::base(ItemId::Stormrazor, 3095, "Stormrazor", "Stormrazor", 3200)
    },
    Item {
        ad: 35.0,
        armor_pen_pct: 0.35,
        crit_chance: 0.25,
        excl_group: excl::LAST_WHISPER,
        summary: "Giant Slayer: up to +15% bonus dmg vs bonus HP (max at 1500)",
        ..Item::base(ItemId::LordDominiksRegards, 3036, "Lord Dominik's Regards", "LDR", 3300)
    },
    Item {
        ad: 35.0,
        armor_pen_pct: 0.30,
        crit_chance: 0.25,
        excl_group: excl::LAST_WHISPER,
        summary: "Sepsis: 40% Grievous Wounds for 3s",
        ..Item::base(ItemId::MortalReminder, 3033, "Mortal Reminder", "Mortal", 3000)
    },
    Item {
        ad: 55.0,
        crit_chance: 0.25,
        excl_group: excl::LIFELINE,
        summary: "Lifeline: Shield below 30% HP",
        ..Item::base(ItemId::ImmortalShieldbow, 6673, "Immortal Shieldbow", "Shieldbow", 3000)
    },
    Item {
        as_pct: 45.0,
        crit_chance: 0.25,
        ult_haste: 30.0,
        summary: "Opening Barrage (after R): next 3 AAs +50% AS & crit 80% dmg (+15% true dmg if already crit)",
        ..Item::base(ItemId::FiendhunterBolts, 2512, "Fiendhunter Bolts", "Fiendhunter", 2650)
    },
    Item {
        ad: 55.0,
        crit_chance: 0.25,
        summary: "Magnification: up to +10% AA dmg by range (max at 500)",
        ..Item::base(ItemId::HexopticsC44, 2523, "Hexoptics C44", "Hexoptics", 2800)
    },
    Item {
        ad: 45.0,
        as_pct: 40.0,
        summary: "Bring It Down (3rd hit on-hit): (150..200)*0.8 phys, up to 1.75x by missing HP",
        ..Item::base(ItemId::KrakenSlayer, 6672, "Kraken Slayer", "Kraken", 3000)
    },
    Item {
        ad: 40.0,
        as_pct: 25.0,
        life_steal: 0.10,
        summary: "Mist's Edge: 6% target current HP phys on-hit; 3rd hit 40..103 magic (15s CD)",
        ..Item::base(ItemId::BladeOfTheRuinedKing, 3153, "Blade of the Ruined King", "BotRK", 3200)
    },
    Item {
        ad: 30.0,
        ap: 30.0,
        as_pct: 25.0,
        summary: "Wrath: 30 magic on-hit; Seething Strike: +8% AS x4, Phantom Hit every 3rd AA",
        ..Item::base(ItemId::GuinsoosRageblade, 3124, "Guinsoo's Rageblade", "Rageblade", 3000)
    },
    Item {
        ad: 30.0,
        as_pct: 35.0,
        excl_group: excl::LAST_WHISPER,
        summary: "Shadow: 30+10%bAD+10%AP magic on-hit; Juxtaposition: up to 30% Armor/Magic Pen",
        ..Item::base(ItemId::Terminus, 3302, "Terminus", "Terminus", 3000)
    },
    Item {
        as_pct: 50.0,
        summary: "Fray: 45 magic on-hit; 45 MR, 20% Tenacity",
        ..Item::base(ItemId::WitsEnd, 3091, "Wit's End", "WitsEnd", 2800)
    },
    Item {
        ad: 45.0,
        ap: 45.0,
        as_pct: 30.0,
        summary: "Electrospark (Energized): +60 magic dmg; Electroshock: +9 Energized stacks/AA",
        ..Item::base(ItemId::StatikkShiv, 3087, "Statikk Shiv", "Shiv", 3000)
    },
    Item {
        ap: 80.0,
        as_pct: 50.0,
        ability_haste: 15.0,
        summary: "Icathian Bite: 15 + 15% AP magic on-hit",
        ..Item::base(ItemId::NashorsTooth, 3115, "Nashor's Tooth", "Nashors", 2900)
    },
    Item {
        hp: 300.0,
        ap: 60.0,
        ability_haste: 20.0,
        as_pct: 20.0,
        summary: "Spellblade (1.5s CD): 75% BaseAD + 10% AP magic on-hit & triggers on-hits twice",
        ..Item::base(ItemId::DuskAndDawn, 2510, "Dusk and Dawn", "DuskDawn", 3100)
    },
    Item {
        ad: 80.0,
        life_steal: 0.15,
        summary: "Ichorshield: Excess lifesteal becomes a shield",
        ..Item::base(ItemId::Bloodthirster, 3072, "Bloodthirster", "BT", 3400)
    },
    Item {
        ad: 35.0,
        mana: 1000.0,
        ability_haste: 15.0,
        summary: "Awe: +2% MaxMana bonus AD; Shock: 1.2% MaxMana phys on-hit, 3% on abilities",
        ..Item::base(ItemId::Muramana, 3042, "Muramana", "Muramana", 2900)
    },
    Item {
        ad: 36.0,
        as_pct: 30.0,
        hp: 333.0,
        ability_haste: 15.0,
        summary: "Spellblade (1.5s CD): 200% BaseAD physical on-hit",
        ..Item::base(ItemId::TrinityForce, 3078, "Trinity Force", "TriForce", 3333)
    },
    Item {
        ad: 45.0,
        armor_pen_pct: 0.35,
        ability_haste: 15.0,
        excl_group: excl::LAST_WHISPER,
        summary: "Bitter Cold: Abilities slow enemies below 50% HP",
        ..Item::base(ItemId::SeryldasGrudge, 6694, "Serylda's Grudge", "Serylda", 3000)
    },
    Item {
        ad: 45.0,
        hp: 400.0,
        ability_haste: 20.0,
        excl_group: excl::LAST_WHISPER,
        summary: "Carve: Physical dmg shreds 6% Armor up to 30% (5 stacks)",
        ..Item::base(ItemId::BlackCleaver, 3071, "Black Cleaver", "Cleaver", 3000)
    },
    Item {
        ad: 40.0,
        as_pct: 20.0,
        hp: 450.0,
        ult_haste: 30.0,
        summary: "Overdrive (after R): +25% AS (ranged) for 8s",
        ..Item::base(ItemId::ExperimentalHexplate, 3073, "Experimental Hexplate", "Hexplate", 3000)
    },
    Item {
        ad: 55.0,
        lethality: 18.0,
        ability_haste: 10.0,
        summary: "Eminence: Takedowns grant 10+2*statues AD for 90s",
        ..Item::base(ItemId::Hubris, 6697, "Hubris", "Hubris", 2800)
    },
    Item {
        ad: 55.0,
        lethality: 10.0,
        ability_haste: 10.0,
        summary: "Firmament (Energized): +6% target current HP phys + 12 Lethality (4s)",
        ..Item::base(ItemId::VoltaicCyclosword, 6699, "Voltaic Cyclosword", "Voltaic", 3000)
    },
    Item {
        ad: 55.0,
        lethality: 18.0,
        ability_haste: 10.0,
        excl_group: excl::HYDRA,
        summary: "ACTIVE Heretical Cleave (10s CD): 80% TotalAD phys; Cleave splash",
        ..Item::base(ItemId::ProfaneHydra, 6698, "Profane Hydra", "Profane", 2850)
    },
    Item {
        ad: 65.0,
        ability_haste: 15.0,
        life_steal: 0.12,
        excl_group: excl::HYDRA,
        summary: "ACTIVE Ravenous Crescent (10s CD): 80% TotalAD phys; Cleave splash",
        ..Item::base(ItemId::RavenousHydra, 3074, "Ravenous Hydra", "Ravenous", 3300)
    },
    Item {
        ad: 40.0,
        as_pct: 25.0,
        hp: 450.0,
        excl_group: excl::HYDRA,
        summary: "ACTIVE Breaking Shockwave (15s CD): 80% TotalAD phys",
        ..Item::base(ItemId::Stridebreaker, 6631, "Stridebreaker", "Stride", 3300)
    },
    Item {
        ad: 40.0,
        hp: 600.0,
        excl_group: excl::HYDRA,
        summary: "Cleave: 0.5% MaxHP on-hit; ACTIVE Titanic Crescent (10s CD): 2% MaxHP on-hit",
        ..Item::base(ItemId::TitanicHydra, 3748, "Titanic Hydra", "Titanic", 3300)
    },
    Item {
        ad: 60.0,
        ability_haste: 15.0,
        summary: "Ever Rising Moon (6s CD): 2 hits within 2s deal 5% target max HP phys",
        ..Item::base(ItemId::Eclipse, 6692, "Eclipse", "Eclipse", 2900)
    },
    Item {
        ad: 40.0,
        hp: 400.0,
        ability_haste: 10.0,
        summary: "Lightshield Strike (8s CD/target): First AA guaranteed Crit",
        ..Item::base(ItemId::SunderedSky, 6610, "Sundered Sky", "Sundered", 3100)
    },
    Item {
        ad: 40.0,
        hp: 500.0,
        summary: "Skipper (5th on-hit): (120% BaseAD + 5% MaxHP)*0.7 phys",
        ..Item::base(ItemId::Hullbreaker, 3181, "Hullbreaker", "Hullbreaker", 3000)
    },
    Item {
        ad: 40.0,
        ap: 80.0,
        summary: "ACTIVE Lightning Bolt (60s CD): 175..253 + 30% AP magic dmg",
        ..Item::base(ItemId::HextechGunblade, 3146, "Hextech Gunblade", "Gunblade", 3000)
    },
    Item {
        ap: 130.0,
        summary: "Magical Opus: +30% Total Ability Power",
        ..Item::base(ItemId::RabadonsDeathcap, 3089, "Rabadon's Deathcap", "Deathcap", 3500)
    },
    Item {
        ad: 45.0,
        hp: 450.0,
        ability_haste: 25.0,
        summary: "Focused Will: +12% ability/passive dmg at 4 stacks",
        ..Item::base(ItemId::SpearOfShojin, 3161, "Spear of Shojin", "Shojin", 3100)
    },
    Item {
        ad: 55.0,
        summary: "Rebirth: Revive stasis (45 Armor)",
        ..Item::base(ItemId::GuardianAngel, 3026, "Guardian Angel", "GA", 3200)
    },
    Item {
        ad: 50.0,
        life_steal: 0.10,
        summary: "ACTIVE Quicksilver (90s CD): Cleanse CC + 50% MS (35 MR)",
        ..Item::base(ItemId::MercurialScimitar, 3139, "Mercurial Scimitar", "Scimitar", 3200)
    },
    Item {
        ad: 55.0,
        lethality: 18.0,
        summary: "ACTIVE Wraith Step (45s CD): Ghosted + MS",
        ..Item::base(ItemId::YoumuusGhostblade, 3142, "Youmuu's Ghostblade", "Youmuu", 2800)
    },
    Item {
        ap: 100.0,
        ability_haste: 10.0,
        summary: "Spellblade (1.5s CD): 75% BaseAD + 40% AP magic on-hit",
        ..Item::base(ItemId::LichBane, 3100, "Lich Bane", "LichBane", 2900)
    },
    // Boots
    Item {
        as_pct: 30.0,
        excl_group: excl::BOOTS,
        is_boots: true,
        summary: "+30% Attack Speed, +45 Move Speed",
        ..Item::base(ItemId::BerserkersGreaves, 3006, "Berserker's Greaves", "Zerkers", 1100)
    },
    Item {
        as_pct: 45.0,
        life_steal: 0.05,
        excl_group: excl::BOOTS,
        is_boots: true,
        summary: "+45% Attack Speed, +5% Life Steal, +45 Move Speed",
        ..Item::base(ItemId::GunmetalGreaves, 3172, "Gunmetal Greaves", "Gunmetal", 1100)
    },
    Item {
        ability_haste: 10.0,
        excl_group: excl::BOOTS,
        is_boots: true,
        summary: "+10 Ability Haste, +45 Move Speed",
        ..Item::base(ItemId::IonianBoots, 3158, "Ionian Boots of Lucidity", "Lucidity", 900)
    },
    Item {
        flat_magic_pen: 12.0,
        excl_group: excl::BOOTS,
        is_boots: true,
        summary: "+12 Magic Penetration, +45 Move Speed",
        ..Item::base(ItemId::SorcerersShoes, 3020, "Sorcerer's Shoes", "SorcShoes", 1100)
    },
    Item {
        as_pct: 40.0,
        ability_haste: 25.0,
        excl_group: excl::BOOTS,
        is_boots: true,
        summary: "+40% AS, +25 AH, +8% MS, +20% Tenacity (Like the Wind)",
        ..Item::base(ItemId::Zephyr, 663172, "Zephyr", "Zephyr", 2500)
    },
];

pub const NUM_LEGENDARIES: usize = 44;
pub const NUM_ITEMS: usize = ITEMS.len();

#[inline]
pub fn item(id: ItemId) -> &'static Item {
    &ITEMS[id as usize]
}
