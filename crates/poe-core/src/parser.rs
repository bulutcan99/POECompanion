//! POE2'de Ctrl+C (basit) ve Ctrl+Alt+C (gelismis) ile kopyalanan item metnini cozer.
//! Ingilizce istemci metnini okur; Turkce istemcininkini once `turkish::to_english` cevirir.

use serde::Serialize;

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
pub enum Rarity {
    Normal,
    Magic,
    Rare,
    Unique,
    Currency,
    Gem,
    Other,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
pub enum Affix {
    Prefix,
    Suffix,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
pub enum ModSource {
    Explicit,
    Implicit,
    Rune,
    Enchant,
    Desecrated,
    Fractured,
    Crafted,
}

#[derive(Debug, Clone, Serialize)]
pub struct ItemMod {
    pub text: String,
    pub source: ModSource,
    pub affix: Option<Affix>,
    pub tier: Option<u8>,
    pub name: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ParsedItem {
    pub item_class: String,
    pub rarity: Rarity,
    pub name: String,
    pub base_type: String,
    pub item_level: Option<u32>,
    pub quality: Option<u32>,
    pub stack_size: Option<u32>,
    pub corrupted: bool,
    /// Divine Orb + Omen of Sanctification: every mod value multiplied by 0.78-1.22, the item locked
    pub sanctified: bool,
    pub unidentified: bool,
    pub mirrored: bool,
    /// Ctrl+Alt+C ile kopyalandiysa true: prefix/suffix ve tier bilgisi vardir.
    pub advanced: bool,
    pub mods: Vec<ItemMod>,
}

impl ParsedItem {
    pub fn explicit_mods(&self) -> impl Iterator<Item = &ItemMod> {
        self.mods
            .iter()
            .filter(|m| matches!(m.source, ModSource::Explicit | ModSource::Desecrated | ModSource::Fractured | ModSource::Crafted))
    }

    pub fn is_gear(&self) -> bool {
        matches!(self.rarity, Rarity::Normal | Rarity::Magic | Rarity::Rare | Rarity::Unique) && self.item_level.is_some()
    }
}

const SEPARATOR: &str = "--------";
const CANNOT_USE: &str = "You cannot use this item";

/// A section of its own that marks the item's state, not a modifier.
fn is_flag(line: &str) -> bool {
    matches!(line, "Corrupted" | "Sanctified" | "Mirrored" | "Split" | "Fractured Item") || is_unidentified(line)
}

/// "Unidentified", also "Unidentified (Tier 2)".
pub fn is_unidentified(line: &str) -> bool {
    line == "Unidentified" || line.starts_with("Unidentified (")
}

/// Mod olmayan, bilgi amacli satirlar.
const NOISE_PREFIXES: &[&str] = &[
    "Place into",
    "Right click",
    "Right-click",
    "Can be used",
    "Shift click",
    "Travel to",
    "Note:",
    "Requires",
    "Requirements",
    "Sockets:",
    "Item Level:",
    "Quality",
    "Stack Size:",
    "Level:",
    "Charm Slots:",
    "Spirit:",
];

const SOURCE_TAGS: &[(&str, ModSource)] = &[
    ("(implicit)", ModSource::Implicit),
    ("(rune)", ModSource::Rune),
    ("(enchant)", ModSource::Enchant),
    ("(desecrated)", ModSource::Desecrated),
    ("(fractured)", ModSource::Fractured),
    ("(crafted)", ModSource::Crafted),
];

fn first_number(s: &str) -> Option<u32> {
    let digits: String = s
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|c| c.is_ascii_digit() || *c == ',' || *c == '.')
        .filter(|c| c.is_ascii_digit())
        .collect();
    digits.parse().ok()
}

fn parse_rarity(s: &str) -> Rarity {
    match s.trim() {
        "Normal" => Rarity::Normal,
        "Magic" => Rarity::Magic,
        "Rare" => Rarity::Rare,
        "Unique" => Rarity::Unique,
        "Currency" => Rarity::Currency,
        "Gem" => Rarity::Gem,
        _ => Rarity::Other,
    }
}

/// `{ Prefix Modifier "Hale" (Tier: 3) — Life }` gibi gelismis basliklari cozer.
fn parse_advanced_header(line: &str) -> (ModSource, Option<Affix>, Option<u8>, Option<String>) {
    let source = if line.contains("Implicit") {
        ModSource::Implicit
    } else if line.contains("Desecrated") || line.contains("Unrevealed") {
        ModSource::Desecrated
    } else if line.contains("Fractured") {
        ModSource::Fractured
    } else if line.contains("Rune") {
        ModSource::Rune
    } else if line.contains("Enchant") {
        ModSource::Enchant
    } else {
        ModSource::Explicit
    };
    let affix = if line.contains("Prefix") {
        Some(Affix::Prefix)
    } else if line.contains("Suffix") {
        Some(Affix::Suffix)
    } else {
        None
    };
    let tier = line.find("Tier:").or_else(|| line.find("Rank:")).and_then(|i| first_number(&line[i..])).and_then(|n| u8::try_from(n).ok());
    let name = line.split('"').nth(1).map(str::to_string).filter(|s| !s.is_empty());
    (source, affix, tier, name)
}

fn strip_source_tag(line: &str) -> (String, Option<ModSource>) {
    for (tag, src) in SOURCE_TAGS {
        if let Some(stripped) = line.strip_suffix(tag) {
            return (stripped.trim().to_string(), Some(*src));
        }
    }
    (line.to_string(), None)
}

pub fn parse(raw: &str) -> Result<ParsedItem, String> {
    let text = raw.replace("\r\n", "\n");
    let sections: Vec<Vec<&str>> = text
        .split(SEPARATOR)
        .map(|s| s.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>())
        .filter(|s| !s.is_empty())
        .collect();

    let header = sections.first().ok_or_else(|| "Bos metin: oyunda item'in uzerine gelip Ctrl+C (veya Ctrl+Alt+C) yapin.".to_string())?;

    let mut item_class = String::new();
    let mut rarity = None;
    let mut names = Vec::new();
    // "You cannot use this item..." pushes the name into a section of its own
    let unusable = header.iter().any(|l| l.starts_with(CANNOT_USE));
    let more: &[&str] = if unusable { sections.get(1).map_or(&[], Vec::as_slice) } else { &[] };
    for line in header.iter().chain(more) {
        if let Some(v) = line.strip_prefix("Item Class:") {
            item_class = v.trim().to_string();
        } else if let Some(v) = line.strip_prefix("Rarity:") {
            rarity = Some(parse_rarity(v));
        } else if !line.starts_with(CANNOT_USE) {
            names.push(line.to_string());
        }
    }
    let rarity =
        rarity.ok_or_else(|| "Bu bir POE2 item metnine benzemiyor (\"Rarity:\" satiri yok). Ingilizce istemci gerekli.".to_string())?;
    let (name, base_type) = match names.as_slice() {
        [] => return Err("Item adi bulunamadi.".into()),
        [one] => (one.clone(), one.clone()),
        [.., n, b] => (n.clone(), b.clone()),
    };

    let mut item = ParsedItem {
        item_class,
        rarity,
        name,
        base_type,
        item_level: None,
        quality: None,
        stack_size: None,
        corrupted: false,
        sanctified: false,
        unidentified: false,
        mirrored: false,
        advanced: text.contains("{ ") && (text.contains("Modifier") || text.contains("Tier:")),
        mods: Vec::new(),
    };

    let mut ilvl_section: Option<usize> = None;
    for (i, sec) in sections.iter().enumerate().skip(1) {
        for line in sec {
            if let Some(v) = line.strip_prefix("Item Level:") {
                item.item_level = first_number(v);
                ilvl_section = Some(i);
            } else if line.starts_with("Quality") {
                item.quality = first_number(line);
            } else if let Some(v) = line.strip_prefix("Stack Size:") {
                item.stack_size = first_number(v.split('/').next().unwrap_or(v));
            } else if *line == "Corrupted" {
                item.corrupted = true;
            } else if *line == "Sanctified" {
                item.sanctified = true;
            } else if is_unidentified(line) {
                item.unidentified = true;
            } else if *line == "Mirrored" {
                item.mirrored = true;
            }
        }
    }

    // Modlar yalnizca "Item Level" bolumunden sonra gelir.
    let Some(start) = ilvl_section else {
        return Ok(item);
    };
    for sec in sections.iter().skip(start + 1) {
        if sec.len() == 1 && is_flag(sec[0]) {
            continue;
        }
        if item.rarity == Rarity::Unique && !item.advanced && sec.iter().all(|l| !l.chars().any(|c| c.is_ascii_digit())) {
            // Unique flavour text: rakam icermeyen bolum.
            continue;
        }
        let mut pending: Option<ItemMod> = None;
        for line in sec {
            if NOISE_PREFIXES.iter().any(|p| line.starts_with(p)) {
                continue;
            }
            if line.starts_with('{') {
                if let Some(m) = pending.take() {
                    item.mods.push(m);
                }
                let (source, affix, tier, name) = parse_advanced_header(line);
                pending = Some(ItemMod { text: String::new(), source, affix, tier, name });
                continue;
            }
            let line = line.strip_suffix(" — Unscalable Value").unwrap_or(line);
            let (text, tag) = strip_source_tag(line);
            let tag = tag.or_else(|| {
                if line.starts_with("Grants Skill:") {
                    Some(ModSource::Implicit) // comes with the base, takes no prefix or suffix
                } else if line.starts_with("Unrevealed") {
                    Some(ModSource::Desecrated)
                } else {
                    None
                }
            });
            match pending.as_mut() {
                // Gelismis mod: hibrit modlar birden fazla satirdir ama tek affix sayilir.
                Some(m) => {
                    if !m.text.is_empty() {
                        m.text.push('\n');
                    }
                    m.text.push_str(&text);
                    if let Some(t) = tag {
                        if m.source == ModSource::Explicit {
                            m.source = t;
                        }
                    }
                }
                // an advanced copy heads every modifier; a bare line there is flavour text or a usage note
                None if item.advanced && tag.is_none() => {}
                None => item.mods.push(ItemMod { text, source: tag.unwrap_or(ModSource::Explicit), affix: None, tier: None, name: None }),
            }
        }
        if let Some(m) = pending.take() {
            item.mods.push(m);
        }
    }
    item.mods.retain(|m| !m.text.is_empty());
    Ok(item)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIMPLE_RARE: &str = "Item Class: Rings
Rarity: Rare
Grim Coil
Sapphire Ring
--------
Requires: Level 40
--------
Item Level: 79
--------
+22% to Cold Resistance (implicit)
--------
+52 to maximum Life
+31% to Fire Resistance
+18% to Lightning Resistance
--------
Corrupted
";

    const ADVANCED_RARE: &str = "Item Class: Body Armours
Rarity: Rare
Doom Shell
Vile Robe
--------
Quality: +12% (augmented)
Energy Shield: 210 (augmented)
--------
Requires: Level 65, 121 Int
--------
Sockets: S S
--------
Item Level: 82
--------
+15% to Chaos Resistance (rune)
--------
{ Prefix Modifier \"Hale\" (Tier: 1) — Life }
+120(120-149) to maximum Life
{ Prefix Modifier \"Shimmering\" (Tier: 4) — Defences, Energy Shield }
+40(35-50) to maximum Energy Shield
+12(10-15)% increased Energy Shield
{ Suffix Modifier \"of the Kaleidoscope\" (Tier: 2) — Elemental, Resistance }
+12(11-13)% to all Elemental Resistances
";

    const CURRENCY: &str = "Item Class: Stackable Currency
Rarity: Currency
Breach Splinter
--------
Stack Size: 1,234/300
--------
Combine 300 Splinters to create a Breachstone.
--------
Shift click to unstack.
";

    #[test]
    fn simple_rare() {
        let it = parse(SIMPLE_RARE).unwrap();
        assert_eq!(it.rarity, Rarity::Rare);
        assert_eq!(it.name, "Grim Coil");
        assert_eq!(it.base_type, "Sapphire Ring");
        assert_eq!(it.item_level, Some(79));
        assert!(it.corrupted);
        assert!(!it.advanced);
        assert_eq!(it.mods.len(), 4);
        assert_eq!(it.mods[0].source, ModSource::Implicit);
        assert_eq!(it.explicit_mods().count(), 3);
    }

    #[test]
    fn advanced_rare() {
        let it = parse(&ADVANCED_RARE.replace('\n', "\r\n")).unwrap();
        assert!(it.advanced);
        assert_eq!(it.item_level, Some(82));
        assert_eq!(it.quality, Some(12));
        let ex: Vec<_> = it.explicit_mods().collect();
        assert_eq!(ex.len(), 3, "{:#?}", it.mods);
        assert_eq!(ex[0].affix, Some(Affix::Prefix));
        assert_eq!(ex[0].tier, Some(1));
        assert_eq!(ex[0].name.as_deref(), Some("Hale"));
        assert!(ex[1].text.contains('\n'), "hibrit mod tek affix olmali");
        assert_eq!(ex[2].affix, Some(Affix::Suffix));
        assert_eq!(it.mods.iter().filter(|m| m.source == ModSource::Rune).count(), 1);
    }

    #[test]
    fn currency_stack() {
        let it = parse(CURRENCY).unwrap();
        assert_eq!(it.rarity, Rarity::Currency);
        assert_eq!(it.name, "Breach Splinter");
        assert_eq!(it.stack_size, Some(1234));
        assert!(it.mods.is_empty());
    }

    /// Real copies; see tests/data/items/NOTICE.
    fn sample(name: &str) -> ParsedItem {
        let f = format!("{}/tests/data/items/ee2-{name}.txt", env!("CARGO_MANIFEST_DIR"));
        parse(&std::fs::read_to_string(f).unwrap()).unwrap()
    }

    #[test]
    fn state_lines_are_not_modifiers() {
        assert_eq!(sample("FracturedItem").explicit_mods().count(), 6);
        assert_eq!(sample("ItemAllTheModifierTypes").explicit_mods().count(), 6);
        for f in ["UnidTier", "UnidentifiedTier"] {
            let it = sample(f);
            assert!(it.unidentified && it.explicit_mods().count() == 0, "{f}: {:#?}", it.mods);
        }
        let it = sample("Unrevealed");
        assert_eq!(it.mods.last().map(|m| m.source), Some(ModSource::Desecrated));
    }

    #[test]
    fn a_skill_the_base_grants_takes_no_affix() {
        assert_eq!(sample("NormalShield").explicit_mods().count(), 0);
        assert_eq!(sample("WandRareItem").explicit_mods().count(), 4);
    }

    #[test]
    fn an_item_you_cannot_use_keeps_its_name() {
        let it = sample("CannotUse");
        assert_eq!((it.name.as_str(), it.base_type.as_str()), ("Hate Pelt", "Soldier Cuirass"));
    }

    #[test]
    fn notes_and_flavour_text_are_not_modifiers() {
        assert_eq!(sample("CharmQuality").explicit_mods().count(), 2);
        let it = sample("BloodMagicHelmet");
        assert_eq!(it.explicit_mods().count(), 5, "{:#?}", it.mods);
        assert!(it.mods.iter().any(|m| m.text == "Blood Magic"));
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse("merhaba dunya").is_err());
        assert!(parse("").is_err());
    }
}
