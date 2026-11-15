# Story Time and hold-to-auto-feed, from the remaster

Status: the behaviour is **`remaster`** (read from the decompiled GDScript, `shell/story.gd`,
`ui/story_screen.gd`, `main.gd` `_open_story`, `native/native_tank.gd` `update_board` /
`mouse_down`), checked against the remaster's own functional tests (catalog `tests.json`,
`expected` values). Nothing here is traced against the original. Per the port's direction, where
Deluxe and the remaster differ the remaster's behaviour is built and the Deluxe difference is noted.

Code: `crates/insaniquarium-sim/src/story.rs` (pages, unlocking, page turning),
`crates/insaniquarium-sim/src/game.rs` (`Screen::Story`, the flow),
`crates/insaniquarium-sim/src/board.rs` (`auto_feed`, `Input::Hold`/`HoldEnd`),
`crates/insaniquarium-app/src/story.rs` (content loading, layout, drawing).

## 1. Story Time

### 1.1 Content (bring your own)

`static` (Deluxe executable) / `guess` (fallback). The page titles and texts are game content and
are never committed. The app reads them at runtime:

1. **Deluxe executable** in the data dir: two tables of 33 `char*` in `.data` of the reference
   build — texts at VA `0x005e1610`, names at VA `0x005e1698` (found by locating the cross-reference
   to the first name). The strings are mapped through the PE section headers and must be printable
   ASCII, else the tables are ignored. `static`; the 33 + 33 strings are byte-identical to the
   remaster's `data/story.json` (checked locally).
2. Else the remaster's decrypted project: `--remaster-project <dir>` or
   `INSANIQUARIUM_REMASTER_PROJECT`, file `<dir>/data/story.json` (`{"names": [...], "texts": [...]}`,
   33 each).
3. Without either, the screen draws its frame, the picture, the page counter and the buttons, with
   no title or text.

Pictures are Deluxe images by resource id: `IMAGE_SCL_<PET>` for pages 0–23, then `SYLV`, `BALROG`,
`GUS`, `DESTRUCTOR`, `ULYSSES`, `PSYCHOSQUID`, `BILATERUS` (row 3), `MINISYLV`, `BOSS`; page 32 is
drawn over `images/talkshow` (exe string `images/talkshow`) when it loads. `static` (ids from
`resources.xml` and the exe's strings; the page → sheet map is the remaster's `Story.SHEETS`).

### 1.2 Pages owned

`guess` (remaster `Story`; tests T2805, T2810–T2813). 33 pages (Deluxe: "%d of 33"). The profile
keeps a 32-bit mask for pages 0–31, a flag for page 32, and the last page read (save key `story`,
`mask,extra,last`, mask in hex). The count of owned pages leaves page 32 out; Back/Next show once
two pages are owned. The remaster's tank-6 pages 33–39 are not part of this port.

### 1.3 Which page a bonus round earns

`guess` (remaster `Story.unlock_for_tank`; T2814–T2824). For a finished bonus round of tank
1–4 (other tanks earn nothing):

- Rows (in order): tank 1 `0 1 2 3 4 20 24 25`, tank 2 `5 6 7 8 9 21 26 27`,
  tank 3 `10 11 12 13 14 22 28 29`, tank 4 `15 16 17 18 19 23 30 31`.
- The first page of the row not yet owned is earned and shown. Pages 20–23 (Brinkley, Nostradamus,
  Stanley, Walter) need more than `page − 20` bonus-store purchases (`Profile::bonus_purchases`);
  until then they are skipped.
- With the row owned: a random owned page of the row is shown (nothing new).
- With all 32 pages owned: page 32 is earned once all six bonus-store items are bought
  (`bonus_purchases > 5`); otherwise a random page among the 32 (33 once page 32 is owned).

Random picks: the remaster uses an unseeded `RandomNumberGenerator`. Here they come from an MT
stream seeded from the board stream's next value (`rng.clone().next_u31() ^ 0x53544f52`) without
advancing it, so no sim stream shifts. `guess`.

The page is earned when the player leaves the bonus screen, so a purchase made on it counts
(the remaster opens the story after its BonusResults screen's buy step).

### 1.4 When it appears

`guess` (remaster `main.gd` `_play_bonus` → BonusResults → `_open_story` → main menu).
After a bonus round, **either button** of the bonus screen (Continue or Menu) opens the story
screen on the earned page; its Back To Main Menu goes to the main menu, and Adventure resumes from
the menu at the next tank.

**Deluxe differs:** in Adventure the bonus screen's Continue goes straight on to the next tank
(`bonus-screen.md`, `traced`); story pages belong to Deluxe's Challenge mode, whose bonus screen
reads "Click for Story Time", and Deluxe's "Stories" button sits on its Challenge-mode tank
chooser. This port follows the remaster. The bonus screen keeps its "Click Here To Continue"
label (the remaster's reads "Click for Story Time"). Under `Rules::remaster` (the app) tank 4
has its bonus round as in the remaster (4-5 → 4-6 → 5-1, `remaster-rules-screens.md` §3), so
tank 4's row is reachable; with Deluxe rules it is not.

There is no main-menu entry for the book (removed by the user's decision, as the remaster has
none): it is reached only after a bonus round, by turning pages on that story screen.
`remaster`.

### 1.5 The story screen

`guess` (remaster `StoryScreen`; T4059–T4111).

- Opening at a page outside 0–32 resumes the last page read; a page not owned moves on to the next
  owned page (wrapping). The page shown is remembered as the last read.
- Buttons, in ContinuumBold14, each `label width + 20` by the font height: **Back To Main Menu** at
  `(630 − w, 460 − h/2)`, **Back** right-aligned at x 220 and **Next** at x 420 in the top bar
  (y 15). Back/Next only with two or more pages owned. A left press on a button acts; other
  clicks, releases and right clicks do nothing. The button under the mouse is white, others grey
  (128).
- Next/Back step to the next/previous owned page, wrapping around the book.
- Drawing: blue `(25, 105, 195)` with seven rising bubble rings, the picture animated at 12 frames
  a second centred on (320, 190) in a box of `min(cel width, 140)`, "THE STORY OF" centred at
  y 72, the page title upper-cased at y 102, the text wrapped at 540 px from x 50 starting at y 280
  (330 on page 32) with lines `min(28, (436 − y)/lines)` apart, black bars over y 0–40 and 440–480,
  "N of 33" centred in the top bar. Page 32 shows the talk-show picture instead of the blue, with
  white titles. Fonts: the remaster draws with Godot's fallback sans; we use the Deluxe fonts
  (JungleFever 17/15 outline for the titles, ContinuumBold14 for the text). `guess`.
- Mirroring: the remaster mirrors page 7 (its Rufus art); with Deluxe art we mirror BILATERUS as
  Deluxe's StoryScreen does (`sprite-variants.md`, `static`).
- Music: the title music (Insaniq2 from order 37), as the remaster plays its "title" song.
- Widescreen: the 640×480 page is centred; the margins stay black (the remaster fills them blue).

## 2. Hold-to-auto-feed

`guess` for the timing (remaster `update_board` @ 1845; T0530–T0534, T3111). Deluxe's state is
`static` (`food.md#clicking-on-a-guppy`: a feeding press sets `board+0x4ec = 1` and
`board+0x3c0` = now), but its update-side timing is not in `docs/re`.

- A left press that reaches the feeding path (the board's own handler or a guppy's: not a shop
  button, coin, pearl, potion, Amp, Walter, a shot, Gus, or tank 5) arms auto-feed and notes the
  level tick. Any other press disarms it; `Input::HoldEnd` (button up) disarms it.
- The app sends `Input::Hold { x, y }` every tick the button stays down. On a tick with a `Hold`,
  after the level tick advances, if armed and
  `level_tick % (16 − max_food) == 0`, more than 200 ms (28 ms ticks) have passed since the press,
  and the mouse is inside the tank (31 ≤ x ≤ 586, 61 ≤ y ≤ 399): pay the food price silently (coins
  in flight count; no buzzer) — free with an armed star potion — and drop one pellet at
  `(x − 10, y − 10)` with edible delay 20 through `AddFood` (food limit and refund as for a click).
- Runs before the level-tick-150 message, the waves and the object updates (the remaster: before
  `_step_wave`). Aliens arriving while held do not stop it (as the remaster).
- The remaster's drop ticks for capacity 3/6/10 (13, 26 / every 10 from 10 / every 6 from 12) and
  money (185/170/150 from 200) are reproduced by `board::tests::holding_the_button_auto_feeds_at_the_remasters_rate`.

Replays never send `Hold`, so recorded runs are unchanged.

## Deviations

- Story random picks are seeded from the board stream (§1.3), not unseeded.
- Fonts and mirroring follow the Deluxe art (§1.5).
