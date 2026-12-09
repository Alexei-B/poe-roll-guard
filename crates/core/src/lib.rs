//! Platform independent logic for Roll Guard.
//!
//! Roll Guard helps roll Path of Exile items with alteration and augmentation
//! orbs. It reads the item description the game copies to the clipboard,
//! judges it against rules the player defined, and blocks the player's own
//! clicks when they would reroll an item that should be kept or augmented.
//! It never generates game actions.
//!
//! The pieces, from the bottom up:
//!
//! * [`item`] parses the clipboard text.
//! * [`moddb`] knows which modifiers can roll on which base, and identifies
//!   the modifiers on a parsed item.
//! * [`rules`] is the player's wish list: a tree of modifier conditions.
//! * [`advisor`] combines the three into a verdict: done, augment or reroll.
//! * [`gate`] turns verdicts into pass/block decisions for mouse clicks.
//! * [`session`] wires input events, the clipboard and the gate together.
//! * [`config`] is what gets saved to disk.
//!
//! Nothing in this crate touches the operating system.

#![forbid(unsafe_code)]

pub mod advisor;
pub mod config;
pub mod gate;
pub mod hotkey;
pub mod item;
pub mod moddb;
pub mod rules;
pub mod session;
pub mod text;
