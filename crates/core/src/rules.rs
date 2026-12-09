//! The rules a player defines to describe the item they are rolling for.
//!
//! A rule is a tree: leaves require one modifier at a tier or better, and
//! groups combine their children with AND (`all`) or OR (`any`). There is
//! deliberately no negation, so adding a modifier can never turn a matching
//! item into a non-matching one.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::item::Generation;
use crate::moddb::{Base, Family, ModDb};

/// A node of the rule tree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Rule {
    /// The item must have this modifier at `worst_tier` or better.
    Mod {
        /// Identifier of the modifier family.
        family: String,
        /// The worst acceptable tier; tier 1 is the best.
        worst_tier: u8,
    },
    /// Every child rule must hold.
    All {
        /// The child rules.
        rules: Vec<Rule>,
    },
    /// At least one child rule must hold.
    Any {
        /// The child rules.
        rules: Vec<Rule>,
    },
}

/// A modifier an item has (or could gain), as the rules see it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Held<'a> {
    /// Identifier of the modifier family.
    pub family: &'a str,
    /// The tier that was rolled.
    pub tier: u8,
}

/// One leaf of a rule tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Condition<'a> {
    /// Identifier of the modifier family.
    pub family: &'a str,
    /// The worst acceptable tier.
    pub worst_tier: u8,
}

impl Condition<'_> {
    /// Whether one of `held` satisfies this condition.
    #[must_use]
    pub fn is_met(&self, held: &[Held<'_>]) -> bool {
        held.iter().any(|h| h.family == self.family && h.tier <= self.worst_tier)
    }
}

impl Rule {
    /// Whether an item holding exactly `held` satisfies this rule.
    ///
    /// An empty `all` group is vacuously true and an empty `any` group is
    /// false; [`validate`] reports both so they never reach the advisor.
    #[must_use]
    pub fn is_met(&self, held: &[Held<'_>]) -> bool {
        match self {
            Self::Mod { family, worst_tier } => {
                Condition { family, worst_tier: *worst_tier }.is_met(held)
            }
            Self::All { rules } => rules.iter().all(|rule| rule.is_met(held)),
            Self::Any { rules } => rules.iter().any(|rule| rule.is_met(held)),
        }
    }

    /// Every leaf of the tree, depth first.
    #[must_use]
    pub fn conditions(&self) -> Vec<Condition<'_>> {
        let mut out = Vec::new();
        self.collect_conditions(&mut out);
        out
    }

    fn collect_conditions<'a>(&'a self, out: &mut Vec<Condition<'a>>) {
        match self {
            Self::Mod { family, worst_tier } => {
                out.push(Condition { family, worst_tier: *worst_tier });
            }
            Self::All { rules } | Self::Any { rules } => {
                for rule in rules {
                    rule.collect_conditions(out);
                }
            }
        }
    }

    fn has_empty_group(&self) -> bool {
        match self {
            Self::Mod { .. } => false,
            Self::All { rules } | Self::Any { rules } => {
                rules.is_empty() || rules.iter().any(Self::has_empty_group)
            }
        }
    }
}

/// A named rule for one base item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Profile {
    /// Stable identifier.
    pub id: String,
    /// Name shown to the player.
    pub name: String,
    /// Identifier of the base item the rule applies to.
    pub base: String,
    /// The rule tree.
    pub rule: Rule,
}

/// Something wrong with a profile. A profile with problems cannot be used.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(export)]
pub enum Problem {
    /// The base item is not in the mod database.
    UnknownBase {
        /// The base identifier that was not found.
        base: String,
    },
    /// The rule has no modifier conditions at all.
    NoConditions,
    /// A group has no children.
    EmptyGroup,
    /// A condition names a modifier that cannot roll on the base.
    UnknownModifier {
        /// The family identifier that was not found.
        family: String,
    },
    /// A condition's tier does not exist for the modifier.
    TierOutOfRange {
        /// The family identifier.
        family: String,
        /// The tier the condition asks for.
        worst_tier: u8,
        /// How many tiers the modifier has.
        tiers: u8,
    },
    /// No magic item (one prefix and one suffix at most) can satisfy the rule.
    ImpossibleOnMagic,
}

/// Checks a profile against the mod database.
#[must_use]
pub fn validate(profile: &Profile, db: &ModDb) -> Vec<Problem> {
    let Some(base) = db.base(&profile.base) else {
        return vec![Problem::UnknownBase { base: profile.base.clone() }];
    };

    let mut problems = Vec::new();
    let conditions = profile.rule.conditions();
    if conditions.is_empty() {
        problems.push(Problem::NoConditions);
    } else if profile.rule.has_empty_group() {
        problems.push(Problem::EmptyGroup);
    }

    for condition in &conditions {
        match base.family(condition.family) {
            None => problems.push(Problem::UnknownModifier { family: condition.family.to_owned() }),
            Some(family) => {
                let tiers = family.worst_tier();
                if condition.worst_tier == 0 || condition.worst_tier > tiers {
                    problems.push(Problem::TierOutOfRange {
                        family: condition.family.to_owned(),
                        worst_tier: condition.worst_tier,
                        tiers,
                    });
                }
            }
        }
    }

    problems.dedup();

    if problems.is_empty() && !possible_on_magic(&profile.rule, base, None) {
        problems.push(Problem::ImpossibleOnMagic);
    }

    problems
}

/// Whether some magic item of this base and item level could satisfy `rule`
/// (`None` means any level).
pub(crate) fn possible_on_magic(rule: &Rule, base: &Base, item_level: Option<u32>) -> bool {
    let wanted: Vec<&Family> = {
        let mut families: Vec<&Family> = rule
            .conditions()
            .iter()
            .filter_map(|condition| base.family(condition.family))
            .collect();

        families.sort_by(|a, b| a.id.cmp(&b.id));
        families.dedup_by(|a, b| a.id == b.id);
        families
    };

    // The best tier that can roll is the most favourable case. A modifier
    // that cannot roll at all at this level is left out.
    let of = |generation: Generation| {
        let rollable = wanted
            .iter()
            .copied()
            .filter(move |family| family.generation == generation)
            .filter_map(move |family| Some((family, family.best_rollable(item_level)?.tier)));

        std::iter::once(None).chain(rollable.map(Some))
    };

    // A magic item holds at most one prefix and one suffix.
    of(Generation::Prefix).any(|prefix| {
        of(Generation::Suffix).any(|suffix| {
            if let (Some((prefix, _)), Some((suffix, _))) = (prefix, suffix)
                && prefix.conflicts_with(suffix)
            {
                return false;
            }

            let held: Vec<Held<'_>> = [prefix, suffix]
                .into_iter()
                .flatten()
                .map(|(family, tier)| Held { family: &family.id, tier })
                .collect();

            rule.is_met(&held)
        })
    })
}

#[cfg(test)]
pub(crate) mod testing {
    use super::*;
    use crate::moddb::testing::{BLOCK, GHASTLY, PHYS, SPEED};

    pub(crate) fn condition(family: &str, worst_tier: u8) -> Rule {
        Rule::Mod { family: family.to_owned(), worst_tier }
    }

    pub(crate) fn profile(rule: Rule) -> Profile {
        Profile { id: "p".to_owned(), name: "Test".to_owned(), base: GHASTLY.to_owned(), rule }
    }

    /// T2+ minion physical damage AND (attack speed OR block).
    pub(crate) fn phys_and_utility() -> Profile {
        profile(Rule::All {
            rules: vec![
                condition(PHYS, 2),
                Rule::Any { rules: vec![condition(SPEED, 1), condition(BLOCK, 1)] },
            ],
        })
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::testing::*;
    use super::*;
    use crate::moddb::testing::{BLOCK, FLAT_REGEN, LIFE, PERCENT_REGEN, PHYS, SPEED, db};

    fn held(family: &str, tier: u8) -> Held<'_> {
        Held { family, tier }
    }

    #[test]
    fn a_condition_accepts_its_tier_or_better() {
        let rule = condition(PHYS, 2);

        assert!(rule.is_met(&[held(PHYS, 1)]));
        assert!(rule.is_met(&[held(PHYS, 2)]));
        assert!(!rule.is_met(&[held(PHYS, 3)]));
        assert!(!rule.is_met(&[held(SPEED, 1)]));
        assert!(!rule.is_met(&[]));
    }

    #[test]
    fn groups_combine_with_and_and_or() {
        let rule = phys_and_utility().rule;

        assert!(rule.is_met(&[held(PHYS, 2), held(SPEED, 1)]));
        assert!(rule.is_met(&[held(PHYS, 1), held(BLOCK, 1)]));
        assert!(!rule.is_met(&[held(PHYS, 2)]));
        assert!(!rule.is_met(&[held(SPEED, 1)]));
        assert!(!rule.is_met(&[held(PHYS, 3), held(SPEED, 1)]));
    }

    #[test]
    fn conditions_are_listed_depth_first() {
        let rule = phys_and_utility().rule;
        let families: Vec<_> = rule.conditions().iter().map(|c| c.family).collect();
        assert_eq!(families, vec![PHYS, SPEED, BLOCK]);
    }

    #[test]
    fn rules_serialise_as_tagged_camel_case_json() {
        let json = serde_json::to_value(condition(PHYS, 2)).unwrap();
        assert_eq!(json, serde_json::json!({ "type": "mod", "family": PHYS, "worstTier": 2 }));

        let group: Rule =
            serde_json::from_value(serde_json::json!({ "type": "any", "rules": [] })).unwrap();
        assert_eq!(group, Rule::Any { rules: vec![] });
    }

    #[test]
    fn a_sound_profile_has_no_problems() {
        assert_eq!(validate(&phys_and_utility(), &db()), vec![]);
    }

    #[test]
    fn validation_reports_structural_problems() {
        let db = db();

        let mut unknown_base = phys_and_utility();
        unknown_base.base = "nope".to_owned();
        assert_eq!(
            validate(&unknown_base, &db),
            vec![Problem::UnknownBase { base: "nope".to_owned() }]
        );

        assert_eq!(
            validate(&profile(Rule::All { rules: vec![] }), &db),
            vec![Problem::NoConditions]
        );

        assert_eq!(
            validate(
                &profile(Rule::All {
                    rules: vec![condition(PHYS, 1), Rule::Any { rules: vec![] }]
                }),
                &db
            ),
            vec![Problem::EmptyGroup]
        );

        assert_eq!(
            validate(&profile(condition("Nonsense", 1)), &db),
            vec![Problem::UnknownModifier { family: "Nonsense".to_owned() }]
        );

        assert_eq!(
            validate(&profile(condition(PHYS, 7)), &db),
            vec![Problem::TierOutOfRange { family: PHYS.to_owned(), worst_tier: 7, tiers: 6 }]
        );

        assert_eq!(
            validate(&profile(condition(PHYS, 0)), &db),
            vec![Problem::TierOutOfRange { family: PHYS.to_owned(), worst_tier: 0, tiers: 6 }]
        );
    }

    #[test]
    fn validation_rejects_rules_no_magic_item_can_meet() {
        let db = db();

        // Two prefixes.
        let two_prefixes =
            profile(Rule::All { rules: vec![condition(PHYS, 2), condition(LIFE, 2)] });
        assert_eq!(validate(&two_prefixes, &db), vec![Problem::ImpossibleOnMagic]);

        // A prefix and a suffix that share a mod group.
        let same_group = profile(Rule::All {
            rules: vec![condition(FLAT_REGEN, 1), condition(PERCENT_REGEN, 1)],
        });

        assert_eq!(validate(&same_group, &db), vec![Problem::ImpossibleOnMagic]);

        // Either prefix is fine.
        let either = profile(Rule::Any { rules: vec![condition(PHYS, 2), condition(LIFE, 2)] });
        assert_eq!(validate(&either, &db), vec![]);
    }

    fn arbitrary_rule() -> impl Strategy<Value = Rule> {
        let families = prop_oneof![Just(PHYS), Just(SPEED), Just(BLOCK), Just(LIFE)];
        let leaf = (families, 1u8..=6).prop_map(|(family, tier)| condition(family, tier));

        leaf.prop_recursive(3, 16, 4, |inner| {
            prop_oneof![
                prop::collection::vec(inner.clone(), 0..4).prop_map(|rules| Rule::All { rules }),
                prop::collection::vec(inner, 0..4).prop_map(|rules| Rule::Any { rules }),
            ]
        })
    }

    fn arbitrary_held() -> impl Strategy<Value = Vec<(&'static str, u8)>> {
        let families = prop_oneof![Just(PHYS), Just(SPEED), Just(BLOCK), Just(LIFE)];
        prop::collection::vec((families, 1u8..=6), 0..4)
    }

    proptest! {
        /// Rules have no negation, so gaining a modifier never un-matches an
        /// item. The advisor relies on this when it looks for completions.
        #[test]
        fn rules_are_monotonic(
            rule in arbitrary_rule(),
            base in arbitrary_held(),
            extra in arbitrary_held(),
        ) {
            let before: Vec<Held<'_>> = base.iter().map(|&(f, t)| held(f, t)).collect();
            let mut after = before.clone();
            after.extend(extra.iter().map(|&(f, t)| held(f, t)));

            prop_assert!(!rule.is_met(&before) || rule.is_met(&after));
        }

        #[test]
        fn rules_round_trip_through_json(rule in arbitrary_rule()) {
            let json = serde_json::to_string(&rule).unwrap();
            prop_assert_eq!(serde_json::from_str::<Rule>(&json).unwrap(), rule);
        }
    }
}
