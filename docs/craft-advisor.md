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

**The odds are weighted.** Each mod has a spawn weight; PoE2's game files don't include them, so the app uses the weights [Craft of Exile](https://www.craftofexile.com/weightings) publishes (measured by the community with recombinators; estimated from trade listings for bases that can't be recombined). A step marked *weighted* shows the chance that one currency hits a wanted mod family: the weight of the wanted families divided by the weight of every family that can still roll on that side (or both sides), with the mods already on the item left out. We checked it against Craft of Exile's calculator: ilvl 82 Dragonscale Boots with life and fire resistance, one Exalted Orb, movement speed: 6000 / 96550 = 6.2 % in both. Where no weights are known the step shows `3/12` instead: 3 of the 12 families that can roll fit, each counted as equally likely. That includes one- and two-handed swords and axes, claws, daggers, flails and the STR/DEX/INT armour bases: Craft of Exile has no measured weights for them (every tier is 1, like the placeholder PoE2's game files give every mod), and summing those per family would count tiers, not chances.

The pool follows the game's rules as Craft of Exile models them, and `tools/coe-check` compares it with Craft of Exile on 2,100 random items over every base:
- **Shared mod groups:** mods that share a group can't be on one item, even with different names (chill, freeze and shock duration on boots; the spell level lines on a staff).
- **Tag blocks:** on caster weapons one element's damage or ailment line blocks the others.
- **Full sides:** with 3 prefixes (1 on a magic item) only suffixes can roll, and the other way round.
- **Greater and Perfect currency** roll only tiers at or above their minimum modifier level (Exalted, Regal, Chaos: 35 and 50; Transmutation, Augmentation: 44 and 70). A family with no such tier rolls its highest available tier.
- **Chaos + Omen of Whittling:** the new mod rolls after the lowest-level mod is gone, so its slot and its family are open again.
- **Chaos + Omen of Sinistral/Dextral Erasure:** the Chaos Orb removes a random mod of that side, then adds a random mod; the chance counts a weak mod going and a target mod coming.
- **Desecration:** the 3 options come from the bone's desecrated pool for the open side (`data/desecrated.json`, from the game files; built by `tools/desecrated/gen.mjs`). Every gear desecrated mod belongs to a Lich: Omen of the Sovereign (Ulaman), Liege (Amanamu) or Blackblooded (Kurgal) keeps a weapon or jewellery desecration to that Lich's pool. Lich mods are mod level 65: below item level 65 the game refuses these omens ("Omen is incompatible", seen in a 1.0 wand craft at item level 61), and the advisor doesn't suggest them. Of the 3 options, 1 (80 %), 2 (15 %) or 3 (5 %) are exclusive desecrated mods when the side has any, and the rest are the item's normal mods by weight; a Lich omen guarantees one option from that Lich (its game text says a random modifier of that Lich). This split isn't in the game files: it is Craft of Exile's emulator (`DESECRATION_MOD_SPAWN_RATE`), and the wiki agrees that at least one option is exclusive at item level 65+. The exclusive mods' weights are hidden, so they are assumed equally likely. Earlier versions counted all 3 options as exclusive, about 2.5 times too likely.
- **Omen of Catalysing Exaltation** (rings, amulets): the Exalt consumes the catalyst quality to favour that type of mod (`data/catalysts.json`, tags from the game files; `tools/catalysts/gen.mjs`). The size of the boost is in neither the game files nor Craft of Exile's emulator, so the step names the catalyst and the target families it favours but shows no odds.
- **Desecrate/essence cycle:** with one non-fractured mod left on a full side, a bone with that side's Necromancy omen can only replace it and a Perfect Essence of that side can only remove the desecrated mod again, so you can cycle desecrations without Omen of Light.
- **Alloys** (Runes of Aldur, core since 1.0): each removes a random mod of a rare and adds a guaranteed crafted mod, and works with the Crystallisation omens like a Perfect Essence. The route uses one for a target mod only an Alloy gives. Mods, classes and prefix/suffix come from poe2db's Alloy pages (e.g. [Swift Alloy](https://poe2db.tw/us/Swift_Alloy)); an item holds one crafted mod (essence, Alloy or instilled emotion).
- **Sanctification:** Divine Orb + Omen of Sanctification multiplies each mod value of a rare by 0.78–1.22 on its own and locks the item ([poe2wiki](https://www.poe2wiki.net/wiki/Omen_of_Sanctification), 0.5.1 values). A sanctified target gets it as its last step; the route counts the values read as the mods' own rolls.
- **Hinekora's Lock** previews what the next currency will do to an item (omens included; [poe2wiki](https://www.poe2wiki.net/wiki/Hinekora%27s_Lock)). When the costliest step of a route is a slam under 10% whose try (slam plus undoing a miss) costs more than a Lock, the route suggests it.
- **Forgemark over a desecrated mod:** a Forgemark (or an Upgrading Forgemark) on the desecrated mod makes it stop counting as desecrated, so another bone can go on. It costs a fraction of Omen of Light; the mark becomes a random fractured mod at the Reforging Bench, and a bone on a full side deletes a random mod there (marks included).
- **One desecrated mod per item:** more come only from Omen of Putrefaction (which corrupts the item) or Kulemak's Grip.
- **Upgrading Forgemark** (Crimson Copper, Leather, Silver; item level 35 or lower): the marked mod goes up one tier at the Reforging Bench. Plain Forgemarks work up to item level 64; Greater and Perfect ones roll mod level 35+ and 50+ (in-game tooltips).
- **Omen of Putrefaction:** bone + omen on a rare whose mods are all weak: every mod becomes one of up to 6 hidden mods (one of 3 options each) and the item is corrupted, so quality and sockets go first.
- **Reported fixed** (players report it stopped working around the Dec 15, 2026 hotfix; the patch notes don't list it): a Forgemark or Bloodmark on the worst mod of a 4-mod rare used to keep the Fracturing Orb off it (1 in 3 instead of 1 in 4), and marks could be used to fracture several mods. The advisor doesn't suggest it.
- **No longer obtainable** (0.3.0 patch notes): Omen of Greater Annulment, Sinistral/Dextral Alchemy and Sinistral/Dextral Coronation. Omen of Homogenising Exaltation and Homogenising Coronation have been drop-disabled since 0.4.0 (old copies still work, but none drop in a new league). The advisor doesn't suggest them.
- **Omen of Greater Exaltation:** two mods from one orb. The step shows the exact chance that at least one is a target (the first takes its family and slot before the second), for the Exalted, Greater and Perfect Exalted Orb, with or without a side omen, and picks the cheapest per success.

**Forgemarks (Conquerors of Wraeclast league).** A Forgemark replaces a mod you pick; at the Reforging Bench every mark becomes a new fractured mod on its own side (prefix or suffix), rolled from the item's normal pool after all marked mods are gone. Greater marks roll mod level 35+, Perfect 50+; plain marks need item level 64 or lower, Upgrading marks (one tier up) item level 35 or lower. A Bloodvial mark goes on a suffix only, once per item, and needs item level 65 (its Bloodforged mods are level 65). An item with a fractured mod can't be marked. The advisor marks the weak mods and shows the exact chance that at least one new mod is a target mod, for each Forgemark tier the item allows; it suggests the tier with the lowest cost per success (or the best odds when prices are missing). These rules come from the game text and Craft of Exile's 1.0 data ([beta site](https://beta.craftofexile.com/?game=poe2)). The Bloodforged mods a Bloodvial can give come from the game files (`data/bloodforged.json`): each spawns only on the item types its spawn tags allow (rings get the 5 ring mods, boots the 3 boots mods; claws, axes, flails, shields and foci get none, so the advisor suggests no Bloodvial there), and the advisor lists them with an equal chance each: their real weights are hidden (PoE2's game files give every mod weight 1). Craft of Exile's 1.0 data lists 17 of them (bow, quarterstaff, body armour, gloves, boots, sceptre and belt mods) on every item class; the game files don't, so we follow the game files. Bloodforged mods aren't target mods, so they don't count in the odds.

**Forgemaster's Bench** (Act 3; called Reforging Bench before 1.0, a name that now belongs to Varric's Forgemark bench): 3 items of the same base and rarity in, 1 random unidentified item of that base out; the lowest item level stays. For a failed rare or magic item the advisor shows the chance that the new item is worth working on: a core mod of the goal plus two target mods in all. It's exact, computed over every weighted order of a fresh roll, and assumes a rare comes out with 4 mods ([maxroll's guide](https://maxroll.gg/poe2/resources/reforging-bench-guide): a 3-mod rare comes out with 4).

## 6. Cost
Prices come from poe.ninja every 15 minutes and are cached on disk for offline use. Each step shows its material cost and the **expected cost per hit** (cost ÷ odds).

## 7. Routes
`data/routes.json` holds step-by-step routes per slot from cheap to expensive, each with a `source`. The app marks the step your item is on. Values that come from guides rather than game data are labelled `community`, `derived from rules` or `unverified`.

## 8. Target item → route
On the Craft page, under *Make the item I want*, paste a screenshot of an item (Win+Shift+S, then Ctrl+V anywhere on the page), pick an image file, or enter its text. Windows' built-in OCR (`Windows.Media.Ocr`) reads the image on your computer; the app rebuilds the item text (base by name, mods matched to the game's mod lines, common misreads such as "%" read as "96" fixed) and you can correct it before building the route.

The route follows the 1.0 meta crafts:
1. **Base:** a white base of that type at the item level the best target tier needs. A fractured target mod means buying a base with it fractured.
2. **Magic stage:** Transmute on fresh bases until a target lands, then Augment the other side. The orb tier (plain, Greater, Perfect) is the one with the lowest expected cost.
3. **Rare:** a Greater Essence when one gives a target at its tier or better (the hardest one to slam), else a Regal.
4. **Slams:** Exalts with the side omen while the other side still has room; two at once with Omen of Greater Exaltation where that is cheaper.
5. **Last slot:** a desecration when cheaper (3 options to pick from, and a miss costs only Annul + Omen of Light). Lich mods use their bone and Lich omen.

Untick a target to take whatever lands in its slot: asking for every exact tier is what makes a route expensive, and a note names the step that carries most of the cost. The shopping list adds up each step's items over its expected tries (every Augment miss needs a new base and Transmute).

Each step shows its chance (game spawn weights; a target counts at its tier or better), the tries it takes and the expected cost. That cost roughly includes undoing a miss (Annul with the side omen); the base price is not included. Perfect Essence and Bloodvial steps are listed without exact odds where the rules leave a choice to the player.

## 9. The item you have → what you want
*Change the item I have* on the Craft page starts from a rare item instead of a white base. You choose the mods that stay and the ones you want; a slot left on "anything" may hold whatever lands there.

Every orb can also take a mod you want to keep, so this isn't a fixed list of steps. The engine (`craft/rework.rs`) goes through every state the item can be in (which wanted mods are on it, how many others on each side, whether its desecrated and crafted slots are free) and finds the action with the lowest expected cost in each, everything that follows a miss included. It weighs:
- Exalts (every tier, side omens, Omen of Greater Exaltation), Annuls and Chaos Orbs with their side omens;
- Omen of Whittling, only for the item as pasted: the levels of mods that come later aren't known in advance;
- Perfect and special essences and Alloys with Crystallisation omens;
- bones with Necromancy, Lich and Echoes omens, a miss undone with Annul + Omen of Light. A bone needs an open slot here: on a full item it would delete a random mod.

A lower tier of a wanted mod blocks it until it is removed. Fracturing Orbs, Forgemarks and the Reforging Bench are not weighed; the item check suggests those. The steps shown are the order when things go well, and the cost of each is what it takes on average until it lands, so they add up to the total. Currency without a price is left out and named in the notes.

## Fixing the data
Wrong route, missing essence, better goal for a slot? Most fixes are JSON edits in `data/`: see [CONTRIBUTING.md](../CONTRIBUTING.md#craft-data). `cargo test` checks that every family name you use exists.
