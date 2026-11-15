# Players and saved levels, from the remaster

Two features: several named players (each with their own Adventure progress and Virtual Tank),
and saving a level in progress so Adventure can continue it later. Behaviour follows the
Godot remaster (`Remastered/tools/functest/build/src/`: `shell/profiles.gd` = `PR`,
`shell/board_save.gd` = `BS`, `ui/profile_dialog.gd` = `PD`, `main.gd` = `MA`,
`ui/main_menu.gd` = `MM`), checked against its numbered tests (catalog `tests.json`). Deluxe
has the same feature set; what is known of it comes from `docs/re/screens/game-selector.md`,
`assets/overview.md` and the strings in `Insaniquarium.exe`. Where the two differ, **the
remaster's behaviour is built** and the Deluxe difference is listed.

Confidence tags: `remaster` = read from the remaster's code and its tests (not from the original
binary); `static` = from Deluxe's strings or static RE only; `guess` = ours.

Code: `crates/insaniquarium-sim/src/players.rs` (roster and dialogs),
`crates/insaniquarium-sim/src/level_save.rs` (the level save), `game.rs` (`impl Game` "Players and
saved levels"), `crates/insaniquarium-app/src/players_store.rs` (files), `menus.rs` (drawing),
`bin/openinsaniquarium.rs` (input, events → files). Tests: `players.rs`, `level_save.rs`,
`tests/level_save.rs` (sim), `players_store.rs` (app).

## 1. Players

### 1.1 The roster (`PR load_all`, `create`, `select`, `rename`, `delete`)

`remaster` (T2715–T2743):

- With no saved roster there is **one placeholder player "AA"** at 1-1. It isn't written to disk
  until something changes.
- Names are trimmed and cut to **24 characters**. A blank name, or one already used by another
  player **in any letter case**, is refused. While the roster is the placeholder, "AA" itself is
  refused.
- **Create** adds the player at the end of the list and makes it active. New players start at 1-1
  with **200 shells** (`PR new_progress`).
- **Select** by name (any case) makes it active; choosing the placeholder keeps it as a real player.
- **Rename** keeps the player's progress and whether it is active; changing only the letter case
  is allowed.
- **Delete**: deleting the active player activates the first one left; deleting the last one
  leaves a fresh "AA" that is *not* a placeholder; an unknown name does nothing.
- A saved active name that no longer exists falls back to the first player (T2718).

Deviation (`guess`): creating the first name while the roster is the placeholder **renames the
placeholder** instead of replacing it (`PR create` discards it). For a fresh placeholder the
result is the same; for a placeholder that holds migrated or already-played progress, nothing is
lost.

Deluxe (`static`): new users start with the shells Deluxe gives (not in docs/re); the 24-letter
limit isn't known for Deluxe.

### 1.2 Shell transfer (`PR can_transfer`, `transfer_shells`)

`remaster` (T2744–T2746): allowed once the player's next level is past tank 1, or the game has
been beaten. The amount must be a whole number from 1 to the active player's shells, to another
existing player. Deluxe has the same feature ("TRANSFER SHELLS", "You need to beat the first tank
before you can transfer shells.", `static`).

### 1.3 Dialogs (`PD`, `MA _show_menu`)

`remaster` (T3663–T3673, T4206, T4240–T4289):

- **First run** (the roster is the placeholder): the menu opens "(Create a New User)" / "Please
  enter your name." with OK / Cancel, **once per session**. OK creates the player (a refused name
  just closes it, leaving the placeholder); Cancel opens the player list.
- The menu's speech bubble shows "WELCOME BACK", the active player's name + "!", and **"If this
  is not you, click here."** (rect (55, 82, 230, 18)), which opens the player list. We show the
  welcome whenever no mode button's hint is in the bubble (`guess`: the remaster has no hover
  hints there; Deluxe shows hints on hover).
- **"WHO ARE YOU?"** (380 × 315): a list whose row 0 is "(Create a New User)" and then every
  player's name in capitals, the active one selected; buttons Rename, Delete, OK, Cancel and
  Transfer Shells. Rename and Delete are greyed and do nothing on row 0. Clicks below the last row
  change nothing. OK on row 0 asks for a new name (create; refused or not, the dialog closes); OK
  on a player selects it; Cancel closes without changes.
- **Rename** asks "Please enter a new name for '<name>'." with the old name filled in; OK or
  Cancel returns to the list with the active player selected; a refused name changes nothing.
- **Delete** asks "Are You Sure?" / "This will permanently remove '<name>' from the player
  roster!" Yes / No; both return to the list. Deleting removes the player's files.
- **Transfer Shells** shows "Not Allowed" (OK → list) when not allowed; else "TRANSFER SHELLS"
  with "Transfer Shells to User", a list of the other players, "Transfer Amount" and OK / Cancel.
  A refused transfer keeps the dialog open; a done one returns to the list.
- Keyboard: typing edits the field (printable ASCII), Backspace, Enter = OK/Yes, Escape =
  Cancel/No. The list scrolls to keep the selection in view past 8 rows (`guess`; the remaster's
  list doesn't scroll).

Deluxe differences (`static`, exe strings): the first-run dialog is titled "NEW USER", and its
Cancel shows "Enter Your Name" (you can't play without a user); refusals show messages ("Invalid
Name" / "Names must be one or more letters in length", "Name Conflict", "Choose User", "You don't
have that many shells to transfer.") where the remaster only buzzes. Our build doesn't buzz yet.

### 1.4 Files (`players_store.rs`)

`guess` (our format; the remaster writes one `profiles.json`, Deluxe `users.dat` + `user%d.dat`):

```text
<config dir>/openinsaniquarium/players.txt        version, active=<id>, placeholder, next_id,
                                                  player=<id> <name> per player, in order
<config dir>/openinsaniquarium/players/<id>/profile.txt       Profile::to_text
<config dir>/openinsaniquarium/players/<id>/virtual-tank.txt  VirtualTank::to_text
<config dir>/openinsaniquarium/players/<id>/level.txt         the level in progress (§2)
```

Ids never change (renames don't move files) and aren't reused. Only changed files are rewritten,
atomically. **Migration:** with no `players.txt`, an existing single-player `profile.txt` and/or
`virtual-tank.txt` are copied into player 1, which stays the unnamed placeholder (so the menu asks
for a name, and the name goes to that player). The old files are left in place. Dev starts
(`--level`, `--start`, `--finish`, `--no-save`) use a session-only player and touch no player
files.

## 2. Saving and resuming a level

### 2.1 When (`MA _leave_level_to_menu`, `_process`, `_notification`, `_on_level_done`)

`remaster` (T3099, T3776–T3791):

- A level can be saved while it is a running Adventure tank level: not won, not lost (GAME
  OVER), not a bonus round or another screen.
- Options → Back to Main Menu on such a level asks **"SAVE YOUR GAME?"** / "Do you want to save
  your progress in this level before returning to the main menu?": **Save** writes it and goes to
  the menu; **Don't save** deletes any save and goes to the menu; **Cancel** returns to the game.
  A level that can't be saved goes straight to the menu.
- **Autosave** after 30 s of unpaused play (1071 ticks); the count restarts while the board is
  paused (focus pause or a board dialog) or under the Options dialog. It is counted in sim ticks,
  not wall time (`guess`: the remaster counts real seconds).
- Closing the window or the window losing focus saves the level at once (nothing on the menu or
  in a bonus round).
- Winning the level or losing it (GAME OVER) deletes the save.

Deluxe (`static`, `options-dialog.md`): Leave Game? ("Your game will be saved.") always saves;
there is no Save / Don't save choice.

### 2.2 Continuing (`MA _start_adventure`, `_continue_saved`)

`remaster` (T3691–T3696): Adventure with a saved level asks **"CONTINUE GAME?"** / "Do you want
to continue your current game or restart the level?" with Continue / Restart Level / Cancel —
when the save is of the player's current level, or of any level once the game is beaten (then the
player's level becomes the saved one). **Continue** resumes the level exactly as saved; **Restart
Level** deletes the save and starts the level fresh (through the pet screen as usual);
**Cancel** stays on the menu and keeps the save. A save of another level is deleted and the
current level starts. Each player has their own save (T2802).

Deluxe has the same dialog text and also a "Restart Level?" confirmation ("Are you sure that you
want to restart the level?", `static`); the remaster (and we) restart at once.

### 2.3 What is saved (`level_save.rs`)

`guess` (our design; the remaster serialises its whole board dictionary, `BS`): the sim is
deterministic, so a save holds what the level **started from** — the profile as the board was
built from it (pets chosen, pets owned, times beaten), both RNG streams' full MT state — plus
**every input the board stepped on** with its step number, and the step count. Loading builds the
board the same way and replays the inputs, so money, fish, pets, aliens, coins, food, timers, RNG
state and shop state are restored exactly (T2798–T2801), and play continues deterministically.
Ticks frozen under the Options dialog aren't board steps and aren't recorded. The music state is
replayed with it; the last tick's sounds are dropped.

A **digest** (FNV-1a of the board's debug text and both RNG states) taken at save time is checked
after the replay. A mismatch means the sim changed between versions: the level still continues
(the replayed board is a valid game, just not the one saved) and the app logs it.

File: `key=value` text, `version=1` (another version or a malformed file is ignored, T2803),
`tank`, `level`, `digest`, `steps`, `rng`/`global` (`mti` then 624 hex words), the start profile's
lines prefixed `p.`, and `in=<step> <input>;<input>…` lines (`c x y` click, `C x y` right click,
`u`/`U x y` releases, `d` dismiss dialog, `b n` buy slot, `p 0|1` pause, `f x y` drop food).
Replaying a long level is fast (thousands of ticks per second even in debug builds).

Tests: `tests/level_save.rs` plays 1-1, 2-3, 4-5 and 5-1 with a fixed stream of clicks and buys,
saves, writes the text, reads it back, resumes in a new game, compares the boards (debug text,
both RNGs, music), runs both on with the same inputs and compares again (`remaster` T2799–T2801's
scenario).

## 3. Not done

- The remaster's buzz on refused names/transfers, and Deluxe's message dialogs for them.
- The main menu's Adventure second line ("Tank T-L") and other per-player labels belong to the
  menu feature, not this one.
- Time Trial / Challenge records per player (those modes aren't built).
