//! Bloodforged mods (Conquerors of Wraeclast): what a Bloodvial mark becomes at the Reforging Bench.
//!
//! From the game files (`data/bloodforged.json`, built by `tools/bloodforged/gen.mjs` from RePoE). A mod spawns on an
//! item when the first of its spawn tags that the base carries has a weight above 0. The weights themselves are hidden:
//! PoE2's game files give every mod weight 1, and Craft of Exile's 1.0 data (beta, all 54 of its Conquerors mods) does
//! too, so the mods an item can roll are taken as equally likely.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::OnceLock;

const DATA: &str = include_str!("../../../data/bloodforged.json");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BloodMod {
    pub id: String,
    pub affix: String,
    pub level: u32,
    pub text: String,
    pub spawn: Vec<(String, u32)>,
    #[serde(default)]
    pub groups: Vec<String>,
    /// the one Bloodvial that can make this mod (two amulet mods each for Rithva and Sevira)
    #[serde(default)]
    pub only: Option<String>,
}

#[derive(Deserialize)]
struct File {
    mods: Vec<BloodMod>,
}

pub fn all() -> &'static [BloodMod] {
    static MODS: OnceLock<Vec<BloodMod>> = OnceLock::new();
    MODS.get_or_init(|| serde_json::from_str::<File>(DATA).map(|f| f.mods).unwrap_or_default())
}

/// The mod's spawn weight on a base with these tags. The sceptre mods spawn on "scepter", while sceptre bases carry
/// "sceptre": read as the same tag.
pub fn weight(m: &BloodMod, tags: &[String]) -> u32 {
    for (t, w) in &m.spawn {
        let t = if t == "scepter" { "sceptre" } else { t.as_str() };
        if tags.iter().any(|x| x == t) {
            return *w;
        }
    }
    0
}

/// The Bloodforged mods this Bloodvial can make on a base with these tags, given the mod groups already on the item,
/// with their weights.
pub fn pool(tags: &[String], vial: &str, taken: &HashSet<String>) -> Vec<(&'static BloodMod, u32)> {
    all()
        .iter()
        .filter(|m| m.only.as_deref().is_none_or(|v| v == vial))
        .filter(|m| !m.groups.iter().any(|g| taken.contains(g)))
        .map(|m| (m, weight(m, tags)))
        .filter(|(_, w)| *w > 0)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tags(s: &str) -> Vec<String> {
        s.split(',').map(String::from).collect()
    }

    #[test]
    fn pools_follow_the_game_spawn_tags() {
        let none = HashSet::new();
        assert!(all().len() >= 60);
        // a ring rolls only the ring mods (Craft of Exile 1.0 also lists bow, belt, boots... mods on rings)
        let ring = pool(&tags("ring,default"), "Bloodvial of Rithva", &none);
        assert_eq!(ring.len(), 5);
        assert!(ring.iter().all(|(m, w)| m.id.contains("Ring") && *w == 1));
        // amulets: the other vial's two exclusive mods are out
        let rithva = pool(&tags("amulet,default"), "Bloodvial of Rithva", &none);
        let sevira = pool(&tags("amulet,default"), "Bloodvial of Sevira", &none);
        assert_eq!((rithva.len(), sevira.len()), (7, 7));
        assert!(rithva.iter().any(|(m, _)| m.id == "ConquerorsAmuletWarcrySkillLevels1"));
        assert!(!sevira.iter().any(|(m, _)| m.id == "ConquerorsAmuletWarcrySkillLevels1"));
        // body armour mods by attribute: a STR/INT chest can't get the evasion one; helmets get none of them
        let chest = pool(&tags("str_int_armour,body_armour,armour,default"), "Bloodvial of Eldra", &none);
        assert!(chest.iter().any(|(m, _)| m.id == "ConquerorsBodyArmourAvoidArmourBreak1"));
        assert!(!chest.iter().any(|(m, _)| m.id == "ConquerorsBodyArmourDexAppliesToEle1"));
        let helm = pool(&tags("str_int_armour,helmet,armour,default"), "Bloodvial of Eldra", &none);
        assert!(helm.iter().all(|(m, _)| m.id.contains("Helmet")) && helm.len() == 3);
        // sceptres ("scepter" spawn tag); claws and shields have none
        assert_eq!(pool(&tags("physical_implicit_skill,sceptre,onehand,default"), "Bloodvial of Komaki", &none).len(), 2);
        assert!(pool(&tags("ezomyte_basetype,claw,one_hand_weapon,onehand,weapon,default"), "Bloodvial of Komaki", &none).is_empty());
        assert!(pool(&tags("str_armour,str_shield,shield,armour,default"), "Bloodvial of Eldra", &none).is_empty());
        // a mod group already on the item is out
        let taken: HashSet<String> = ["CurseDuration".to_string()].into();
        assert_eq!(pool(&tags("helmet,default"), "Bloodvial of Eldra", &taken).len(), 2);
    }
}
