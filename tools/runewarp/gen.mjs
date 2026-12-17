// Writes data/runewarp.json: the mods a rune-warping rune (Kolr's Hunt, Katla's Gloom...) lets an item roll once
// socketed. Source: Craft of Exile beta (PoE2 1.0.0.5.2 data), read off its class mod pools: each rune adds an
// "influence" pool to the classes below, with these spawn weights. `group` is the game's mod family, which the rune's
// mods share with the item's normal mods (Marksman crit and the gloves' own crit can't both be on an item).
// Usage: node tools/runewarp/gen.mjs > data/runewarp.json
const WEAPONS = [
  "Spears", "Flails", "Wands", "Daggers", "Claws", "One Hand Axes", "One Hand Swords", "One Hand Maces", "Sceptres",
  "Bows", "Crossbows", "Staves", "Quarterstaves", "Talismans", "Two Hand Axes", "Two Hand Swords", "Two Hand Maces",
  "Traps", "Trarthan Cannon",
];

// [id, side, mod level, game family, text, weight, only (defence types or classes)]
const RUNES = [
  {
    name: "Kolr's Hunt", influence: "Marksman", classes: ["Gloves"], mods: [
      ["MarksmanInfluenceProjectileDamage1", "p", 45, "ProjectileDamage", "(11-20)% increased Projectile Damage", 1000],
      ["MarksmanInfluenceProjectileDamage2", "p", 65, "ProjectileDamage", "(21-30)% increased Projectile Damage", 1000],
      ["MarksmanInfluenceProjectileDamage3", "p", 75, "ProjectileDamage", "(31-40)% increased Projectile Damage", 1000],
      ["MarksmanInfluenceMarkEffect1", "p", 45, "CurseEffectiveness", "(15-24)% increased Effect of your Mark Skills", 1000],
      ["MarksmanInfluenceMarkEffect2", "p", 65, "CurseEffectiveness", "(25-39)% increased Effect of your Mark Skills", 1000],
      ["MarksmanInfluenceProjectileSpeed1", "p", 45, "ProjectileSpeed", "(11-20)% increased Projectile Speed", 1000],
      ["MarksmanInfluenceProjectileSpeed2", "p", 65, "ProjectileSpeed", "(21-30)% increased Projectile Speed", 1000],
      ["MarksmanInfluenceProjectileSpeed3", "p", 75, "ProjectileSpeed", "(31-40)% increased Projectile Speed", 1000],
      ["MarksmanInfluenceCriticalHitChance1", "s", 45, "CriticalStrikeChanceIncrease", "(16-21)% increased Critical Hit Chance", 1000],
      ["MarksmanInfluenceCriticalHitChance2", "s", 65, "CriticalStrikeChanceIncrease", "(22-27)% increased Critical Hit Chance", 1000],
      ["MarksmanInfluenceCriticalHitChance3", "s", 75, "CriticalStrikeChanceIncrease", "(28-34)% increased Critical Hit Chance", 500],
      ["MarksmanInfluenceChanceToPierce1", "s", 45, "ChanceToPierce", "+(25-50)% Surpassing chance to Pierce a target", 1000],
      ["MarksmanInfluenceChanceToPierce2", "s", 75, "ChanceToPierce", "+(51-100)% Surpassing chance to Pierce a target", 500],
      ["MarksmanInfluenceSurpassingChanceAdditionalProjectiles1", "s", 45, "AdditionalProjectileChance", "+(23-36)% Surpassing chance to fire an additional Projectile", 1000],
      ["MarksmanInfluenceSurpassingChanceAdditionalProjectiles2", "s", 65, "AdditionalProjectileChance", "+(37-50)% Surpassing chance to fire an additional Projectile", 1000],
      ["MarksmanInfluenceSurpassingChanceAdditionalProjectiles3", "s", 75, "AdditionalProjectileChance", "+(51-66)% Surpassing chance to fire an additional Projectile", 1000],
      ["MarksmanInfluenceChainToChainOffTerrain1", "s", 45, "ChainFromTerrain", "Projectiles have (10-19)% chance to Chain an additional time from terrain", 1000],
      ["MarksmanInfluenceChainToChainOffTerrain2", "s", 75, "ChainFromTerrain", "Projectiles have (20-32)% chance to Chain an additional time from terrain", 500],
      ["MarksmanInfluenceChanceForAdditionalProjectileWhenForking1", "s", 45, "ForkingProjectiles", "Projectiles have (25-50)% chance for an additional Projectile when Forking", 1000],
      ["MarksmanInfluenceChanceForAdditionalProjectileWhenForking2", "s", 75, "ForkingProjectiles", "Projectiles have (51-100)% chance for an additional Projectile when Forking", 1000],
      ["MarksmanInfluenceIncreasedMarkDuration1", "s", 45, "MarkDuration", "Mark Skills have (50-74)% increased Skill Effect Duration", 1000],
      ["MarksmanInfluenceIncreasedMarkDuration2", "s", 75, "MarkDuration", "Mark Skills have (75-100)% increased Skill Effect Duration", 1000],
      ["MarksmanInfluenceMarkSkillUseSpeed1", "s", 45, "MarkUseSpeed", "Mark Skills have (13-23)% increased Use Speed", 1000],
      ["MarksmanInfluenceMarkSkillUseSpeed2", "s", 75, "MarkUseSpeed", "Mark Skills have (24-39)% increased Use Speed", 1000],
      ["MarksmanInfluenceMarkSkillLevels1", "s", 45, "IncreaseSocketedGemLevel", "+(1-2) to Level of all Mark Skills", 500],
      ["MarksmanInfluenceMarkSkillLevels2", "s", 65, "IncreaseSocketedGemLevel", "+(3-4) to Level of all Mark Skills", 500],
      ["MarksmanInfluenceProjectileSkills1", "s", 45, "IncreaseSocketedGemLevel", "+1 to Level of all Projectile Skills", 500],
      ["MarksmanInfluenceProjectileSkills2", "s", 65, "IncreaseSocketedGemLevel", "+2 to Level of all Projectile Skills", 500],
    ],
  },
  {
    name: "Katla's Gloom", influence: "Decay", classes: ["Gloves"], mods: [
      ["DecayInfluenceIgniteMagnitude1", "p", 45, "IgniteEffect", "(20-34)% increased Ignite Magnitude", 1000],
      ["DecayInfluenceIgniteMagnitude2", "p", 75, "IgniteEffect", "(35-50)% increased Ignite Magnitude", 1000],
      ["DecayInfluenceBleedMagnitude1", "p", 45, "BleedingDamage", "(20-29)% increased Magnitude of Bleeding you inflict", 1000],
      ["DecayInfluenceBleedMagnitude2", "p", 75, "BleedingDamage", "(30-42)% increased Magnitude of Bleeding you inflict", 1000],
      ["DecayInfluencePoisonMagnitude1", "p", 45, "PoisonEffect", "(20-29)% increased Magnitude of Poison you inflict", 1000],
      ["DecayInfluencePoisonMagnitude2", "p", 75, "PoisonEffect", "(30-42)% increased Magnitude of Poison you inflict", 1000],
      ["DecayInfluenceAilmentMagnitude1", "p", 45, "AilmentEffect", "(20-25)% increased Magnitude of Ailments you inflict", 1000],
      ["DecayInfluenceAilmentMagnitude2", "p", 75, "AilmentEffect", "(26-32)% increased Magnitude of Ailments you inflict", 1000],
      ["DecayInfluenceFasterDamagingAilments1", "p", 45, "FasterAilmentDamage", "Damaging Ailments deal damage (8-13)% faster", 1000],
      ["DecayInfluenceFasterDamagingAilments2", "p", 75, "FasterAilmentDamage", "Damaging Ailments deal damage (14-20)% faster", 1000],
      ["DecayInfluenceAilmentDuration1", "s", 45, "DamagingAilmentDuration", "(10-19)% increased Duration of Damaging Ailments on Enemies", 1000],
      ["DecayInfluenceAilmentDuration2", "s", 75, "DamagingAilmentDuration", "(20-30)% increased Duration of Damaging Ailments on Enemies", 1000],
      ["DecayInfluenceFasterLeech1", "s", 45, "LifeLeech", "Leech (8-12)% of Physical Attack Damage as Life / Leech Life (15-25)% faster", 1000],
      ["DecayInfluenceSlowerLeech1", "s", 45, "LifeLeech", "Leech (8-12)% of Physical Attack Damage as Life / Leech Life (15-25)% slower", 1000],
      ["DecayInfluenceLeechAmount1", "s", 45, "LifeLeechAmount", "(30-40)% increased amount of Life Leeched", 1000],
      ["DecayInfluenceWitherMagnitude1", "s", 45, "WitheredEffect", "(15-24)% increased Withered Magnitude", 1000],
      ["DecayInfluenceWitherMagnitude2", "s", 75, "WitheredEffect", "(25-35)% increased Withered Magnitude", 1000],
      ["DecayInfluenceCurseMagnitude1", "s", 45, "CurseEffectiveness", "(15-21)% increased Curse Magnitudes", 1000],
      ["DecayInfluenceCurseMagnitude2", "s", 75, "CurseEffectiveness", "(22-29)% increased Curse Magnitudes", 1000],
      ["DecayInfluenceExposureEffect1", "s", 45, "ExposureEffect", "(20-34)% increased Exposure Effect", 1000],
      ["DecayInfluenceExposureEffect2", "s", 75, "ExposureEffect", "(35-50)% increased Exposure Effect", 1000],
      ["DecayInfluenceIncreasedCurseDuration1", "s", 75, "BaseCurseDuration", "(50-99)% increased Curse Duration", 500],
      ["DecayInfluenceFasterCurseActivation1", "s", 75, "CurseDelay", "(20-30)% faster Curse Activation", 500],
    ],
  },
  {
    name: "Uhtred's Sidereus", influence: "Time", classes: ["Boots"], mods: [
      ["TimeInfluenceIncreasedDuration1", "s", 45, "SkillEffectDuration", "(15-19)% increased Skill Effect Duration", 1000],
      ["TimeInfluenceIncreasedDuration2", "s", 55, "SkillEffectDuration", "(20-29)% increased Skill Effect Duration", 1000],
      ["TimeInfluenceIncreasedDuration3", "s", 78, "SkillEffectDuration", "(30-40)% increased Skill Effect Duration", 500],
      ["TimeInfluenceCooldownRecovery1", "s", 45, "CooldownRecovery", "(12-17)% increased Cooldown Recovery Rate", 1000],
      ["TimeInfluenceCooldownRecovery2", "s", 55, "CooldownRecovery", "(18-23)% increased Cooldown Recovery Rate", 1000],
      ["TimeInfluenceCooldownRecovery3", "s", 78, "CooldownRecovery", "(24-30)% increased Cooldown Recovery Rate", 500],
      ["TimeInfluenceMovementSpeed1", "p", 65, "MovementVelocity", "(24-26)% increased Movement Speed / (10-15)% reduced Slowing Potency of Debuffs on You", 1000],
      ["TimeInfluenceMovementSpeed2", "p", 70, "MovementVelocity", "(27-29)% increased Movement Speed / (16-20)% reduced Slowing Potency of Debuffs on You", 1000],
      ["TimeInfluenceMovementSpeed3", "p", 78, "MovementVelocity", "(30-32)% increased Movement Speed / (21-25)% reduced Slowing Potency of Debuffs on You", 500],
      ["TimeInfluenceSprintSpeed1", "p", 45, "MovementVelocityWhileSprinting", "(10-14)% increased Movement Speed while Sprinting", 1000],
      ["TimeInfluenceSprintSpeed2", "p", 78, "MovementVelocityWhileSprinting", "(17-23)% increased Movement Speed while Sprinting", 1000],
      ["TimeInfluenceDodgeRoll1", "p", 45, "DodgeRoll", "+(0.3-0.4) metres to Dodge Roll distance", 1000],
      ["TimeInfluenceDodgeRoll2", "p", 78, "DodgeRoll", "+(0.4-0.5) metres to Dodge Roll distance", 500],
      ["TimeInfluenceCharges1", "s", 45, "ChargeChanceToNotConsume", "Skills have (7-10)% chance to not remove Charges but still count as consuming them", 1000],
      ["TimeInfluenceCharges2", "s", 78, "ChargeChanceToNotConsume", "Skills have (11-15)% chance to not remove Charges but still count as consuming them", 500],
      ["TimeInfluenceDebuffExpiry1", "s", 45, "DebuffTime", "Debuffs on you expire (50-69)% faster", 1000],
      ["TimeInfluenceDebuffExpiry2", "s", 78, "DebuffTime", "Debuffs on you expire (70-89)% faster", 500],
    ],
  },
  {
    name: "Vorana's Carnage", influence: "Berserker", classes: ["Helmets"], mods: [
      ["BerserkInfluenceMaximumRage1", "p", 45, "MaximumRage", "+(4-7) to Maximum Rage", 1000],
      ["BerserkInfluenceMaximumRage2", "p", 75, "MaximumRage", "+(8-12) to Maximum Rage", 1000],
      ["BerserkInfluenceDamageWithWarcries1", "p", 45, "WarcryDamage", "(20-34)% increased Damage with Warcries", 1000],
      ["BerserkInfluenceDamageWithWarcries2", "p", 65, "WarcryDamage", "(35-49)% increased Damage with Warcries", 1000],
      ["BerserkInfluenceDamageWithWarcries3", "p", 75, "WarcryDamage", "(50-75)% increased Damage with Warcries", 500],
      ["BerserkInfluencePowerWithWarcries1", "p", 45, "WarcryPower", "(20-34)% increased total Power counted by Warcries", 1000],
      ["BerserkInfluencePowerWithWarcries2", "p", 75, "WarcryPower", "(35-55)% increased total Power counted by Warcries", 1000],
      ["BerserkInfluenceArmourBreakMagnitude1", "p", 45, "ArmourBreakEffect", "(15-24)% increased effect of Fully Broken Armour", 1000],
      ["BerserkInfluenceArmourBreakMagnitude2", "p", 65, "ArmourBreakEffect", "(25-39)% increased effect of Fully Broken Armour", 1000],
      ["BerserkInfluenceArmourBreakMagnitude3", "p", 75, "ArmourBreakEffect", "(40-60)% increased effect of Fully Broken Armour", 500],
      ["BerserkInfluenceGloryGeneration1", "p", 45, "GloryGeneration", "(20-49)% increased Glory generation", 1000],
      ["BerserkInfluenceGloryGeneration2", "p", 75, "GloryGeneration", "(50-85)% increased Glory generation", 1000],
      ["BerserkInfluenceRageCostEfficiency1", "p", 45, "RageCost", "(20-34)% increased Rage Cost Efficiency", 1000],
      ["BerserkInfluenceRageCostEfficiency2", "p", 75, "RageCost", "(35-60)% increased Rage Cost Efficiency", 1000],
      ["BerserkInfluenceRageLossDelay1", "s", 45, "RageLossDelay", "Inherent Rage loss starts 1 second later", 1000],
      ["BerserkInfluenceRageLossDelay2", "s", 75, "RageLossDelay", "Inherent Rage loss starts (3-5) seconds later", 1000],
      ["BerserkInfluenceRageWhenHit1", "s", 45, "GainRage", "Gain (4-5) Rage when Hit by an Enemy", 1000],
      ["BerserkInfluenceRageWhenHit2", "s", 75, "GainRage", "Gain (6-10) Rage when Hit by an Enemy", 1000],
      ["BerserkInfluenceWarcrySpeed1", "s", 45, "WarcrySpeed", "(23-36)% increased Warcry Speed", 1000],
      ["BerserkInfluenceWarcrySpeed2", "s", 75, "WarcrySpeed", "(37-50)% increased Warcry Speed", 1000],
      ["BerserkInfluenceWarcryCooldown1", "s", 45, "WarcryCooldownSpeed", "(23-36)% increased Warcry Cooldown Recovery Rate", 1000],
      ["BerserkInfluenceWarcryCooldown2", "s", 75, "WarcryCooldownSpeed", "(37-50)% increased Warcry Cooldown Recovery Rate", 1000],
      ["BerserkInfluenceWarcryArea1", "s", 45, "AreaOfEffect", "Warcry Skills have (15-29)% increased Area of Effect", 1000],
      ["BerserkInfluenceWarcryArea2", "s", 75, "AreaOfEffect", "Warcry Skills have (30-50)% increased Area of Effect", 1000],
      ["BerserkInfluenceWarcryLifeRecovery1", "s", 45, "WarcryLifeRecovery", "Recover (2-3)% of maximum Life when you use a Warcry", 1000],
      ["BerserkInfluenceWarcryLifeRecovery2", "s", 75, "WarcryLifeRecovery", "Recover (4-5)% of maximum Life when you use a Warcry", 1000],
      ["BerserkInfluenceArmourBreakDuration1", "s", 45, "ArmourBreakDuration", "(50-99)% increased Armour Break Duration", 1000],
      ["BerserkInfluenceArmourBreakDuration2", "s", 75, "ArmourBreakDuration", "(100-150)% increased Armour Break Duration", 1000],
      ["BerserkInfluenceAdditionalCombo1", "s", 45, "AdditionalComboChance", "(20-39)% chance to build an additional Combo on Hit", 1000],
      ["BerserkInfluenceAdditionalCombo2", "s", 75, "AdditionalComboChance", "(40-60)% chance to build an additional Combo on Hit", 1000],
    ],
  },
  {
    name: "Medved's Tending", influence: "Soul", classes: ["Body Armours"], mods: [
      ["SoulInfluenceIncreasedLifePercent", "p", 65, "MaximumLifeIncreasePercent", "(1-15)% increased maximum Life", 500],
      ["SoulInfluenceIncreasedManaPercent", "p", 65, "MaximumManaIncreasePercent", "(1-15)% increased maximum Mana", 500],
      ["SoulInfluenceIncreasedSpiritPercent", "p", 65, "MaximumSpiritIncreasePercent", "(1-15)% increased Spirit", 500],
      ["SoulInfluenceIncreasedLifeAndMana", "p", 65, "IncreasedLife", "+(19-189) to maximum Life / +(19-189) to maximum Mana", 500],
      ["SoulInfluenceSpiritDefencesHybridArmour", "p", 65, "BaseLocalDefencesAndLife", "(6-52)% increased Armour / +(1-24) to Spirit", 500, ["str"]],
      ["SoulInfluenceManaDefencesHybridArmour", "p", 65, "BaseLocalDefencesAndLife", "(6-52)% increased Armour / +(7-57) to maximum Mana", 500, ["str"]],
      ["SoulInfluenceSpiritDefencesHybridEvasion", "p", 65, "BaseLocalDefencesAndLife", "(6-52)% increased Evasion Rating / +(1-24) to Spirit", 500, ["dex"]],
      ["SoulInfluenceManaDefencesHybridEvasion", "p", 65, "BaseLocalDefencesAndLife", "(6-52)% increased Evasion Rating / +(7-57) to maximum Mana", 500, ["dex"]],
      ["SoulInfluenceSpiritDefencesHybridEnergyShield", "p", 65, "BaseLocalDefencesAndLife", "(6-52)% increased Energy Shield / +(1-24) to Spirit", 500, ["int"]],
      ["SoulInfluenceManaDefencesHybridEnergyShield", "p", 65, "BaseLocalDefencesAndLife", "(6-52)% increased Energy Shield / +(7-57) to maximum Mana", 500, ["int"]],
      ["SoulInfluenceSpiritDefencesHybridArmourEvasion", "p", 65, "BaseLocalDefencesAndLife", "(6-52)% increased Armour and Evasion / +(1-24) to Spirit", 500, ["str_dex"]],
      ["SoulInfluenceManaDefencesHybridArmourEvasion", "p", 65, "BaseLocalDefencesAndLife", "(6-52)% increased Armour and Evasion / +(7-57) to maximum Mana", 500, ["str_dex"]],
      ["SoulInfluenceSpiritDefencesHybridArmourEnergyShield", "p", 65, "BaseLocalDefencesAndLife", "(6-52)% increased Armour and Energy Shield / +(1-24) to Spirit", 500, ["str_int"]],
      ["SoulInfluenceManaDefencesHybridArmourEnergyShield", "p", 65, "BaseLocalDefencesAndLife", "(6-52)% increased Armour and Energy Shield / +(7-57) to maximum Mana", 500, ["str_int"]],
      ["SoulInfluenceSpiritDefencesHybridEvasionEnergyShield", "p", 65, "BaseLocalDefencesAndLife", "(6-52)% increased Evasion and Energy Shield / +(1-24) to Spirit", 500, ["dex_int"]],
      ["SoulInfluenceManaDefencesHybridEvasionEnergyShield", "p", 65, "BaseLocalDefencesAndLife", "(6-52)% increased Evasion and Energy Shield / +(7-57) to maximum Mana", 500, ["dex_int"]],
      ["SoulInfluenceReducedAilmentDurationAgainstYou", "s", 65, "ReducedAilmentDuration", "(5-50)% reduced duration of Ailments on you", 500],
      ["SoulInfluenceReducedCriticalDamageAgainstYou", "s", 65, "ReducedCriticalStrikeDamageTaken", "Hits against you have (10-99)% reduced Critical Damage Bonus", 500],
      ["SoulInfluenceFireAndChaosResistance", "s", 65, "FireAndChaosDamageResistance", "+(3-31)% to Fire and Chaos Resistances", 500],
      ["SoulInfluenceColdAndChaosResistance", "s", 65, "ColdAndChaosDamageResistance", "+(3-31)% to Cold and Chaos Resistances", 500],
      ["SoulInfluenceLightningAndChaosResistance", "s", 65, "LightningAndChaosDamageResistance", "+(3-31)% to Lightning and Chaos Resistances", 500],
    ],
  },
  {
    name: "Thrud's Might", influence: "Destruction", classes: WEAPONS, mods: [
      ["DestructionInfluencePhysicalModifierEffect", "s", 65, "PhysicalModifierEffect", "(10-15)% increased Explicit Physical Modifier magnitudes", 500],
      ["DestructionInfluenceFireModifierEffect", "s", 65, "ElementalModifierEffect", "(15-20)% increased Explicit Fire Modifier magnitudes", 500],
      ["DestructionInfluenceColdModifierEffect", "s", 65, "ElementalModifierEffect", "(15-20)% increased Explicit Cold Modifier magnitudes", 500],
      ["DestructionInfluenceLightningModifierEffect", "s", 65, "ElementalModifierEffect", "(15-20)% increased Explicit Lightning Modifier magnitudes", 500],
      ["DestructionInfluenceElementalModifierEffect", "s", 65, "ElementalModifierEffect", "(15-20)% increased Explicit Elemental Damage Modifier magnitudes", 250],
      ["DestructionInfluenceChaosModifierEffect", "s", 65, "ChaosModifierEffect", "(15-20)% increased Explicit Chaos Modifier magnitudes", 500],
      ["DestructionInfluenceSpeedModifierEffect", "p", 65, "SpeedModifierEffect", "(25-30)% increased Explicit Speed Modifier magnitudes", 500],
      ["DestructionInfluenceCriticalModifierEffect", "p", 65, "CriticalModifierEffect", "(20-30)% increased Explicit Critical Modifier magnitudes", 500],
      ["DestructionInfluenceManaModifierEffect", "s", 65, "ManaModifierEffect", "(25-30)% increased Explicit Mana Modifier magnitudes", 500, ["Wands", "Sceptres", "Bows", "Staves", "Traps"]],
    ],
  },
];

// the numbers of one line: "(11-20)" -> [11, 20], a plain number -> [n, n]
function ranges(text) {
  const out = [];
  for (const m of text.matchAll(/\((-?[\d.]+)-(-?[\d.]+)\)|(-?\d+(?:\.\d+)?)/g)) {
    out.push(m[3] !== undefined ? [Number(m[3]), Number(m[3])] : [Number(m[1]), Number(m[2])]);
  }
  return out;
}

const runes = RUNES.map((r) => ({
  name: r.name,
  influence: r.influence,
  classes: r.classes,
  mods: Object.fromEntries(
    r.mods.map(([id, side, ilvl, group, text, weight, only]) => [
      id,
      {
        // tiers of one rune mod line share a family of their own; `group` is what it shares with the item's mods
        family: `${r.influence}:${id.replace(/\d+$/, "")}`,
        group,
        affix: side === "p" ? "prefix" : "suffix",
        ilvl,
        text,
        ranges: ranges(text),
        weight,
        ...(only ? { only } : {}),
      },
    ]),
  ),
}));

process.stdout.write(
  JSON.stringify({ source: "Craft of Exile beta, PoE2 1.0.0.5.2 data (class mod pools, influences 1002-1007)", runes }, null, 1) + "\n",
);
