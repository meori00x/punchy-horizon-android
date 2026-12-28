//! The clips a mod runs, and the packs they come from.
//!
//! Punchy! ships its animations as files and lets a resource pack replace any
//! of them. Horizon's native mods get their data compiled in (`native_data!`)
//! and may read more from the mod's own folder, so a pack here is a set of
//! files added in order: the mod's defaults first, then whatever the player
//! put in `horizon-mods/.horizon-mod-data/punchy/animations/`. A clip with the
//! same id replaces the one before it, as a resource pack's file does.

use crate::clip::Clip;
use crate::json::{parse_bytes, Json};

/// A set of clips, by id.
#[derive(Clone, Debug, Default)]
pub struct PackSet {
    clips: Vec<Clip>,
}

impl PackSet {
    /// An empty set.
    pub fn new() -> PackSet {
        PackSet { clips: Vec::new() }
    }

    /// Reads one file and adds the clip (or clips) it holds.
    ///
    /// A file is either one clip, whose `id` names it, or an object with a
    /// `clips` map of several. Returns how many clips it added or replaced.
    pub fn add(&mut self, file: &str, bytes: &[u8]) -> Result<usize, String> {
        let json = parse_bytes(bytes).map_err(|err| format!("{file}: {err}"))?;
        match json {
            Json::Obj(fields) if fields.iter().any(|(k, _)| k == "clips") => {
                let clips = json
                    .get("clips")
                    .and_then(Json::as_obj)
                    .ok_or_else(|| format!("{file}: `clips` is not an object"))?;
                let mut added = 0;
                for (id, value) in clips {
                    let clip = Clip::parse(id, value).map_err(|err| format!("{file}: {err}"))?;
                    self.put(clip);
                    added += 1;
                }
                Ok(added)
            }
            other => {
                let id = other
                    .get("id")
                    .and_then(Json::as_str)
                    .map(str::to_owned)
                    .unwrap_or_else(|| id_from_file(file));
                let clip = Clip::parse(&id, &other).map_err(|err| format!("{file}: {err}"))?;
                self.put(clip);
                Ok(1)
            }
        }
    }

    /// Adds a clip, replacing one with the same id.
    pub fn put(&mut self, clip: Clip) {
        match self.clips.iter().position(|c| c.id == clip.id) {
            Some(at) => self.clips[at] = clip,
            None => self.clips.push(clip),
        }
    }

    /// The clip with this id, if a pack has it.
    pub fn get(&self, id: &str) -> Option<&Clip> {
        self.clips.iter().find(|clip| clip.id == id)
    }

    /// Every clip's id, in the order they were added.
    pub fn ids(&self) -> Vec<&str> {
        self.clips.iter().map(|clip| clip.id.as_str()).collect()
    }

    /// Every clip, in the order they were added.
    pub fn clips(&self) -> &[Clip] {
        &self.clips
    }

    /// How many clips this holds.
    pub fn len(&self) -> usize {
        self.clips.len()
    }

    /// Whether this holds no clips.
    pub fn is_empty(&self) -> bool {
        self.clips.is_empty()
    }

    /// The ids a state machine asks for that no pack has: what a log line
    /// should say when an animation is missing.
    pub fn missing(&self, ids: &[&str]) -> Vec<String> {
        ids.iter()
            .filter(|id| self.get(id).is_none())
            .map(|id| (*id).to_owned())
            .collect()
    }
}

/// The clip id a file's name gives: its stem, with `_` as the id's `.`.
///
/// `animations/attack_sword_1.json` is `attack.sword.1`, which a file's own
/// `id` overrides.
pub fn id_from_file(file: &str) -> String {
    let name = file.rsplit('/').next().unwrap_or(file);
    let stem = name.strip_suffix(".json").unwrap_or(name);
    stem.replace('_', ".")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(text: &str) -> Vec<u8> {
        text.as_bytes().to_vec()
    }

    #[test]
    fn reads_one_clip_a_file() {
        let mut packs = PackSet::new();
        let added = packs
            .add(
                "animations/attack_sword_1.json",
                &bytes(r#"{"id": "punchy.attack.sword.1", "length": 0.3, "channels": {"pitch": {"0.3": 10}}}"#),
            )
            .unwrap();
        assert_eq!(added, 1);
        assert_eq!(packs.len(), 1);
        assert!(packs.get("punchy.attack.sword.1").is_some());
        assert_eq!(packs.ids(), vec!["punchy.attack.sword.1"]);
    }

    #[test]
    fn a_file_without_an_id_is_named_by_its_file() {
        let mut packs = PackSet::new();
        packs
            .add(
                "animations/dig_pickaxe_loop.json",
                &bytes(r#"{"length": 0.2, "channels": {"pitch": {"0.2": 4}}}"#),
            )
            .unwrap();
        assert!(packs.get("dig.pickaxe.loop").is_some());
        assert_eq!(id_from_file("animations/a_b_c.json"), "a.b.c");
    }

    #[test]
    fn reads_several_clips_from_one_file() {
        let mut packs = PackSet::new();
        let added = packs
            .add(
                "animations/base.json",
                &bytes(
                    r#"{"clips": {
                        "punchy.base.idle": {"length": 1, "channels": {"pitch": {"1": 1}}},
                        "punchy.base.walk": {"length": 1, "loop": true, "channels": {"roll": {"1": 2}}}
                    }}"#,
                ),
            )
            .unwrap();
        assert_eq!(added, 2);
        assert!(packs.get("punchy.base.idle").is_some());
        assert!(packs.get("punchy.base.walk").unwrap().looping);
    }

    #[test]
    fn a_later_pack_replaces_an_earlier_clip() {
        let mut packs = PackSet::new();
        packs
            .add(
                "default.json",
                &bytes(r#"{"id": "punchy.place", "length": 0.2, "channels": {"pitch": {"0.2": 5}}}"#),
            )
            .unwrap();
        packs
            .add(
                "override.json",
                &bytes(r#"{"id": "punchy.place", "length": 0.4, "channels": {"pitch": {"0.4": 9}}}"#),
            )
            .unwrap();
        assert_eq!(packs.len(), 1, "a replacement isn't a second clip");
        assert_eq!(packs.get("punchy.place").unwrap().length, 0.4);
    }

    #[test]
    fn a_bad_file_is_named_with_its_error() {
        let mut packs = PackSet::new();
        let err = packs.add("animations/broken.json", b"{").unwrap_err();
        assert!(err.contains("animations/broken.json"), "{err}");
        let err = packs
            .add("animations/empty.json", b"{}")
            .unwrap_err();
        assert!(err.contains("needs `channels` or `bones`"), "{err}");
    }

    #[test]
    fn missing_clips_are_listed() {
        let mut packs = PackSet::new();
        packs
            .add("a.json", &bytes(r#"{"id": "punchy.a", "channels": {"pitch": {"0": 1}}}"#))
            .unwrap();
        assert_eq!(packs.missing(&["punchy.a", "punchy.b"]), vec!["punchy.b".to_owned()]);
    }
}
