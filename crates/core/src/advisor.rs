//! Decides what to do with an item: stop, augment or reroll.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::item::{Generation, Item, ItemMod, Rarity};
use crate::moddb::{Base, Family, ModDb, Resolved};
use crate::rules::{Condition, Held, Profile, Rule, possible_on_magic, validate};

/// What the player should do next with the item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Verdict {
    /// The item satisfies the rule. Do not modify it.
    Done,
    /// One open affix slot could complete the rule: use an Orb of Augmentation.
    Augment,
    /// The item cannot be completed as it is: use an Orb of Alteration.
    Reroll,
    /// The item is normal rarity: use an Orb of Transmutation.
    Transmute,
    /// The rule does not apply to this item, which is left unguarded.
    NotApplicable,
    /// The item could not be read reliably. It is guarded until the player
    /// decides, because rolling over an unread item could destroy a match.
    Unreadable,
}

/// Why an item was judged [`Verdict::NotApplicable`] or [`Verdict::Unreadable`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Obstacle {
    /// The active profile has problems.
    InvalidProfile,
    /// The item is not the base the profile is for.
    WrongBase,
    /// The item is rare or unique.
    UnsupportedRarity,
    /// The item is corrupted and cannot be modified.
    Corrupted,
    /// The item is mirrored and cannot be modified.
    Mirrored,
    /// The item is unidentified.
    Unidentified,
    /// The modifiers on the item do not look like a magic item's.
    UnexpectedModifiers,
    /// A modifier is not in the mod database.
    UnknownModifier,
}

/// How much of the rule the item satisfies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum MatchLevel {
    /// The whole rule is satisfied.
    Full,
    /// At least one condition is satisfied.
    Partial,
    /// No condition is satisfied.
    None,
}

/// One modifier of the judged item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ModReport {
    /// Prefix or suffix.
    pub generation: Generation,
    /// The affix name printed by the game.
    pub name: Option<String>,
    /// Stat lines as printed by the game.
    pub lines: Vec<String>,
    /// The identified family, if the modifier is in the database.
    pub family: Option<String>,
    /// The tier according to the database.
    pub tier: Option<u8>,
    /// The tier printed by the game, when it disagrees with the database.
    pub game_tier_differs: Option<u8>,
    /// Whether this modifier satisfies one of the rule's conditions.
    pub wanted: bool,
}

/// The state of one condition of the rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ConditionReport {
    /// Identifier of the modifier family.
    pub family: String,
    /// Display name of the modifier.
    pub label: String,
    /// The worst acceptable tier.
    pub worst_tier: u8,
    /// Whether the item satisfies the condition.
    pub met: bool,
    /// The tier the item has of this modifier, if any.
    pub held_tier: Option<u8>,
    /// The item level from which a tier that satisfies the condition can
    /// roll, if the item's own level is below it.
    pub needs_item_level: Option<u32>,
}

/// The advisor's judgement of an item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Advice {
    /// What to do next.
    pub verdict: Verdict,
    /// Why the item could not be judged, if it could not.
    pub obstacle: Option<Obstacle>,
    /// How much of the rule is satisfied.
    pub match_level: MatchLevel,
    /// The item's name for display.
    pub item_name: String,
    /// The item's level, when the game printed it.
    pub item_level: Option<u32>,
    /// Whether no roll can make the item satisfy the rule, because its item
    /// level is too low for a tier the rule needs. The item is judged and
    /// guarded all the same; this is a warning that rolling it is pointless.
    /// See [`ConditionReport::needs_item_level`].
    pub out_of_reach: bool,
    /// The item's prefix and suffix modifiers.
    pub mods: Vec<ModReport>,
    /// Each condition of the rule and whether it is met.
    pub conditions: Vec<ConditionReport>,
    /// Display names of the modifiers an augmentation could add to complete the rule.
    pub completions: Vec<String>,
}

/// Judges `item` against `profile`.
#[must_use]
pub fn advise(item: &Item, profile: &Profile, db: &ModDb) -> Advice {
    let unjudged = |obstacle| Advice {
        verdict: Verdict::NotApplicable,
        obstacle: Some(obstacle),
        match_level: MatchLevel::None,
        item_name: item.display_name().to_owned(),
        item_level: item.item_level,
        out_of_reach: false,
        mods: Vec::new(),
        conditions: Vec::new(),
        completions: Vec::new(),
    };

    let Some(base) = db.base(&profile.base).filter(|_| validate(profile, db).is_empty()) else {
        return unjudged(Obstacle::InvalidProfile);
    };

    if !item.is_base(&base.name) {
        return unjudged(Obstacle::WrongBase);
    }

    let reading = Reading::of(item, base);
    let held = reading.held();
    let conditions = profile.rule.conditions();
    let condition_reports: Vec<ConditionReport> = conditions
        .iter()
        .map(|condition| ConditionReport {
            family: condition.family.to_owned(),
            label: base
                .family(condition.family)
                .map_or_else(|| condition.family.to_owned(), |family| family.label.clone()),
            worst_tier: condition.worst_tier,
            met: condition.is_met(&held),
            held_tier: held.iter().find(|h| h.family == condition.family).map(|h| h.tier),
            needs_item_level: base
                .family(condition.family)
                .and_then(|family| level_needed(family, condition.worst_tier))
                .filter(|needed| item.item_level.is_some_and(|level| level < *needed)),
        })
        .collect();

    let match_level = if profile.rule.is_met(&held) {
        MatchLevel::Full
    } else if condition_reports.iter().any(|condition| condition.met) {
        MatchLevel::Partial
    } else {
        MatchLevel::None
    };

    let judgement = judge(item, &reading, &profile.rule, base, match_level);

    // The rule is sound, so if nothing can meet it the item's level is why.
    let out_of_reach = matches!(judgement.verdict, Verdict::Reroll | Verdict::Transmute)
        && !possible_on_magic(&profile.rule, base, item.item_level);

    Advice {
        verdict: judgement.verdict,
        obstacle: judgement.obstacle,
        match_level,
        item_name: item.display_name().to_owned(),
        item_level: item.item_level,
        out_of_reach,
        mods: reading.report(&conditions),
        conditions: condition_reports,
        completions: judgement.completions.iter().map(|family| family.label.clone()).collect(),
    }
}

/// The lowest item level at which `family` can roll at `worst_tier` or better.
fn level_needed(family: &Family, worst_tier: u8) -> Option<u32> {
    family.tiers.iter().filter(|tier| tier.tier <= worst_tier).map(|tier| tier.required_level).min()
}

/// The item's prefix and suffix modifiers, each identified in the database
/// where possible.
struct Reading<'a> {
    affixes: Vec<(&'a ItemMod, Option<Resolved<'a>>)>,
}

impl<'a> Reading<'a> {
    fn of(item: &'a Item, base: &'a Base) -> Self {
        Self {
            affixes: item.affixes().map(|item_mod| (item_mod, base.resolve(item_mod))).collect(),
        }
    }

    fn resolved(&self) -> impl Iterator<Item = Resolved<'a>> + '_ {
        self.affixes.iter().filter_map(|(_, resolved)| *resolved)
    }

    fn held(&self) -> Vec<Held<'a>> {
        self.resolved().map(|r| Held { family: &r.family.id, tier: r.tier.tier }).collect()
    }

    fn count(&self, generation: Generation) -> usize {
        self.affixes.iter().filter(|(item_mod, _)| item_mod.generation == Some(generation)).count()
    }

    fn has_unknown(&self) -> bool {
        self.affixes.iter().any(|(_, resolved)| resolved.is_none())
    }

    fn report(&self, conditions: &[Condition<'_>]) -> Vec<ModReport> {
        self.affixes
            .iter()
            .filter_map(|(item_mod, resolved)| {
                let tier = resolved.map(|r| r.tier.tier);

                Some(ModReport {
                    generation: item_mod.generation?,
                    name: item_mod.name.clone(),
                    lines: item_mod.lines.clone(),
                    family: resolved.map(|r| r.family.id.clone()),
                    tier,
                    game_tier_differs: item_mod
                        .tier
                        .filter(|game| tier.is_some_and(|ours| ours != *game)),
                    wanted: resolved.is_some_and(|r| {
                        let own = [Held { family: &r.family.id, tier: r.tier.tier }];
                        conditions.iter().any(|condition| condition.is_met(&own))
                    }),
                })
            })
            .collect()
    }
}

struct Judgement<'db> {
    verdict: Verdict,
    obstacle: Option<Obstacle>,
    completions: Vec<&'db Family>,
}

impl Judgement<'_> {
    fn of(verdict: Verdict) -> Self {
        Self { verdict, obstacle: None, completions: Vec::new() }
    }

    fn blocked_by(verdict: Verdict, obstacle: Obstacle) -> Self {
        Self { verdict, obstacle: Some(obstacle), completions: Vec::new() }
    }
}

fn judge<'db>(
    item: &Item,
    reading: &Reading<'_>,
    rule: &Rule,
    base: &'db Base,
    match_level: MatchLevel,
) -> Judgement<'db> {
    let fixed = [
        (item.unidentified, Obstacle::Unidentified),
        (item.corrupted, Obstacle::Corrupted),
        (item.mirrored, Obstacle::Mirrored),
    ];

    if let Some((_, obstacle)) = fixed.into_iter().find(|(applies, _)| *applies) {
        return Judgement::blocked_by(Verdict::NotApplicable, obstacle);
    }

    match item.rarity {
        Rarity::Normal => return Judgement::of(Verdict::Transmute),
        Rarity::Magic => {}
        Rarity::Rare | Rarity::Unique | Rarity::Other => {
            return Judgement::blocked_by(Verdict::NotApplicable, Obstacle::UnsupportedRarity);
        }
    }

    // From here on a wrong answer could cost the player a finished item, so
    // anything unexpected makes the item unreadable instead of rerollable.
    let prefixes = reading.count(Generation::Prefix);
    let suffixes = reading.count(Generation::Suffix);
    if prefixes > 1 || suffixes > 1 || prefixes + suffixes == 0 {
        return Judgement::blocked_by(Verdict::Unreadable, Obstacle::UnexpectedModifiers);
    }

    if reading.has_unknown() {
        return Judgement::blocked_by(Verdict::Unreadable, Obstacle::UnknownModifier);
    }

    if match_level == MatchLevel::Full {
        return Judgement::of(Verdict::Done);
    }

    let present: Vec<&Family> = reading.resolved().map(|r| r.family).collect();
    let held = reading.held();
    let completions: Vec<&Family> =
        [(Generation::Prefix, prefixes == 0), (Generation::Suffix, suffixes == 0)]
            .into_iter()
            .filter_map(|(slot, open)| open.then_some(slot))
            .flat_map(|slot| completions(rule, base, slot, &present, &held, item.item_level))
            .collect();

    let verdict = if completions.is_empty() { Verdict::Reroll } else { Verdict::Augment };
    Judgement { verdict, obstacle: None, completions }
}

/// The families that would complete `rule` if rolled into the open `slot`.
fn completions<'db>(
    rule: &Rule,
    base: &'db Base,
    slot: Generation,
    present: &[&Family],
    held: &[Held<'_>],
    item_level: Option<u32>,
) -> Vec<&'db Family> {
    let mut found: Vec<&Family> = Vec::new();
    for condition in rule.conditions() {
        let Some(family) = base.family(condition.family) else {
            continue;
        };

        if family.generation != slot
            || found.iter().any(|seen| seen.id == family.id)
            || present.iter().any(|other| family.conflicts_with(other))
        {
            continue;
        }

        // Rules are monotonic, so the best tier that can roll is the only one
        // worth trying.
        let Some(best) = family.best_rollable(item_level) else {
            continue;
        };

        let mut with_extra = held.to_vec();
        with_extra.push(Held { family: &family.id, tier: best.tier });
        if rule.is_met(&with_extra) {
            found.push(family);
        }
    }

    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item::{self, fixtures};
    use crate::moddb::testing::{BLOCK, FLAT_REGEN, LIFE, PERCENT_REGEN, PHYS, SPEED, db};
    use crate::rules::testing::{condition, phys_and_utility, profile};

    fn judge(text: &str, profile: &Profile) -> Advice {
        advise(&item::parse(text).unwrap(), profile, &db())
    }

    #[test]
    fn a_complete_item_is_done() {
        let advice = judge(fixtures::PHYS_AND_SPEED, &phys_and_utility());

        assert_eq!(advice.verdict, Verdict::Done);
        assert_eq!(advice.match_level, MatchLevel::Full);
        assert_eq!(advice.obstacle, None);
        assert!(advice.mods.iter().all(|m| m.wanted));
        assert_eq!(advice.mods[0].tier, Some(2));
        assert_eq!(advice.mods[0].game_tier_differs, None);
        let met: Vec<_> = advice.conditions.iter().map(|c| (c.family.as_str(), c.met)).collect();
        assert_eq!(met, vec![(PHYS, true), (SPEED, true), (BLOCK, false)]);
    }

    #[test]
    fn a_wanted_prefix_with_an_open_suffix_should_be_augmented() {
        let advice = judge(fixtures::PHYS_ONLY, &phys_and_utility());

        assert_eq!(advice.verdict, Verdict::Augment);
        assert_eq!(advice.match_level, MatchLevel::Partial);
        assert_eq!(advice.completions.len(), 2, "{:?}", advice.completions);
    }

    #[test]
    fn a_wanted_suffix_with_an_open_prefix_should_be_augmented() {
        let advice = judge(fixtures::SPEED_ONLY, &phys_and_utility());

        assert_eq!(advice.verdict, Verdict::Augment);
        assert_eq!(advice.completions, vec!["Minions deal # to # additional Physical Damage"]);
    }

    #[test]
    fn a_full_item_that_falls_short_should_be_rerolled() {
        let advice = judge(fixtures::LOW_PHYS_AND_JUNK, &phys_and_utility());

        assert_eq!(advice.verdict, Verdict::Reroll);
        assert_eq!(advice.match_level, MatchLevel::None);
        let phys = &advice.conditions[0];
        assert_eq!((phys.met, phys.held_tier), (false, Some(5)));
        assert!(!advice.mods[0].wanted);
    }

    #[test]
    fn an_open_slot_that_cannot_complete_the_rule_means_reroll() {
        // Tier 5 physical damage: the suffix is open, but no suffix can make up
        // for the prefix being too low.
        let low_phys_only = fixtures::LOW_PHYS_AND_JUNK
            .replace("{ Suffix Modifier \"of Dexterity\" (Tier: 1) — Attribute }\n", "")
            .replace("+14(12-16) to Dexterity\n", "");

        let advice = judge(&low_phys_only, &phys_and_utility());

        assert_eq!(advice.mods.len(), 1);
        assert_eq!(advice.verdict, Verdict::Reroll);
    }

    #[test]
    fn augmenting_needs_a_tier_the_item_level_allows() {
        // Tier 1 physical damage needs item level 83, tier 2 needs 72.
        let rule = profile(Rule::Any {
            rules: vec![
                Rule::All { rules: vec![condition(PHYS, 1), condition(SPEED, 1)] },
                Rule::All { rules: vec![condition(PHYS, 2), condition(BLOCK, 1)] },
            ],
        });
        assert_eq!(judge(fixtures::SPEED_ONLY, &rule).verdict, Verdict::Augment);

        // The rule can still be met at this level, but not by adding to this suffix.
        let low_level = fixtures::SPEED_ONLY.replace("Item Level: 84", "Item Level: 82");
        let advice = judge(&low_level, &rule);
        assert_eq!((advice.verdict, advice.out_of_reach), (Verdict::Reroll, false));
        assert_eq!(advice.item_level, Some(82));

        let needed: Vec<_> = advice.conditions.iter().map(|c| c.needs_item_level).collect();
        assert_eq!(needed, vec![Some(83), None, None, None]);
    }

    #[test]
    fn an_item_whose_level_rules_a_match_out_is_judged_with_a_warning() {
        let rule = phys_and_utility();
        let low_level = fixtures::SPEED_ONLY.replace("Item Level: 84", "Item Level: 71");
        let advice = judge(&low_level, &rule);

        // Nothing an augmentation could add would finish it, so: roll again.
        assert_eq!((advice.verdict, advice.obstacle), (Verdict::Reroll, None));
        assert!(advice.out_of_reach);
        assert_eq!(advice.match_level, MatchLevel::Partial);

        let needed: Vec<_> =
            advice.conditions.iter().map(|c| (c.family.as_str(), c.needs_item_level)).collect();
        assert_eq!(needed, vec![(PHYS, Some(72)), (SPEED, None), (BLOCK, None)]);

        // One level more and tier 2 can roll.
        let high_enough = fixtures::SPEED_ONLY.replace("Item Level: 84", "Item Level: 72");
        let advice = judge(&high_enough, &rule);
        assert_eq!((advice.verdict, advice.out_of_reach), (Verdict::Augment, false));

        // A match is a match, whatever the level says could have rolled.
        let done = fixtures::PHYS_AND_SPEED.replace("Item Level: 84", "Item Level: 1");
        let advice = judge(&done, &rule);
        assert_eq!((advice.verdict, advice.out_of_reach), (Verdict::Done, false));
    }

    #[test]
    fn augmenting_is_ruled_out_by_a_shared_mod_group() {
        // The prefix slot is open and the rule wants flat regeneration, a
        // prefix. But the item holds percent regeneration, which shares a mod
        // group with it, so the flat one can never roll onto this item.
        let percent_regen_only = fixtures::SPEED_ONLY
            .replace("of Training", "of Longevity")
            .replace(
                "Minions have 4(4-6)% increased Attack Speed\n",
                "Minions Regenerate 0.5(0.4-0.8)% of Life per second\n",
            )
            .replace("Minions have 4(4-6)% increased Cast Speed\n", "");

        let needs_flat = profile(condition(FLAT_REGEN, 3));
        let advice = judge(&percent_regen_only, &needs_flat);

        assert_eq!(advice.mods[0].family.as_deref(), Some(PERCENT_REGEN));
        assert_eq!(advice.verdict, Verdict::Reroll);
    }

    #[test]
    fn a_rule_met_by_one_modifier_is_done_even_with_an_open_slot() {
        let advice = judge(fixtures::PHYS_ONLY, &profile(condition(PHYS, 2)));
        assert_eq!(advice.verdict, Verdict::Done);
    }

    #[test]
    fn an_unwanted_modifier_with_a_useful_open_slot_should_be_augmented() {
        let either = profile(Rule::Any { rules: vec![condition(PHYS, 2), condition(LIFE, 1)] });
        assert_eq!(judge(fixtures::SPEED_ONLY, &either).verdict, Verdict::Augment);
    }

    #[test]
    fn normal_items_need_transmuting() {
        assert_eq!(judge(fixtures::NORMAL, &phys_and_utility()).verdict, Verdict::Transmute);
    }

    #[test]
    fn items_the_profile_does_not_cover_are_not_applicable() {
        let profile = phys_and_utility();
        let cases = [
            (fixtures::MURDEROUS, Obstacle::WrongBase),
            (fixtures::ALTERATION, Obstacle::WrongBase),
            (fixtures::RARE, Obstacle::UnsupportedRarity),
            (fixtures::CORRUPTED, Obstacle::Corrupted),
        ];

        for (text, obstacle) in cases {
            let advice = judge(text, &profile);
            assert_eq!((advice.verdict, advice.obstacle), (Verdict::NotApplicable, Some(obstacle)));
        }
    }

    #[test]
    fn a_rare_item_still_reports_what_it_matches() {
        let advice = judge(fixtures::RARE, &phys_and_utility());
        assert_eq!(advice.match_level, MatchLevel::Full);
        assert_eq!(advice.mods.len(), 3);
    }

    #[test]
    fn an_invalid_profile_judges_nothing() {
        let advice = judge(fixtures::PHYS_AND_SPEED, &profile(Rule::All { rules: vec![] }));
        assert_eq!(
            (advice.verdict, advice.obstacle),
            (Verdict::NotApplicable, Some(Obstacle::InvalidProfile))
        );
    }

    #[test]
    fn an_unknown_modifier_makes_the_item_unreadable() {
        let mystery = fixtures::PHYS_AND_SPEED
            .replace("of Training", "of Mystery")
            .replace("increased Attack Speed", "increased Mystery")
            .replace("increased Cast Speed", "increased Enigma");

        let advice = judge(&mystery, &phys_and_utility());

        assert_eq!(
            (advice.verdict, advice.obstacle),
            (Verdict::Unreadable, Some(Obstacle::UnknownModifier))
        );

        assert_eq!(advice.mods[1].family, None);
    }

    #[test]
    fn a_magic_item_without_readable_modifiers_is_unreadable() {
        // The pre-3.29 plain format has no modifier headers.
        let plain = "Item Class: Abyss Jewels\n\
Rarity: Magic\n\
Flaring Ghastly Eye Jewel\n\
--------\n\
Item Level: 84\n\
--------\n\
Minions deal 24 to 36 additional Physical Damage\n";

        let advice = judge(plain, &phys_and_utility());

        assert_eq!(
            (advice.verdict, advice.obstacle),
            (Verdict::Unreadable, Some(Obstacle::UnexpectedModifiers))
        );
    }

    #[test]
    fn a_tier_the_game_reports_differently_is_flagged() {
        let relabelled = fixtures::PHYS_ONLY.replace("(Tier: 1)", "(Tier: 3)");
        let advice = judge(&relabelled, &phys_and_utility());

        assert_eq!(advice.mods[0].tier, Some(1));
        assert_eq!(advice.mods[0].game_tier_differs, Some(3));
    }
}
