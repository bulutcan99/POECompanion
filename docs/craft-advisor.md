# Craft advisor

How PoE Companion turns an item into advice. Code: `crates/poe-core/src/craft.rs`.

## 1. Reading the item
The copied text is parsed (`parser.rs`): class, rarity, base, item level, quality, sockets, corruption and every mod line. With `Ctrl+Alt+C` the game also says which mods are prefixes or suffixes and their tier; with a plain `Ctrl+C` the app works that out itself.

## 2. Recognising mods
Each mod line is matched against the mod database (`data/moddb.json`, from RePoE) for that base: which **mod family** it is, prefix or suffix, its **tier** (T1 is best) out of how many, and where the roll sits in the tier's range. The table shows this as `T2/8` and a roll bar.

## 3. Picking the goal
Each slot has **archetypes** in `data/archetypes.json`: what the item is crafted for (for boots: movement speed + resists + life, or energy shield…), with **core** and **wanted** mod families. The app scores every archetype against your mods (a core mod counts 4, a wanted one 1) and picks the best; you can choose another under **Goal**.

## 4. Verdict
For a rare item, counting the mods that fit the goal ("keepers"), the great ones (top tiers) and the junk:
- **SELL:** three or more great mods, or four keepers with at most one junk mod.
- **CRAFT:** two or more keepers and an open slot or a junk mod to replace. A normal (white) base is always CRAFT; a magic item with a keeper too.
- **TRY:** anything in between (often a single keeper): a cheap step may be worth it, but it is a gamble.
- **VENDOR:** nothing that fits the goal.
- **USE:** corrupted or mirrored, so it can't be crafted further. **CHECK:** uniques and other items to price-check rather than craft.

## 5. Next steps and odds
For every craft action that fits the item (exalt with or without a side omen, Abyss bones, essences, Whittling, annuls, Reforging, Fracturing…) the app lists the mod families that could land, counts how many fit the goal and shows `hits / pool`. Steps are ranked by these odds and by cost: `score − ln(cost) × 3`, so a cheap step with fair odds beats an expensive one with slightly better odds. Unknown prices and Whittling with open slots are pushed down.

**The odds are weighted.** Each mod has a spawn weight; PoE2's game files don't include them, so the app uses the weights [Craft of Exile](https://www.craftofexile.com/weightings) publishes (measured by the community with recombinators; estimated from trade listings for bases that can't be recombined). A step marked *weighted* shows the chance that one currency hits a wanted mod family: the weight of the wanted families divided by the weight of every family that can still roll on that side (or both sides), with the mods already on the item left out. We checked it against Craft of Exile's calculator: ilvl 82 Dragonscale Boots with life and fire resistance, one Exalted Orb, movement speed: 6000 / 96550 = 6.2 % in both. Where no weights are known the step shows `3/12` instead: 3 of the 12 families that can roll fit, each counted as equally likely.

## 6. Cost
Prices come from poe.ninja every 15 minutes and are cached on disk for offline use. Each step shows its material cost and the **expected cost per hit** (cost ÷ odds).

## 7. Routes
`data/routes.json` holds step-by-step routes per slot from cheap to expensive, each with a `source`. The app marks the step your item is on. Values that come from guides rather than game data are labelled `community`, `derived from rules` or `unverified`.

## Fixing the data
Wrong route, missing essence, better goal for a slot? Most fixes are JSON edits in `data/`: see [CONTRIBUTING.md](../CONTRIBUTING.md#craft-data). `cargo test` checks that every family name you use exists.
