# Remaster screens and flow (WP5: C43, C44, C46, C47, C49–C52)

Every claim here is `remaster`: it was read from the remaster's decompiled scripts (`main.gd`,
`ui/pet_select.gd`, `ui/ending_screen.gd`, `shell/profiles.gd`, `shell/virtual_*.gd`,
`native/native_tank.gd`) and checked by the numbered remaster tests named. None of it is traced
against Deluxe. The causes are listed in `Remastered/tools/functest/build/diff_causes.md`.

## 0. Gating

`remaster`. `Game` has a `rules: Rules` field. It defaults to `Rules::default()` (the Deluxe flow,
used by every replay and trace test), and `Game::new_with_rules` sets it. The app always plays
with `Rules::REMASTER`, and the functest sets it in `t85.rs` `S::new`. Board rules are not
switched here: boards are still built with their own rules (WP1 owns that).

- **Gated** (`if self.rules.remaster`, marked `// remaster: Cnn`) wherever Deluxe behaviour is
  known and tested:
  - the pet screen (§1);
  - the level flow after 4-5 and after a lost level (§2, §3);
  - the final battle's end and loss (§4);
  - the main-menu store label (§5).
- **Not gated**, following the remaster directly:
  - the Virtual Tank fixes (§7), since no Deluxe VT trace exists and every VT rule already came
    from the remaster;
  - the ending's line heights and cast sprites (§6), where the Deluxe spec has no number for
    them;
  - the removal of the main-menu "Stories" label, which was a port-only addition and is the
    user's decision.

## 1. Pet screen (C51)

`remaster` (`ui/pet_select.gd`; T3979–T3995, T3685, T3986, T3988). `PetScreen::new_remaster`
handles this; `PetScreen::new` (Deluxe) is unchanged.

- **When it opens:** whenever the player owns at least one pet and the level is not on tank 5.
  Deluxe opens it only when there are more pets than slots. The rule is
  `Profile::needs_pet_screen_remaster`.
- **Limit:** `min(pet slots, 4)` (`Profile::adventure_pet_limit`). It is not capped by the
  number of pets owned.
- **Picks:**
  - They are kept in the order they were clicked. A click on a picked pet unpicks it.
  - The level's pets are spawned in that order.
  - The picks are saved in the profile (`picks=`). The next pet screen starts with them,
    keeping only pets still owned and at most the limit.
  - Advancing to the next level clears them.
- **Card:** shows the pet under the mouse. With none under the mouse it shows the first pick,
  else the first owned pet.
- **Prompt:**
  - Top line: "Choose N more pets" while slots are free. It is hidden when no slot is free or
    every owned pet is picked.
  - Second line: "to take to the next level!".
- **Continue with fewer than `min(3, owned)` picks:** the first press only warns. The top line
  reads "You can take more pets!" and the second "Click here again to start anyway."; the
  second press starts the level. Any toggle clears the warning.
- **Buttons:** Continue at (223, 250, 194, 30) and Menu at (525, 4, 80, 31).
- The app takes the button rectangles from the screen (`continue_rect` / `menu_rect`).

## 2. Lost levels and restarts (C50)

`remaster` (`main.gd` `_on_game_over`; T3762–T3767).

- Under remaster, dismissing GAME OVER restarts the same level at once with the pets that were
  running (`Game::running_pets`), on the board's next streams.
- Deluxe goes back to the main menu; that path is unchanged.
- Tank 5 is different: see §4.

## 3. Tank 4's bonus round (user decision)

`remaster` (`shell/profiles.gd` `finish_level`, `main.gd` `_play_bonus`; T3751, T2815–T2818).

- `Profile::finish_level_rules(tank, level, remaster)` maps 4-5 to the bonus round 4-6, which
  is played like the other bonus rounds (shells, bonus screen, Story Time). Finishing 4-6 goes
  to 5-1.
- The remaster then goes to its tank 6, which is out of scope, so T3751 still differs
  ("6-1" vs "5-1").
- With Deluxe rules, 4-5 goes straight to 5-1, as before.

## 4. Final battle end, loss and boss relief (C50, C43 3068)

`remaster` (`main.gd` `_final_battle_won`, `_final_battle_lost`, `native_tank.gd` boss setup;
T3068, T3768, T3769, T2781).

- **Win:**
  - There is no hatch screen: the level goes straight to the ending crawl.
  - After the crawl, a notice reads "You saved S of T pets and earned 5000 shells." plus the
    Presto line, with one Main menu button (`Notice::Congratulations`).
  - T is our 18 final-battle pets; the remaster's 23 include tank 6's pets. T3768 and T3769
    still differ on that number only.
- **Loss:**
  - A notice (`Notice::PetsDevoured`) has two buttons. Try Again restarts 5-1 with no pet
    screen; Main menu goes to the menu.
  - If the boss had taken more than 1000 damage, the profile's `relief` goes up by 1, to at
    most 21 (`Profile::record_final_boss_loss`).
- **Relief:**
  - At the next 5-1, Cyrax starts with `5000 − r·2500/20` health, where
    `r = clamp(relief − 1, 0, 20)`.
  - The value reaches the board through its `boss_relief` field (a two-line local addition in
    board.rs, read in `final_battle.rs`).
  - Deluxe never sets relief, so its boss is unchanged.

## 5. Profile and the bonus-pet store on the main menu (C49)

`remaster` (`main.gd` `_open_store`, `shell/profiles.gd`; T3674–T3682, T2714).

- Under remaster, the main menu's shells label (`MenuButton::Store`) opens a modal store dialog
  that offers the next bonus pet:
  - Buy uses the bonus screen's own purchase rule. When it succeeds, the dialog shows the next
    offer, or "sold out" when none is left.
  - With too few shells it shows the "not enough" text.
  - Close closes the dialog.
- The dialog texts are the app's (`menus.rs` `store_text`); no remaster text is committed.
- The players' tests start from a new player's 200 shells (`players::new_profile`).
- The Stories label is gone from the main menu (user decision; `story-and-autofeed.md` §1.4).
- In the app the shells label is drawn only when shells > 0; the remaster always shows it.

## 6. Ending crawl line heights and cast sprites (C52)

`remaster` (`ui/ending_screen.gd`; T4123–T4131).

- A cast line that has a creature picture is that creature's size plus 36 pixels tall:
  - the 15 creatures use sizes 64, 110 or 90 (`ending::CAST`);
  - the 20 pets use size 60, Presto included (`CAST_PETS`).
- Store pets that have not been bought keep their "?" line with no picture.
- Other lines keep their kind's height.
- `Ending::line_height` gives the height of each line, and `total_height` adds them up.
- The app draws each sprite at (size × size), centred on x 325 and 2 px below the line's top.
  The text sits 8 px below the picture.
- Bilaterus is drawn from `IMAGE_BILATERUS`, row 3 (`screen_layout::cast_sheet`; T4123–T4128
  compare the cast as a digest of sheet and row). `static`
- T4131 compares the crawl's end time. It differs by under a tick, because our crawl moves a
  whole number of ticks; the test reports the formula time in that case.

## 7. Virtual Tank (C44, C45, C46, C47; C20's VT hint)

`remaster` (`shell/virtual_model.gd`, `shell/virtual_store.gd`, `virtual_view.gd`). This section
is not gated (§0). Details are in `virtual-tank.md` §5.10.

- **C44, model tables** (`virtual_tank.rs`, `vt_store.rs`):
  - Food options follow each class's option, with special-diet overrides.
  - The full 0–7 `feed_options` list is kept. The feed bar is limited to the built foods 0–3.
  - `drop_interval` no longer raises a negative mood to 0.
  - The Guppycruncher's shell value is 0; its larva still pays 7.
  - Only guppies grow from meals.
  - Ludwig's colour is 0x8DF5BE.
  - The names Grubber and Gekko were already the remaster's (user decision).
  - Tests: T2473, T2474, T2476, T2491, T2520, T2527, T2581.
- **C46, drop positions** (T2549–T2562): drops are placed relative to the body centre (half
  size 40, Ultravore 80), not the top-left corner.
- **C47, purchase flow** (T2704, T3551–T3564, T3571, T3587):
  - Buying a fish asks no confirmation question.
  - The naming prompt opens instead.
  - The thank-you text counts down before a tick's inputs (108 ticks right after buying).
- **C20, VT part** (T3519): the hint banner counts down from the tick after it is set.
- **C45, Godot RNG, partly done:**
  - `virtual_tank::GodotRng` (Godot's PCG32 seed and `randi`) sits behind the `DropRng` trait
    that `tick_drops` takes, and T2548 passes.
  - The screen keeps `MtRand`, because the remaster seeds its VT stream from the clock, so no
    seed could match a remaster session.
  - T3493 and T3494 still differ. They depend on the twin board's spawn state, not on this
    generator (`guess`).

## 8. Remaster tests ported from skips

`remaster`. Each group below says which sim code its tests drive.

### 8.1 Story Time and auto-feed (T0530–T0534, T2805–T2827, T3111, T4059–T4111)

`remaster` (`shell/story.gd`, `ui/story_screen.gd`; `confirmed` for the dice by T2815–T2818 and
T2822/T2823 passing).

- **Harness files:** `t70/story.rs` (`story::StoryBook`), `t90/story.rs` (`story::StoryScreen`)
  and `t10/autofeed.rs` (`Input::Hold` / `HoldEnd`).
- **Sim changes** (`story.rs`, no behaviour change):
  - `StoryBook::unlock_for_tank_with` takes any dice. `unlock_for_tank` wraps it with the same
    MT stream as before.
  - `story::owns_bonus_pet` is the page 20 + k rule.
- **Godot's dice:** the harness has `GodotRng`, a copy of Godot 4's `RandomNumberGenerator`
  (PCG32, increment 1442695040888963407).
- **Kept as skips:**
  - App-level: the page title, text and picture; "N of 33"; the button rectangles; hover;
    and the main-menu mermaid (T4208–T4210).
  - Remaster-only: the Vietnamese tests, the tests that need tank-6 pages, and widescreen.

### 8.2 Players, saved levels and leaving a bonus round (T2715–T2804, T3663–T3673, T3780–T3791, T4240–T4283)

`remaster` (`main.gd` `_leave_level_to_menu`, `_process`); the harness mapping is a `guess`.

- **Harness files:** `t70/players.rs`, `t85/save.rs` and `t90/players.rs`.
- **Sim changes:**
  - The tank's Options dialog also opens on a bonus round. Back to Main Menu leaves at once,
    because a bonus round can't be saved (`// remaster: C50`). This is not gated: the bonus
    round is itself a port addition.
  - `Game::step_menu` zeroes the autosave count (T3787).
- **How the harness maps the remaster's tests:**
  - The remaster's "saved" and "reloaded" values come from `Roster::to_text` and
    `Profile::to_text`, read back through their parsers.
  - The dialog tests check which dialog the sim opens, not its strings (the strings are the
    app's).
- **By design:** a save is the level's start plus its inputs, so a value set by hand on a board
  isn't saved. Those keys are left out (PASS-PART).
- **Kept as skips:**
  - App-level: the roster file read, level file naming, and the "not you" hit test.
  - No equivalent: the remaster's JSON and Variant serialiser quirks, its view snapshot, and
    its `keep` dialog argument.
  - Remaster-only: T3101 (wide view, C42).
  - Not in port: T2782 (the most-pets-saved record).

### 8.3 Virtual Tank (T0656, T2474, T2541, T3561–T3629)

`remaster`. These run on `VirtualScreen` and `VtStore`.

- The help-line tests T3620–T3629 read their text from the user's install through the app's
  `vt_text.rs`. They skip as app-level when `INSANIQUARIUM_DATA` doesn't resolve.
- **Kept as skips:**
  - the tank-6 pets (T3603, T3604, T3606);
  - VT screensaver mode (T3452, T3453);
  - feed-bar foods 4–7 (T3479–T3482);
  - Bubbulator, Alien Attractor and primal scream (T2565–T2570, T3521–T3543).

## 9. Bonus round on the remaster's wide view (C42, T3279–T3282)

- `BonusRound::extra` is the remaster's `TankBounds.extra` (213 on its 853-px view, 0 by
  default and in the app). The shell x roll is `r % (520 + extra) + 20` and the counter is at
  x 550 + extra. Only the functest view tests set it. `static`
- Under remaster rules the shells' x, y and speed are f64 (GDScript floats); Deluxe rules
  round every step to f32, which is the old f32 arithmetic exactly. The f32 rounding made a
  falling shell's `iy` one higher on some ticks, so clicks hit different shells (found by
  comparing a per-tick log of the remaster's T3279 with ours). `static`

## 10. Best times, bonus rounds, bonus results and shared screen layout (WP g5)

`static`: read from the remaster's `main.gd`, `ui/bonus_results.gd`, `ui/pet_select.gd`,
`shell/profiles.gd` and `ui/ending_screen.gd`, and checked by T3725–T3751 and T3943–T4022.

- **Best level times** (C50): `Profile::best_ticks` keeps the fewest ticks per tank and level.
  Under remaster rules `Game::step_tank` records the level's tick count when the level is won.
  A tick is 28 ms (`profile::TICK_MS`), and `ticks_to_seconds` gives the remaster's
  `elapsed_seconds`. It is saved as `best=t-l:n,…`; old saves without it load empty. `static`
- **Bonus rounds played**: `Profile::bonus_rounds` holds one bit per tank (saved as
  `bonuses=`). Under remaster rules `finish_bonus_round` sets the bit, banks the shells and
  moves on, as before. `static`
- **Bonus results screen** (C51/C52, T4000–T4022). Under remaster rules
  (`BonusScreen::new_remaster`):
  - The screen shows the collected and total shells and the offer (`Buy Bonus Pet #n`,
    `Buy 4 Pet Limit`, `Buy 7 Pet Virtual Tank Limit`, then "for N Shells").
  - Clicking the offer opens a dialog: "Not Enough Shells" (OK) when the shells are short,
    otherwise "Confirm Purchase" (Yes/No). Continue and Menu do nothing while it is open.
  - Yes buys. A pet purchase switches to the "You Have Bought" view with the pet's
    sprite, name and description. An upgrade moves on to the next offer.
  - The Deluxe path (`BonusScreen::new`, `BonusInput::Buy`) is unchanged.
  - `static`
- **Shared layout** (`insaniquarium-app/src/screen_layout.rs`). This is pure code that the app
  and the functest both use. It holds:
  - the main-menu widgets, buttons and store label;
  - the player dialog rects;
  - the pet screen's texts and bubble groups;
  - the bonus results texts, buttons and dialogs;
  - the Story Time buttons;
  - the ending cast sheets.

  The app draws and hit-tests from it, and the tests report from it. Short UI labels ("You
  collected", "Yes", "No", "Click Here To Continue") are written in it. Longer game texts are
  not. `static`
- **Pet texts** (`insaniquarium-app/src/pet_text.rs`). The pets' names and descriptions, and the
  "You Have Bought" texts, are found at run time in the player's `Insaniquarium.exe` by an FNV-1a
  hash of each whole string, so only the hashes are committed. The bought name is wrapped at
  270 px in JungleFever12outline (the remaster's `PetText.wrap`). The pet screen's info card and
  the hatch screen use these texts, falling back to the old built-in text when there is no exe.
  The VT scene still uses the old text. `static`
- **Left failing**:
  - T3948/T3949 (29 pets), T3751 (6-1) and T3768/T3769 (23 pets) need tank 6.
  - T4016–T4019 `t` is the remaster's float clock.
  - T3661 `side_fill` is the wide view.
  - T3692 and T3776 `money`/`tick`: our save is the start state plus the inputs, so a value set
    by hand isn't saved.
  - T3770 `speed_shown`: there is no game-speed option.
  - T3781: the remaster's "FEATURE" placeholder dialog.
  - T3787: the remaster's float `_process` timers and Time Trial.
  - `static`

## Deviations

- The congratulations notice counts 18 pets, not the remaster's 23 (§4): tank 6 is out of scope.
- Tank 4's bonus round leads to 5-1, not to the remaster's tank 6 (§3).
- The shells label is drawn only when shells > 0 (§5).
- Bonus results: the purchased pet's clock (`t`, 0.25 s in T4016–T4019) is the remaster's float
  clock and has no counterpart in our 28-ms ticks (§10).

## Left out

- **C42, the remaster's 853-px wide play area** (T3101 and others), apart from the bonus
  round (§9). This would take a board-wide `extra` width:
  - every `% 520`-style spawn roll and every x bound in `board.rs`, `bonus_round.rs` and the fish
    bounds would use it;
  - the app would need a wider view.

  It is large and would collide with WP1's board work.
- **C48, the VT special-food model** (food sinks to y ≥ 120) and the popup offset (T3473–T3478,
  T3485, T3486, T3516, T3589). Large, in `virtual_screen.rs`; T3589 alone would be a one-line
  offset fix.
