//! What a held item is, and what a mod should do with it.
//!
//! Punchy! gives each kind of tool its own swing: a shovel digs, a pickaxe
//! swings forward, an axe chops from the side. That is a table of item ids and
//! id patterns in `data/items.json`, read here, so a pack (or a mod's own
//! items) can join in without a rebuild of this crate.

use crate::json::Json;

/// What the engine does with a held item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Nothing in the hand: the bare arm.
    Empty,
    /// A sword: the combo weapon.
    Sword,
    /// An axe: a chop from the side.
    Axe,
    /// A pickaxe: a forward swing.
    Pickaxe,
    /// A shovel: a dig.
    Shovel,
    /// A hoe.
    Hoe,
    /// Shears.
    Shears,
    /// A brush.
    Brush,
    /// A bow.
    Bow,
    /// A crossbow.
    Crossbow,
    /// A trident.
    Trident,
    /// A spear (its own charge and jab).
    Spear,
    /// A shield, held in the off hand.
    Shield,
    /// A map.
    Map,
    /// A block, placed by right clicking.
    Block,
    /// Food, eaten by holding right click.
    Food,
    /// A drink.
    Drink,
    /// A potion.
    Potion,
    /// A lantern and its kin: an item that swings like a pendulum.
    Swinging,
    /// Anything else.
    Other,
}

impl Kind {
    /// Every kind, for a settings page or a data file's documentation.
    pub const ALL: [Kind; 20] = [
        Kind::Empty,
        Kind::Sword,
        Kind::Axe,
        Kind::Pickaxe,
        Kind::Shovel,
        Kind::Hoe,
        Kind::Shears,
        Kind::Brush,
        Kind::Bow,
        Kind::Crossbow,
        Kind::Trident,
        Kind::Spear,
        Kind::Shield,
        Kind::Map,
        Kind::Block,
        Kind::Food,
        Kind::Drink,
        Kind::Potion,
        Kind::Swinging,
        Kind::Other,
    ];

    /// The kind's name, as a data file writes it.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Empty => "empty",
            Kind::Sword => "sword",
            Kind::Axe => "axe",
            Kind::Pickaxe => "pickaxe",
            Kind::Shovel => "shovel",
            Kind::Hoe => "hoe",
            Kind::Shears => "shears",
            Kind::Brush => "brush",
            Kind::Bow => "bow",
            Kind::Crossbow => "crossbow",
            Kind::Trident => "trident",
            Kind::Spear => "spear",
            Kind::Shield => "shield",
            Kind::Map => "map",
            Kind::Block => "block",
            Kind::Food => "food",
            Kind::Drink => "drink",
            Kind::Potion => "potion",
            Kind::Swinging => "swinging",
            Kind::Other => "other",
        }
    }

    /// The kind a data file's name asks for.
    pub fn from_name(name: &str) -> Option<Kind> {
        let name = name.trim().to_ascii_lowercase();
        Kind::ALL
            .into_iter()
            .find(|kind| kind.name() == name)
    }

    /// The stem of this kind's clip ids (`punchy.attack.<stem>.1`,
    /// `punchy.dig.<stem>.start`), or None for a kind with no tool clips.
    pub fn stem(self) -> Option<&'static str> {
        match self {
            Kind::Sword => Some("sword"),
            Kind::Axe => Some("axe"),
            Kind::Pickaxe => Some("pickaxe"),
            Kind::Shovel => Some("shovel"),
            Kind::Hoe => Some("hoe"),
            Kind::Shears | Kind::Brush => Some("shears"),
            Kind::Bow | Kind::Crossbow | Kind::Trident | Kind::Spear => Some("ranged"),
            _ => None,
        }
    }

    /// Whether this kind is a tool a player digs with.
    pub fn digs(self) -> bool {
        matches!(
            self,
            Kind::Pickaxe | Kind::Axe | Kind::Shovel | Kind::Hoe | Kind::Shears
        )
    }

    /// Whether this kind is swung at something rather than used over time.
    pub fn swings(self) -> bool {
        matches!(
            self,
            Kind::Sword | Kind::Axe | Kind::Pickaxe | Kind::Shovel | Kind::Hoe | Kind::Shears
        )
    }

    /// Whether this kind is drawn out over time (eaten, drunk, charged).
    pub fn used_over_time(self) -> bool {
        matches!(
            self,
            Kind::Bow
                | Kind::Crossbow
                | Kind::Trident
                | Kind::Spear
                | Kind::Brush
                | Kind::Food
                | Kind::Drink
                | Kind::Potion
                | Kind::Shield
        )
    }
}

/// The first-person pose of an item in use, as the game's own hook names it.
///
/// This mirrors `horizon_world::consumable::UseAnimation`, which the glue
/// translates: the engine never names a game type, so it can be tested (and
/// built) on its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UseAnim {
    /// The item's ordinary pose.
    None,
    /// Food, brought to the mouth.
    Eat,
    /// A drink.
    Drink,
    /// A shield, raised.
    Block,
    /// A bow, drawn.
    Bow,
    /// A trident, raised.
    Trident,
    /// A crossbow, charged.
    Crossbow,
    /// A spyglass.
    Spyglass,
    /// A goat horn.
    TootHorn,
    /// A brush, swept.
    Brush,
    /// A bundle.
    Bundle,
    /// A spear, charged.
    Spear,
}

impl UseAnim {
    /// Every use animation, in the game's own order.
    pub const ALL: [UseAnim; 12] = [
        UseAnim::None,
        UseAnim::Eat,
        UseAnim::Drink,
        UseAnim::Block,
        UseAnim::Bow,
        UseAnim::Trident,
        UseAnim::Crossbow,
        UseAnim::Spyglass,
        UseAnim::TootHorn,
        UseAnim::Brush,
        UseAnim::Bundle,
        UseAnim::Spear,
    ];

    /// The animation's name, as a data file writes it.
    pub fn name(self) -> &'static str {
        match self {
            UseAnim::None => "none",
            UseAnim::Eat => "eat",
            UseAnim::Drink => "drink",
            UseAnim::Block => "block",
            UseAnim::Bow => "bow",
            UseAnim::Trident => "trident",
            UseAnim::Crossbow => "crossbow",
            UseAnim::Spyglass => "spyglass",
            UseAnim::TootHorn => "toot_horn",
            UseAnim::Brush => "brush",
            UseAnim::Bundle => "bundle",
            UseAnim::Spear => "spear",
        }
    }

    /// The animation a data file's name asks for.
    pub fn from_name(name: &str) -> Option<UseAnim> {
        let name = name.trim().to_ascii_lowercase();
        let name = name.replace('-', "_");
        UseAnim::ALL.into_iter().find(|a| a.name() == name)
    }

    /// The clip stem of this animation (`punchy.use.<stem>`), or None.
    pub fn stem(self) -> Option<&'static str> {
        match self {
            UseAnim::None => None,
            UseAnim::TootHorn => Some("horn"),
            other => Some(other.name()),
        }
    }
}

/// The item table a pack or the mod's own defaults supply.
#[derive(Clone, Debug, Default)]
pub struct ItemRules {
    classes: Vec<(String, Kind)>,
    swinging: Vec<String>,
    blacklist: Vec<String>,
    uses: Vec<(String, UseAnim)>,
}

impl ItemRules {
    /// Reads `items.json`.
    ///
    /// ```json
    /// {
    ///   "classes": {"sword": {"patterns": ["minecraft:*_sword"]}},
    ///   "swinging": {"patterns": ["minecraft:lantern"]},
    ///   "blacklist": {"items": ["minecraft:elytra"]},
    ///   "use_animation": {"minecraft:honey_bottle": "drink"}
    /// }
    /// ```
    pub fn parse(json: &Json) -> Result<ItemRules, String> {
        if !matches!(json, Json::Obj(_)) {
            return Err(format!("items.json is {}, not an object", json.kind()));
        }
        let mut rules = ItemRules::default();
        if let Some(classes) = json.get("classes") {
            let fields = classes
                .as_obj()
                .ok_or_else(|| format!("`classes` is {}, not an object", classes.kind()))?;
            for (name, value) in fields {
                let kind = Kind::from_name(name)
                    .ok_or_else(|| format!("`classes` has no kind called `{name}`"))?;
                for pattern in patterns(value)? {
                    rules.classes.push((pattern, kind));
                }
            }
        }
        if let Some(swinging) = json.get("swinging") {
            for pattern in patterns(swinging)? {
                rules.swinging.push(pattern);
            }
        }
        if let Some(blacklist) = json.get("blacklist") {
            if let Some(items) = blacklist.get("items") {
                for pattern in patterns(items)? {
                    rules.blacklist.push(pattern);
                }
            }
        }
        if let Some(uses) = json.get("use_animation") {
            let fields = uses
                .as_obj()
                .ok_or_else(|| format!("`use_animation` is {}, not an object", uses.kind()))?;
            for (item, value) in fields {
                let name = value
                    .as_str()
                    .ok_or_else(|| format!("`use_animation.{item}` is {}, not a name", value.kind()))?;
                let anim = UseAnim::from_name(name)
                    .ok_or_else(|| format!("`use_animation.{item}` names `{name}`, which isn't an animation"))?;
                rules.uses.push((item.clone(), anim));
            }
        }
        Ok(rules)
    }

    /// What a held item is. An item the table doesn't name is `Kind::Other`.
    pub fn kind(&self, item: &str) -> Kind {
        if item.is_empty() {
            return Kind::Empty;
        }
        for (pattern, kind) in &self.classes {
            if matches(pattern, item) {
                return *kind;
            }
        }
        Kind::Other
    }

    /// Whether a held item swings like a pendulum as the player moves.
    pub fn swings_like_a_pendulum(&self, item: &str) -> bool {
        self.swinging.iter().any(|pattern| matches(pattern, item))
    }

    /// Whether an item is on the blacklist: never animated.
    pub fn blacklisted(&self, item: &str) -> bool {
        self.blacklist.iter().any(|pattern| matches(pattern, item))
    }

    /// The first-person use animation an item should have, if the table names
    /// one. `None` leaves the game's own answer alone.
    pub fn use_animation(&self, item: &str) -> Option<UseAnim> {
        self.uses
            .iter()
            .find(|(pattern, _)| matches(pattern, item))
            .map(|(_, anim)| *anim)
    }

    /// How many item patterns this holds.
    pub fn len(&self) -> usize {
        self.classes.len() + self.swinging.len() + self.blacklist.len() + self.uses.len()
    }

    /// Whether this holds nothing at all.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// The item patterns of a table's entry: a list, or an object with `items`
/// and `patterns` lists.
fn patterns(value: &Json) -> Result<Vec<String>, String> {
    match value {
        Json::Arr(items) => Ok(string_list(items)?),
        Json::Obj(fields) => {
            let mut out = Vec::new();
            for (key, value) in fields {
                if key != "items" && key != "patterns" {
                    return Err(format!("an item table has `items` or `patterns`, not `{key}`"));
                }
                match value.as_arr() {
                    Some(items) => out.extend(string_list(items)?),
                    None => return Err(format!("`{key}` is {}, not a list", value.kind())),
                }
            }
            Ok(out)
        }
        other => Err(format!("an item table is {}, not a list", other.kind())),
    }
}

/// A list of strings.
fn string_list(items: &[Json]) -> Result<Vec<String>, String> {
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        out.push(
            item.as_str()
                .ok_or_else(|| format!("an item list has {}, not a string", item.kind()))?
                .trim()
                .to_owned(),
        );
    }
    Ok(out)
}

/// Whether an id matches a pattern, where `*` is any run of characters
/// (`minecraft:*_sword` names every sword).
pub fn matches(pattern: &str, id: &str) -> bool {
    let pattern = pattern.trim();
    let id = id.trim();
    if pattern == id {
        return true;
    }
    if !pattern.contains('*') {
        return false;
    }
    let parts: Vec<&str> = pattern.split('*').collect();
    let mut rest = id;
    let first = parts[0];
    if !first.is_empty() && !rest.starts_with(first) {
        return false;
    }
    rest = &rest[first.len()..];
    let last = parts[parts.len() - 1];
    let middle = &parts[1..parts.len() - 1];
    for part in middle {
        match rest.find(part) {
            Some(at) => rest = &rest[at + part.len()..],
            None => return false,
        }
    }
    if last.is_empty() {
        return true;
    }
    rest.ends_with(last)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::parse;

    fn rules(text: &str) -> ItemRules {
        ItemRules::parse(&parse(text).unwrap()).unwrap()
    }

    #[test]
    fn names_every_sword_and_pickaxe() {
        let rules = rules(
            r#"{
                "classes": {
                    "sword": {"patterns": ["minecraft:*_sword"]},
                    "pickaxe": {"patterns": ["minecraft:*_pickaxe"]}
                }
            }"#,
        );
        assert_eq!(rules.kind("minecraft:diamond_sword"), Kind::Sword);
        assert_eq!(rules.kind("minecraft:netherite_pickaxe"), Kind::Pickaxe);
        // An unknown kind name is an error, so a typo can't be silent.
        assert!(Kind::from_name("lantern").is_none());
        assert_eq!(rules.kind("minecraft:stick"), Kind::Other);
        assert_eq!(rules.kind(""), Kind::Empty);
    }

    #[test]
    fn a_mods_own_items_are_named_too() {
        let rules = rules(r#"{"classes": {"sword": {"items": ["mymod:katana"]}}}"#);
        assert_eq!(rules.kind("mymod:katana"), Kind::Sword);
    }

    #[test]
    fn swinging_and_blacklist_are_tables_of_patterns() {
        let rules = rules(
            r#"{
                "swinging": {"patterns": ["minecraft:*_lantern", "minecraft:torch"]},
                "blacklist": {"items": ["minecraft:elytra", "other:*"]}
            }"#,
        );
        assert!(rules.swings_like_a_pendulum("minecraft:soul_lantern"));
        assert!(rules.swings_like_a_pendulum("minecraft:torch"));
        assert!(!rules.swings_like_a_pendulum("minecraft:diamond_sword"));
        assert!(rules.blacklisted("minecraft:elytra"));
        assert!(rules.blacklisted("other:anything"));
        assert!(!rules.blacklisted("minecraft:stick"));
    }

    #[test]
    fn use_animations_are_named_by_item() {
        let rules = rules(
            r#"{"use_animation": {"minecraft:honey_bottle": "drink", "minecraft:goat_horn": "toot_horn"}}"#,
        );
        assert_eq!(rules.use_animation("minecraft:honey_bottle"), Some(UseAnim::Drink));
        assert_eq!(rules.use_animation("minecraft:goat_horn"), Some(UseAnim::TootHorn));
        assert_eq!(rules.use_animation("minecraft:stick"), None);
    }

    #[test]
    fn patterns_match_any_run_of_characters() {
        assert!(matches("minecraft:*_sword", "minecraft:iron_sword"));
        assert!(matches("minecraft:*_sword", "minecraft:_sword"));
        assert!(!matches("minecraft:*_sword", "minecraft:iron_sword_extra"));
        assert!(matches("a*b*c", "axxbyyc"));
        assert!(!matches("a*b*c", "acb"));
        assert!(matches("*", "anything"));
        assert!(matches("minecraft:stick", "minecraft:stick"));
        assert!(!matches("minecraft:stick", "minecraft:sticks"));
    }

    #[test]
    fn kinds_have_clip_stems() {
        assert_eq!(Kind::Sword.stem(), Some("sword"));
        assert_eq!(Kind::Pickaxe.stem(), Some("pickaxe"));
        assert_eq!(Kind::Bow.stem(), Some("ranged"));
        assert_eq!(Kind::Empty.stem(), None);
        assert!(Kind::Pickaxe.digs());
        assert!(!Kind::Sword.digs());
        assert!(Kind::Sword.swings());
        assert!(Kind::Bow.used_over_time());
        assert_eq!(UseAnim::Spear.stem(), Some("spear"));
        assert_eq!(UseAnim::None.stem(), None);
        assert_eq!(UseAnim::TootHorn.stem(), Some("horn"));
    }

    #[test]
    fn a_mistake_is_named() {
        let err = ItemRules::parse(&parse(r#"{"classes": {"spoon": {"items": []}}}"#).unwrap())
            .unwrap_err();
        assert!(err.contains("no kind called `spoon`"), "{err}");
        let err =
            ItemRules::parse(&parse(r#"{"use_animation": {"minecraft:stick": "chew"}}"#).unwrap())
                .unwrap_err();
        assert!(err.contains("isn't an animation"), "{err}");
        let err = ItemRules::parse(&parse(r#"{"classes": {"sword": {"swords": []}}}"#).unwrap())
            .unwrap_err();
        assert!(err.contains("`items` or `patterns`"), "{err}");
    }
}
