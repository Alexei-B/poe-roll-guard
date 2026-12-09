//! Parser for the item description the game puts on the clipboard when the
//! player presses Ctrl+C over an item.
//!
//! Since game version 3.29 that description always uses the "advanced" format,
//! in which every modifier is introduced by a header line such as
//! `{ Prefix Modifier "Tempered" (Tier: 2) — Damage, Physical, Minion }`.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

const SECTION_BREAK: &str = "--------";
const ITEM_CLASS: &str = "Item Class: ";
const RARITY: &str = "Rarity: ";
const ITEM_LEVEL: &str = "Item Level: ";
const UNSCALABLE: &str = " — Unscalable Value";
/// Markers the game appends to stat lines of special modifiers.
const LINE_TAGS: [&str; 5] =
    [" (crafted)", " (fractured)", " (implicit)", " (enchant)", " (scourge)"];

/// Whether a modifier is a prefix or a suffix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Generation {
    /// Occupies a prefix slot.
    Prefix,
    /// Occupies a suffix slot.
    Suffix,
}

/// Item rarity as printed on the `Rarity:` line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Rarity {
    /// White item without explicit modifiers.
    Normal,
    /// Blue item with at most one prefix and one suffix.
    Magic,
    /// Yellow item.
    Rare,
    /// Unique item.
    Unique,
    /// Anything else: currency, gems, divination cards and so on.
    Other,
}

/// The crafting currencies the gate needs to tell apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Orb {
    /// Orb of Alteration: rerolls a magic item.
    Alteration,
    /// Orb of Augmentation: adds a modifier to a magic item with an open slot.
    Augmentation,
}

impl Orb {
    /// The item name the game uses for this orb.
    #[must_use]
    pub fn item_name(self) -> &'static str {
        match self {
            Self::Alteration => "Orb of Alteration",
            Self::Augmentation => "Orb of Augmentation",
        }
    }
}

/// Where a modifier on an item came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModOrigin {
    /// A regular rolled prefix or suffix.
    Rolled,
    /// Added at the crafting bench.
    Crafted,
    /// Fractured: permanently fixed on the item.
    Fractured,
    /// Implicit modifier of the base or from corruption.
    Implicit,
    /// Anything this parser does not model (enchantments, unique modifiers, ...).
    Other,
}

/// One modifier on an item together with its stat lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemMod {
    /// Prefix or suffix, when the header says so.
    pub generation: Option<Generation>,
    /// Where the modifier came from.
    pub origin: ModOrigin,
    /// The affix name from the header, for example `Tempered` or `of Training`.
    pub name: Option<String>,
    /// The tier the game reports in the header.
    pub tier: Option<u8>,
    /// Stat lines exactly as printed, minus reminder text and trailing markers.
    pub lines: Vec<String>,
}

impl ItemMod {
    /// Whether this modifier occupies a prefix or suffix slot.
    #[must_use]
    pub fn is_affix(&self) -> bool {
        self.generation.is_some()
    }
}

/// An item description parsed from the clipboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// The text after `Item Class: `.
    pub item_class: String,
    /// The item's rarity.
    pub rarity: Rarity,
    /// The name lines of the header. A magic item has one line holding both
    /// affix names and the base type; a rare item has its name and then its base.
    pub names: Vec<String>,
    /// Item level, when printed.
    pub item_level: Option<u32>,
    /// Whether the item is corrupted.
    pub corrupted: bool,
    /// Whether the item is mirrored.
    pub mirrored: bool,
    /// Whether the item is unidentified.
    pub unidentified: bool,
    /// Every modifier that had a header line, in order.
    pub mods: Vec<ItemMod>,
}

impl Item {
    /// The modifiers that occupy prefix and suffix slots.
    pub fn affixes(&self) -> impl Iterator<Item = &ItemMod> {
        self.mods.iter().filter(|item_mod| item_mod.is_affix())
    }

    /// Whether any header name line mentions `base_name`.
    #[must_use]
    pub fn is_base(&self, base_name: &str) -> bool {
        self.names.iter().any(|line| line.contains(base_name))
    }

    /// The crafting orb this item is, if it is one.
    #[must_use]
    pub fn as_orb(&self) -> Option<Orb> {
        let name = self.names.first()?;
        [Orb::Alteration, Orb::Augmentation].into_iter().find(|orb| orb.item_name() == name)
    }

    /// A short name for display: the last header line.
    #[must_use]
    pub fn display_name(&self) -> &str {
        self.names.last().map_or("", String::as_str)
    }
}

/// Why clipboard text could not be read as an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    /// The text does not start with the item header the game writes.
    #[error("the text is not an item description")]
    NotAnItem,
}

/// Parses an item description copied from the game.
pub fn parse(text: &str) -> Result<Item, ParseError> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let mut sections = lines.split(|line| *line == SECTION_BREAK);

    let header = sections.next().ok_or(ParseError::NotAnItem)?;
    let mut item = parse_header(header)?;
    for section in sections {
        parse_section(section, &mut item);
    }

    Ok(item)
}

fn parse_header(lines: &[&str]) -> Result<Item, ParseError> {
    let mut lines = lines.iter().copied().filter(|line| !line.is_empty());
    let item_class =
        lines.next().and_then(|line| line.strip_prefix(ITEM_CLASS)).ok_or(ParseError::NotAnItem)?;
    let rarity =
        lines.next().and_then(|line| line.strip_prefix(RARITY)).ok_or(ParseError::NotAnItem)?;

    Ok(Item {
        item_class: item_class.to_owned(),
        rarity: match rarity {
            "Normal" => Rarity::Normal,
            "Magic" => Rarity::Magic,
            "Rare" => Rarity::Rare,
            "Unique" => Rarity::Unique,
            _ => Rarity::Other,
        },
        names: lines.map(str::to_owned).collect(),
        item_level: None,
        corrupted: false,
        mirrored: false,
        unidentified: false,
        mods: Vec::new(),
    })
}

fn parse_section(lines: &[&str], item: &mut Item) {
    let mut current: Option<ItemMod> = None;
    let mut in_reminder = false;

    for &line in lines {
        if let Some(header) = parse_mod_header(line) {
            item.mods.extend(current.replace(header));
            in_reminder = false;
            continue;
        }

        if let Some(open_mod) = current.as_mut() {
            // Reminder text is wrapped in parentheses and may span lines.
            if in_reminder || line.starts_with('(') {
                in_reminder = !line.ends_with(')');
                continue;
            }

            if !line.is_empty() {
                open_mod.lines.push(clean_stat_line(line).to_owned());
            }

            continue;
        }

        if let Some(level) = line.strip_prefix(ITEM_LEVEL) {
            item.item_level = level.trim().parse().ok();
        } else {
            match line {
                "Corrupted" => item.corrupted = true,
                "Mirrored" => item.mirrored = true,
                "Unidentified" => item.unidentified = true,
                _ => {}
            }
        }
    }

    item.mods.extend(current);
}

/// Parses a `{ ... }` modifier header line.
fn parse_mod_header(line: &str) -> Option<ItemMod> {
    let inner = line.strip_prefix('{')?.strip_suffix('}')?;
    // Everything after the first em dash is tags and roll information.
    let descriptor = inner.split('\u{2014}').next().unwrap_or(inner).trim();
    let kind = descriptor.split(['"', '(']).next().unwrap_or(descriptor).trim();

    let generation = if kind.ends_with("Prefix Modifier") {
        Some(Generation::Prefix)
    } else if kind.ends_with("Suffix Modifier") {
        Some(Generation::Suffix)
    } else {
        None
    };

    let origin = if kind.contains("Implicit") {
        ModOrigin::Implicit
    } else if kind.starts_with("Master Crafted") {
        ModOrigin::Crafted
    } else if kind.starts_with("Fractured") {
        ModOrigin::Fractured
    } else if generation.is_some() {
        ModOrigin::Rolled
    } else {
        ModOrigin::Other
    };

    let name = descriptor.split('"').nth(1).map(str::to_owned);
    let tier = descriptor
        .split_once("(Tier: ")
        .and_then(|(_, rest)| rest.split(')').next())
        .and_then(|digits| digits.trim().parse().ok());

    Some(ItemMod { generation, origin, name, tier, lines: Vec::new() })
}

fn clean_stat_line(line: &str) -> &str {
    let mut line = line.strip_suffix(UNSCALABLE).unwrap_or(line);
    for tag in LINE_TAGS {
        line = line.strip_suffix(tag).unwrap_or(line);
    }

    line.trim()
}

#[cfg(test)]
pub(crate) mod fixtures {
    //! Item descriptions in the game's advanced clipboard format.

    pub(crate) const PHYS_AND_SPEED: &str = "Item Class: Abyss Jewels\r\n\
Rarity: Magic\r\n\
Tempered Ghastly Eye Jewel of Training\r\n\
--------\r\n\
Abyss\r\n\
--------\r\n\
Item Level: 84\r\n\
--------\r\n\
{ Prefix Modifier \"Tempered\" (Tier: 2) — Damage, Physical, Minion }\r\n\
Minions deal 19(18-21) to 25(24-27) additional Physical Damage\r\n\
{ Suffix Modifier \"of Training\" (Tier: 1) — Attack, Caster, Speed, Minion }\r\n\
Minions have 5(4-6)% increased Attack Speed\r\n\
Minions have 5(4-6)% increased Cast Speed\r\n\
--------\r\n\
Place into an Abyssal Socket on an Item or into an allocated Jewel Socket on the Passive Skill Tree. Right click to remove from the Socket.\r\n";

    pub(crate) const PHYS_ONLY: &str = "Item Class: Abyss Jewels\n\
Rarity: Magic\n\
Flaring Ghastly Eye Jewel\n\
--------\n\
Abyss\n\
--------\n\
Item Level: 84\n\
--------\n\
{ Prefix Modifier \"Flaring\" (Tier: 1) — Damage, Physical, Minion }\n\
Minions deal 24(23-26) to 36(33-39) additional Physical Damage\n\
--------\n\
Place into an Abyssal Socket on an Item or into an allocated Jewel Socket on the Passive Skill Tree. Right click to remove from the Socket.\n";

    pub(crate) const SPEED_ONLY: &str = "Item Class: Abyss Jewels\n\
Rarity: Magic\n\
Ghastly Eye Jewel of Training\n\
--------\n\
Abyss\n\
--------\n\
Item Level: 84\n\
--------\n\
{ Suffix Modifier \"of Training\" (Tier: 1) — Attack, Caster, Speed, Minion }\n\
Minions have 4(4-6)% increased Attack Speed\n\
Minions have 4(4-6)% increased Cast Speed\n\
--------\n\
Place into an Abyssal Socket on an Item or into an allocated Jewel Socket on the Passive Skill Tree. Right click to remove from the Socket.\n";

    pub(crate) const LOW_PHYS_AND_JUNK: &str = "Item Class: Abyss Jewels\n\
Rarity: Magic\n\
Gleaming Ghastly Eye Jewel of Dexterity\n\
--------\n\
Abyss\n\
--------\n\
Item Level: 84\n\
--------\n\
{ Prefix Modifier \"Gleaming\" (Tier: 5) — Damage, Physical, Minion }\n\
Minions deal 6(5-8) to 12(11-14) additional Physical Damage\n\
{ Suffix Modifier \"of Dexterity\" (Tier: 1) — Attribute }\n\
+14(12-16) to Dexterity\n\
--------\n\
Place into an Abyssal Socket on an Item or into an allocated Jewel Socket on the Passive Skill Tree. Right click to remove from the Socket.\n";

    pub(crate) const NORMAL: &str = "Item Class: Abyss Jewels\n\
Rarity: Normal\n\
Ghastly Eye Jewel\n\
--------\n\
Abyss\n\
--------\n\
Item Level: 84\n\
--------\n\
Place into an Abyssal Socket on an Item or into an allocated Jewel Socket on the Passive Skill Tree. Right click to remove from the Socket.\n";

    pub(crate) const RARE: &str = "Item Class: Abyss Jewels\n\
Rarity: Rare\n\
Dire Sliver\n\
Ghastly Eye Jewel\n\
--------\n\
Abyss\n\
--------\n\
Item Level: 84\n\
--------\n\
{ Prefix Modifier \"Tempered\" (Tier: 2) — Damage, Physical, Minion }\n\
Minions deal 19(18-21) to 25(24-27) additional Physical Damage\n\
{ Prefix Modifier \"Robust\" (Tier: 3) — Life }\n\
+28(26-30) to maximum Life\n\
{ Suffix Modifier \"of Training\" (Tier: 1) — Attack, Caster, Speed, Minion }\n\
Minions have 5(4-6)% increased Attack Speed\n\
Minions have 5(4-6)% increased Cast Speed\n\
--------\n\
Place into an Abyssal Socket on an Item or into an allocated Jewel Socket on the Passive Skill Tree. Right click to remove from the Socket.\n";

    pub(crate) const CORRUPTED: &str = "Item Class: Abyss Jewels\n\
Rarity: Magic\n\
Flaring Ghastly Eye Jewel\n\
--------\n\
Abyss\n\
--------\n\
Item Level: 84\n\
--------\n\
{ Prefix Modifier \"Flaring\" (Tier: 1) — Damage, Physical, Minion }\n\
Minions deal 24(23-26) to 36(33-39) additional Physical Damage\n\
--------\n\
Place into an Abyssal Socket on an Item or into an allocated Jewel Socket on the Passive Skill Tree. Right click to remove from the Socket.\n\
--------\n\
Corrupted\n";

    pub(crate) const MURDEROUS: &str = "Item Class: Abyss Jewels\n\
Rarity: Magic\n\
Murderous Eye Jewel of Dexterity\n\
--------\n\
Abyss\n\
--------\n\
Item Level: 84\n\
--------\n\
{ Suffix Modifier \"of Dexterity\" (Tier: 1) — Attribute }\n\
+14(12-16) to Dexterity\n\
--------\n\
Place into an Abyssal Socket on an Item or into an allocated Jewel Socket on the Passive Skill Tree. Right click to remove from the Socket.\n";

    pub(crate) const ALTERATION: &str = "Item Class: Stackable Currency\n\
Rarity: Currency\n\
Orb of Alteration\n\
--------\n\
Stack Size: 1,204/20\n\
--------\n\
Reforges a magic item with new random modifiers\n\
--------\n\
Right click this item then left click a magic item to apply it.\n\
Shift click to unstack.\n";

    pub(crate) const AUGMENTATION: &str = "Item Class: Stackable Currency\n\
Rarity: Currency\n\
Orb of Augmentation\n\
--------\n\
Stack Size: 311/30\n\
--------\n\
Augments a magic item with a new random modifier\n\
--------\n\
Right click this item then left click a magic item to apply it. Magic items can have up to two random modifiers.\n\
Shift click to unstack.\n";
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    #[test]
    fn parses_a_magic_jewel() {
        let item = parse(fixtures::PHYS_AND_SPEED).unwrap();

        assert_eq!(item.item_class, "Abyss Jewels");
        assert_eq!(item.rarity, Rarity::Magic);
        assert_eq!(item.names, vec!["Tempered Ghastly Eye Jewel of Training"]);
        assert_eq!(item.item_level, Some(84));
        assert!(!item.corrupted);
        assert!(item.is_base("Ghastly Eye Jewel"));
        assert!(!item.is_base("Murderous Eye Jewel"));

        assert_eq!(
            item.mods,
            vec![
                ItemMod {
                    generation: Some(Generation::Prefix),
                    origin: ModOrigin::Rolled,
                    name: Some("Tempered".to_owned()),
                    tier: Some(2),
                    lines: vec![
                        "Minions deal 19(18-21) to 25(24-27) additional Physical Damage".to_owned()
                    ],
                },
                ItemMod {
                    generation: Some(Generation::Suffix),
                    origin: ModOrigin::Rolled,
                    name: Some("of Training".to_owned()),
                    tier: Some(1),
                    lines: vec![
                        "Minions have 5(4-6)% increased Attack Speed".to_owned(),
                        "Minions have 5(4-6)% increased Cast Speed".to_owned(),
                    ],
                },
            ]
        );
    }

    #[test]
    fn parses_flags_and_rare_names() {
        assert!(parse(fixtures::CORRUPTED).unwrap().corrupted);

        let rare = parse(fixtures::RARE).unwrap();
        assert_eq!(rare.rarity, Rarity::Rare);
        assert_eq!(rare.display_name(), "Ghastly Eye Jewel");
        assert_eq!(rare.affixes().count(), 3);

        let normal = parse(fixtures::NORMAL).unwrap();
        assert_eq!(normal.rarity, Rarity::Normal);
        assert_eq!(normal.mods, vec![]);
    }

    #[test]
    fn recognises_crafting_orbs() {
        assert_eq!(parse(fixtures::ALTERATION).unwrap().as_orb(), Some(Orb::Alteration));
        assert_eq!(parse(fixtures::AUGMENTATION).unwrap().as_orb(), Some(Orb::Augmentation));
        assert_eq!(parse(fixtures::PHYS_ONLY).unwrap().as_orb(), None);
    }

    #[test]
    fn classifies_special_modifier_headers() {
        let text = "Item Class: Rings\n\
Rarity: Rare\n\
Doom Loop\n\
Two-Stone Ring\n\
--------\n\
Item Level: 80\n\
--------\n\
{ Implicit Modifier — Elemental, Fire, Cold, Resistance }\n\
+14(12-16)% to Fire and Cold Resistances (implicit)\n\
--------\n\
{ Fractured Prefix Modifier \"Hale\" (Tier: 7) — Life }\n\
+35(30-39) to maximum Life (fractured)\n\
{ Master Crafted Suffix Modifier \"of Craft\" (Rank: 2) — Mana }\n\
30(26-30)% increased Mana Regeneration Rate (crafted)\n\
{ Suffix Modifier \"of Maiming\" (Tier: 1) }\n\
Attacks have 10% chance to Maim on Hit — Unscalable Value\n\
(Maimed enemies have 30% reduced Movement Speed)\n\
--------\n\
Corrupted\n";

        let item = parse(text).unwrap();
        let origins: Vec<_> = item.mods.iter().map(|m| (m.origin, m.generation)).collect();

        assert_eq!(
            origins,
            vec![
                (ModOrigin::Implicit, None),
                (ModOrigin::Fractured, Some(Generation::Prefix)),
                (ModOrigin::Crafted, Some(Generation::Suffix)),
                (ModOrigin::Rolled, Some(Generation::Suffix)),
            ]
        );

        assert_eq!(item.mods[0].lines, vec!["+14(12-16)% to Fire and Cold Resistances"]);
        assert_eq!(item.mods[1].lines, vec!["+35(30-39) to maximum Life"]);
        assert_eq!(item.mods[2].tier, None);
        assert_eq!(item.mods[3].lines, vec!["Attacks have 10% chance to Maim on Hit"]);
        assert!(item.corrupted);
    }

    #[test]
    fn rejects_text_that_is_not_an_item() {
        assert_eq!(parse(""), Err(ParseError::NotAnItem));
        assert_eq!(parse("hello world"), Err(ParseError::NotAnItem));
        assert_eq!(parse("Item Class: Abyss Jewels"), Err(ParseError::NotAnItem));
    }

    proptest! {
        /// The parser runs on whatever happens to be on the clipboard.
        #[test]
        fn never_panics_on_arbitrary_text(text in "\\PC{0,400}") {
            let _ = parse(&text);
        }

        #[test]
        fn never_panics_on_item_like_text(body in "[-{}()\"\u{2014}:a-zA-Z0-9 \n]{0,300}") {
            let _ = parse(&format!("Item Class: Abyss Jewels\nRarity: Magic\n{body}"));
        }
    }
}
