# Virtual Tank screens (Deluxe 1.1)

This spec covers every Deluxe Virtual Tank screen except the store: how you get in, the welcome dialog, the tank screen (top bar, feed strip, labels, shell counter, Menu), Fish Setup, Add/Remove Pets, Tank Setup and the screensaver hookup.

The simulation (meals, growth, shell drops, saves) is in `sim/virtual-tank-sim.md`. The Menu → Options dialog is in `screens/options-dialog.md`. The shared pet-bubble screen is in `screens/pet-screen.md`.

Exe: `Insaniquarium.exe` 1.1 (sha fa2ffd4a…f37b, image base 0x400000). All addresses are VAs. Offsets are `this`-relative. "App" is the WinFishApp, "board" is `app+0x730` and "profile" is `app+0x8b8`. Game text is cited only by string address and purpose, never copied.

Confidence: everything here is `static`. The game was not run for this package.

## Conventions

These SexyApp facts are used throughout:
- Widget fields: x `+0x30`, y `+0x34`, w `+0x38`, h `+0x3c`, visible `+0x54`, disabled `+0x56`.
- vtable `+0xa0` is Resize(x, y, w, h).
- Button listener slots: 0 ButtonPress(id, clicks) fires on mouse-down; 2 ButtonDepress(id) fires on mouse-up; 4/5 are mouse enter/leave.
- App vtable: `+0xd8` PlaySample; `+0x120` DoDialog(id, modal, title, text, footer, buttonMode); `+0x12c` AddDialog; `+0x134` KillDialog.
- `app+0x87c` is the game mode, and 5 = Virtual Tank. `app+0x880` is only ever written 0 in this exe (0x51f18e, 0x54dabd), so it is not a VT flag here.
- `app+0x358` is the screensaver-run flag (read through 0x54abe0 → 0x479fc0).

`static`

## Entry from the main menu

1. GameSelector ButtonDepress (0x51eb70, case at 0x51f1d0), button id 2:
   - `app+0x87c = 5`;
   - 0x54b360;
   - `App::NextLevel(1, 1)` (0x552380).
2. NextLevel in mode 5:
   - Once per process (guard global 0x5e963c), it sets 0x5e8f16 = 1 and registers a callback (0x54b280).
   - It never shows the pet screen.
   - With resume = 1 it tries the saved tank (0x54cb20), then StartLevel (0x54cbf0).
3. StartLevel mode 5 has two paths:
   - **Load:** build the board (0x54c540) and load `userdata\sim<profile id>.dat` (name built by 0x505880 from prefix "sim" and `profile+0x44`) with Board::Load (0x546aa0).
   - **No save:** InitLevel (0x541a20), then VT populate (0x53c3f0).
4. 0x54b2d0 then stops all music in mode 5. **The tank screen has no music.**

VT populate (0x53c3f0) does the following:
- clears `board+0x2bc`, `+0x94` and `+0x440` (no armed potion), and zeroes `+0x444` and `+0x450`;
- sets `+0x4ee = 1`;
- resets a few globals;
- seeds `+0x3b4`/`+0x3b8` from 0x537b60;
- sets the names flag `board+0x4fc = 1`;
- calls 0x5394e0, 0x53a4f0 and 0x53aa00.

The Board ctor's defaults for the VT flag bytes are `0x4fc..0x4ff = 0` and `0x500 = 1`.

`static`

## First-visit welcome (dialog 0x27)

0x53aa00 runs after populate and also after a load (0x546cd3). If this is not a screensaver run and the mode is 5, it calls 0x53a980. 0x53a980 sets `board+0x2b8` = "some object in list `+0x104` has `+0xac ≥ 0`", i.e. the tank holds at least one VT fish.

When `+0x2b8 == 0`, `App::ShowVirtualDialog` (0x54b4e0):
1. kills dialog 0x27;
2. builds a `VirtualDialog` (ctor 0x536c80, vtable 0x5a68c4, 0x16c bytes);
3. places it at x = 320 − w/2, y = 70;
4. adds it as dialog 0x27.

The dialog is the standard SexyApp dialog base 0x530920:
- art: IMAGE_DIALOG with IMAGE_DIALOGBUTTON;
- one footer button, string 0x5b161c;
- title 0x5a7b4c.

Its Draw (0x536e70) draws:
- an intro line, 0x5a7c78, in JF12outline colour (255, 255, 136);
- a FISHBOX-boxed panel holding three rows in JF10outline white, each an icon plus a word-wrapped text:

  | Row | Icon | Text |
  |---|---|---|
  | 1 | TROPHYBUTTONS cel col 2 (cart) | 0x5a7c18 |
  | 2 | IMAGE_HELPSHELL | 0x5a7bd0 |
  | 3 | TROPHYBUTTONS col 5 (tank) | 0x5a7b80 |

- FONT_TINY captions under the icons in colour (170, 255, 170): 0x5a7b78, 0x5a7b70 and 0x5a7b68.

Exact pixel offsets inside the dialog were not decoded.

**Help arrow.** It shows while there is no fish, no dialog 0x27 and no screensaver. Board::Draw (0x53f5f0, at 0x53f9bc) draws:
- IMAGE_HELPARROW at (100, 70);
- strings 0x5a80f8 at (125, 95) and 0x5a80ec at (140, 107), in JF10outline colour (110, 250, 110).

`static`

## Tank screen

### Top bar

Board::DrawMenuBar (inside 0x53f5f0) draws differently in mode 5:
- **IMAGE_TROPHYBAR** (640×75) at (0, 0) instead of MENUBAR. A screensaver run draws no bar.
- The level label and time text are skipped (jump to 0x5400c8).
- The money flash at (545, 39) still runs while `+0x450 % 20 < 10`.

The six VT buttons are built once by 0x53e280 (while `+0x420 == 0`):
- Each is a `MenuButtonWidget` (ctor 0x5373c0(wm, id, listener, tooltip)).
- State art is MENUBTNU/O/D: up, over and down.
- Rect is (x, 2, 58, 60).
- The label is drawn in FONT_TINY colour (110, 250, 110), centred, baseline = ascent + 45.
- The icon is a TROPHYBUTTONS cel (282×40 sheet, 6 columns), set by SetIcon(img, 5, 1, row 0, col).
- After building them, the message widget `+0x118` gets x 20, w 600 (y 60 in a screensaver run).

| id | Purpose | x | tooltip | label | icon col |
|---|---|---|---|---|---|
| 10 | Store | 70 | 0x5a802c | 0x5a7b78 | 2 cart |
| 11 | Fish Setup | 144 | 0x5a801c | 0x5a8014 | 3 fish |
| 12 | Pets | 216 | 0x5a4f88 | 0x5a4788 | 4 |
| 14 | Feed | 290 | 0x5a7ff4 | 0x5a7fec | 1 |
| 13 | Tank Setup | 364 | 0x5a8004 | 0x5a7b68 | 5 tank |
| 15 | Back (main menu) | 438 | 0x5a74a8 | 0x5a7fe4 | 0 arrow |

The icons are **static cels**, not animated.

Behaviour shared with the Adventure shop bar (`sim/shop-bar.md`):
- Update (0x530500) runs the pop-in counter while the board is unpaused.
- Draw (0x530540) draws the state image, then the icon, the label and MENUBUTTONREFLECTION.
- MouseEnter (0x530460) moves the tooltip widget to (bx + 15, by + 60) and shows it. MouseLeave hides it.

Board::ButtonPress (0x54a370) acts on **mouse-down** and plays SOUND_BUTTONCLICK. In mode 5 nothing is bought. Ids 10–15 go through jump table 0x54a40c:

| id | Action |
|---|---|
| 10 | 0x54bca0, the store (other package) |
| 11 | 0x54c060, Fish Setup |
| 12 | 0x54c2d0, the pets screen |
| 13 | 0x551c90, Tank Setup |
| 14 | If `KillDialog(0x20)` closes an open food strip, stop. Otherwise call 0x5492b0 (see Feed). The button **toggles** the strip. |
| 15 | 0x552230: 0x54afd0 (profile save 0x514730) → 0x54ba40 → destroy board 0x54bc30 → 0x552100 main menu |

`static`

### Menu

The Board's own Menu button (id 0x7b, field `board+0x114`) also exists in VT:
- Created in the Board ctor (0x542c78) with IMAGE_BLANK, OPTIONSBUTTON and OPTIONSBUTTOND, rect (525, 3, 101, 29).
- Added to the widget manager by InitLevel and Load with no mode check. The TROPHYBAR art has the matching plate at the right.

ButtonDepress (0x538070) → 0x54c620(0) opens **the Options dialog**, dialog 0x26 (`screens/options-dialog.md`). It does not leave the tank.

0x53a730 hides the Menu button, the shell counter and another widget. It is probably used by the screensaver; its caller was not traced.

`static`

### Shell counter

The `board+0x438` label (ctor 0x534600):
- at (535, 40), width 80;
- FONT_CONTINUUMBOLD12;
- colour (250, 155, 150, 255) in mode 5 (else (180, 255, 90)).

0x53a360 sets its text with format 0x5adec0 from **`profile+0x48`** (the shells) in mode 5, or from `board+0x3f0` (money) otherwise.

`static`

### Name labels and hungry look

`GameObject::DrawName` (0x4e1400(g, force)) draws when all of these hold:
- the object has a name (`+0xc4`);
- the board names flag `0x4fc` is set;
- the object is not (`+0xfc` set with `+0x100 == 0`), unless `force` is set.

It draws:
- the name string `+0xb0` as stored (no case change);
- in JF10outline, centred on the object's width, at y = h + vfunc `+0x11c`() − 2 in object space;
- in white, or (214, 207, 41) when the fish has the hungry look (0x4d6f30).

While the fade `+0xa0` runs, a second pass in (214, 207, 41) is drawn at alpha `fade·255/5`.

The VT overlay pass (0x53bd90) draws, in order:
- the Bubbulator if `0x4fd` is set: a shadow plus IMAGE_BUBBULATOR cel `+0x44c`, positioned by 0x538b60;
- the Attractor beam if `0x4fe` is set: AA_BEAM with alpha from the countdowns `+0x2c0 < 30` / `+0x2c4`, then 0x500940;
- if `0x4fc` is set, forced names for objects with `+0xf4`, `+0xfc` and `+0x100 == 0`.

The two hungry rules:
- **Hungry look** (0x4d6f30): hunger `+0x9c ≤ 300`, fade `+0xa0 == 0`, and (meals today `+0x148 < 3` or board `0x4ff`).
- **Hungry marker** (0x4d6980(t)): MISCITEMS cel 2. It needs hunger < t, **a Blip present** (`board+0x178`), and the same `+0x148`/`0x4ff` rule.

So once a fish has had 3 meals today it stops looking hungry, unless Tank Setup's "always show hungry" byte `0x4ff` is set.

`static`

### Feed (food strip, dialog 0x20)

0x5492b0 builds two 8-entry census arrays over 8 diet categories:
- **A[k]** (0x53a3c0): visible fish in list `+0x104` that eat category k. Each fish adds itself through 0x4d7210 by its type `+0xf0`.
- **B[k]** (0x5397a0): food objects of category k already in the water.

Let n = the number of categories with A > 0, and d = the number with A − B > 0. Then:
- d = 0: nothing happens.
- d > 0 and n > 1: open the strip, 0x54c780.
- d > 0 and n = 1: drop directly. For each k with A − B > 0, call 0x547530(k).

0x547530(k) spawns one food of category k through jump table 0x547588. Categories 0, 3, 4 use 0x547490, 0x5474c0 and 0x5474f0; 1 and 2 use 0x544630 and 0x544720; 5–7 use 0x543570 with arg 3/4/5. The new object gets `+0x120 = 40`. Categories and spawners are listed in `sim/virtual-tank-sim.md`.

**FoodDialog** (ctor 0x533d80, vtable 0x5a6cf4, 0x220 bytes, dialog id 0x20):
- Built on the dialog base with IMAGE_DIALOG, a button labelled 0x5a7454 and title 0x5a7444. Its rect is (0, 65, 640, 50) (0x530310).
- Draw (0x534030):
  - fills the rect with ARGB 0xB0000000 and outlines it in white;
  - draws a two-line caption, 0x5a7464 and 0x5a745c, at x 10 in JF12outline yellow (255, 255, 0).
- **Cells:** one per category with A > 0, each 50×50 at y 2. They start at x = 300 − (count·56)/2 and step 56 (`+0x160 + 24·k`).
  - Background: `ImageTable[0x3c]`. When pressed it is 0x3b, drawn offset (+1, +1). On hover it is 0x3d.
  - Then an icon by category (table 0x534338) and MENUBUTTONREFLECTION 40 px high:

    | Category | Icon | Offset |
    |---|---|---|
    | 0 | IMAGE_SMALLSWIM cel (0, 0) | (−10, −17) |
    | 1 | IMAGE_MONEY cel row 2 | (−8, −12) |
    | 2 | IMAGE_MONEY row 5 | (−8, −15) |
    | 3 | IMAGE_SCL_OSCAR | (+8, +3) |
    | 4 | IMAGE_SCL_ULTRA | (+8, +3) |
    | 5 | IMAGE_CHICKEN | (+6, 0) |
    | 6 | IMAGE_PIZZA | (+8, +2) |
    | 7 | IMAGE_ICECREAM | (+13, 0) |

- **Click:** MouseDown (0x532690) records the pressed cell. MouseUp (0x5326c0) on the same cell recomputes A and B:
  - A[k] > B[k]: drop 0x547530(k);
  - otherwise: only SOUND_BUTTONCLICK plays.

  The strip stays open. It closes on Feed again or its own button.

A third caller of 0x547530 is at 0x4fbfac, an automatic feeder whose owner was not identified.

`static`

### Clicks on the tank

The tank uses the ordinary Board::MouseDown (vtable 0x5a8404 slot 54, 0x543920). It is shared with Adventure; see `objects/food.md`.
1. Coins and shells are picked up first. That is the list `+0xdc` hit test (0x4d82a0) followed by 0x543640.
2. Otherwise a food pellet is dropped at (x − 10, y − 10), inside x 31..586 and y 61..399.

On board `+0x3c8 == 5` the drop is only allowed in mode 5.

The price `board+0x4ac` is 5 (InitLevel, 0x541ac5). But the spend routine 0x540b30 **returns success at once in mode 5** without charging (0x540b65 → 0x540ca3). **VT pellets are free.** The pellet count limit still applies (`objects/food.md`).

`static`

## Fish Setup (`Sexy::SimFishScreen`)

**Show** (App 0x54c060):
1. kill dialogs and the old sub-screen (0x54ae70);
2. pause the board (0x53db80(1));
3. build the screen (ctor 0x52f2c0, vtable 0x5a12a4, listener vtable 0x5a1280) and keep it at `app+0x828`.

Ctor:
- Music: stop all, then (2, 0), which the music remap turns into the menu song (`assets/music.md`).
- Grid origin `+0x10c = 25`, step `+0x110 = 94`.
- A text helper `+0x90` (0x505350 + 0x500120 rect (236, 48, fishbox.w − 40, 335), 0x500180(10, 3), 0x512080).

**Buttons** (listener = the screen):

| id | Purpose | art | rect |
|---|---|---|---|
| 105 | Hide all, label 0x5a5128 | MAINBUTTON | (500, 4, 100, h) |
| 106 | Show all, label 0x5a5134 | MAINBUTTON | same rect, starts hidden |
| 100 | Return, label 0x5a4ea4 | DialogButton, JF10outline | (218, 428, 206, h) |
| 101 | Menu, 0x5a2b10 | MAINBUTTON | (525, 4, 80, h): overlaps 105 and has **no case** in ButtonDepress |
| 102 | Hide/Show (label set by refresh) | LEFTBUTTON | (225, 390, 58, h) |
| 104 | Rename, 0x5a5c1c | CENTERBUTTON | x 281, w 77 |
| 103 | Sell | RIGHTBUTTON | x 355 |

Button 106 is never used as a separate button. Refresh (0x529cc0) relabels button 105 and switches its id between 0x69 and 0x6a.

Button 101 cannot do anything in Fish Setup (`static`). Whether it is ever shown was not proven.

**Background** (a 640×480 MemoryImage at `+0x108`, built once), in order:
1. SCREENBACK boxed over (−5, −5, 650, 490);
2. SCREENTITLE boxed over (20, 0, 600, h);
3. SCREENTITLEHOLE boxed around button 105;
4. FISHBOX boxed over (216, 48, w, 350);
5. FISHBOXBUTTON at (221, 385);
6. a PETBUTTONHOLE cut-out at every slot.

### Slot grid

- **Which fish:** objects in board list `+0x104` with `+0xac` in 0..19. They are sorted by the 64-bit purchase time `+0xd0/+0xd4` and assigned in that order to slots 0..19 (0x518cc0).
- **Layout:** each slot is a `FishButtonWidget` (ctor 0x532410(fish, slot, listener)), 90×83, filled **column by column**:
  - x = 25 (slots 0–4), 119 (5–9), 425 (10–14), 519 (15–19);
  - y = 41 + 83·(slot % 5).
- **Art:** PETBUTTON has 4 cels: 0 disabled (empty slot), 1 normal, 3 over, 2 down. The selected button draws cel 2 (`+0x150` flag, rect `+0x130`).
- **Icon:**
  - Update calls fish vfunc `+0x138` (slot 78). For Guppy, Oscar, Ultra, Gekko and Sylvester that is 0x4df070: `+0x12c += 1`, then `+0x130 = (+0x12c / 2) % 10`.
  - Draw calls fish vfunc `+0x13c(g, 3)` (slot 79), i.e. icon mode 3.

  **The slot icons animate**: the 10-cel swim cycle, one cel per 2 widget updates. This runs while the board is paused, because the screen drives the counter.
- **Overlay** (vtable 0x5a1164, Draw 0x528dd0), in order:
  1. the background;
  2. the helper (0x504b60);
  3. the title 0x5a510c, centred at y 25, JF17outline (255, 200, 0);
  4. for each slot: PETBUTTONRING, plus PETBUTTONREFLECT if the slot is enabled;
  5. for a hidden fish (`fish+0xf4 == 0`), the word 0x5a5104 in JF12outline (255, 96, 96) at (x + 13, y + 50).

**Icon draw** (0x4dee90(g, mode)) translates by mode (table 0x4df05c) before drawing:

| mode | offset |
|---|---|
| 0 | (19, 20) |
| 1 | (10, 17) |
| 2 | (19, 0) |
| 3 | (5, 0) |
| 4 | (−40, −5) |

- Row comes from the stage `+0x1a0` (stage 3 → row 2, stage 4 → row 3).
- VT colour variants (`+0x1d0`) draw `ImageTable` layers 0xb8, 0xb9 and 0xba tinted with `+0x1d8`/`+0x1e8`.
- Otherwise the icon is IMAGE_SMALLSWIM column `+0x130`, 80×80.
- Other classes' slot 78/79 pairs:

  | Class | slot 78 | slot 79 |
  |---|---|---|
  | Breeder | 0x4d9000 | 0x4dd190 |
  | Penta | 0x4d9000 | 0x4e3060 |
  | Grubber | 0x4d9000 | 0x4e1c20 |
  | BallFish | 0x4db650 | 0x4db550 |
  | BiFish | 0x4dbc20 | 0x4dbaf0 |

`static`

### Info card (selected fish = `+0x104` button → its `+0x158` fish)

**Preview:** translate to (320, 90), then fish vfunc `+0x13c(g, 4)`. It is the same animated icon in mode 4, **animated** like the slots.

**Name:** `+0xb0` in JF15outline (255, 200, 0), centred at y 80. If the name is wider than 170 px, longer than 4 characters and ends in the junior suffix, the suffix goes to its own line: 0x5a5100 at y 100.

**Fields:** labels are (255, 200, 0) and values white, both JF10outline. H = font height and L = round(1.75·H).

| # | Label | Placement | Value |
|---|---|---|---|
| 1 | Birth date 0x5a50e4 when `fish+0x8c == 0 && +0x22a`; else purchase date 0x5a50d4 | y 180 | strftime 0x5a50c8 of time `+0xd0` (clamped ≥ 0), else unknown 0x5965e8. At +H. |
| 2 | Hometown 0x5a50bc | +L | At +H. Sources, in order: debug global 0x5e1604 → table 0x5e0430; else `+0x124` in 0..5 → table 0x5e0414; else `+0xdc` → table 0x5e0430 (count 0x59bdc8); else unknown. |
| 3 | Mental state 0x5a50ac | | 0x4d65f0() |
| 4 | Notes 0x5a5098 | | Word-wrapped and centred in (234, y + 5, 172, 100). Debug global 0x5e1608 → format 0x59d664 with table 0x5dfee8; else 0x506b40(fish). |

**Sell hover:** entering Sell sets `+0x118 = 1` and `+0x114 = 8`. Leaving (if `+0x119 == 0`) sets `+0x118 = 0` and `+0x114 = 1`. Update counts the cross-fade down to 0 or back up.

The info fades out at alpha `+0x114·255/8`. The price panel fades in:
- purchase price 0x5a5088 at y 190, value 0x5a2a0c(`+0xe0`) or "not applicable" 0x5a5084;
- resale value 0x5a5068 from vfunc `+0x120`; −1 shows the full-refund string 0x5a5078.

**No selection:** 0x5a5058 in JF15outline (255, 200, 0), word-wrapped and centred in (230, 180, 180, 100).

`static`

### Buttons and input

ButtonPress (0x519090) plays BUTTONCLICK. A **double-click** (clickCount 2) on a slot (id ≤ 19) sends ButtonDepress(0x66), which toggles hide.

ButtonDepress (0x529dd0):
- **Slot 0..19:** if that slot has a fish and is not already selected, deselect the old one (0x532c20(0)), select it (0x532c20(1)) and refresh. Empty slots are disabled.
- **0x64 Return:**
  1. stop music;
  2. remove the screen (0x54ae70);
  3. save the board (0x54aff0) if the changed flag (screen `+0x11a`) is set;
  4. board music (0x538940): mode 5 stops, or plays alien music during an attractor countdown;
  5. unpause.
- **0x66 Hide/Show:** with a fish selected, set changed, then 0x5449c0(fish, hide = !`+0xf4`). That removes the fish from or returns it to the board list `+0x104`. A breeder (`+0x8c == 10`) applies the same to its baby (id `+0xac + 100`). Then refresh.
- **0x69 Hide all / 0x6a Show all:** set changed and apply 0x5449c0 to all 20 slots. Refresh then relabels the button: it shows 0x5a5134 (show all, id 0x6a) when no slot has a visible fish, else 0x5a5128 (hide all, id 0x69). Button 102's label is set the same way: 0x5a5118 (show) for a hidden fish, else 0x5a5120 (hide).
- **0x68 Rename:** set changed, then open the **FishNamingDialog** (0x54c800(prompt 0x5a5140, isBreeder, &fish name, 0); vtable 0x5a6b94). It is a modal dialog, not an inline edit.
- **0x67 Sell:** start the price-panel fade (`+0x119 = +0x118 = 1`, `+0x114 = 0`). Build the confirm text 0x5a51a4, appending note 0x5a5164 for a breeder whose baby is in the tank. Then call 0x54fc90: dialog **0x24**, title 0x5a92e0, buttons yes / 0x5a51d0, width 250 when `app+0x828` is set.

**Dialog 0x24, yes** (App 0x54b8a0 → 0x52a090(1)). This code plays **no sound**.
1. Credit shells: resale vfunc `+0x120`, or if that is ≤ 0, the purchase price `+0xe0` (0x501200 adds to the profile).
2. Remove the fish (0x4d6830(0)).
3. A breeder's baby inherits its mother's slot id `+0xac`.
4. The button now holds the baby, or is disabled if there is none.
5. Refresh.

`static`

## Add/Remove Pets (`Sexy::PetsScreen` in mode 5)

This is the Adventure pet screen (`screens/pet-screen.md`: bubble positions for pets 0–23, 90×83 PETBUTTON bubbles with the same 4 cels, the card and its fade). The mode-5 branches are:

**Ctor (0x527820):**
- Relabels Continue (id 99) to 0x5a4ea4, stops music and plays (2, 0), the menu song.
- Skips SCREENTITLEHOLE around Menu, so Menu has no frame in VT.
- Does **not** clear `profile+0x5a..`.
- Pre-selects every pet already in the tank. It walks board list `+0x104`; for each object with `+0xac − 1000` in 0..23 that is enabled, it adds 1 to the count, sets shown and fallback to it, presses the bubble (0x532dd0(1)) and records it in `+0x100 + id`.
- The limit is `+0x130 = min(profile+0xb4, owned count)`. **There is no cap of 4 in VT.** `profile+0xb4` is 3, then 4 after the Bonus screen's 5th purchase and 7 after the 6th (`bonus-screen.md`). So the VT limit can be 3, 4 or 7.

**Draw (0x528690):** the title is 0x5a4f88 instead of the Adventure one, and line 2 of the prompt is 0x5a4f5c.

**Clicks:** as in Adventure. A pick beyond the limit is refused silently, and a bubble click plays BUTTONCLICK.

**Continue / return** (0x5289f0, id 99, mode 5): for each id 0..23, compare the bubble's chosen state with the initial `+0x100 + id`.
- Newly chosen: board 0x544a90(id, −1, −1, 0, 0) adds the pet.
- Newly un-chosen: board 0x53a770(id + 1000) removes it.

Then, with **no "select more" dialog in VT**:
1. remove the screen (0x54af90);
2. save the board (0x54aff0) if anything changed;
3. board music (0x538940);
4. unpause.

The pets in the tank are simply board objects. They persist through the board save (`sim%d.dat`); `profile+0x5a..` is not used in VT.

**Menu (id 100):** removes the screen and goes to the main menu (0x552100) with no save. Whether it is shown in VT is not proven (see Open questions).

`static`

## Tank Setup (`Sexy::SimSetupScreen`)

**Show** (App 0x551c90):
1. kill dialogs and the old sub-screen;
2. pause the board;
3. build the screen (ctor 0x52a190, vtable 0x5a13f4, 0xc8 bytes) at (0, 0, app w, h) and keep it at `app+0x824`.

The ctor stops music and plays (2, 0), the menu song. Origin `+0x94 = 60`, `+0x98 = 140`.

**Buttons:**

| id | Purpose | art | rect |
|---|---|---|---|
| 9 | Return 0x5a4ea4 | DialogButton | (225, 420, 186, h) |
| 8 | Screensaver 0x5a51e0 | DialogButton | (80, 320, 186, h) |
| 0 | Prev 0x5a51d8 | LEFTBUTTON | (74, 274, 65, h) |
| 1 | Next 0x5a3440 | RIGHTBUTTON | Layout 0x4403 right of Prev, pad 65 → x 204 |
| 2 | Sell 0x5a51d0 | CENTERBUTTON | Layout 0x4402, x 137; GrowToLeft to Next, width pad 3 → w 70 |

**Checkboxes** (0x500b70; 46×45; the first at (340, 140), each next one Below/SameLeft/SameSize; checked state at `+0x90`). Each mirrors a board byte:

| field | id | board byte | meaning |
|---|---|---|---|
| `+0xb4` | 3 | `0x4fc` | names shown |
| `+0xb8` | 4 | `0x4fd` | Bubbulator shown (needs `profile+0x90`) |
| `+0xbc` | 5 | `0x4fe` | alien attractor on (needs `profile+0x94`) |
| `+0xc0` | 6 | `0x500` | fish may drop shells (read by the drop gates 0x4d70b0 / 0x4d7100 / 0x4d8e70) |
| `+0xc4` | 7 | `0x4ff` | always show hungry (two-line label 0x5a55b0 / 0x5a55a0) |

**Draw (0x52a6d0):**
- the frame:
  - SCREENBACK boxed over (−5, −5, 650, 490);
  - SCREENTITLE boxed over (20, 0, 600, h);
  - HORZCREASE at y 100 and y 400 (x 13, w 614);
  - VERTCREASE at x 310, y 105, h 298;
  - bolts at (33/587, 115) and (33/587, 385), plus 0x5193d0 bolts;
- the title 0x5a562c, centred at y 25, JF17outline (255, 200, 0);
- TANKCHOOSER at (60, 140), with the backdrop `ImageTable[board+0x3e8 + 0x61]` at (76, 150);
- the caption 0x5a5618, JF12outline white, centred over the chooser at y 135;
- checkbox labels in JF10outline white. Each is drawn at x = cb.x + 43: one-line labels at y = cb.y + 24, two-line labels at cb.y + 15 and cb.y + 30 (0x506920).
- the **help line**: JF10outline (255, 255, 170), word-wrapped and centred in (60, 70 − h/2, 520). It is chosen by what the mouse is over:

  | Mouse over | String |
  |---|---|
  | names box | 0x5a5540 |
  | Bubbulator | 0x5a54e8 |
  | attractor | 0x5a5488 |
  | drops | 0x5a5438 |
  | hungry | 0x5a53b8 |
  | Screensaver (over or down) | 0x5a5228 |
  | Sell | 0x5a52c0 |
  | Prev / Next | 0x5a5308 |
  | anything else | 0x5a5388 |

- the **status line**: 0x5a51fc with enabled/disabled from `app+0x838`, centred on the Screensaver button at its bottom + 20. When enabled, it adds 0x5a51f0 with the screensaver user name `app+0x860` at +15.

**Checkbox listener (0x52b110):**
- plays BUTTONCLICK and sets changed `+0x9c`;
- checking Bubbulator without `profile+0x90`, or the attractor without `profile+0x94`, opens dialog 0xe (title 0x5a56fc, text 0x5a56c0 or 0x5a5708) and **unchecks** the box. The boxes are never greyed.

All five settings take effect only on Return.

**ButtonDepress (0x52ae40):**
- **9 Return:**
  1. remove the screen;
  2. copy the boxes into board bytes `0x4fc..0x500`;
  3. if the attractor is off, set `board+0x2c0 = 3000`;
  4. board music (0x538940);
  5. save the board (0x54aff0) if changed;
  6. unpause.
- **0 / 1 Prev / Next:**
  1. set changed;
  2. make sure the current backdrop is marked owned (`profile+0x72 + cur = 1`);
  3. step −1/+1, wrapping over 0..5, to the next owned backdrop;
  4. apply it at once with SetBackdrop (0x538a10(cur + 1); clamped to 1..6, sets `board+0x3e8`).
- **2 Sell:** count the owned backdrops (`profile+0x72..0x77`).
  - If only 1 is owned: dialog 0xe with title 0x5a5684, text 0x5a5690 and button mode 3.
  - Otherwise: confirm (0x54fc90) with text 0x5a5638 formatted with 10000, as dialog 0x24.

  **Yes** (0x54b8a0 → 0x519470(1)):
  1. set changed;
  2. if another owned backdrop exists, un-own the current one;
  3. credit **10000 shells** (0x501200);
  4. step +1 to the next owned backdrop and SetBackdrop it.

  No sound is played in this path.
- **8 Screensaver:** 0x54fef0 builds the **ScreenSaverDialog** (ctor 0x535e10, vtable 0x5a65d4, 0x174 bytes) at (110, 40, 420, h) as dialog 0x25.

`static`

## Screensaver

**ScreenSaverDialog** (0x535e10, dialog 0x25, title 0x5a7814):
- Six checkboxes, ids 0..5, labels in order 0x5a7ad4, 0x5a7ab4, 0x5a7aa4, 0x5a7a90, 0x5a7a74, 0x5a7a5c: enable, monitor powersave, sound, rotate backdrops, periodic darken, show shells collected.
- Hover help strings 0x5a7a20, 0x5a79b8, 0x5a7970, 0x5a7900, 0x5a78b8, 0x5a7848; heading 0x5a7820.
- The same ctor area also builds a rename/delete user list (0x5a7b14, 0x5a7b04, 0x5a5c1c, 0x5a7afc). It was not decoded further.

**Settings** live in the registry key `…\ScreenSaver` (key name built at 0x54d9eb/0x54d9fa):
- 0x54e2d0 reads them and 0x54e5xx writes them:
  - OldPath → `app+0x840`
  - Enabled → `+0x838`
  - Sound → `+0x839`
  - RotateBackDrops → `+0x83a`
  - PeriodicDim → `+0x83b`
  - ShowMoney → `+0x83c`
  - Powersave → `+0x83e`
- 0x551d70 also reads ScrSound and ScrPowersave.
- In a screensaver run, ScrPowersave sets `app+0x343/0x345` (else clears `+0x343/+0x359`), and sound off sets `app+0xf0`.
- 0x550950 writes the value `Executable` (the exe's own path).

**`Insaniquarium.scr`** (274 432 bytes, 2008, sha256 beceb693…) is a small native launcher:
- It reads the same key's `Executable`, `Directory` and `OldPath` values.
- It runs the game with ` -screensaver` (CreateProcessA).
- It also handles the Windows screensaver plumbing: the SCRNSAVE.EXE entry in `Control Panel\Desktop` / SYSTEM.INI, password checks, preview window class.
- It knows `screensaver.dat` and a `pcpins2a` helper.

The game exe recognizes `-screensaver` (string 0x5bfb84, parsed at 0x4881b0). In that mode it:
- runs mode 5 with `app+0x358` set;
- draws no top bar;
- shows no welcome;
- hides the Menu and the counter (0x53a730).

0x54d4xx–0x54d7xx install side:
- locates `<exe dir>\Insaniquarium.scr` (GetShortPathNameA);
- copies it with CopyFileA when CompareFileTime says it differs;
- writes a one-byte `screensaver.dat` (0x4e).

The target folder was not decoded. 0x54aaa7/0x54d137 touch SCRNSAVE.EXE.

**What the screensaver shows:** the tank of the user who last enabled it (`app+0x860`). The save format and the `userdata/scr%d.dat` copy (0x59d60c; users 0x505aa0, 0x5148fd, 0x515952) are in `sim/virtual-tank-sim.md`.

**`WinFish_Scr.exe`** (2 172 232 bytes, 2008, sha256 17b3f12c…) is a full game build. The 1.1 exe and `Insaniquarium.scr` contain no reference to that name, so 1.1 does not use it. It is probably the older build the 1.0 launcher ran, left in the install.

`static` (the .scr findings are from its import and string tables only)

## Dialogs

| id | Where | Purpose | Notes |
|---|---|---|---|
| 0x27 | welcome | one footer button | |
| 0x20 | food strip | | |
| 0x24 | sell confirm | | Shared by Fish Setup and Tank Setup. App 0x54b8a0 routes yes to whichever screen exists (`app+0x828` fish, else `app+0x824` setup). App DialogButtonDepress 0x552b00, table 0x552e1c / 0x552dec, routes no to 0x54b8a0(0). |
| 0x25 | screensaver settings | | |
| 0x26 | options (Menu) | | |
| 0xe | refusals | "not allowed" / "unavailable" | |
| — | FishNamingDialog | rename | |

`static`

## Sounds and music per screen

| Screen | Music | Sounds |
|---|---|---|
| Tank | none (stopped at StartLevel; Return paths call 0x538940, which stops it or plays alien music during an attractor countdown) | bar buttons BUTTONCLICK on mouse-down; pellet and pickup sounds as in Adventure |
| Fish Setup | menu song (2, 0) | buttons BUTTONCLICK; selling plays nothing extra |
| Pets | menu song (2, 0) | bubbles and buttons BUTTONCLICK |
| Tank Setup | menu song (2, 0) | checkboxes BUTTONCLICK |
| Food strip | — | BUTTONCLICK when a category has no shortfall |

`static`

## Deviations

Where the port (`virtual_screen.rs`, `vt_scene.rs`, `vt_layout.rs`, `vt_text.rs`) does not yet draw or act as above:

- **Screensaver:** the port has none. Tank Setup's Screensaver button only flips the stored flag, and the status line reads it.
- **Guessed looks:** the tooltip box (a pale box with black FONT_TINY), the disabled top-bar button (drawn at alpha 120), the food strip's pressed cell (PETBTNU at +1, +1; no PETBTND exists) and the CLOSE button's spot (536, 77, 94, 28) were not decoded. Sell's width in Fish Setup (62) and the dialogs' panel sizes are the port's.
- **Welcome dialog:** the intro and the three rows are drawn as text paragraphs, without the row icons and captions (their offsets were not decoded).
- **Fish Setup:** the junior-suffix line split is not done; the info rows step H + L (the spec's "+L" read as after the value line); the birth-date label is never used (purchase date always). The date is the port's "Mon DD YYYY", which is what strftime 0x5a50c8 ("%b %d %Y") gives in the C locale.
- **Pets:** Return rebuilds the tank's pets as a whole, so pets that stay are placed afresh. The Pets button is enabled when any VT pet (0..23) is owned (`profile+0x18` was not traced).
- **Checkbox labels:** all but the hungry one (0x5a55b0 / 0x5a55a0) are the port's short labels, as their string addresses were not given; the status line's enabled/disabled words are the port's.

`guess`

## Open questions

- Whether the Fish Setup Menu (id 101) and the VT pets Menu (id 100) are added to the widget manager. The add calls for those screens were not found.
- The welcome dialog's interior pixel offsets.
- The tank-click coin/shell hit radius in VT (it lives in the shared coin code).
- Who owns the automatic feeder at 0x4fbfac.
- The folder the exe copies `Insaniquarium.scr` to, and what its `screensaver.dat` byte means.
- The ScreenSaverDialog's user list and its OK path.
