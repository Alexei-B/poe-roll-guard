//! The database of modifiers that can roll on each supported base item.
//!
//! The data is generated from the community `RePoE` export by
//! `scripts/generate-mod-db.ts` and compiled into the binary.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::item::{Generation, ItemMod};
use crate::text::{StatLine, StatTemplate};

const BUNDLED: &str = include_str!("../../../data/mod-db.json");
const SCHEMA_VERSION: u32 = 1;

/// One rollable tier of a modifier. Tier 1 is the best.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Tier {
    /// Tier number, starting at 1 for the best tier.
    pub tier: u8,
    /// The game's internal identifier of the modifier.
    pub mod_id: String,
    /// The affix name the game shows, for example `Tempered`.
    pub name: String,
    /// Minimum item level at which this tier can roll.
    pub required_level: u32,
    /// Spawn weight on this base.
    pub weight: u32,
    /// Stat lines with roll ranges.
    pub lines: Vec<String>,
}

impl Tier {
    /// Whether `lines` have this tier's wording with every value in range.
    fn describes(&self, lines: &[StatLine]) -> bool {
        self.lines.len() == lines.len()
            && self
                .lines
                .iter()
                .zip(lines)
                .all(|(own, line)| StatTemplate::parse(own).accepts(line))
    }
}

/// Every tier of one modifier on one base.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Family {
    /// Stable identifier, shared by every tier of the modifier.
    pub id: String,
    /// Whether the modifier is a prefix or a suffix.
    pub generation: Generation,
    /// Mod groups; an item cannot hold two modifiers that share a group.
    pub groups: Vec<String>,
    /// Human readable name with numbers replaced by `#`.
    pub label: String,
    /// Tiers ordered best first.
    pub tiers: Vec<Tier>,
}

impl Family {
    /// The tier with the given number.
    #[must_use]
    pub fn tier(&self, tier: u8) -> Option<&Tier> {
        self.tiers.iter().find(|candidate| candidate.tier == tier)
    }

    /// The number of the worst tier.
    #[must_use]
    pub fn worst_tier(&self) -> u8 {
        self.tiers.iter().map(|tier| tier.tier).max().unwrap_or(0)
    }

    /// The best tier that can roll at `item_level` (`None` means any level).
    #[must_use]
    pub fn best_rollable(&self, item_level: Option<u32>) -> Option<&Tier> {
        self.tiers
            .iter()
            .filter(|tier| item_level.is_none_or(|level| tier.required_level <= level))
            .min_by_key(|tier| tier.tier)
    }

    /// Whether this family shares a mod group with `other`.
    #[must_use]
    pub fn conflicts_with(&self, other: &Family) -> bool {
        self.groups.iter().any(|group| other.groups.contains(group))
    }
}

/// A base item and the modifiers that can roll on it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Base {
    /// Stable identifier, for example `ghastly-eye-jewel`.
    pub id: String,
    /// The base type name as the game prints it.
    pub name: String,
    /// The item class as printed on the `Item Class:` line.
    pub item_class: String,
    /// Every modifier that can roll on this base.
    pub families: Vec<Family>,
}

/// A modifier on an item, identified in the database.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Resolved<'db> {
    /// The modifier family.
    pub family: &'db Family,
    /// The tier that was rolled.
    pub tier: &'db Tier,
}

impl Base {
    /// The family with the given identifier.
    #[must_use]
    pub fn family(&self, id: &str) -> Option<&Family> {
        self.families.iter().find(|family| family.id == id)
    }

    /// Identifies a modifier copied from an item.
    ///
    /// A modifier is the tier whose wording matches and whose ranges contain
    /// every rolled value. Several tiers can fit (their ranges may overlap), in
    /// which case the affix name decides. The name alone is never enough: names
    /// are reused between modifiers, and a modifier whose text this database
    /// does not describe must come back as `None` so that the caller can refuse
    /// to judge the item instead of guessing.
    #[must_use]
    pub fn resolve(&self, item_mod: &ItemMod) -> Option<Resolved<'_>> {
        let generation = item_mod.generation?;
        let lines: Vec<StatLine> =
            item_mod.lines.iter().map(|line| StatLine::parse(line)).collect();

        let fitting: Vec<Resolved<'_>> = self
            .families
            .iter()
            .filter(|family| family.generation == generation)
            .flat_map(|family| family.tiers.iter().map(move |tier| Resolved { family, tier }))
            .filter(|candidate| candidate.tier.describes(&lines))
            .collect();

        let named: Vec<Resolved<'_>> = fitting
            .iter()
            .copied()
            .filter(|candidate| item_mod.name.as_deref() == Some(candidate.tier.name.as_str()))
            .collect();

        only(&named).or_else(|| only(&fitting))
    }
}

/// The single element of `candidates`, if there is exactly one.
fn only<'db>(candidates: &[Resolved<'db>]) -> Option<Resolved<'db>> {
    match candidates {
        [single] => Some(*single),
        _ => None,
    }
}

/// The modifier database.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ModDb {
    /// Version of the JSON layout.
    pub schema_version: u32,
    /// Where the data was generated from.
    pub source: String,
    /// Supported base items.
    pub bases: Vec<Base>,
}

/// Why a mod database could not be loaded.
#[derive(Debug, thiserror::Error)]
pub enum ModDbError {
    /// The JSON could not be parsed.
    #[error("the mod database is not valid JSON: {0}")]
    Json(#[from] serde_json::Error),
    /// The JSON has a layout this build does not understand.
    #[error("unsupported mod database schema version {0}")]
    SchemaVersion(u32),
    /// The data violates an assumption the rest of the code relies on.
    #[error("invalid mod database: {0}")]
    Invalid(String),
}

impl ModDb {
    /// Loads the database compiled into the binary.
    pub fn bundled() -> Result<Self, ModDbError> {
        Self::from_json(BUNDLED)
    }

    /// Loads and validates a database from JSON.
    pub fn from_json(json: &str) -> Result<Self, ModDbError> {
        let db: Self = serde_json::from_str(json)?;
        if db.schema_version != SCHEMA_VERSION {
            return Err(ModDbError::SchemaVersion(db.schema_version));
        }

        db.validate()?;
        Ok(db)
    }

    /// The base with the given identifier.
    #[must_use]
    pub fn base(&self, id: &str) -> Option<&Base> {
        self.bases.iter().find(|base| base.id == id)
    }

    fn validate(&self) -> Result<(), ModDbError> {
        for base in &self.bases {
            for family in &base.families {
                let context = || format!("{} / {}", base.name, family.id);

                if family.tiers.is_empty() {
                    return Err(ModDbError::Invalid(format!("{} has no tiers", context())));
                }

                let sequential =
                    family.tiers.iter().zip(1u8..).all(|(tier, expected)| tier.tier == expected);
                if !sequential {
                    return Err(ModDbError::Invalid(format!(
                        "{} tiers are not numbered 1..n",
                        context()
                    )));
                }

                if family.tiers.iter().any(|tier| tier.weight == 0 || tier.lines.is_empty()) {
                    return Err(ModDbError::Invalid(format!(
                        "{} has a tier that cannot roll or has no text",
                        context()
                    )));
                }
            }
        }

        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod testing {
    use super::*;

    pub(crate) const GHASTLY: &str = "ghastly-eye-jewel";
    pub(crate) const PHYS: &str = "MinionAddedPhysicalDamage";
    pub(crate) const SPEED: &str = "MinionAttackAndCastSpeed";
    pub(crate) const BLOCK: &str = "ChanceToBlockIfDamagedRecently";
    pub(crate) const LIFE: &str = "AbyssJewelLife";
    pub(crate) const FLAT_REGEN: &str = "FlatMinionLifeRegeneration";
    pub(crate) const PERCENT_REGEN: &str = "MinionLifeRegeneration";

    pub(crate) fn db() -> ModDb {
        ModDb::bundled().unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;
    use super::*;
    use crate::item::{self, ModOrigin, fixtures};

    fn affix(generation: Generation, name: &str, lines: &[&str]) -> ItemMod {
        ItemMod {
            generation: Some(generation),
            origin: ModOrigin::Rolled,
            name: Some(name.to_owned()),
            tier: None,
            lines: lines.iter().map(|&line| line.to_owned()).collect(),
        }
    }

    #[test]
    fn bundled_database_loads_and_covers_abyss_jewels() {
        let db = db();
        let names: Vec<_> = db.bases.iter().map(|base| base.name.as_str()).collect();
        for expected in [
            "Ghastly Eye Jewel",
            "Hypnotic Eye Jewel",
            "Murderous Eye Jewel",
            "Searching Eye Jewel",
        ] {
            assert!(names.contains(&expected), "missing {expected}");
        }
    }

    #[test]
    fn minion_physical_damage_has_six_tiers_best_first() {
        let db = db();
        let family = db.base(GHASTLY).unwrap().family(PHYS).unwrap();

        assert_eq!(family.generation, Generation::Prefix);
        assert_eq!(family.label, "Minions deal # to # additional Physical Damage");
        assert_eq!(family.worst_tier(), 6);
        assert_eq!(
            family.tier(1).unwrap().lines,
            vec!["Minions deal (23-26) to (33-39) additional Physical Damage"]
        );

        let levels: Vec<_> = family.tiers.iter().map(|tier| tier.required_level).collect();
        assert!(levels.is_sorted_by(|a, b| a >= b), "{levels:?}");
    }

    #[test]
    fn best_rollable_respects_item_level() {
        let db = db();
        let family = db.base(GHASTLY).unwrap().family(PHYS).unwrap();

        assert_eq!(family.best_rollable(None).unwrap().tier, 1);
        assert_eq!(family.best_rollable(Some(83)).unwrap().tier, 1);
        assert_eq!(family.best_rollable(Some(82)).unwrap().tier, 2);
        assert_eq!(family.best_rollable(Some(1)).unwrap().tier, 6);
    }

    #[test]
    fn flat_and_percent_minion_regeneration_conflict() {
        let db = db();
        let base = db.base(GHASTLY).unwrap();
        let flat = base.family(FLAT_REGEN).unwrap();

        assert!(flat.conflicts_with(base.family(PERCENT_REGEN).unwrap()));
        assert!(!flat.conflicts_with(base.family(SPEED).unwrap()));
    }

    #[test]
    fn resolves_the_modifiers_of_a_parsed_item() {
        let db = db();
        let base = db.base(GHASTLY).unwrap();
        let item = item::parse(fixtures::PHYS_AND_SPEED).unwrap();

        let resolved: Vec<_> = item
            .affixes()
            .map(|item_mod| base.resolve(item_mod).unwrap())
            .map(|resolved| (resolved.family.id.as_str(), resolved.tier.tier))
            .collect();

        assert_eq!(resolved, vec![(PHYS, 2), (SPEED, 1)]);
    }

    #[test]
    fn tiers_that_share_a_name_are_told_apart_by_value() {
        let db = db();
        let base = db.base(GHASTLY).unwrap();
        let wording = "Minions have 4(3-4)% chance to Blind on Hit with Attacks";

        let low = base.resolve(&affix(Generation::Suffix, "of Stifling", &[wording])).unwrap();
        let high = base
            .resolve(&affix(
                Generation::Suffix,
                "of Stifling",
                &["Minions have 6(5-6)% chance to Blind on Hit with Attacks"],
            ))
            .unwrap();

        assert_eq!((low.tier.tier, high.tier.tier), (2, 1));
    }

    #[test]
    fn modifiers_that_share_a_name_are_told_apart_by_wording() {
        let db = db();
        let base = db.base("murderous-eye-jewel").unwrap();

        let resolve = |weapon: &str| {
            let line = format!("2 to 3 Added Physical Damage with {weapon} Attacks");
            base.resolve(&affix(Generation::Prefix, "Glinting", &[&line]))
                .map(|resolved| resolved.family.id.clone())
        };

        assert_eq!(resolve("Sword").as_deref(), Some("AddedPhysicalDamageWithSwords"));
        assert_eq!(resolve("Axe").as_deref(), Some("AddedPhysicalDamageWithAxes"));
    }

    #[test]
    fn a_renamed_modifier_is_resolved_by_its_text() {
        let db = db();
        let base = db.base(GHASTLY).unwrap();

        let renamed = affix(
            Generation::Suffix,
            "of Bloodletting",
            &["Minions Leech 0.4(0.3-0.5)% of Damage as Life"],
        );

        assert_eq!(base.resolve(&renamed).unwrap().family.id, "MinionLifeLeech");
    }

    #[test]
    fn modifiers_the_database_does_not_describe_are_not_resolved() {
        let db = db();
        let base = db.base(GHASTLY).unwrap();

        let unknown = affix(Generation::Prefix, "Mysterious", &["Grants 3 Mystery"]);
        assert_eq!(base.resolve(&unknown), None);

        // A known name is not enough: names are reused between modifiers.
        let reworded = affix(
            Generation::Suffix,
            "of Vampirism",
            &["Minions Leech 0.4% of Damage as Vitality"],
        );

        assert_eq!(base.resolve(&reworded), None);

        // Nor is known wording with a value no tier allows.
        let out_of_range =
            affix(Generation::Suffix, "of Vampirism", &["Minions Leech 0.9% of Damage as Life"]);
        assert_eq!(base.resolve(&out_of_range), None);

        let wrong_slot = affix(
            Generation::Suffix,
            "Tempered",
            &["Minions deal 19(18-21) to 25(24-27) additional Physical Damage"],
        );

        assert_eq!(base.resolve(&wrong_slot), None);
    }

    #[test]
    fn every_tier_resolves_to_itself() {
        // Guards the generator and the resolver against each other: a modifier
        // rolled at the bottom of its range must be identified as that exact tier.
        let db = db();
        for base in &db.bases {
            for family in &base.families {
                for tier in &family.tiers {
                    let lines: Vec<String> =
                        tier.lines
                            .iter()
                            .map(|line| {
                                let template = StatTemplate::parse(line);
                                let mut lows =
                                    template.ranges.iter().map(|(low, _)| low.to_string());

                                template
                                    .shape
                                    .chars()
                                    .map(|c| {
                                        if c == '#' { lows.next().unwrap() } else { c.to_string() }
                                    })
                                    .collect()
                            })
                            .collect();

                    let item_mod = ItemMod {
                        generation: Some(family.generation),
                        origin: ModOrigin::Rolled,
                        name: Some(tier.name.clone()),
                        tier: Some(tier.tier),
                        lines,
                    };

                    let resolved = base.resolve(&item_mod);
                    assert_eq!(
                        resolved.map(|r| r.tier.mod_id.as_str()),
                        Some(tier.mod_id.as_str()),
                        "{} / {} tier {}",
                        base.name,
                        family.id,
                        tier.tier
                    );
                }
            }
        }
    }

    #[test]
    fn rejects_unsupported_or_inconsistent_data() {
        assert!(matches!(
            ModDb::from_json(r#"{"schemaVersion":2,"source":"x","bases":[]}"#),
            Err(ModDbError::SchemaVersion(2))
        ));

        assert!(matches!(ModDb::from_json("not json"), Err(ModDbError::Json(_))));

        let gap = r#"{"schemaVersion":1,"source":"x","bases":[{"id":"b","name":"B","itemClass":"C",
            "families":[{"id":"f","generation":"prefix","groups":[],"label":"l","tiers":[
            {"tier":2,"modId":"m","name":"n","requiredLevel":1,"weight":1,"lines":["x"]}]}]}]}"#;

        assert!(matches!(ModDb::from_json(gap), Err(ModDbError::Invalid(_))));
    }
}
