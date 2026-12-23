//! Where the player is, from the game's own log (`logs/Client.txt`): the last area it generated.
//! The area lines are in English in every client language.

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Place {
    pub area_level: u32,
    /// 1-6 in the campaign; none in maps, hideouts and areas whose id doesn't name an act.
    pub act: Option<u32>,
}

/// `... Generating level 34 area "G3_2_1" with seed 12`
fn area(line: &str) -> Option<Place> {
    // the log also holds chat: the game's own line has only its "[INFO Client 123]" tag before the text
    let (tag, rest) = line.split_once("] Generating level ")?;
    if tag.contains(']') {
        return None;
    }
    let (level, rest) = rest.split_once(" area \"")?;
    let id = rest.split('"').next()?;
    let act = id.strip_prefix('G').and_then(|r| r.split('_').next()).and_then(|n| n.parse().ok()).filter(|a| (1..=6).contains(a));
    Some(Place { area_level: level.parse().ok()?, act })
}

/// The last area in the log's tail. A town or hideout says nothing new, so with no act the caller keeps what it knows.
pub fn last_place(tail: &str) -> Option<Place> {
    tail.lines().rev().find_map(area)
}

/// Library folders of Steam's `libraryfolders.vdf`.
pub fn steam_libraries(vdf: &str) -> Vec<String> {
    vdf.lines()
        .filter_map(|l| l.trim().strip_prefix("\"path\""))
        .filter_map(|r| r.trim().strip_prefix('"')?.strip_suffix('"').map(|p| p.replace("\\\\", "\\")))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_last_area() {
        let log = "2026/12/23 10:00:00 1 a [DEBUG Client 9] Generating level 1 area \"G1_1\" with seed 1\n2026/12/23 11:00:00 2 b [DEBUG Client 9] Generating level 34 area \"G3_2_1\" with seed 5\n2026/12/23 11:00:03 3 c [INFO Client 9] : You have entered Jungle Ruins.\n";
        assert_eq!(last_place(log), Some(Place { area_level: 34, act: Some(3) }));
        let map = "2026/12/23 11:00:00 2 b [DEBUG Client 9] Generating level 79 area \"MapSteppe\" with seed 5\n";
        assert_eq!(last_place(map), Some(Place { area_level: 79, act: None }));
        assert_eq!(last_place("nothing here"), None);
    }

    #[test]
    fn chat_can_not_fake_an_area() {
        let chat = "2026/12/23 11:00:00 2 b [INFO Client 9] #Someone: [x] Generating level 5 area \"G5_1\" with seed 1\n";
        assert_eq!(last_place(chat), None);
    }

    #[test]
    fn reads_steam_libraries() {
        let vdf = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"C:\\\\Program Files (x86)\\\\Steam\"\n\t}\n}\n";
        assert_eq!(steam_libraries(vdf), ["C:\\Program Files (x86)\\Steam"]);
    }
}
