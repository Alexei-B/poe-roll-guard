//! The input gate: decides which left clicks on a guarded item get through.
//!
//! The gate never produces input. It only watches the player's own clicks and
//! refuses the ones that would modify an item that should not be modified.
//!
//! The gate cannot see the game's item grid. It knows an item by its text and
//! by the spots where that text was read: the cursor positions at the time. A
//! click within [`GateSettings::guard_radius`] of such a spot is a click on
//! that item. How far the item extends beyond its spots is not known, and it
//! can be a lot: the crafting slot of the currency stash tab is several times
//! the size of the item in it. So a click on a spot that has not been read,
//! but lies within [`GateSettings::item_reach`] of a guarded item, is refused
//! until that spot has been read. Reading it either finds the same text, which
//! adds the spot to the item, or another item, which is then guarded by itself.
//!
//! Guarded items stay guarded until they are read again, unlocked or the gate
//! is reset, so finished items remain protected while the next one is rolled.
//!
//! An item that should be augmented is blocked until the player has put down
//! the orb that rolled it: by letting go of Shift, which drops an orb kept on
//! the cursor, or by a right-click, which picks another one up. Either is
//! taken as the switch to an Orb of Augmentation. The gate also keeps a belief
//! about which orb is on the cursor, built from where the player right-clicked
//! and where the orbs were when the player checked them. It cannot know more
//! than that, so it is only used where it is certain: a pickup at the spot of
//! the Orb of Alteration does not open the lock, and one at the spot of the
//! Orb of Augmentation opens it whatever came before.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::item::Orb;

/// A position on screen, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Point {
    /// Horizontal position.
    pub x: i32,
    /// Vertical position.
    pub y: i32,
}

impl Point {
    /// Whether `other` is at most `radius` pixels away.
    #[must_use]
    pub fn is_within(self, other: Point, radius: u32) -> bool {
        self.distance_squared(other) <= i128::from(radius) * i128::from(radius)
    }

    /// Squared distance; wide enough that no pair of points can overflow it.
    fn distance_squared(self, other: Point) -> i128 {
        let dx = i128::from(self.x) - i128::from(other.x);
        let dy = i128::from(self.y) - i128::from(other.y);
        dx * dx + dy * dy
    }
}

/// Whether an input event reaches the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    /// Let the event through.
    Pass,
    /// Swallow the event.
    Block,
}

/// The state of the guarded item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Lock {
    /// The item may be clicked.
    Open,
    /// The item was clicked since it was last read, so what it holds now is
    /// unknown. Blocked until it is read again.
    NeedsCheck,
    /// The item should be augmented. Blocked until the player lets go of the
    /// orb that rolled it or picks another one up, and while an Orb of
    /// Alteration is known to be on the cursor.
    UseAugment,
    /// The item is finished. Blocked until explicitly unlocked.
    Done,
    /// The item could not be read. Blocked until explicitly unlocked.
    Unreadable,
}

/// What the gate believes is on the cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "state", content = "orb", rename_all = "camelCase")]
pub enum Hand {
    /// Nothing: the last orb picked up has been used.
    Empty,
    /// Something was right-clicked that could not be identified.
    Unknown,
    /// The player right-clicked where this orb is known to be.
    Holding(Orb),
}

/// Tunable distances and behaviour of the gate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GateSettings {
    /// Clicks within this many pixels of a spot where an item was read count
    /// as clicks on that item. Roughly half the diagonal of an inventory cell.
    pub guard_radius: u32,
    /// How far from a spot where it was read an item may still extend, in
    /// pixels. Unread spots this close to a guarded item are not clicked
    /// through.
    pub item_reach: u32,
    /// Right-clicks within this many pixels of a known orb position count as
    /// picking that orb up.
    pub orb_radius: u32,
    /// Whether a click on a guarded item must be followed by a reading before
    /// the next click is allowed.
    pub require_check: bool,
}

/// How many items are guarded at once before the oldest is given up.
const MAX_TARGETS: usize = 64;

/// How many spots are remembered for one item. More add nothing: the unread
/// rest of the item is covered by [`GateSettings::item_reach`].
const MAX_SPOTS: usize = 16;

/// How many spots that hold nothing to guard are remembered.
const MAX_CLEAR_SPOTS: usize = 64;

/// A guarded item.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Target {
    /// Where the item has been read, newest first. Never empty.
    spots: Vec<Point>,
    lock: Lock,
    /// The item's text when it was last read. It is what tells the item from
    /// its neighbours, and a fresh reading from a stale one.
    text: String,
    /// Whether the player has released Shift or right-clicked since the item
    /// was read: the orb that was on the cursor then is no longer the one in
    /// use. Only matters under [`Lock::UseAugment`].
    switched: bool,
}

impl Target {
    /// Whether a click on the item is let through with `hand` on the cursor.
    fn admits(&self, hand: Hand) -> bool {
        match self.lock {
            Lock::Open => true,
            Lock::UseAugment => match hand {
                Hand::Holding(Orb::Augmentation) => true,
                Hand::Holding(Orb::Alteration) => false,
                Hand::Empty | Hand::Unknown => self.switched,
            },
            Lock::NeedsCheck | Lock::Done | Lock::Unreadable => false,
        }
    }

    /// Whether one of the item's spots is at most `distance` from `position`.
    fn is_within(&self, position: Point, distance: u32) -> bool {
        self.spots.iter().any(|spot| spot.is_within(position, distance))
    }

    /// Squared distance from `position` to the closest of the item's spots.
    fn distance_squared(&self, position: Point) -> i128 {
        self.spots.iter().map(|spot| spot.distance_squared(position)).min().unwrap_or(i128::MAX)
    }
}

/// What the gate knows about a position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    /// On the guarded item with this index.
    Item(usize),
    /// Read, and found to hold nothing to guard.
    Clear,
    /// Not read, and close enough to a guarded item to be part of it.
    Unread,
    /// Not read, and too far from every guarded item to be part of one.
    Apart,
}

/// The gate state machine. See the module documentation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gate {
    settings: GateSettings,
    /// Guarded items, the one read longest ago first.
    targets: Vec<Target>,
    /// Spots near guarded items that were read and hold nothing to guard,
    /// oldest first. Clicks on them go through.
    clear_spots: Vec<Point>,
    hand: Hand,
    /// Whether the orb in hand was applied while Shift was held, in which case
    /// it stays on the cursor until Shift is released.
    applied_with_shift: bool,
    last_pickup: Option<Point>,
    alteration: Option<Point>,
    augmentation: Option<Point>,
    /// A left press was blocked, so its release must be swallowed as well.
    swallow_release: bool,
}

impl Gate {
    /// Creates a gate that guards nothing yet.
    #[must_use]
    pub fn new(settings: GateSettings) -> Self {
        Self {
            settings,
            targets: Vec::new(),
            clear_spots: Vec::new(),
            hand: Hand::Unknown,
            applied_with_shift: false,
            last_pickup: None,
            alteration: None,
            augmentation: None,
            swallow_release: false,
        }
    }

    /// Replaces the settings without touching the guarded items.
    pub fn set_settings(&mut self, settings: GateSettings) {
        self.settings = settings;
    }

    /// The lock on the guarded item at `position`, if there is one.
    #[must_use]
    pub fn lock_at(&self, position: Point) -> Option<Lock> {
        self.target_at(position).map(|target| target.lock)
    }

    /// Whether both positions are on the same guarded item.
    #[must_use]
    pub fn same_item(&self, a: Point, b: Point) -> bool {
        self.item_at(a).is_some_and(|index| self.item_at(b) == Some(index))
    }

    /// Whether `position` has not been read and is close enough to a guarded
    /// item to be part of it. Clicks on such a spot are blocked.
    #[must_use]
    pub fn is_unread(&self, position: Point) -> bool {
        self.place(position) == Place::Unread
    }

    /// Whether `text` is what an item at or near `position` held before it
    /// was last clicked. A reading of that text says nothing about what the
    /// click made of the item: the game may not have applied the click yet.
    #[must_use]
    pub fn is_stale(&self, position: Point, text: &str) -> bool {
        self.targets.iter().any(|target| {
            target.lock == Lock::NeedsCheck
                && target.text == text
                && target.is_within(position, self.settings.item_reach)
        })
    }

    /// Whether a left click at `position` would be refused as things stand.
    #[must_use]
    pub fn blocks(&self, position: Point) -> bool {
        match self.place(position) {
            Place::Item(index) => {
                self.targets.get(index).is_some_and(|target| !target.admits(self.hand))
            }
            // An unread spot may be part of a guarded item, whatever its lock.
            Place::Unread => true,
            Place::Clear | Place::Apart => false,
        }
    }

    /// How many guarded items have the given lock.
    #[must_use]
    pub fn count(&self, lock: Lock) -> usize {
        self.targets.iter().filter(|target| target.lock == lock).count()
    }

    /// What the gate believes is on the cursor.
    #[must_use]
    pub fn hand(&self) -> Hand {
        self.hand
    }

    /// Whether the position of `orb` has been learned.
    #[must_use]
    pub fn knows(&self, orb: Orb) -> bool {
        self.orb_position(orb).is_some()
    }

    /// Guards the item read at `position`, whose description is `text`, with
    /// the given lock.
    ///
    /// The reading belongs to a guarded item if that item is at or near
    /// `position` and held the same text, or if it is at `position` and was
    /// waiting to be read after a click. That item gets the new lock, and the
    /// spot if it is a new one. Any other reading is of an item the gate has
    /// not seen, which replaces whatever was guarded at `position`.
    ///
    /// A reading that finds an item that was not clicked unchanged leaves a
    /// switch of orbs made since the reading before it in force.
    pub fn guard(&mut self, position: Point, text: &str, lock: Lock) {
        let GateSettings { guard_radius, item_reach, .. } = self.settings;
        let here = self.item_at(position);
        let mut spots = vec![position];
        let mut switched = false;

        let mut index = 0;
        self.targets.retain(|target| {
            let is_here = here == Some(index);
            let same_text = target.text == text && target.is_within(position, item_reach);
            index += 1;

            if same_text || (is_here && target.lock == Lock::NeedsCheck) {
                spots.extend(&target.spots);
            }

            // A switch made after a click came before its result was known.
            switched |= same_text && target.lock != Lock::NeedsCheck && target.switched;

            !(same_text || is_here)
        });

        // Spots almost on top of a newer one add nothing.
        let mut kept: Vec<Point> = Vec::with_capacity(spots.len().min(MAX_SPOTS));
        for spot in spots {
            let adds_cover = !kept.iter().any(|newer| newer.is_within(spot, guard_radius / 2));

            if adds_cover && kept.len() < MAX_SPOTS {
                kept.push(spot);
            }
        }

        self.clear_spots.retain(|spot| !spot.is_within(position, guard_radius));

        if self.targets.len() >= MAX_TARGETS {
            // Give up the oldest item that is not finished, or failing that the
            // oldest item.
            let index = self.targets.iter().position(|t| t.lock != Lock::Done).unwrap_or(0);
            self.targets.remove(index);
        }

        self.targets.push(Target { spots: kept, lock, text: text.to_owned(), switched });
    }

    /// Stops guarding the item at `position`. Returns whether one was guarded.
    ///
    /// Used when the spot turns out to hold an item the rule does not cover.
    pub fn release(&mut self, position: Point) -> bool {
        let Some(index) = self.item_at(position) else {
            return false;
        };

        self.targets.remove(index);
        true
    }

    /// Opens the lock on the item at `position`, at the player's request.
    /// Returns whether an item is guarded there.
    ///
    /// The item stays known, so the next click on it is still followed by a
    /// reading.
    pub fn unlock(&mut self, position: Point) -> bool {
        let Some(index) = self.item_at(position) else {
            return false;
        };

        if let Some(target) = self.targets.get_mut(index) {
            target.lock = Lock::Open;
        }

        true
    }

    /// Records that `position` was read and holds nothing to guard, so that
    /// clicks on it go through even though a guarded item is near.
    pub fn mark_clear(&mut self, position: Point) {
        let near_an_item =
            self.targets.iter().any(|target| target.is_within(position, self.settings.item_reach));

        if !near_an_item {
            // Clicks this far from every guarded item go through anyway.
            return;
        }

        self.clear_spots.retain(|spot| !spot.is_within(position, self.settings.guard_radius / 2));

        if self.clear_spots.len() >= MAX_CLEAR_SPOTS {
            self.clear_spots.remove(0);
        }

        self.clear_spots.push(position);
    }

    /// Forgets the guarded items and the hand, but keeps the learned orb
    /// positions. Used when guarding is switched off and on.
    pub fn reset(&mut self) {
        self.targets.clear();
        self.clear_spots.clear();
        self.hand = Hand::Unknown;
        self.applied_with_shift = false;
        self.last_pickup = None;
    }

    /// Records that `orb` was seen under the cursor at `position`.
    pub fn orb_seen(&mut self, orb: Orb, position: Point) {
        let other = match orb {
            Orb::Alteration => &mut self.augmentation,
            Orb::Augmentation => &mut self.alteration,
        };

        // One spot cannot hold both orbs, so a nearby older sighting is stale.
        if other.is_some_and(|known| known.is_within(position, self.settings.orb_radius)) {
            *other = None;
        }

        match orb {
            Orb::Alteration => self.alteration = Some(position),
            Orb::Augmentation => self.augmentation = Some(position),
        }

        // The player may have picked the orb up before identifying it.
        if self.hand == Hand::Unknown
            && let Some(pickup) = self.last_pickup
        {
            self.hand = self.classify(pickup);
        }
    }

    /// The player pressed the right mouse button, which picks up whatever
    /// currency is under the cursor (or cancels the one in hand).
    pub fn right_down(&mut self, position: Point) {
        self.applied_with_shift = false;
        self.last_pickup = Some(position);
        self.hand = self.classify(position);
        self.orb_switched();
    }

    /// The player released Shift, which drops an orb that was kept on the
    /// cursor by shift-clicking.
    pub fn shift_released(&mut self) {
        if self.applied_with_shift {
            self.applied_with_shift = false;
            self.hand = Hand::Empty;
            self.last_pickup = None;
        }

        self.orb_switched();
    }

    /// The player pressed the left mouse button.
    pub fn left_down(&mut self, position: Point, shift_held: bool) -> Decision {
        if self.blocks(position) {
            self.swallow_release = true;
            return Decision::Block;
        }

        let require_check = self.settings.require_check;

        if let Some(target) = self.item_at(position).and_then(|index| self.targets.get_mut(index)) {
            // The click changes the item, so the verdict it was given is spent.
            target.lock = if require_check { Lock::NeedsCheck } else { Lock::Open };
        }

        self.note_click(shift_held);
        Decision::Pass
    }

    /// The player released the left mouse button.
    pub fn left_up(&mut self) -> Decision {
        if std::mem::take(&mut self.swallow_release) { Decision::Block } else { Decision::Pass }
    }

    /// The orb that was on the cursor is no longer the one in use.
    fn orb_switched(&mut self) {
        for target in &mut self.targets {
            target.switched = true;
        }
    }

    fn note_click(&mut self, shift_held: bool) {
        if self.hand == Hand::Empty {
            return;
        }

        if shift_held {
            self.applied_with_shift = true;
        } else {
            // Without Shift an orb is used up by the click. If the click did
            // not land on an item the orb may still be in hand, but believing
            // the hand empty only ever blocks more, never less.
            self.hand = Hand::Empty;
            self.last_pickup = None;
        }
    }

    /// What is known about `position`. Of the spots in range, the closest
    /// decides, and an item's spot wins a tie.
    fn place(&self, position: Point) -> Place {
        let GateSettings { guard_radius, item_reach, .. } = self.settings;

        let item = self
            .targets
            .iter()
            .enumerate()
            .filter(|(_, target)| target.is_within(position, guard_radius))
            .map(|(index, target)| (target.distance_squared(position), index))
            .min();

        let clear = self
            .clear_spots
            .iter()
            .filter(|spot| spot.is_within(position, guard_radius))
            .map(|spot| spot.distance_squared(position))
            .min();

        match (item, clear) {
            (Some((distance, _)), Some(clear)) if clear < distance => Place::Clear,
            (Some((_, index)), _) => Place::Item(index),
            (None, Some(_)) => Place::Clear,
            (None, None) if self.targets.iter().any(|t| t.is_within(position, item_reach)) => {
                Place::Unread
            }
            (None, None) => Place::Apart,
        }
    }

    /// Index of the guarded item at `position`, if there is one.
    fn item_at(&self, position: Point) -> Option<usize> {
        match self.place(position) {
            Place::Item(index) => Some(index),
            Place::Clear | Place::Unread | Place::Apart => None,
        }
    }

    fn target_at(&self, position: Point) -> Option<&Target> {
        self.item_at(position).and_then(|index| self.targets.get(index))
    }

    fn orb_position(&self, orb: Orb) -> Option<Point> {
        match orb {
            Orb::Alteration => self.alteration,
            Orb::Augmentation => self.augmentation,
        }
    }

    /// Which orb a right-click at `position` picked up. Only a position near
    /// exactly one known orb identifies it.
    fn classify(&self, position: Point) -> Hand {
        let near = |orb| {
            self.orb_position(orb)
                .is_some_and(|known| known.is_within(position, self.settings.orb_radius))
        };

        match (near(Orb::Alteration), near(Orb::Augmentation)) {
            (true, false) => Hand::Holding(Orb::Alteration),
            (false, true) => Hand::Holding(Orb::Augmentation),
            _ => Hand::Unknown,
        }
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    const ITEM: Point = Point { x: 500, y: 500 };
    const ELSEWHERE: Point = Point { x: 900, y: 100 };
    const ALT_ORB: Point = Point { x: 100, y: 300 };
    const AUG_ORB: Point = Point { x: 100, y: 400 };

    fn settings(require_check: bool) -> GateSettings {
        GateSettings { guard_radius: 60, item_reach: 200, orb_radius: 25, require_check }
    }

    /// Guards an item at `position` whose text is unlike that of any item
    /// read anywhere else.
    fn guard(gate: &mut Gate, position: Point, lock: Lock) {
        gate.guard(position, &format!("the item at {}, {}", position.x, position.y), lock);
    }

    fn gate() -> Gate {
        Gate::new(settings(true))
    }

    fn gate_knowing_orbs() -> Gate {
        let mut gate = gate();
        gate.orb_seen(Orb::Alteration, ALT_ORB);
        gate.orb_seen(Orb::Augmentation, AUG_ORB);
        gate
    }

    #[test]
    fn positions_are_on_the_same_item_only_if_one_guarded_item_covers_both() {
        let mut gate = gate();
        let nearby = Point { x: ITEM.x + 20, y: ITEM.y };
        assert!(!gate.same_item(ITEM, nearby), "nothing is guarded yet");

        guard(&mut gate, ITEM, Lock::Open);
        assert!(gate.same_item(ITEM, nearby));
        assert!(!gate.same_item(ITEM, ELSEWHERE));
        assert!(!gate.same_item(ITEM, Point { x: ITEM.x + 61, y: ITEM.y }));

        // A second item next to the first: each position belongs to the nearer.
        guard(&mut gate, Point { x: ITEM.x + 70, y: ITEM.y }, Lock::Open);
        assert!(!gate.same_item(ITEM, Point { x: ITEM.x + 50, y: ITEM.y }));
    }

    /// A full click: press and release. Returns the decision for the press and
    /// asserts the release got the same treatment.
    fn click(gate: &mut Gate, position: Point, shift: bool) -> Decision {
        let down = gate.left_down(position, shift);
        assert_eq!(gate.left_up(), down, "press and release must be treated alike");
        down
    }

    #[test]
    fn point_distance_is_inclusive() {
        let origin = Point { x: 0, y: 0 };
        assert!(origin.is_within(Point { x: 3, y: 4 }, 5));
        assert!(!origin.is_within(Point { x: 3, y: 5 }, 5));
        assert!(Point { x: i32::MIN, y: 0 }.is_within(Point { x: i32::MIN, y: 0 }, 0));
        assert!(
            !Point { x: i32::MIN, y: i32::MIN }.is_within(Point { x: i32::MAX, y: i32::MAX }, 9)
        );
    }

    #[test]
    fn nothing_is_blocked_until_an_item_is_guarded() {
        let mut gate = gate();
        assert_eq!(click(&mut gate, ITEM, true), Decision::Pass);
        assert_eq!(gate.lock_at(ITEM), None);
    }

    #[test]
    fn an_open_item_allows_one_roll_then_needs_a_check() {
        let mut gate = gate();
        guard(&mut gate, ITEM, Lock::Open);

        assert_eq!(click(&mut gate, ITEM, true), Decision::Pass);
        assert_eq!(gate.lock_at(ITEM), Some(Lock::NeedsCheck));
        assert_eq!(click(&mut gate, ITEM, true), Decision::Block);
        assert_eq!(click(&mut gate, ITEM, true), Decision::Block);

        guard(&mut gate, ITEM, Lock::Open);
        assert_eq!(click(&mut gate, ITEM, true), Decision::Pass);
    }

    #[test]
    fn without_required_checks_an_open_item_stays_open() {
        let mut gate = Gate::new(settings(false));
        guard(&mut gate, ITEM, Lock::Open);

        assert_eq!(click(&mut gate, ITEM, true), Decision::Pass);
        assert_eq!(click(&mut gate, ITEM, true), Decision::Pass);
        assert_eq!(gate.lock_at(ITEM), Some(Lock::Open));
    }

    #[test]
    fn a_finished_item_stays_locked_until_released() {
        let mut gate = gate_knowing_orbs();
        guard(&mut gate, ITEM, Lock::Done);

        assert_eq!(click(&mut gate, ITEM, true), Decision::Block);
        gate.right_down(AUG_ORB);
        assert_eq!(click(&mut gate, ITEM, false), Decision::Block);
        gate.right_down(ALT_ORB);
        assert_eq!(click(&mut gate, ITEM, false), Decision::Block);
        assert_eq!(gate.lock_at(ITEM), Some(Lock::Done));

        assert!(gate.unlock(ITEM));
        assert_eq!(click(&mut gate, ITEM, false), Decision::Pass);
    }

    #[test]
    fn an_unreadable_item_stays_locked_until_unlocked() {
        let mut gate = gate();
        guard(&mut gate, ITEM, Lock::Unreadable);
        assert_eq!(click(&mut gate, ITEM, false), Decision::Block);
        assert!(gate.unlock(ITEM));
        assert_eq!(click(&mut gate, ITEM, false), Decision::Pass);
    }

    #[test]
    fn an_unlocked_item_stays_known() {
        let mut gate = gate();
        guard(&mut gate, ITEM, Lock::Done);

        assert!(!gate.unlock(ELSEWHERE));
        assert!(gate.unlock(ITEM));
        assert_eq!(gate.lock_at(ITEM), Some(Lock::Open));

        // So the click that follows still leaves it waiting to be read.
        assert_eq!(click(&mut gate, ITEM, false), Decision::Pass);
        assert_eq!(gate.lock_at(ITEM), Some(Lock::NeedsCheck));
    }

    #[test]
    fn a_released_item_is_forgotten() {
        let mut gate = gate();
        guard(&mut gate, ITEM, Lock::Done);

        assert!(gate.release(ITEM));
        assert!(!gate.release(ITEM));
        assert_eq!(gate.lock_at(ITEM), None);
        assert_eq!(click(&mut gate, ITEM, false), Decision::Pass);
    }

    #[test]
    fn an_unread_spot_near_a_guarded_item_is_blocked_whatever_the_lock() {
        for lock in [Lock::Open, Lock::Done] {
            let mut gate = gate();
            guard(&mut gate, ITEM, lock);

            // Where the item was read, its lock decides.
            let edge = Point { x: ITEM.x + 60, y: ITEM.y };
            assert!(!gate.is_unread(edge));
            assert_eq!(gate.lock_at(edge), Some(lock));

            // Further out the item may or may not be what is under the cursor.
            let beside = Point { x: ITEM.x + 61, y: ITEM.y };
            let within_reach = Point { x: ITEM.x, y: ITEM.y + 200 };
            for spot in [beside, within_reach] {
                assert!(gate.is_unread(spot));
                assert_eq!(gate.lock_at(spot), None);
                assert_eq!(click(&mut gate, spot, false), Decision::Block);
            }

            // Beyond its reach it cannot be.
            let out_of_reach = Point { x: ITEM.x, y: ITEM.y + 201 };
            assert!(!gate.is_unread(out_of_reach));
            assert_eq!(click(&mut gate, out_of_reach, false), Decision::Pass);
            assert_eq!(click(&mut gate, ELSEWHERE, false), Decision::Pass);
        }
    }

    #[test]
    fn the_same_text_read_at_another_spot_is_the_same_item() {
        let mut gate = gate();
        let other_end = Point { x: ITEM.x, y: ITEM.y + 150 };
        gate.guard(ITEM, "a jewel", Lock::Open);
        gate.guard(other_end, "a jewel", Lock::Open);

        assert!(gate.same_item(ITEM, other_end));
        assert_eq!(gate.count(Lock::Open), 1);

        // A click on one spot is a click on the whole item.
        assert_eq!(click(&mut gate, other_end, true), Decision::Pass);
        assert_eq!(gate.lock_at(ITEM), Some(Lock::NeedsCheck));
        assert_eq!(click(&mut gate, ITEM, true), Decision::Block);

        // And what it then reads as, read at either spot, holds for both.
        gate.guard(ITEM, "a better jewel", Lock::Done);
        assert_eq!(gate.lock_at(other_end), Some(Lock::Done));
        assert_eq!(gate.count(Lock::Done), 1);
    }

    #[test]
    fn the_same_text_out_of_reach_is_another_item() {
        let mut gate = gate();
        gate.guard(ITEM, "a jewel", Lock::Done);
        gate.guard(ELSEWHERE, "a jewel", Lock::Done);

        assert!(!gate.same_item(ITEM, ELSEWHERE));
        assert_eq!(gate.count(Lock::Done), 2);
    }

    #[test]
    fn other_text_read_on_an_item_that_was_not_clicked_is_another_item() {
        let mut gate = gate();
        let other_end = Point { x: ITEM.x, y: ITEM.y + 150 };
        gate.guard(ITEM, "a finished jewel", Lock::Done);
        gate.guard(other_end, "a finished jewel", Lock::Done);

        // The finished jewel was taken out and the next one put in its place.
        gate.guard(ITEM, "the next jewel", Lock::Open);
        assert_eq!(gate.lock_at(ITEM), Some(Lock::Open));
        assert_eq!(gate.count(Lock::Done), 0);

        // What the old jewel's other spot holds now has to be read again.
        assert_eq!(gate.lock_at(other_end), None);
        assert!(gate.is_unread(other_end));
    }

    #[test]
    fn a_spot_read_as_clear_lets_clicks_through_next_to_a_guarded_item() {
        let mut gate = gate();
        let orb_stack = Point { x: ITEM.x + 100, y: ITEM.y };
        guard(&mut gate, ITEM, Lock::Done);
        assert_eq!(click(&mut gate, orb_stack, false), Decision::Block);

        gate.mark_clear(orb_stack);
        assert!(!gate.is_unread(orb_stack));
        assert_eq!(click(&mut gate, orb_stack, false), Decision::Pass);
        assert_eq!(click(&mut gate, ITEM, false), Decision::Block);

        // Between the two, the closer spot decides.
        assert_eq!(click(&mut gate, Point { x: ITEM.x + 49, y: ITEM.y }, false), Decision::Block);
        assert_eq!(click(&mut gate, Point { x: ITEM.x + 51, y: ITEM.y }, false), Decision::Pass);

        // An item read there later takes the spot back.
        guard(&mut gate, orb_stack, Lock::Done);
        assert_eq!(click(&mut gate, orb_stack, false), Decision::Block);
    }

    #[test]
    fn text_from_before_a_click_is_stale_only_until_the_item_is_read() {
        let mut gate = gate();
        let other_end = Point { x: ITEM.x, y: ITEM.y + 150 };
        gate.guard(ITEM, "a jewel", Lock::Open);
        assert!(!gate.is_stale(ITEM, "a jewel"), "nothing was clicked yet");

        click(&mut gate, ITEM, true);
        assert!(gate.is_stale(ITEM, "a jewel"));
        assert!(gate.is_stale(other_end, "a jewel"), "the item may reach this far");
        assert!(!gate.is_stale(ITEM, "a better jewel"));
        assert!(!gate.is_stale(ELSEWHERE, "a jewel"));

        gate.guard(ITEM, "a better jewel", Lock::Open);
        assert!(!gate.is_stale(ITEM, "a jewel"));
        assert!(!gate.is_stale(ITEM, "a better jewel"));
    }

    #[test]
    fn finished_items_stay_locked_while_a_neighbour_is_rolled() {
        let mut gate = gate();
        let neighbour = Point { x: ITEM.x + 90, y: ITEM.y };
        guard(&mut gate, ITEM, Lock::Done);
        guard(&mut gate, neighbour, Lock::Open);

        assert_eq!(click(&mut gate, neighbour, true), Decision::Pass);
        assert_eq!(gate.lock_at(neighbour), Some(Lock::NeedsCheck));
        assert_eq!(click(&mut gate, ITEM, true), Decision::Block);
        assert_eq!((gate.count(Lock::Done), gate.count(Lock::NeedsCheck)), (1, 1));

        // Between the two, the closer one decides.
        let nearer_item = Point { x: ITEM.x + 40, y: ITEM.y };
        let nearer_neighbour = Point { x: ITEM.x + 50, y: ITEM.y };
        assert_eq!(gate.lock_at(nearer_item), Some(Lock::Done));
        assert_eq!(gate.lock_at(nearer_neighbour), Some(Lock::NeedsCheck));

        // Unlocking one leaves the other.
        assert!(gate.unlock(neighbour));
        assert_eq!(gate.lock_at(neighbour), Some(Lock::Open));
        assert_eq!(gate.lock_at(ITEM), Some(Lock::Done));
    }

    #[test]
    fn checking_the_same_spot_again_replaces_its_lock() {
        let mut gate = gate();
        guard(&mut gate, ITEM, Lock::NeedsCheck);
        guard(&mut gate, Point { x: ITEM.x + 10, y: ITEM.y - 10 }, Lock::Done);

        assert_eq!(gate.lock_at(ITEM), Some(Lock::Done));
        assert_eq!(gate.count(Lock::NeedsCheck), 0);
    }

    #[test]
    fn the_oldest_unfinished_item_is_given_up_when_full() {
        let mut gate = gate();
        let spot = |index: usize| Point { x: i32::try_from(index).unwrap() * 1000, y: 0 };
        guard(&mut gate, spot(0), Lock::Done);
        for index in 1..=MAX_TARGETS {
            guard(&mut gate, spot(index), Lock::NeedsCheck);
        }

        assert_eq!(gate.lock_at(spot(0)), Some(Lock::Done));
        assert_eq!(gate.lock_at(spot(1)), None);
        assert_eq!(gate.lock_at(spot(MAX_TARGETS)), Some(Lock::NeedsCheck));
    }

    #[test]
    fn augmenting_requires_the_augmentation_orb_in_hand() {
        let mut gate = gate_knowing_orbs();
        gate.right_down(ALT_ORB);
        assert_eq!(gate.hand(), Hand::Holding(Orb::Alteration));
        guard(&mut gate, ITEM, Lock::UseAugment);

        // Still holding the alteration orb.
        assert!(gate.blocks(ITEM));
        assert_eq!(click(&mut gate, ITEM, true), Decision::Block);

        gate.shift_released();
        gate.right_down(AUG_ORB);
        assert_eq!(gate.hand(), Hand::Holding(Orb::Augmentation));
        assert!(!gate.blocks(ITEM));
        assert_eq!(click(&mut gate, ITEM, false), Decision::Pass);

        // The augmentation changed the item and used up the orb.
        assert_eq!(gate.lock_at(ITEM), Some(Lock::NeedsCheck));
        assert_eq!(gate.hand(), Hand::Empty);
        assert_eq!(click(&mut gate, ITEM, false), Decision::Block);
    }

    #[test]
    fn releasing_shift_opens_the_augment_lock() {
        let mut gate = gate();
        gate.right_down(ALT_ORB);
        assert_eq!(click(&mut gate, ITEM, true), Decision::Pass);
        guard(&mut gate, ITEM, Lock::UseAugment);

        // The orb that rolled the item is still on the cursor.
        assert_eq!(click(&mut gate, ITEM, true), Decision::Block);

        gate.shift_released();
        assert!(!gate.blocks(ITEM));
        assert_eq!(click(&mut gate, ITEM, false), Decision::Pass);
        assert_eq!(gate.lock_at(ITEM), Some(Lock::NeedsCheck));
    }

    #[test]
    fn picking_up_an_unidentified_orb_opens_the_augment_lock() {
        let mut gate = gate();
        guard(&mut gate, ITEM, Lock::UseAugment);
        assert_eq!(click(&mut gate, ITEM, false), Decision::Block);

        gate.right_down(AUG_ORB);
        assert_eq!(gate.hand(), Hand::Unknown);
        assert_eq!(click(&mut gate, ITEM, false), Decision::Pass);
    }

    #[test]
    fn a_switch_made_before_the_item_was_read_does_not_open_the_augment_lock() {
        let mut gate = gate();
        guard(&mut gate, ITEM, Lock::Open);
        assert_eq!(click(&mut gate, ITEM, false), Decision::Pass);

        // Picked up before the result of the click was known.
        gate.right_down(ALT_ORB);
        guard(&mut gate, ITEM, Lock::UseAugment);

        assert_eq!(click(&mut gate, ITEM, false), Decision::Block);
    }

    #[test]
    fn picking_up_the_alteration_orb_does_not_open_the_augment_lock() {
        let mut gate = gate_knowing_orbs();
        guard(&mut gate, ITEM, Lock::UseAugment);

        gate.shift_released();
        gate.right_down(ALT_ORB);
        assert_eq!(click(&mut gate, ITEM, false), Decision::Block);

        gate.right_down(ELSEWHERE);
        assert_eq!(click(&mut gate, ITEM, false), Decision::Pass);
    }

    #[test]
    fn reading_the_item_unchanged_keeps_a_switch_in_force() {
        let mut gate = gate();
        gate.guard(ITEM, "one modifier", Lock::UseAugment);
        gate.right_down(AUG_ORB);

        // Another part of the same item is read, and it is as it was.
        gate.guard(Point { x: ITEM.x, y: ITEM.y + 150 }, "one modifier", Lock::UseAugment);
        assert_eq!(click(&mut gate, ITEM, false), Decision::Pass);
    }

    #[test]
    fn identifying_an_orb_after_picking_it_up_updates_the_hand() {
        let mut gate = gate();
        gate.right_down(AUG_ORB);
        guard(&mut gate, ITEM, Lock::UseAugment);
        assert_eq!(gate.hand(), Hand::Unknown);
        assert_eq!(click(&mut gate, ITEM, false), Decision::Block);

        gate.orb_seen(Orb::Augmentation, Point { x: AUG_ORB.x + 5, y: AUG_ORB.y - 5 });
        assert_eq!(gate.hand(), Hand::Holding(Orb::Augmentation));
        assert_eq!(click(&mut gate, ITEM, false), Decision::Pass);
    }

    #[test]
    fn a_pickup_between_two_known_orbs_is_unknown() {
        let mut gate = gate();
        gate.orb_seen(Orb::Alteration, Point { x: 100, y: 300 });
        gate.orb_seen(Orb::Augmentation, Point { x: 100, y: 340 });

        gate.right_down(Point { x: 100, y: 320 });
        assert_eq!(gate.hand(), Hand::Unknown);
        gate.right_down(Point { x: 100, y: 345 });
        assert_eq!(gate.hand(), Hand::Holding(Orb::Augmentation));
    }

    #[test]
    fn a_new_sighting_replaces_a_stale_one_at_the_same_spot() {
        let mut gate = gate();
        gate.orb_seen(Orb::Alteration, ALT_ORB);
        gate.orb_seen(Orb::Augmentation, ALT_ORB);

        assert!(!gate.knows(Orb::Alteration));
        gate.right_down(ALT_ORB);
        assert_eq!(gate.hand(), Hand::Holding(Orb::Augmentation));
    }

    #[test]
    fn a_shift_applied_orb_stays_in_hand_until_shift_is_released() {
        let mut gate = gate_knowing_orbs();
        gate.right_down(AUG_ORB);

        assert_eq!(click(&mut gate, ELSEWHERE, true), Decision::Pass);
        assert_eq!(gate.hand(), Hand::Holding(Orb::Augmentation));
        gate.shift_released();
        assert_eq!(gate.hand(), Hand::Empty);
    }

    #[test]
    fn releasing_shift_before_applying_keeps_the_orb() {
        let mut gate = gate_knowing_orbs();
        gate.right_down(AUG_ORB);
        gate.shift_released();
        assert_eq!(gate.hand(), Hand::Holding(Orb::Augmentation));
    }

    #[test]
    fn an_orb_used_elsewhere_without_shift_is_gone() {
        let mut gate = gate_knowing_orbs();
        gate.right_down(AUG_ORB);
        guard(&mut gate, ITEM, Lock::UseAugment);

        assert_eq!(click(&mut gate, ELSEWHERE, false), Decision::Pass);
        assert_eq!(gate.hand(), Hand::Empty);
        assert_eq!(click(&mut gate, ITEM, false), Decision::Block);
        // An orb identified later must not be credited to the spent pickup.
        gate.orb_seen(Orb::Augmentation, AUG_ORB);
        assert_eq!(gate.hand(), Hand::Empty);
    }

    #[test]
    fn a_blocked_click_does_not_count_as_using_the_orb() {
        let mut gate = gate_knowing_orbs();
        gate.right_down(AUG_ORB);
        guard(&mut gate, ITEM, Lock::Done);

        assert_eq!(click(&mut gate, ITEM, false), Decision::Block);
        assert_eq!(gate.hand(), Hand::Holding(Orb::Augmentation));
    }

    #[test]
    fn reset_keeps_orb_positions_but_forgets_the_rest() {
        let mut gate = gate_knowing_orbs();
        gate.right_down(AUG_ORB);
        guard(&mut gate, ITEM, Lock::Done);

        gate.reset();
        assert_eq!(gate.lock_at(ITEM), None);
        assert_eq!(gate.hand(), Hand::Unknown);
        assert!(gate.knows(Orb::Alteration) && gate.knows(Orb::Augmentation));
    }

    #[derive(Debug, Clone)]
    enum Action {
        LeftClick { on_item: bool, shift: bool },
        RightClick(u8),
        ShiftUp,
        SeeOrb(bool, u8),
    }

    fn spot(index: u8) -> Point {
        [ALT_ORB, AUG_ORB, ELSEWHERE, ITEM][usize::from(index % 4)]
    }

    fn arbitrary_action() -> impl Strategy<Value = Action> {
        prop_oneof![
            (any::<bool>(), any::<bool>())
                .prop_map(|(on_item, shift)| Action::LeftClick { on_item, shift }),
            any::<u8>().prop_map(Action::RightClick),
            Just(Action::ShiftUp),
            (any::<bool>(), any::<u8>()).prop_map(|(aug, at)| Action::SeeOrb(aug, at)),
        ]
    }

    proptest! {
        /// Whatever the player does with orbs and clicks, a finished or
        /// unreadable item is never clicked through.
        #[test]
        fn hard_locks_never_open_without_release(
            lock in prop_oneof![Just(Lock::Done), Just(Lock::Unreadable), Just(Lock::NeedsCheck)],
            actions in prop::collection::vec(arbitrary_action(), 0..40),
        ) {
            let mut gate = gate();
            guard(&mut gate, ITEM, lock);

            for action in actions {
                match action {
                    Action::LeftClick { on_item, shift } => {
                        let position = if on_item { ITEM } else { ELSEWHERE };
                        let decision = click(&mut gate, position, shift);
                        prop_assert_eq!(decision == Decision::Block, on_item);
                    }
                    Action::RightClick(at) => gate.right_down(spot(at)),
                    Action::ShiftUp => gate.shift_released(),
                    Action::SeeOrb(aug, at) => {
                        let orb = if aug { Orb::Augmentation } else { Orb::Alteration };
                        gate.orb_seen(orb, spot(at));
                    }
                }

                prop_assert_eq!(gate.lock_at(ITEM), Some(lock));
            }
        }

        /// The augment lock opens only once the player has let go of Shift or
        /// picked something up, or holds an identified augmentation orb; never
        /// for an identified alteration orb; and then for a single click.
        #[test]
        fn the_augment_lock_opens_only_after_a_switch_of_orbs(
            actions in prop::collection::vec(arbitrary_action(), 0..40),
        ) {
            let mut gate = gate();
            guard(&mut gate, ITEM, Lock::UseAugment);
            let mut switched = false;

            for action in actions {
                match action {
                    Action::LeftClick { on_item, shift } => {
                        let position = if on_item { ITEM } else { ELSEWHERE };
                        let before = (gate.lock_at(ITEM), gate.hand());
                        let decision = click(&mut gate, position, shift);
                        if on_item && decision == Decision::Pass {
                            prop_assert_eq!(before.0, Some(Lock::UseAugment));
                            prop_assert_ne!(before.1, Hand::Holding(Orb::Alteration));
                            prop_assert!(
                                switched || before.1 == Hand::Holding(Orb::Augmentation)
                            );

                            prop_assert_eq!(gate.lock_at(ITEM), Some(Lock::NeedsCheck));
                        }
                    }
                    Action::RightClick(at) => {
                        gate.right_down(spot(at));
                        switched = true;
                    }
                    Action::ShiftUp => {
                        gate.shift_released();
                        switched = true;
                    }
                    Action::SeeOrb(aug, at) => {
                        let orb = if aug { Orb::Augmentation } else { Orb::Alteration };
                        gate.orb_seen(orb, spot(at));
                    }
                }
            }
        }
    }
}
