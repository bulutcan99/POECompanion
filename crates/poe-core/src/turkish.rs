//! Items copied from the Turkish game client, turned into the English text the rest of the app reads.
//!
//! Line by line with the game's own texts (`data/item_text_tr.json`): a modifier is translated only when it matches
//! a whole template, and its numbers are carried over as they are. A line the table doesn't know stays as copied
//! (the client itself shows some lines in English).

use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

const DATA: &str = include_str!("../../../data/item_text_tr.json");

#[derive(Deserialize)]
struct File {
    stats: Vec<(String, String)>,
    classes: HashMap<String, String>,
    bases: HashMap<String, String>,
    names: HashMap<String, String>,
    labels: HashMap<String, String>,
}

struct Table {
    /// (folded Turkish template cut at its numbers, the number each gap holds, English template)
    stats: Vec<(Vec<String>, Vec<usize>, String)>,
    classes: HashMap<String, String>,
    bases: HashMap<String, String>,
    /// Longest first, so "Asker Büyük Miğferi" wins over a shorter base inside it.
    bases_by_length: Vec<(String, String)>,
    names: HashMap<String, String>,
    labels: HashMap<String, String>,
}

/// Lower case, with every i the same letter ("İ", "I", "ı"); one char stays one char.
fn fold(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'İ' | 'I' | 'ı' => 'i',
            c => c.to_lowercase().next().unwrap_or(c),
        })
        .collect()
}

/// "a {0} b {1}" -> (["a ", " b ", ""], [0, 1])
fn cut(template: &str) -> (Vec<String>, Vec<usize>) {
    let (mut parts, mut idx) = (vec![String::new()], Vec::new());
    let mut rest = template;
    while let Some((before, after)) = rest.split_once('{') {
        let Some((n, tail)) = after.split_once('}') else { break };
        parts.last_mut().unwrap().push_str(before);
        idx.push(n.parse().unwrap_or(idx.len()));
        parts.push(String::new());
        rest = tail;
    }
    parts.last_mut().unwrap().push_str(rest);
    (parts, idx)
}

fn table() -> &'static Table {
    static T: OnceLock<Table> = OnceLock::new();
    T.get_or_init(|| {
        let f: File = serde_json::from_str(DATA).expect("item_text_tr.json");
        let folded = |m: HashMap<String, String>| m.into_iter().map(|(k, v)| (fold(&k), v)).collect::<HashMap<_, _>>();
        let stats = f
            .stats
            .into_iter()
            .map(|(tr, en)| {
                let (parts, idx) = cut(&fold(&tr));
                (parts, idx, en)
            })
            .collect();
        let bases = folded(f.bases);
        let mut bases_by_length: Vec<(String, String)> =
            bases.iter().filter(|(k, _)| k.chars().count() >= 4).map(|(k, v)| (k.clone(), v.clone())).collect();
        bases_by_length.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then(a.0.cmp(&b.0)));
        Table { stats, classes: folded(f.classes), bases, bases_by_length, names: folded(f.names), labels: folded(f.labels) }
    })
}

/// A number at the start of `s`: sign, digits, and the roll range an advanced copy adds ("+52(28-56)").
fn number(s: &str) -> Option<&str> {
    let b = s.as_bytes();
    let mut i = usize::from(matches!(b.first(), Some(b'+' | b'-')));
    let start = i;
    while i < b.len()
        && (b[i].is_ascii_digit() || (matches!(b[i], b'.' | b',') && i > start && b.get(i + 1).is_some_and(u8::is_ascii_digit)))
    {
        i += 1;
    }
    if i == start {
        return None;
    }
    if b.get(i) == Some(&b'(') {
        let end = s[i..].find(')')? + i;
        if s[i + 1..end].chars().all(|c| c.is_ascii_digit() || matches!(c, '-' | '+' | '.' | ',')) {
            i = end + 1;
        }
    }
    Some(&s[..i])
}

fn matches<'a>(line: &'a str, parts: &[String]) -> Option<Vec<&'a str>> {
    let mut rest = line.strip_prefix(parts[0].as_str())?;
    let mut nums = Vec::new();
    for p in &parts[1..] {
        let n = number(rest)?;
        rest = rest[n.len()..].strip_prefix(p.as_str())?;
        nums.push(n);
    }
    rest.is_empty().then_some(nums)
}

/// Writes the numbers into the English template; a "+" the template spells out isn't doubled.
fn fill(en: &str, idx: &[usize], nums: &[&str]) -> Option<String> {
    let (parts, order) = cut(en);
    let mut out = parts[0].clone();
    for (n, p) in order.iter().zip(&parts[1..]) {
        let v = nums[idx.iter().position(|i| i == n)?];
        // "%{0} maksimum oyuncu dirençleri" is copied as "%-9": the sign belongs to the number in both languages
        out.push_str(if out.ends_with('+') { v.strip_prefix('+').unwrap_or(v) } else { v });
        out.push_str(p);
    }
    Some(out)
}

/// The game's text markup, "[Fire|Ateş] Direncine" -> "Ateş Direncine".
fn plain(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some((before, after)) = rest.split_once('[') {
        let Some((inner, tail)) = after.split_once(']') else { break };
        out.push_str(before);
        out.push_str(inner.rsplit('|').next().unwrap_or(inner));
        rest = tail;
    }
    out + rest
}

/// "... (örtük)" -> ("...", " (implicit)")
fn split_tag(line: &str) -> (&str, String) {
    const TAGS: &[(&str, &str)] = &[
        ("implicit", "implicit"),
        ("örtük", "implicit"),
        ("rune", "rune"),
        ("rün", "rune"),
        ("enchant", "enchant"),
        ("fractured", "fractured"),
        ("desecrated", "desecrated"),
        ("kirletilmiş", "desecrated"),
        ("crafted", "crafted"),
        ("augmented", "augmented"),
    ];
    let Some(i) = line.rfind(" (") else { return (line, String::new()) };
    let Some(word) = line[i + 2..].strip_suffix(')') else { return (line, String::new()) };
    let w = fold(word);
    match TAGS.iter().find(|t| fold(t.0) == w) {
        Some(t) => (&line[..i], format!(" ({})", t.1)),
        None => (line, String::new()),
    }
}

fn modifier(t: &Table, line: &str) -> Option<String> {
    let core = line.split(" — ").next().unwrap_or(line);
    let (body, tag) = split_tag(core);
    let low = fold(body.trim());
    t.stats.iter().find_map(|(parts, idx, en)| matches(&low, parts).and_then(|n| fill(en, idx, &n))).map(|s| s + &tag)
}

/// `{ Ön Ek Değiştirici "Çivili" (Kademe: 7) — Zırh }` -> `{ Prefix Modifier (Tier: 7) }`. The affix name is left out:
/// the modifier is recognised by its text.
fn header(line: &str) -> String {
    let low = fold(line);
    let mut kind = String::new();
    for (tr, en) in
        [("kirletilmiş", "Desecrated "), ("örtük", "Implicit "), ("eşsiz", "Unique "), ("ön ek", "Prefix "), ("son ek", "Suffix ")]
    {
        if low.contains(&fold(tr)) {
            kind.push_str(en);
        }
    }
    let tier = low.split("kademe:").nth(1).map(|r| r.trim().chars().take_while(char::is_ascii_digit).collect::<String>());
    match tier.filter(|t| !t.is_empty()) {
        Some(n) => format!("{{ {kind}Modifier (Tier: {n}) }}"),
        None => format!("{{ {kind}Modifier }}"),
    }
}

/// The value of a "Label: value" line: words from the labels, "%5,00" -> "5.00%", "1,29" -> "1.29".
fn value(t: &Table, v: &str) -> String {
    if let Some(en) = t.labels.get(&fold(v)) {
        return en.clone(); // "Para Birimi"
    }
    v.split(' ')
        .map(|w| {
            let bare = w.trim_end_matches(',');
            if let Some(en) = t.labels.get(&fold(bare)) {
                return format!("{en}{}", &w[bare.len()..]);
            }
            let (num, pct) = match w.strip_prefix('%') {
                Some(n) => (n, "%"),
                None => (w, ""),
            };
            // a decimal comma has one or two digits after it, a thousands separator three
            let num = match num.rsplit_once(',') {
                Some((a, b)) if (1..=2).contains(&b.len()) && b.bytes().all(|c| c.is_ascii_digit()) && !a.is_empty() => format!("{a}.{b}"),
                _ => num.to_string(),
            };
            num + pct
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// A name line of the header. Only the last one can be a base type with affixes around it (a magic item).
fn name(t: &Table, line: &str, last: bool) -> String {
    let low = fold(line);
    if let Some(b) = t.bases.get(&low).or_else(|| t.names.get(&low)) {
        return b.clone();
    }
    if last {
        for (tr, en) in &t.bases_by_length {
            if let Some(at) = low.find(tr.as_str()) {
                // `fold` keeps the number of characters, not of bytes
                let (from, len) = (low[..at].chars().count(), tr.chars().count());
                let chars: Vec<char> = line.chars().collect();
                return format!("{}{en}{}", chars[..from].iter().collect::<String>(), chars[from + len..].iter().collect::<String>());
            }
        }
    }
    line.to_string()
}

/// True for an item copied from the Turkish client.
pub fn is_turkish(raw: &str) -> bool {
    raw.lines().map(str::trim).find(|l| !l.is_empty()).is_some_and(|l| {
        let l = fold(l);
        l.starts_with(&fold("Eşya Sınıfı:")) || l.starts_with("nadirlik:")
    })
}

/// The English text of an item copied from the Turkish client; any other text as it is.
pub fn to_english(raw: &str) -> String {
    if !is_turkish(raw) {
        return raw.to_string();
    }
    let t = table();
    let text = raw.replace('\r', "");
    let lines: Vec<String> = text.trim().lines().map(|l| plain(l.trim())).collect();
    let head_end = lines.iter().position(|l| l.starts_with("---")).unwrap_or(lines.len());
    let mut out: Vec<String> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let label = line.split_once(':').and_then(|(k, v)| {
            // the client writes both "Gerektirdiği" and "Gerektirir"
            let en = if fold(k) == "gerektirir" { "Requires" } else { t.labels.get(&fold(k))? };
            Some((en, v.trim()))
        });
        out.push(if line.is_empty() || line.starts_with("---") {
            line.clone()
        } else if line.starts_with('{') {
            header(line)
        } else if fold(line).starts_with(&fold("Tanımlanmamış")) {
            "Unidentified".to_string()
        } else if let Some((en, v)) = label {
            match en {
                "Item Class" => format!("Item Class: {}", t.classes.get(&fold(v)).map_or(v, String::as_str)),
                "Sockets" => format!("Sockets: {v}"),
                _ => format!("{en}: {}", value(t, v)),
            }
        } else if i < head_end {
            name(t, line, i + 1 == head_end)
        } else {
            modifier(t, line).or_else(|| t.labels.get(&fold(line)).cloned()).unwrap_or_else(|| line.clone())
        });
    }
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::{parse, Affix, ModSource, Rarity};

    // real copies from the Turkish client (Path of Assistant's test data, MIT)
    const HELM: &str = "Eşya Sınıfı: Başlık\nNadirlik: Nadir\nZebella Güneşlik\nAsker Büyük Miğferi\n--------\nZırh: 154 (augmented)\n--------\nGerektirdiği: Seviye 12, 19 Kuv\n--------\nEşya Seviyesi: 19\n--------\n{ Ön Ek Değiştirici \"Çivili\" (Kademe: 7) — Zırh }\nZırha +52(28-56)\n{ Ön Ek Değiştirici \"Pekiştirilmiş\" (Kademe: 7) — Zırh }\n%17(15-26) zırh artışı\n{ Son Ek Değiştirici \"Bulut\" (Kademe: 8) — Elemental, Yıldırım, Direnç }\nYıldırım Direncine %+7(6-10)\n";
    const BOW: &str = "Eşya Sınıfı: Yay\r\nNadirlik: Nadir\r\nKükürt Esinti\r\nÇift Kirişli Yay\r\n--------\r\nFiziksel Hasar: 24-43 (augmented)\r\nAteş Hasarı: 9-18 (fire)\r\nKritik Vuruş Şansı: %5,00\r\nSaniye Başına Saldırı: 1,29 (augmented)\r\n--------\r\nGerektirdiği: Seviye 28, 52 Çvk\r\n--------\r\nEşya Seviyesi: 28\r\n--------\r\nAdds 5(4-6) to 8(7-11) Physical Damage\r\nİsabet oranına +75(61-84)\r\nSaldırı hızında %12(11-13) artış\r\n";

    #[test]
    fn an_advanced_copy_reads_like_the_english_one() {
        assert_eq!(
            to_english(HELM),
            "Item Class: Helmets\nRarity: Rare\nZebella Güneşlik\nSoldier Greathelm\n--------\nArmour: 154 (augmented)\n--------\nRequires: Level 12, 19 Str\n--------\nItem Level: 19\n--------\n{ Prefix Modifier (Tier: 7) }\n+52(28-56) to Armour\n{ Prefix Modifier (Tier: 7) }\n17(15-26)% increased Armour\n{ Suffix Modifier (Tier: 8) }\n+7(6-10)% to Lightning Resistance"
        );
        let it = parse(&to_english(HELM)).unwrap();
        assert_eq!((it.rarity, it.item_level, it.mods.len()), (Rarity::Rare, Some(19), 3));
        assert_eq!((it.mods[2].affix, it.mods[2].tier), (Some(Affix::Suffix), Some(8)));
        let db = crate::moddb::ModDb::load_default().unwrap();
        let (_, base) = db.find_base(&it).unwrap();
        for m in &it.mods {
            assert!(db.identify(base, it.item_level, m).is_some(), "{}", m.text);
        }
    }

    #[test]
    fn a_plain_copy_and_decimal_commas() {
        let en = to_english(BOW);
        for l in [
            "Item Class: Bows",
            "Dualstring Bow",
            "Critical Hit Chance: 5.00%",
            "Attacks per Second: 1.29 (augmented)",
            "Adds 5(4-6) to 8(7-11) Physical Damage",
            "+75(61-84) to Accuracy Rating",
            "12(11-13)% increased Attack Speed",
        ] {
            assert!(en.lines().any(|x| x == l), "{l} not in\n{en}");
        }
    }

    #[test]
    fn markup_and_turkish_tags() {
        let en = to_english("Eşya Sınıfı: Kolye\nNadirlik: Nadir\nKader Halkası\nLaciverttaşı Kolye\n--------\nGerektirir: Seviye 45\n--------\nEşya Seviyesi: 60\n--------\n[Intelligence|Zekâya] +12 (örtük)\n--------\nRuha +38\n[Fire|Ateş] Direncine %+26\n--------\nBozulmuş\n");
        let it = parse(&en).unwrap();
        assert_eq!(it.base_type, "Lapis Amulet");
        assert!(it.corrupted);
        assert_eq!(it.mods[0].source, ModSource::Implicit);
        assert_eq!(
            it.mods.iter().map(|m| m.text.as_str()).collect::<Vec<_>>(),
            ["+12 to Intelligence", "+38 to Spirit", "+26% to Fire Resistance"]
        );
    }

    #[test]
    fn a_magic_item_and_a_currency() {
        let en = to_english("Eşya Sınıfı: Başlık\nNadirlik: Büyülü\nÇivili Asker Büyük Miğferi\n--------\nEşya Seviyesi: 19\n");
        assert_eq!(en.lines().nth(2), Some("Çivili Soldier Greathelm"));
        let en = to_english("Eşya Sınıfı: Biriktirilebilir Para\nNadirlik: Para Birimi\nKaos Küresi\n--------\nİstif Boyutu: 3/20\n");
        let it = parse(&en).unwrap();
        assert_eq!((it.rarity, it.name.as_str(), it.stack_size), (Rarity::Currency, "Chaos Orb", Some(3)));
    }

    #[test]
    fn a_waystone_is_checked() {
        let en = to_english("Eşya Sınıfı: Yoltaşı\nNadirlik: Nadir\nX\nYoltaşı (Kademe 15)\n--------\nYoltaşı Kademesi: 15\n--------\nEşya Seviyesi: 81\n--------\n%-9 maksimum oyuncu dirençleri\n");
        let c = crate::waystone::check(&en, crate::craft::Lang::Tr, Default::default(), &Default::default()).unwrap();
        assert_eq!((c.tier, c.verdict), (Some(15), "avoid"));
    }

    #[test]
    fn english_text_is_left_alone() {
        let en = "Item Class: Rings\nRarity: Rare\nGrim Coil\nSapphire Ring\n";
        assert_eq!(to_english(en), en);
        assert_eq!(to_english("Merhaba: 5"), "Merhaba: 5");
    }

    /// Every line of the table, with numbers put in, gives its own English line and not another one's.
    #[test]
    fn every_template_finds_its_own_english_line() {
        let f: File = serde_json::from_str(DATA).unwrap();
        let put = |tpl: &str| (0..6).fold(tpl.to_string(), |s, i| s.replace(&format!("{{{i}}}"), &(17 + 6 * i).to_string()));
        let wrong: Vec<String> = f
            .stats
            .iter()
            .filter_map(|(tr, en)| {
                let got = modifier(table(), &put(tr));
                (got.as_deref().map(str::to_lowercase) != Some(put(en).to_lowercase())).then(|| format!("{tr} -> {got:?}, not {en}"))
            })
            .collect();
        assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong[..wrong.len().min(40)].join("\n"));
    }

    /// How much of our own modifier list has a Turkish text: `cargo test -p poe-core coverage -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn coverage() {
        let shape = |s: &str| crate::moddb::shape(s).0.to_lowercase().replace('+', "");
        let known: std::collections::HashSet<String> = table()
            .stats
            .iter()
            .map(|s| {
                shape(&{
                    let (p, _) = cut(&s.2);
                    p.join("1")
                })
            })
            .collect();
        let db = crate::moddb::ModDb::load_default().unwrap();
        let mut missing: Vec<String> = db
            .bases_by_class()
            .values()
            .flatten()
            .filter_map(|(b, _)| db.base_by_name(b))
            .flat_map(|b| db.line_templates(b))
            .map(str::to_string)
            .filter(|l| !known.contains(&shape(l)))
            .collect();
        missing.sort();
        missing.dedup();
        println!("{} without a Turkish text:\n{}", missing.len(), missing.join("\n"));
    }
}
