# Roll Guard

An overlay for Path of Exile that helps roll magic items with Orbs of
Alteration and Augmentation. You describe the modifiers you want; while you
roll, it tells you whether the item matches, and it blocks your next click when
that click would destroy a match or waste an orb.

It was written for rolling magic abyss jewels, and the bundled modifier data
covers the five abyss jewel bases.

> [!WARNING]
> **Disclaimer.** This tool is 100% vibe coded: all of it was written by an AI
> coding assistant. I have not vetted that it is within the terms of service
> of Grinding Gear Games (GGG), and I take no responsibility for any action
> GGG might take against a player for using it. I am only sharing the tool
> and its source, for total transparency. Use it at your own risk.
>
> Roll Guard is not affiliated with or endorsed by Grinding Gear Games.

## What it does and does not do to your input

This section describes what the tool was designed to do, so that you can judge
it for yourself. It is not a statement that the tool is allowed.

The game's terms forbid tools that turn one player action into several. Roll
Guard is built around that line:

- **It never clicks, never moves the cursor and never uses an orb.** Every roll
  is your own click.
- **The only thing it ever sends is the game's copy shortcut (Ctrl+C).**
  Copying an item's text is how price-checking overlays read items; it happens
  in the game client and changes nothing in the game. It is sent in three
  situations:
  - when you press the check key, once, in place of that key press;
  - when you click a spot that has not been read and is close enough to a
    guarded item to be part of it, once, in place of that click. The click
    itself is dropped: this is the same thing as the check key, asked for
    with the mouse. It only happens while reading after clicks is on;
  - after your own click on an item you have already checked, a moment after
    you let go of the button, to read what the click made of the item. Your
    click reaches the game untouched, and a copy follows it. If that copy
    brings back nothing, or the item as it was before the click, it is sent
    again, at most twice more by default. This is the "read the item again
    after each click" setting, which is on by default.
- **Otherwise it only watches, and sometimes swallows.** A click on a guarded
  item is either passed on untouched or dropped. No click, and nothing that
  changes anything in the game, is ever sent in its place.

With reading after each click switched on, one click of yours therefore
results in more than one input reaching the game: the click itself, which is
the only one that does anything in the game, and between one and three copies.
There are two ways to make this stricter. Setting **Further readings if the
first tells nothing** to 0 means exactly one copy follows each click. Switching
reading after each click off means the copy is only ever sent in place of your
check key.

- **It only looks at input while the game is in front.** Keys and clicks are
  examined only while a window titled exactly `Path of Exile` is the foreground
  window, and only while guarding is switched on.

The code that touches input is small and lives in one crate,
[`crates/platform`](crates/platform/src): `hooks.rs` observes and blocks,
`input.rs` sends the one copy shortcut.

## Using it

1. Start Roll Guard. It sits in the notification area; click its icon for the
   rule editor.
2. In the editor, set up a profile: pick the base item, then build the rule.
   Type in an "Add a modifier" field to search the modifiers that can roll on
   that base, and choose the worst tier you accept for each. Groups are either
   **All of** (every member must match) or **Any of** (one is enough) and can be
   nested, so "high physical damage AND (attack speed OR life leech OR block)"
   is an All-of group holding one modifier and one Any-of group. Save.
3. In the game, press **F7** to switch guarding on. The overlay shows the state.
4. Hover the item you want to roll and press **Space** once to check it. Then
   roll as usual: after each of your clicks on the item, it is read again by
   itself and the overlay shows the new verdict:

   | Verdict             | Meaning                                                 | Clicks on the item                                  |
   | ------------------- | ------------------------------------------------------- | --------------------------------------------------- |
   | Match               | The rule is satisfied.                                  | Blocked until you unlock it                         |
   | Use an augmentation | One wanted modifier and an open slot that can finish it | Blocked until you let go of Shift or pick up an orb |
   | No match            | Nothing worth keeping.                                  | Pass                                                |
   | Could not read      | A modifier is not in the database.                      | Blocked until you unlock it, to be on the safe side |

5. **Ctrl+Space** over a locked item unlocks it. Switching guarding off (F7)
   lifts every lock.

An item that should be augmented is blocked for as long as the orb that rolled
it may still be on the cursor. Letting go of Shift drops that orb, and a right
click picks up another, so either one opens the item: Roll Guard takes it that
you have seen the verdict and are switching to an Orb of Augmentation. It
cannot see which orb you picked up. If you want it to catch a pickup of the
wrong one, hover the Orb of Alteration in your stash and press **Space** once:
from then on, a right click on that spot keeps the item blocked. The same can
be done for the Orb of Augmentation, whose spot then opens the item whatever
came before. Positions are forgotten when the application closes.

Between a click and the reading that follows it, further clicks on the item are
dropped, so you cannot click twice on a result that has not been judged. Keep
the cursor on the item while you roll.

The reading is made a fixed time after you let go of the mouse button (150 ms
by default), because the game needs a moment to apply the click. A reading
made too early finds nothing, or finds the item as it was before the click:
both have been seen in the game with a copy sent 150 ms after the press. Neither
tells anything about the roll, so the item is read again after the same wait,
up to twice more by default. If that still tells nothing, the item stays
blocked and the overlay asks you to press Space, which checks it properly. That
is also what happens on the rare roll that lands on exactly the same modifiers
and values. If rolls are often read more than once, raise the wait in the
settings.

With **Read the item again after each click** switched off, nothing is sent
after a click. **Require a check after every roll** then decides whether each
click blocks the item until you press Space yourself.

All three keys can be changed in the editor's settings. The editor also has a
panel for pasting an item's text to see how a rule judges it.

### Things to know

- The game must run in windowed or borderless mode for the overlay to show.
- An item is known by its text and by the spots where the cursor was when it
  was read. A click close to such a spot is a click on that item. Items that
  sit very close together, as in a quad stash tab, cannot be told apart.
- An item can be much larger than one spot: the crafting slot of the currency
  stash tab is. So the first click on a part of a guarded item that has not
  been read, or on anything else that close to it, is held back and that spot
  is read instead, in place of your click. If it reads as the same item, the
  spot belongs to it from then on; if it reads as something else, clicks there
  go through. Click again to carry on.
- If the item's level is too low for a tier your rule asks for, no roll can
  ever match. The overlay then says "This item can never match" in place of
  "roll again", with the item level that tier needs. The item is read and
  guarded as usual; an augmentation is only ever advised if it could finish
  the rule at that item level.
- The check key is taken from the game only while guarding is on and the game
  is in front, so Space works normally everywhere else.
- Unlocking a finished item (Ctrl+Space) opens it for one click. It stays
  guarded, so that click is read and judged like any other.
- Two items lying next to each other with exactly the same text are taken for
  one item.
- If a check reports that nothing was copied, the game did not put an item on
  the clipboard: the cursor was not on an item, or the game ignored the
  shortcut.
- Items that could not be read are written to the log together with their
  text, which is what is needed to fix the cause.

Settings are stored in `%APPDATA%\dev.rollguard.app\config.json`.

## Building

Requirements: Windows, [Rust](https://rustup.rs) 1.92 or later, Node.js 24 or
later, and the WebView2 runtime (part of Windows 11).

```powershell
npm install
```

```powershell
npm run app:dev
```

```powershell
npm run app:build
```

`app:dev` runs the application with live reload; `app:build` produces an
installer under `target/release/bundle`.

The interface can also be worked on in a browser without building the
application: `npm run dev`, then open `http://localhost:1420/` for the editor or
`http://localhost:1420/overlay.html?scene=augment` for the overlay (scenes:
`off`, `idle`, `checking`, `reroll`, `augment`, `done`, `unreadable`). In the
browser a stand-in backend supplies sample data and judges nothing.

## Layout

| Path               | What it is                                                                                         |
| ------------------ | -------------------------------------------------------------------------------------------------- |
| `crates/core`      | All of the logic, with no I/O and no unsafe code: item parsing, rules, the verdict, the click gate |
| `crates/platform`  | Windows integration: input hooks, clipboard, the overlay window                                    |
| `src-tauri`        | The application shell: threads, configuration file, tray icon, commands for the interface          |
| `ui`               | The rule editor and the overlay (React, TypeScript)                                                |
| `ui/src/bindings`  | TypeScript types generated from the Rust types by `cargo test`                                     |
| `data/mod-db.json` | The modifiers of each supported base item, generated from [RePoE](https://repoe-fork.github.io)    |
| `scripts`          | The generator for `data/mod-db.json`                                                               |

How an item is judged, in `crates/core`: `item.rs` parses the copied text;
`moddb.rs` identifies each modifier by its wording and rolled values (affix
names are not unique, so they only break ties); `rules.rs` holds the rule tree;
`advisor.rs` decides the verdict, including whether an open slot could still
complete the rule given the item's level and the modifiers that exclude each
other; `gate.rs` turns verdicts into pass-or-block decisions for clicks; and
`session.rs` ties these to the stream of keys and clicks. A modifier that
cannot be identified with certainty makes the item unreadable, and unreadable
items are locked, never guessed at.

## Checks

```powershell
npm run check
```

This runs Prettier, ESLint (strict, type-checked), the TypeScript compiler and
the interface tests, then `cargo fmt`, Clippy (pedantic, warnings are errors)
and the Rust tests. CI runs the same on every push, with Rust 1.96. Clippy
gains lints with every release, so a newer toolchain may report more.

After changing a Rust type that the interface uses, run `cargo test` and commit
the regenerated files in `ui/src/bindings`.

### Updating the modifier data

```powershell
npm run data:generate -- --refresh
```

This downloads the current RePoE export and rewrites `data/mod-db.json`. Do it
after a game patch that changes modifiers. Until then, a new or changed
modifier makes the items carrying it unreadable.

## Code style

Formatters decide line breaks; blank lines are the author's job. Inside a
function, lines that belong together stay together, and a blank line separates
one step from the next. In particular, a statement that spans several lines (a
chained expression, a block, a multi-line literal) is followed by a blank line,
and so is the last step before a function's result.

## License

[MIT](LICENSE). The modifier data in `data/mod-db.json` is derived from Path of
Exile's game data by way of RePoE; the game and its data belong to Grinding
Gear Games.
