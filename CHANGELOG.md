# Changelog

All notable changes are listed here. Versions follow [Semantic Versioning](https://semver.org).

## 0.9.0 (2026-12-25)

- **Change the item I have** (Craft page): paste a rare item, even one with all six mods, say which mods stay and pick what you want instead of the others, with the lowest tier you accept. The app works out the way there that costs least on average: Annul, Chaos with Erasure or Whittling, side-omen Exalts, essences and bones are weighed against each other, and so is the risk that an orb takes a mod you want to keep. You get the steps with their chance and cost, what to do on a miss, the average shopping list (skip what you don't have), what the same item would cost from a white base, and a trade search for the finished one. Fractured mods are safe; a mod that can't be made again is kept out of danger where possible.
- Fixed: the AI assistant answered every question with "API 400 … not accessible to our user agent: ['reddit.com']". Reddit no longer lets Claude's web search in, so it is off the search list, and if another site does the same the assistant searches the remaining ones instead of failing.

## 0.8.0 (2026-12-24)

- **Turkish game client:** items copied from the game in Turkish are now read, in the item check, the craft route, the comparison and the assistant. The app turns them into the English text with the game's own wording. A line it doesn't know stays as copied.
- **Your resistances:** the Item page adds up the fire, cold, lightning and chaos resistance of the items you saved as worn, takes off the penalty of your act (or endgame maps) and shows what is missing to 75%. The comparison shows how the totals change if you put the new item on (once at most two slots are empty).
- **Weapon DPS:** a copied weapon shows its DPS, split into physical, elemental and chaos, and what it would be at 20% quality.
- Fixed: "Fractured Item", a skill the base grants (wands, sceptres, shields) and usage or flavour lines of detailed copies were counted as modifiers, so an item could look fuller than it is.
- Fixed: "Unidentified (Tier 2)" wasn't recognised as unidentified, and an item you can't use yet lost its name and base.

## 0.7.0 (2026-12-24)

- **New look:** a night-blue theme, and the answer first: one or two words in large type (Wear it, Sell, 1 deadly mod), the reasons under it.
- **Compare with what you wear:** press *I'm wearing this* on an item, and later ones for that slot get *Wear it / Your call / Keep yours* with every stat gained and lost. Two rings are kept, and the new one is compared with the one it improves most. It compares the numbers on the two items, not your build's damage.
- **Waystones your way:** mark a modifier *Deadly* or *Fine* and the app remembers it on every later Waystone.
- **Waystone search builder:** pick modifiers to avoid or want and the lowest tier, and copy the text into the stash search.
- **Leveling:** the next thing to do in your act in large type, and a checklist per act. If you turn it on, the app follows your act from the game's log file (read only, off by default, nothing is sent).
- **Home page:** the app opens on "What do you want to do?" with a button for each question: is this item worth anything, should I run this Waystone, how much is my drop, what do I turn my currency into, craft, make currency, level, progress in endgame, find items at vendors, ask. Each one opens the right page.
- **Item:** the verdict and the three best steps come first; the mod table, missing mods, craft routes and the other steps open on a click. **Try a sample item** (or Waystone) shows how it works without the game.
- **Craft** has two separate tools: *Make the item I want* and *Which mods can roll?*. Ctrl+V works anywhere on the page, with a screenshot or item text. A mod the app doesn't recognise is named above the route.
- **Prices** replaces the Mechanics and Profits tabs, and one search looks through every category.
- **Guide:** long source lists are closed until you click them. **Assistant:** the question box comes first. **Settings** moved to the top bar. Pages say in a line what they are for.
- Home warns when a shortcut doesn't work because another program holds it, with a button to change it.
- Fixed: ticked options in Settings looked crossed out; the leveling guide scrolled sideways; the budget label was empty on mid-budget craft routes.

## 0.6.0 (2026-12-20)

- **What to start from:** every craft route now lists the items worth starting with, each with a trade search: a magic base that already has the mod the route fishes for, a base with the hardest mod fractured, a white base with an extra socket, or a plain white one. Bought starts show the price they are worth, and the route can be rebuilt from the fractured base.
- **Vendor search:** Guide → Leveling has a vendor search builder. Tick what you want (movement speed, resistances, +skill levels, life…) and copy the text into the vendor window's search box: it highlights the items with any of them. Each piece is checked against every modifier in the game data so it only matches its own stat.
- **Skip a currency in a craft route:** press *skip* next to an orb, omen or bone in the shopping list and the route goes another way without it (you don't have it, or won't buy it). The list is remembered; press the name under the list to use it again. When no route works without it, the normal route stays with a note.
- Item analysis knows rune-warping runes too: gloves with a Marksman mod (Kolr's Hunt) or another rune's mod are read with that rune socketed, so the mod is no longer unknown and the next steps count its pool.
- **Waystone check:** copy a Waystone and press the item hotkey: each modifier is marked deadly / hard / annoying / fine with the reason (maximum resistances, less recovery, crit…), and the Waystone gets AVOID / CAREFUL / RUN IT. A stash search string that highlights Waystones without deadly modifiers comes with it. Two ticks on the card fit it to your build: an Energy Shield build counts poison, bleeding and extra chaos as deadly; resistances below 75% count extra elemental damage and penetration as deadly. Modifier texts are from poe2db's 1.0 Waystone and Desecrated Waystone lists; danger levels follow the endgame guide.
- **AI assistant uses the craft engine:** asked how to craft an item, it now calls the app's own route (the same steps, odds and average cost as the Craft tab, checked against Craft of Exile) instead of guessing from web guides, and reminds you when buying the finished item may be cheaper.
- **Your build for the assistant:** write it once on the Assistant tab (e.g. "Gas Arrow Infiltrator, 2k ES, T15 maps, 20 div budget") and every answer is fitted to it.
- The assistant shows what it is doing while it works (searching the web for…, reading the craft engine, the guides), instead of a blank wait.
- **In-game assistant hotkey** (Ctrl+Shift+X, changeable in Settings): Ctrl+C over an item in game, press it, and the assistant opens with that item and a ready question (sell or craft, steps and cost). The clipboard is read once per press; nothing is sent until you press Enter.

## 0.5.3 (2026-12-17)

- **Target item → craft route** (Craft tab): paste a screenshot of an item you want, pick an image, or enter its text. The app reads it with Windows' built-in OCR (on your computer, nothing uploaded) and lists the route from a white base: the base and item level to buy, Transmute/Augment, essence or Regal, side-omen Exalts (Greater Exaltation where cheaper) and a final desecration, with each step's chance, tries and expected cost.
  - A Perfect Essence step adds a filler mod on its side first (Exalt) and prices the chance it removes a target instead; a desecration can fill any open slot when it is cheaper than a slam (from Arkk's 1.0 sword craft).
  - Bases without known weights (swords, axes...) count mod families instead of showing no chance.
  - The Perfect (or special) Essence goes last: on a full item it has to take a mod of its own side, so no Crystallisation omen is needed (from FGKorbyn21's 1.0 sword and Arkk's boots crafts).
  - A hybrid mod's two lines (plain copy or screenshot) count as one target; two lines of one family keep the better one.
  - When one step carries most of the cost, a note names the mod: a tier lower is far cheaper.
  - An item of level 35 or lower with tiers above its level is read as a 1.0 Upgrading Forgemark craft: the route aims one tier lower (a Greater Essence can give it) and ends with Crimson Copper/Leather/Silver on those mods and the Reforging Bench, instead of asking for a level-65 base (from CaptainLance9's 1.0 leveling daggers).
  - Below item level 40 the route uses a plain bone, not an Ancient one: an Ancient bone only offers mods of level 40 or more.
  - Omen of Catalysing Exaltation now shows odds: Craft of Exile gives the mods of the quality's type 5 times their weight at 20% quality.
  - Buy or craft: type the price of the finished item on trade (ex or div) under the route, and it is set against the route's average expected cost, with which is cheaper and by how much. The craft cost is an average: luck moves it both ways.
  - Rune-warping runes: a target with a mod only a socketed rune lets the item roll (Kolr's Hunt: +2 Projectile Skills and other Marksman mods on gloves; Katla's Gloom, Uhtred's Sidereus, Vorana's Carnage, Medved's Tending, Thrud's Might) starts with socketing that rune, and the odds include its mods. Pools and weights from Craft of Exile (from Flower's 1.0 gloves craft).
  - Runes: a Masterwork Rune turns a socketed Greater rune into its Perfect version (Sheepishly's 1.0 bow).
  - An amulet's Bloodforged mod that only Bloodvial of Sevira gives now gets Sevira in the route, not Rithva (it showed a 0% chance).
  - Screenshot reading copes better with small or compressed images: a garbled tier range after a value is dropped, a short line with one misread word ("28% INCREASED SPtQIT") is matched, and a line that lost its value goes when another reading has it.
  - An essence's tier is read from its exact ranges: overlapping tiers made some Greater Essences look a tier lower than they are, so routes used a Regal or slam where the essence already gives the mod (life on jewellery, chaos resistance, flat physical).
  - Screenshots are read three times (enlarged 2× and 3×, and with dim text brightened) and the readings merged: a coloured line or digit one reading loses another keeps. A line misread in two words ("APPUES TO ELEMENTAL DAMACE") is still matched, and a line that starts with its value no longer fails the match (Arkk's 1.0 Warlord Cuirass now reads 6/6 mods).
  - Advisor: the Fracturing Orb step says to remove weak mods first when the item has more than 4 fracturable mods (Annul + side omen, or Chaos + Omen of Whittling), and shows the better odds.
  - A missed slam also suggests one Greater Forgemark on the bad mod (league mechanics on): only that mod rerolls, and the item comes out fractured, so it works once per item.
  - A button searches the finished item on the trade site (its target mods): buying it is often cheaper than crafting it.
  - Untick a target mod to take whatever lands in its slot: the route stops aiming for it and gets cheaper. A shopping list adds up what the route needs (bases, orbs, omens, bones) over the expected tries.
  - Essence of Hysteria/Delirium/Horror/Insanity count as the way to their mod (e.g. 30% movement speed on boots) when they give it at its value or better; like a Perfect Essence they are the item's one crafted mod, so no Greater Essence goes before them (from Arkk's 1.0 boots craft).
  - **Alloys** (Runes of Aldur; Expedition is core in 1.0): a target mod only an Alloy gives (e.g. attack speed on a ring from Swift Alloy, elemental penetration on gloves from Prismatic Alloy) is routed through that Alloy with a Crystallisation omen, like a Perfect Essence. Celestial and Transcendent Alloy's two-line mods count as one. An item holds one crafted mod, so a second Alloy or Perfect Essence target gets a note.
  - A **Sanctified** target (Divine Orb + Omen of Sanctification) gets that as its last step: each mod value is multiplied by 0.78–1.22 and the item is locked. The "Sanctified" line is no longer read as an unknown mod.
  - When the costliest step is a long-odds slam whose try costs more than a Hinekora's Lock, a note suggests the Lock: it previews the next currency's result (omens included), so a bad preview can be cleared cheaply instead of spent.
  - Fixed: a target no slam can bring (e.g. one that shares a mod group with another target) no longer gets a 0 % desecration step and an infinite total. Two targets of one mod group (a staff's +level of Cold and Chaos Spell Skills) are named as such instead of "don't roll from slams". A text that rolls on both sides (an amulet's prefix and suffix Rarity of Items found) keeps both lines.
  - Advisor: the desecrate/essence cycle can close with the cheapest Alloy or corrupted essence of that side, not only a Perfect Essence (SaVeQ's 1.0 tech).
  - Bases whose implicit changes room per side (Absent Amulet 2/2, Penumbra Ring 5/1, Dusk/Gloam/Tenebrous …) now count that room in the advisor and in routes; `tools/moddb-gen` writes it from the base implicits.
  - Routes: a bone needs a rare item, so a route whose slam targets all came in the magic stage now makes it rare with a plain Regal first. When the Necromancy omen on every bone try costs more than filling the other side once (Exalt + that side's Exaltation omen), the route fills it instead (SaVeQ's 1.0 belts).
  - Advisor: with only one side open a bone can only go there, so the Desecrate step no longer adds a Necromancy omen.
  - Desecration odds follow Craft of Exile's model: 1 to 3 of the 3 Well of Souls options are exclusive desecrated mods (80/15/5 %), the rest normal mods by weight, and a Lich omen guarantees one option from its Lich. Routes and the advisor counted all 3 as exclusive before, so exclusive targets read about 2.5 times too likely. The normal options are drawn without replacement like Craft of Exile does (a drawn family leaves the pool), and its exclusive mods all weigh 1 there, as the engine assumes.
  - Routes: a Greater Essence counts when its own range covers the target's values, though its middle maps to a lower normal tier (Greater Essence of Abrasion for "Adds 24 to 33 Physical Damage" on a bow). The bone step for a normal mod can fill the other side with Exalts first instead of a Necromancy omen on every try (Sheepishly's 1.0 bow).
  - Routes: before a Perfect or corrupted essence, plain Exalts fill the other side when cheaper than the Crystallisation omen; on a full item the essence must take a mod of its own side (maxroll; Arkk's 1.0 boots).
  - Routes: a tooltip line that sums two mods (a screenshot or plain copy shows equal stats as one line, "137% increased Energy Shield" = the % mod + the Energy Shield / Life hybrid) is split back into both mods, with a note (Fre drik's 1.0 helmet).
  - Routes: the magic stage is built two ways, fishing for any target or for the one that would cost most to slam later, and the cheaper route is kept (MinionCasualMaster's 1.0 +4 minion sceptre). Each fresh base of the Transmute stage now counts at 1 ex when the price list has none (white high-level bases sell for 1 to 30 ex, FGKorbyn21). Past 200 bases the step says to buy the magic base on trade.
  - Screenshot to recipe: a mod line cut off at the image's right edge is completed when one mod line of the base starts with it, one cut at the left edge or with a misread word when one mod line ends with it (up to 2 letters off); a lost decimal point is put back on mods with decimal ranges (284 → 28.4); a "+" read as "." is fixed; a mod line whose value OCR lost is kept and shown as unread instead of dropped (tested on tooltips from Sheepishly's, Arkk's and MinionCasualMaster's 1.0 videos).
  - Advisor: Essence of the Abyss + the side's Crystallisation omen as a junk remover before a desecration: it removes a random mod of that side and leaves the Mark of the Abyssal Lord, which the next bone turns into a desecrated mod of level 40% of the item level or more (MazBro's 1.0 chest; poe2wiki).
  - Spawn weights for one- and two-handed swords and axes, claws, daggers, flails and the STR/DEX/INT armour bases, which Craft of Exile's main data leaves at a placeholder: taken from its beta's PoE2 1.0 data (checked class by class against the page; where the main data has weights the two agree, 151 of 155 on maces). Chances and costs on these bases now follow real weights instead of counting families, so a T1 roll like 170% increased Physical Damage on a sword reads as the rare hit it is.
  - PoE2 1.0 weight changes from the same beta data: the +skill level tiers on weapons are rarer (maces, bows, crossbows, quarterstaves, talismans, spears; +4 minion levels on a sceptre now 100 instead of 250), Energy Shield Recharge on DEX/INT and STR/INT body armour is twice as common, and the lightning staff's spell damage and mana hybrid has its tiers in order. 56 of our mod groups now equal Craft of Exile 1.0 exactly; the rest differ only in mods our data lacks or where the beta has placeholders.
- **Forgemark instead of Omen of Light** for a bad desecrated mod: a marked mod stops counting as desecrated, so another bone can go on for a fraction of the price (the mark turns into a random fractured mod at the bench; a bone on a full side can delete one of its mods). Upgrading Forgemarks also go past what the item level allows (from Keyson's 1.0 video).
- The Upgrading Forgemark step now marks every valuable mod below the top tier in one go, essence and desecrated mods included: the bench reforges an item once (from GhazzyTV's 1.0 crafting currency video).
From 1.0 craft videos (GhazzyTV, SaVeQ, P4wnyhof, Belton, MazBro, XTheFarmerX, Raxxanterax):

- **Omen of Putrefaction:** for a rare with no useful mods on a good base (item level 65+), a bone with this omen replaces every mod with up to 6 hidden mods (pick one of 3 each) and corrupts the item. No odds: the mod count and weights are unknown.
- **Regal Orb:** on a magic item with an open side it now warns to Augment first and ranks lower.

- **Desecrate/essence cycle:** when every mod of a full side but one is fractured (common after a reforge), the advisor suggests the cycle: bone + side Necromancy omen replaces that mod, a Perfect Essence of that side can only remove the desecrated mod again. It shows the cost per cycle and the chance one of the 3 options fits.
- **Upgrading Forgemark** (Crimson Copper / Leather / Silver, item level 35 or lower): new leveling step that raises a target mod one tier at the Reforging Bench.
- **Desecrate step:** when nothing in the bone's pool fits the goal, it drops below the steps that can hit.
- **Omen of Catalysing Exaltation (rings, amulets):** new step naming the catalyst whose quality favours the largest share of your target mods (tags from the game files). The size of the boost is in neither the game files nor Craft of Exile, so it shows no odds.

## 0.5.2 (2026-12-16)
- **Bench names fixed:** the 3 → 1 bench (essences, runes, catalysts, soul cores, emotions, 3 items of one base) is the **Forgemaster's Bench** in Act 3. The 1.0 patch notes renamed it from Reforging Bench, and "Reforging Bench" now means only Varric's Forgemark bench. 0.5.1 had this backwards (maxroll's guide still uses the old name).
- **Essences:** 3 of the same essence give 1 random essence (rarely a Greater), not the next tier. The Opportunities tab no longer shows Lesser → normal or normal → Greater essence profits that don't exist.
- **Odds no longer pretend to be weighted where nothing is known:** Craft of Exile has only placeholder weights (every tier 1) for swords, axes, claws, daggers, flails and STR/DEX/INT armour, so those bases now show plain family counts ("3/12") instead of odds that counted tiers.
- **Chaos + Omen of Sinistral/Dextral Erasure:** new step with its exact chance that a weak mod on that side goes and a target mod comes.
- **Desecration pool and Lich omens:** the desecrate step now shows the bone's pool for the open side (from the game files) and the chance that one of the 3 options fits; for weapons and jewellery it suggests Omen of the Sovereign / Liege / Blackblooded when that Lich's pool fits better. Desecrated weights are hidden, so the mods are assumed equally likely.
- **Omen of Greater Exaltation:** the two-mod step now has its exact chance that at least one of the two mods is a target (the pool shrinks after the first), compares Exalted, Greater and Perfect Exalted Orbs and a side omen, and suggests the cheapest per success. Before, it showed the one-mod chance.
- **English:** the simple advice for uniques and unknown bases, and its warnings, now follow the language setting.
- **Forgemark tier by cost:** the reforge step works out the odds for each Forgemark tier the item allows (plain up to item level 64, Greater, Perfect) and picks the cheapest per success, or the best odds when prices are missing; it shows the comparison. Before, the tier came from item level alone.
- **Trade search:** resistance mods become the trade site's pseudo totals (total elemental, total chaos resistance), so items with the same total spread over other resistance mods match too.
- **Links:** the item card links the item's poe2db page, and craft route sources open in the browser.
- **Unique prices:** a copied unique now shows poe.ninja's price for its base (plain or Runemastered) and corruption, with the listing count, and a warning when listings are few or no line matches.
- **About:** the data sources and privacy texts mention Craft of Exile weights and the optional AI assistant.
- **Bloodvials:** the chance of each Bloodforged mod is now labelled as assumed equal; the game files say which mods can come, not how likely each is.

## 0.5.1 (2026-12-16)
- **Craft engine checked against Craft of Exile on 2,100 random items over every base.** Fixes from it: mods that share a mod group (chill, freeze and shock duration; spell level lines) or block each other by tag (one element's line on caster weapons) no longer show up together; Greater and Perfect currency count only tiers at their minimum modifier level, so their odds differ from a normal orb; Chaos + Omen of Whittling counts the odds after the removal, so a full item gets odds too.
- **All 2,100 Craft of Exile checks now match** (150 couldn't run before: Craft of Exile's page can't open its STR/DEX/INT armour bases and breaks on daggers; the checker now works around both). Every mod in our database now has a weight: the STR/DEX/INT gloves' Critical Hit Chance was missing because Craft of Exile has a different mod there.
- **Bloodvials:** the reforge step lists the Bloodforged mods a Bloodvial can give on that item (from the game files' spawn tags) and the chance of each, assumed equal because the real weights are hidden. No Bloodvial is suggested on claws, axes, flails, shields or foci, which have none. The "+1 Charm Slot" belt route now shows it is one of 8 possible mods.
- **Forgemark reforge odds:** the reforge step now shows the exact chance that at least one new fractured mod is a target mod (each mark rolls on its own side, Greater 35+ / Perfect 50+). Rules checked against the game text and Craft of Exile's 1.0 data: plain Forgemarks up to item level 64, Upgrading ones up to 35, Bloodvials suffix only and from item level 65, Bloodvial of Komaki on weapons only (not quivers).
- **Reforging Bench:** for a failed rare or magic item the advisor now suggests reforging three of the same base, with the exact chance the new item is worth working on.
- **Bench recipes:** the 3 → 1 catalyst, soul core and essence recipes are on the Reforging Bench, not the Forgemaster's Bench; catalyst and soul core are now confirmed for 1.0.

## 0.5.0 (2026-12-15)
- **Weighted craft odds:** the chance shown for each craft step now uses real mod spawn weights instead of counting mod families. PoE2's game files have none, so they come from [Craft of Exile](https://www.craftofexile.com/weightings), measured by the community; they cover nearly every base (99.9 % of mods). Steps say *weighted*; bases without known weights still show a family count. Checked against Craft of Exile's calculator.
- **Data checked against 1.0:** league mechanics, currency conversions, craft routes and targets and the four guides were re-checked against 1.0 sources and corrected where they were out of date (for example: campaign is 6 acts with no Interludes, wand +4 spell-level tier at ilvl 75, Flux resist-swap route, which Citadel drops which Crisis Fragment, Currency Exchange opens in Act 4). Essence values were largely out of date and now match 1.0 (Body, Sorcery now gives *more* spell damage, Seeking, Alacrity, Hysteria, Infinite and more), so Essence of Sorcery is suggested again. A new **Reforging** mechanic shows the league's Forgemarks and Bloodvials with live prices.

## 0.4.0 (2026-12-15)
- **Guide** (new tab): what experienced players know, gathered from sourced PoE2 1.0 guides, in Turkish and English. Four parts: **Making currency** (strategies by budget with steps, pitfalls and live prices of what you farm), **Endgame** (a roadmap from your first map to pinnacle bosses that you tick off, readiness targets, atlas tips, map mods to avoid, bosses), **Leveling and builds** (act by act what not to miss, beginner-friendly builds with guide links, gear checks) and **Loot** (loot filter, what to always pick up, what makes a rare valuable per slot, bases and uniques worth keeping). Every entry names its sources; anything resting on few sources is labelled. Search covers all four.
- **AI assistant** (new tab, optional, off until you add a key): a PoE coach on Claude (`claude-opus-5-5`) that answers your questions in Turkish or English. It searches a fixed list of PoE sites (wiki, poe.ninja, official site, build sites, Reddit), looks at live prices, the item you last copied and the built-in guides, and shows its sources. It runs on **your own Anthropic API key**, billed to your account; the key is kept in Windows Credential Manager, not in a file. Nothing is sent until you ask a question.

## 0.3.0 (2026-12-15)
- **New name:** Exile Rehber is now **PoE Companion**. Settings from 0.2.0 are not carried over (the app's data folder moved with the new name).
- **Updates in the app:** the app checks GitHub Releases a few seconds after it starts and every hour. When a new version is out, Settings → About shows it with an **Update** button: one click downloads it, checks its signature, installs it and reopens the app. Nothing is downloaded until you click.
- **What's new:** after an update the app shows once what changed in the new version.
- **Bug reports:** Settings → About has **Report a bug** (opens a GitHub issue form), **Copy diagnostics** (app version, Windows, price and data status and the last log lines, with your Windows user name hidden) and **Open log folder**. The app keeps its own log of errors and crashes (about 1 MB); nothing is sent by itself.
- **One copy at a time:** starting the app again brings the open window forward.
- **Language:** a fresh install starts in Turkish when Windows is set to Turkish and in English otherwise (Settings → General → Language).
- **Installer:** installs for the current user without admin rights, with English and Turkish wizards, its own artwork and a new icon.
- **Security:** a stricter content security policy for the window.
- **For contributors:** the game logic is its own crate (`crates/poe-core`) with no Tauri dependency; CI checks formatting, clippy, the tests and the UI's JavaScript, and starts the real app to open every tab. Releases are built and signed on GitHub Actions from a version tag. New docs: contributing, security policy, code of conduct, third-party notices and user guides in `docs/`.

## 0.2.0 (2026-12-15)
- **Craft advisor:** copy an item and press the shortcut to see a sell / craft / vendor verdict, every mod with its tier and roll, the next best craft steps with their odds and live costs, the mods still missing for your target and step-by-step craft routes.
- **Craft planner** (new tab): pick a slot, target and base to see which mods can roll at your item level and the easiest route to make it.
- **Trade search:** one click opens the official trade site with your item's good mods filled in.
- **Settings:** language (Turkish / English), league, both shortcuts, league mechanics and always on top.
- Onboarding card, About section with privacy notes and sources.
