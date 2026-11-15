# Virtual Tank, from the remaster

> **Note (2026-11-15):** the port's Virtual Tank now follows Deluxe 1.1 as documented in
> `docs/re/**` (mainly `docs/re/sim/virtual-tank-sim.md`, whose §Port status lists what still
> differs, `docs/re/screens/virtual-tank-screens.md` and the Fish Emporium's
> `docs/re/screens/virtual-tank-store.md`), whatever the Remastered toggle says. The
> remaster's rules below are historical: they record what the remaster does, not what the port
> does.

Status: every claim here is **`remaster`**: read from the decompiled GDScript of the Godot
"Insaniquarium Remaster" (`Remastered/decompiled/scripts/`), not from the original binary and not
traced against a recording. File abbreviations used in citations:

| Short | File | What it holds |
|---|---|---|
| `VM` | `shell/virtual_model.gd` | constants, mood, feeding, capacity, shell drops, upgrades runtime |
| `VS` | `shell/virtual_store.gd` | the daily store stock (the generator actually used) |
| `ST` | `shell/store_text.gd` | the shopkeeper's speech-bubble texts |
| `VV` | `virtual_view.gd` | the screen: input, the twin board, drawing, sub-screens, sounds/music |
| `NT` | `native/native_tank.gd` | the Adventure sim, run as a "twin" board in mode `"virtual"` |
| `PR` | `shell/profiles.gd` | profile JSON, shells, the bonus store (7-pet VT limit) |
| `MM` / `MA` | `ui/main_menu.gd` / `main.gd` | entry from the menu, screensaver launch |
| `HS` | `ui/help_screen.gd` | help pages (VT texts) |
| `GD` | `shell/game_data.gd` | `VT_BACKDROPS`, `PET_ORDER` |

`VM 134` means line 134 of `VM`. Where the binary-derived specs in `docs/re/` say something about the
same thing, the two are compared; where they disagree, **prefer `docs/re/`**. The remaster's Virtual
Tank is visibly **unfinished** in places (placeholder art for three species, number-labelled food
icons, dead code paths, two features that can't work); those are flagged in §8 instead of being
specified as behaviour.

## 0. Architecture of the remaster's Virtual Tank (read first)

The remaster runs **two models side by side** while the tank screen is up:

1. **The persistent model** `VM` (a `Dictionary` stored in the profile, §2): per-fish records with
   name, mood, feeds today, growth, shell-drop counters, and position. It owns everything that
   persists and everything that pays shells (§3.4, §3.5).
2. **A throw-away "twin" Adventure board** `_nb` (`VV _nb_ensure` 1066–1117):
   `NativeTank.new_board(randi(), tank 1, stage 1, mode "virtual", world_w)`, with `alien_type 0`,
   `wave_timer = 1 << 30` (no waves ever), `weapon 2`, `food_capacity 6`. Every persistent fish gets a
   twin created by the Adventure "bought" spawner of its species (`spawn_bought_oscar/gekko/penta/
   grubber/breeder/ultra`, everything else `spawn_bought_guppy`), placed at the record's position
   (`pf.x = f.x − w/2`, `pf.y = f.y − h/2`, `vy = 0`). The twin does the **swimming, hunger AI,
   pellet eating, eat/turn animation, aliens and pets**; the record copies back position, facing and
   cel every tick (`VV _nb_step` 1153–1159).

Each tick (`VV _tick` 778–814, only while the tank screen is up and no panel is open):

```
nb_step:           twins: reserve = max(reserve, 5), dead = false        # can't starve (1132–1133)
                   feeder guppies: reserve = 900, dead = false            (1136–1139)
                   NativeTank.update_board(nb)                            (1141)
                   nb_meals:   "eat" events → VM.feed on the nearest record (§3.3)
                   nb_scream:  f104 fish near an alien scream (§3.8)
                   delete every twin-board coin whose kind != 4 (diamond) (1144–1146)
                   nb.earned delta → profile shells, "+N" message, save   (1147–1151)
                   copy twin x/y/facing/cel back into the records          (1153–1159)
VM.step(move=false):         shell-drop counters (§3.4)                  (787)
VM.step_feeding:             Feed-bar foods steer and feed (§3.3)         (790)
filter foods, move drops (shells fall, larvae rise)                       (793–800)
VM.step_runtime:             Bubbulator, Alien Attractor countdown (§3.6, §3.7)  (801)
start/stop alien combat                                                   (807–809)
bubbles rise                                                              (812–814)
```

`TICK = 0.028` s (28 ms, `VV 9`), at most 8 ticks per frame (`VV 747`). Sub-screens (store, fish,
pets, setup) **pause** the sim (`VV 779`). All randomness is Godot's `RandomNumberGenerator`
(`_rng.randomize()`, `VV 122`) or `randi()`, so the tank itself is not deterministic; only the
store stock is (`NativeRand`, §4).

**Porting decision.** The twin-board design is a remaster workaround (its Adventure sim has one
`fish` list and no VT mode). In the Rust engine the cleaner port is **one** `Board` with a
Virtual-Tank mode flag (the original's `app+0x87c == 5`, `docs/re/sim/shop-bar.md`), whose typed
lists already hold every VT species (§6), plus a persistent `VirtualTank` record list mapped by id
to board objects. Keep the remaster's split of responsibilities: the board animates and eats; the
persistent model counts meals, mood and shells.

## 1. Entry, unlock and screen flow

### 1.1 Main menu (`MM 113–114`, `MA 205–210`)

- Button **"VIRTUAL TANK"**, rect (357, 287, 217, 66), font `JungleFever17outline`, label shifted
  −8 px; under it `"%d SHELLS"` (profile shells) in `JungleFever10outline` at (357, 322, 217, 20).
  Clicking the shells line opens the bonus-pet store (`MM 115`), not the VT.
- **No unlock requirement**: the button is always live (Adventure is relabelled/hidden at 1-1, VT
  is not). Agrees with `docs/re/screens/game-selector.md` (only Time Trial and Challenge raise
  "Not Yet!"). Difference: the original shows the `N Shells` line **only when the profile has
  shells**; the remaster always shows it. Prefer the original.
- Rect (357, 287, 217, 66) and the `BATTLETANKBUTTON`/`BATTLETANKBUTTOND` art are in
  `game-selector.md` and already drawn by the Rust menu; only the action is missing.
- Original hover hint (`game-selector.md`): "Buy and raise your own\ncustom fish, then use them\nas
  a screensaver!".

### 1.2 Flow

```
Menu ──VIRTUAL TANK──▶ VirtualView (screen "tank")         MA 205: v.back → save_all → menu
  tank ──STORE──▶ store ──Back──▶ tank
  tank ──FISH───▶ fish setup ──Return to Tank──▶ tank
  tank ──PETS───▶ pets       ──Return to Tank──▶ tank
  tank ──FEED───▶ (toggles the feed bar on the tank screen)
  tank ──TANK───▶ tank setup ──Return to Tank──▶ tank
  tank ──BACK / "Menu" (528,4,96,30)──▶ save, main menu          VV 275–278
Command line /s or -s ──▶ VirtualView in screensaver mode (MA 49–51, 197–202); /p quits (MA 47–48)
```

On entry (`VV _ready` 115–222): load/create the VT state (§2), migrate x for the current world width
(`_migrate_world` 106–113), `day = day_number()`, `reconcile_all` (§2.3), grant backdrop 6 if level
"6-1" is done (133–135, remaster-only), start music `"vtank"` (220), and if the tank has **no fish**
show the welcome dialog (221–222, §5.7). On a fresh profile the shells line starts at **200**
(`PR new_progress` 19); the Rust `Profile::default` has 0 (original value unknown; see §8).

Screensaver mode (`VV 217–219`, 933–942): UI hidden, menubar not drawn (`VV 1287`), any key or click,
or a mouse move > 8 px from the first motion position, quits the app. Setup's "Screensaver..."
button only toggles `settings.screensaver` (`VV 629–632`); there is no OS integration.

## 2. Persistence and the real-time model

### 2.1 Where it lives

`Profiles.progress()["virtual"]` (`VV 124–126`) inside `user://profiles.json` (one JSON for all
profiles, `PR save_all` 66–71). Shells are the profile's **shared** `progress["shells"]`
(every mode pays into it). Saved (`Profiles.save_all`) on: picking up a shell (`VV 828`), every
twin-board earning (1151), every purchase/sale/rename/hide/setting change, "Return to Tank", and
leaving (`MA 207–209`). The twin board, foods, drops, bubbles and messages are **not** saved.

Original (`docs/re/assets/overview.md`): profile shells at `+0x48` (Rust `Profile::shells`);
separate files `scr%d.dat` (probably per-profile VT state) and `screensaver.dat`; binary format
not reversed. The store RNG seed comes from a profile int64 at `+0x748` (`docs/re/framework/rng.md`).

### 2.2 Saved fields

Tank (`VM new_state` 101–109, plus fields added later):

| Field | Init | Meaning |
|---|---|---|
| `upgrades.{bubbulator, alien_attractor, food_upgrade}` | false | bought upgrades |
| `settings.showNames` | true | draw names |
| `settings.showBubbulator` | false (true on buying it, `VM 352–353`) | draw/run the Bubbulator |
| `settings.alienAttractor` | false (true on buying it, `VM 354–355`) | run the alien countdown |
| `settings.allowShellDrops` | true | fish drop shells |
| `settings.alwaysShowHungry` | false | **stored and shown only; nothing reads it** |
| `settings.screensaver` | absent = false | Setup toggle (`VV 630`) |
| `fish` | [] | records, below |
| `pets` | [] | pet keys on display |
| `petCounters` | {} | written by `toggle_pet` (`VM 386–395`), never read |
| `ownedBackdrops` | [0] | sorted ids 0..6 |
| `selectedBackdrop` | 0 | |
| `runtime.bubbulatorCounter` | 0 | §3.6 |
| `runtime.alienCountdown` | 3000 | §3.7 |
| `runtime.alienEffect` | 0 | attractor glow, 35 → 0 |
| `runtime.activeAlien` | null | alien type while a fight is pending/running |
| `next_id` | 1 | fish id counter |
| `storeSeed` | `randi() & 0x7FFFFFFF` | per-profile store seed (§4) |
| `soldDay`, `soldSlots` | absent | store slots sold today (§4.6) |
| `worldW` | absent | widescreen x migration (remaster-only) |

Fish record (`VM new_fish` 278–289, `roll_bio` 234–243):

| Field | Init | Meaning |
|---|---|---|
| `id` | `next_id++` | |
| `born` | today | purchase day (for "Purchase Date") |
| `key`, `type` | from the offer | species key / class id (§3.9) |
| `name` | typed name, else offer name, else `FISH_NAMES[key]` | max 32 chars (`VV 436`) |
| `purchasePrice` | offer price | full refund on sale |
| `trait`, `seed`, `rare`, `colors` | offer | colour variant (§5.3) |
| `special`, `sid` | offer | named special fish id 0..4, −1 otherwise |
| `f0`, `f104`, `f110` | offer | features (§4.4); **`fc`, `ff5`, `ff6` are dropped here** |
| `feedsToday` | 0 | 0..3 |
| `totalFeeds` | 0 | never read |
| `mood` | **3** | 0..6 |
| `lastReconciledDay`, `careDayAnchor` | today | §2.3 |
| `stage` | 0 | guppy growth only (§3.3) |
| `growthProgress` | 0 | |
| `growthThreshold` | `12 + (id·5) % 9` | 12..20 meals |
| `dropCounter`, `dropBaseline` | 0, 0 | §3.4 |
| `pentaFeedCounter` | 0 | §3.3 |
| `x`, `y` | `80 + (id·83) % 480`, `105 + (id·67) % 250` | centre |
| `vx`, `vy` | ±0.35 (−0.35 for odd ids), 0.12 | facing = sign(vx) |
| `frame`, `ticks` | 0 | cel |
| `hidden` | false | not drawn (twin still swims and eats) |
| `hometown` | `r % (N−1) + 1` (index 0 "Virtual Tank" never rolled) | `fish_bio.json`, 375 hometowns |
| `interests` | 3 distinct `r % 331` | "Likes A, B, and C." |
| `moodVariant` | `r % 1000` | picks the mood-6 label |

`r` here is a separate, randomized Godot RNG (`VM 222, 229`); the bio is cosmetic.

### 2.3 Days, feeds and mood (`VM 118–136`, 293–340)

- `day_number()` = whole days since the Unix epoch **in local time**:
  `floor((u − fposmod(u + bias·60, 86400)) / 86400)` where `bias` is the system time-zone bias in
  minutes (`VM 118–122`). Checked on entry and every frame; on a change, `reconcile_all` runs
  (`VV 765–767`).
- `reconcile(f, day)`: if `day > lastReconciledDay`:
  `mood = max(0, mood − max(0, day − careDayAnchor − 1))`, `feedsToday = 0`,
  `lastReconciledDay = day`. `careDayAnchor` is the last day the fish got its 3rd meal.
- `feed(f, day, nutrition)` (`VM 320–340`), called once per credited meal (§3.3):
  1. `reconcile`. If `feedsToday ≥ 3` → refused (the food is still eaten by the twin; no credit).
  2. `feedsToday += 1`; when it **reaches 3**: `mood = min(6, mood + 1)`, `careDayAnchor = day`.
  3. Guppy with `stage < 2`: `growthProgress += (nutrition ≥ 2 ? 2 : 1)`; at `≥ growthThreshold`:
     `stage += 1`, `growthProgress = 0`. (Nutrition is only ever 0 or 1, so the Food Upgrade never
     speeds growth; §8.) Help text: "about one real world week if fed every day" (`HS 49`):
     12–20 meals / 3 per day = 4–7 days per stage.
  4. `totalFeeds += 1`.
  5. Starcatcher (`penta`): `pentaFeedCounter += 1`; at 3 → 0 and a **5-shell** drop (§3.4).
- **Away time is not simulated.** Only whole days matter: no catch-up ticks for drops, alien
  countdown or bubbulator. Mood decay is applied lazily per reconcile: missing `k` days then
  reconciling once costs `k` mood; reconciling on each missed day costs 1, 2, 3, … (cumulative,
  since `day − careDayAnchor − 1` grows while the anchor stays). Likely a remaster artefact (§8).
- **No death**: twins' hunger is clamped at ≥ 5 every tick and `dead` cleared (`VV 1132–1133`);
  aliens never eat in `"virtual"` mode (`NT 4763`); the board never ends the game (`NT 1878, 1885`).
  Help: "Virtual Tank fish can not die or be killed" (`HS 51`). `docs/re` lists VT-specific
  starving thresholds (`fish-guppy.md`: hunger < −2159/−4319 by species; `carnivore.md`: ≤ −2160)
  inside `0x004d69d0`, but the same check also needs the VT state `+0xac < 0`; whether original VT
  fish can starve is open (§8). Follow the help text.
- Mood labels (`VM 22–23`, `mood_label` 129–131): 0 "Horribly Depressed", 1 "Feeling Neglected",
  2 "Quite Hungry", 3 "Contented", 4 "Happy", 5 "Chipper", 6 → `MOOD_TOP[moodVariant % 5]`:
  "Super Pumped", "Lovin' It!", "High on Life", "Totally Stoked", "Fish-tastic!".

## 3. The per-tick sim

### 3.1 Bounds, input and clicks

- `BOUNDS = Rect2(31, 61, 555, 338)` (x 31..586, y 61..399; `VM 19`), widened by the extra world
  width on wide screens (`VV _bounds` 62–64). Same play rectangle as Adventure
  (`NT _inside_play_area`: x−31 ∈ [0, 556), y−61 ∈ [0, 339)).
- Left click on the tank (`VV _gui_input` 817–857), ignored above y 68 (113 with the feed bar),
  in this order:
  1. A **shell/larva drop** within 26 px of `(d.x + 16, d.y + 16)`: shells += value, "+N" message,
     save, done.
  2. A twin-board **diamond** (kind 4) within 40 px of `(c.x + 36, c.y + 36)`: `collect_coin`,
     `SOUND_DIAMOND`; its value goes through `earned` (5 shells, §3.5).
  3. During a fight, inside an alien's 160×160 box: `mouse_down` + `mouse_up` on the twin board
     (fires the laser, §3.7).
  4. If the tank has fish: drop an Adventure pellet on the twin board with **no cost**
     (`spawn_food` at `(clamp(x, bounds) − 10, max(y, 61) − 10)`, `food_quality` = 1 with the Food
     Upgrade else 0), `SOUND_DROPFOOD` unless fighting. Up to **6 pellets** at once
     (`food_capacity 6`, `VV 1074`; the board refuses more).
  (`_food_kind` is always −1, so the branch at 853–857 that would drop special food on click is
  dead; special food only comes from the feed bar.)
- No holding to spray food; no money; no shop bar.

### 3.2 Food kinds and who eats what (`VM 52–76`)

`food_option(f)`: `f0` if it is a special diet (`SPECIAL_DIET_OPTION = {1000: 0, 1005: 3, 1006: 4,
5: 5, 3: 6, 4: 7}`), else `CLASS_OPTION[key]`, else −1.

| Option | Feed-bar icon (`VV 996–1006`) | Eaten by (class) |
|---|---|---|
| −1 | (normal click pellet) | guppy, breeder (not in `CLASS_OPTION`) |
| 0 | small guppy (`smallswim` row 0) = **feeder guppy** | carnivore (`oscar`), `grubber`, `bifish`; diet 1000 |
| 1 | `money` row 2 (star) | Starcatcher (`penta`) |
| 2 | `money` row 5 (beetle) | Beetlemuncher (`gekko`) |
| 3 | `scl_oscar` (a carnivore) | Ultravore (`ultra`); diet 1005 |
| 4 | the digit "4" (no art) | `sylvester_fish`; diet 1006 |
| 5 | "5" | diet 5 |
| 6 | "6" | diet 3 |
| 7 | "7" | `ballfish`; diet 4 |

The feed bar lists the distinct options of the fish in the tank, sorted (`VM feed_options` 69–76).

Hypothesis from `docs/re` (unverified): the original's VT bought foods are kinds **3/4/5**
(`alien-kind4.md`: Gus loses 30/20/25 HP eating them; made by `0x00543570` via census cases 6, 5,
7), and the original has `IMAGE_PIZZA`, `IMAGE_ICECREAM`, `IMAGE_CHICKEN` (`resources.xml`), which
the remaster never draws. Diets 1000+n match `pet-stinky.md` ("VT: `+0x24 = id + 1000`" for pets).
The meaning of the 1000-series diets is not known (§8).

### 3.3 Feeding paths (three of them)

1. **Click pellets (option −1)** — twin-board Adventure eating. A twin eats when its own hunger
   logic says so (`reserve < 500` for guppies/carnivores, the Adventure rule), producing an
   `{"type": "eat", "food": true}` event. `VV _nb_meals` (1164–1185): for each `eat` event, the
   record whose twin top-left is nearest the event position, if `d² < 40²` and the record eats that
   kind (`food: true` → −1, else 0), gets `VM.feed(…, nutrition = food_upgrade ? 1 : 0)`.
   Sound per event (not during a fight): `SOUND_SLURP` for pellets, `SOUND_CHOMP` otherwise.
2. **Feeder guppies (option 0)** (`VV _drop_special` 293–307): the feed bar's guppy button spawns a
   `spawn_bought_guppy` on the twin board flagged `feedmeat` (only if fewer than **4** exist), at
   `x = 60 + rand·(440 + extra)`, `SOUND_DROPFOOD`. Feeder guppies never starve (`reserve = 900`)
   and are drawn but never saved. In virtual mode **carnivores only target feeders** (`NT
   _oscar_target` 3379, `_oscar_eat_test` 3465); eating one emits `eat` without `food` → option 0
   → `VM.feed` for the nearest option-0 record.
3. **Feed-bar foods (options 1..7)** (`VV 308–310`; `VM step_feeding` 461–490): a food object at
   `x = left + 40 + rand·(width − 80)`, `y = max(top, 120)`, `nutrition` 0/1, `kind`. Falls
   **0.65 px/tick** (`VM FOOD_FALL` 18, applied in `VM step` 433–434), removed at the bottom
   (`VV 793`). Each tick, every record with `feedsToday < 3` picks the nearest food it eats and
   **steers its record directly**: `vx = dx/dist · 0.55`, `vy = dy/dist · 0.45`, moves, and sets
   `fedmove` so the twin is teleported to the record next tick (`VV 1124–1127`). Within 24 px:
   `VM.feed`; if accepted the food is removed and a 5-shell penta reward (if any) drops at
   `(x + 5, y − 12)`. Foods that nobody accepts fall through. No sound on eating.

### 3.4 Shell drops (`VM step` 400–431, `drop_interval` 134–136, `shell_value` 306–316)

Per record, every tick, when `settings.allowShellDrops`:

```
if dropBaseline == 0: dropBaseline = 4320 + rand % 200        # DROP_BASE_MIN, 1 draw
dropCounter += 1
if dropCounter >= max(360, clamp(dropBaseline, 4320, 4519) − min(6, mood) · 540):
    dropCounter = 0
    dropBaseline = 4320 + rand % 200                           # 1 draw
    grubber: larva at (x + 4, y − 10), 7 shells
    else v = shell_value(f); if v > 0: shell at (x + 5, y + 10) (Ultravore: x + 40, y + 90), v shells
```

Interval by mood: 0 → 4320–4519 ticks (≈ 2 min), 3 → 2700–2899 (≈ 76 s), 6 → 1080–1279 (≈ 30 s);
the 360 floor never binds. The counter runs only while the tank screen is shown.

| Key | Shells per drop |
|---|---|
| guppy | stage 0: **0**, 1: 2, 2: 5 (3: 10, 4: 20 unreachable) |
| oscar (Carnivore) | 5 |
| ultra (Ultravore) | 20 |
| gekko (Beetlemuncher) | 10 |
| grubber (Guppycruncher) | larva worth **7** |
| penta (Starcatcher) | 0 (instead: 5 every 3rd meal, §3.3) |
| breeder | 0 |
| bifish | 2 |
| ballfish | stage 0: 1, 1: 2, ≥2: 5 (non-guppies never grow, so always 1) |
| sylvester_fish | stage 1: 10, else 20 (so always 20) |

`docs/re` agreement: the VT coin interval `Rand() % 200 + 4320` for guppies (`fish-guppy.md` R6)
and Guppycruncher larvae (`guppycruncher.md` R5); the VT larva pays **$7** (`larva.md`); the VT
growth threshold `Rand() % 9 + 12` (`fish-guppy.md`; the remaster uses `12 + (id·5) % 9` instead of
a draw). The original's VT carnivore drops need hunger ≥ 1 (`carnivore.md`); the mood term is not
in `docs/re` (§8).

Drops in the view (`VV 788–800`): shells fall **0.8 px/tick** to y **372** and stay there; larvae
rise **1 px/tick** with x clamped ≤ 530 (+extra width) and vanish above y 64. Uncollected drops are
lost on leaving the screen.

### 3.5 Twin-board income (`VV 1144–1151`, `NT 1477–1482`)

All twin-board coins except **kind 4 (diamond)** are deleted every tick, so guppy coins, stars,
pet coins etc. never appear. Diamonds stay: alien deaths (`NT _alien_death` 5136) and **carnivore
twins' Adventure diamond drops** (`NT _timed_drop` 1313–1317, interval `r % 200 + 150` ticks). In
virtual mode coins are worth `COIN_VALUE_VIRTUAL` (`{1:1, 2:2, 3:3, 4:5, 5:5, 6:10, 7:20, …}`), so a
diamond pays **5 shells**; the board's `earned` delta is added to the profile shells with a "+N"
message at the wallet. The carnivore double-dip (VT shells every ~76 s **plus** a 5-shell diamond
every 4–10 s) is a remaster artefact: in the original the VT carnivore's diamond *is* its VT drop
(`carnivore.md`: VT interval via `0x004d71d0`, needs hunger ≥ 1). **Don't port the twin diamonds.**

### 3.6 Bubbulator (`VM step_runtime` 441–445, `VV _draw_decor` 1037–1040, 802–804)

When owned and `showBubbulator`: `bubbulatorCounter += 1`; `off = counter % 500`. Animation cel
`(off / 3) % 20` while `off < 60`, else 0, drawn 71 px at `(584.5 + wx, 359)`. Bubble bursts at
`off ∈ {13, 33, 53}`: `5 + rand % 5` bubbles at `x = 560 + wx + rand·20`, `y = 380`, speed
`1 + rand` px/tick upward, removed at y ≤ 70; drawn as white circles r 3, alpha 0.5. Effect:
capacity **20** instead of 10 (`VM capacity` 112–113).

### 3.7 Aliens (`VM step_runtime` 446–457, `VV _combat_start` 1210–1236)

- Needs the Alien Attractor bought **and** `settings.alienAttractor` **and** no active alien.
  `alienCountdown −= 1` per tick (starts 3000 = 84 s of tank-screen time, persisted).
- At **33**: "Something is coming..." at (220, 240), alpha fading over 1 s (`VV 805–806`, 1281).
- At **0**: `activeAlien = ALIEN_TYPES[rand % 7]`, `ALIEN_TYPES = [2, 3, 4, 5, 7, 6, 8]` (uniform
  over kinds 2 Sylvester-II, 3 Balrog, 4 Gus, 5 Destructor, 7 Psychosquid, 6 Ulysses, 8
  Bilaterus; ids = the original's kinds, `alien-sylvester.md` table), `alienEffect = 35` (glow),
  countdown back to 3000.
- Combat start: `new_alien(nb, ax, anchor.y − 180, type)` with `ax = anchor.x − 39`
  (`anchor.x + 1` for kind 8). The **anchor** is the attractor's spot per backdrop
  (`AA_ANCHORS`, key = backdrop + 1: 1 (267, 320), 2 (255, 310), 3 (260, 310), 4 (270, 345),
  5 (292, 320), 6 (210, 352); default 1; + wx). Alert "ALIEN SIGNATURE TYPE-%s DETECTED" (roman
  II..VIII) at (318, 463) in red `JungleFever12outline` while fighting; centre text "An alien is
  attacking! Click it to send it away." at (180, 240).
- Fight: the Adventure alien AI and laser at **weapon 2**, with Adventure health
  (`ALIEN_STATS`: 60/130/100/150/220/260 × `hp_scale`). Aliens can't eat fish in virtual mode
  (`NT 4763`); Gus still eats pellets. The fight ends when aliens, dead aliens, missiles and coins
  are all gone (`VV _combat_check` 1233–1236; so the 5-shell death diamond must be clicked or the
  "fight" lingers). `activeAlien` is persisted, so leaving mid-fight restarts it on return.
- `docs/re` (prefer it): VT alien health is `grand() % 100 + 150` (kinds 1/5/6/7), `% 50 + 70` for
  Gus (`alien-kind4.md`, `-kind5.md`, `-kind6.md`, `-kind7.md`, `alien-sylvester.md` §2), with
  `+0x1a8 = 144`; kinds 5/6 **fall** to the floor at y 280 (`vy += 0.4·div` while y < 280) instead
  of spawning there; the Destructor picks no missile targets in VT and its fire interval is
  `rand(50) + 150 + 360`; Gus loses **8 HP** per pellet whatever the level, 30/20/25 for VT foods
  3/4/5; the wave block is skipped in VT unless `board+0x4fe`. The remaster ports none of these.
- **Kind 8 can't spawn**: `ALIEN_STATS` has no key 8 (`NT 4579`) and the Bilaterus is normally
  built by `create_bilaterus`, so `new_alien(…, 8)` fails. Treat as unfinished (§8).

### 3.8 Feature effect: primal scream (`VV _nb_scream` 1190–1207)

While an alien exists, a record with `f104` whose twin's `c108 == 0` and whose centre is within
100 px of an alien's centre: `SOUND_PRIMALSCREAM` (`bigchomp`), twin `c108 = 150`, `c10c = 80`,
`cf8 = 100` (mouth-open/eat animation). Only `f104` and `f0` have any effect in the remaster.

### 3.9 Species in the Virtual Tank

| Key | Class id | Name (`VM 41–44`) | Original object (`docs/re`) | Twin spawner | Remaster VT behaviour |
|---|---|---|---|---|---|
| `guppy` | 0 | Guppy | `Fish` (`fish-guppy.md`) | `spawn_bought_guppy` (`NT 5911`) | Adventure swim; eats click pellets; grows 0→2 by meals (§2.3) |
| `oscar` | 5 | Carnivore | `Sexy::Oscar` (`carnivore.md`) | `spawn_bought_oscar` (`NT 3345`) | eats feeder guppies only |
| `penta` | 8 | Starcatcher | `Sexy::Penta` (`starcatcher.md`) | `spawn_bought_penta` (`NT 1893`) | Adventure star-chasing AI has no stars (deleted coins); fed by "star" food (option 1); pays 5 every 3rd meal |
| `grubber` | 9 | Grubber | `Sexy::Grubber` = Guppycruncher (`guppycruncher.md`) | `spawn_bought_grubber` (`NT 2063`) | drops larvae (7); option 0 but **can't be credited** (its kill emits `eaten`, not `eat`); **its twin hunts and deletes stage-0 guppy twins** (`NT 2093–2167`, no VT filter) |
| `gekko` | 7 | Gekko | `Sexy::Gekko` = Beetlemuncher (`beetlemuncher.md`) | `spawn_bought_gekko` (`NT 2247`) | fed by "beetle" food (option 2) |
| `breeder` | 10 | Breeder | `Sexy::Breeder` (`tank4.md` §2) | `spawn_bought_breeder` (`NT 2401`) | eats pellets; **babies are deleted** next tick by `_nb_ensure` (`VV 1115–1117`); drops nothing |
| `ultra` | 6 | Ultravore | `Sexy::Ultra` (`tank4.md` §3) | `spawn_bought_ultra` (`NT 2444`) | fed by option 3; **its twin hunts and deletes carnivore twins** (`NT 2475–2570`, no VT filter) |
| `bifish` | 36 | Bi-Fish | not in `docs/re`; no image in `resources.xml` | falls back to a guppy twin | **placeholder**: purple-tinted `smallswim` row 3; option 0 (never credited) |
| `ballfish` | 35 | Ball Fish | same | guppy twin | placeholder; option 7 |
| `sylvester_fish` | 34 | Sylvester Fish | same | guppy twin | placeholder; option 4 |

**Virtual-only species: Bi-Fish (36), Ball Fish (35), Sylvester Fish (34).** The remaster has only
their store weights, prices, shell values and shopkeeper lines (`ST 72–77`): Sylvester Fish "Don't
worry. This "fish" has been domesticated."; Ball Fish "Some people think this fish looks like a
ball."; Bi-Fish "This "fish" may look dead, but he is actually quite lively!". No art, no AI. Class
ids 34–36 sit next to the original's type numbering (`0x22–0x24`), so they likely exist in the
binary; spec them from the binary before porting (§7 phase 6).

A twin removed by another twin (grubber/ultra kills, above) leaves its record frozen in place
(the record still maps to the deleted dict). The port must make VT fish uneatable by fish as well.

## 4. The store (`VS build` 304–362, called via `VM store_layout` 197–203)

Note: `VM daily_offers` (160–191) and `VM _weighted_native` (208–218) are **dead code** from an
earlier design (FNV-hashed date, Godot RNG); the screen uses `VS`.

### 4.1 Seed and RNG

`r = NativeRand((storeSeed + day) & 0x7FFFFFFF)` — MT19937 with PopCap's 31-bit output,
bit-identical to `sexy_core::rand::MtRand` (`tank4.md` §0); `r.next() % n` = `next_range(n)`.
The stock is rebuilt every time the store opens, so it is stable for a day and changes at local
midnight. `docs/re/framework/rng.md`: the original's `StoreScreen::mRand` is seeded from a profile
int64 (`+0x748`), a counter, an argument and game state, "so the shop inventory is reproducible
from save state" — same idea, different formula (§8).

### 4.2 Layout (8 slots)

| Slot | Index | Content |
|---|---|---|
| left 0 | 0 | plain Guppy (`_new_fish(GUPPY)`, 0 draws) |
| left 1 | 1 | plain Carnivore |
| left 2 | 2 | **primary**: first missing upgrade in order Bubbulator (20000), Alien Attractor (50000), Food Upgrade (20000); when all owned: Cookie (special 2) if not owned, else `make_fish(r, 0, −1, 9)` and on `r & 1 == 0` `add_features(…, forced=false)` |
| top 0 | 3 | colour-variant Guppy (`_variant`: 2 draws) |
| top 1 | 4 | colour-variant Carnivore (2 draws) |
| top 2 | 5 | **first** = `make_fish(r, 0, −1, 9)` |
| top 3 | 6 | **second**: `sel = schedule(day % 100)`; if `sel == 8` and some of specials {0, 1, 3, 4} unowned → `special_fish(cand[r % n])`; else `make_fish(r, 1, first.cls, sel)` then `add_features(r, f, day, forced=true)` |
| right | 7 | **backdrop**: candidates = ids 0..5 not owned, id 5 only if `r % 5 == 0` (the draw happens only when 5 is unowned); pick `cands[day % n]` at 15000; if none: `make_fish(r, 1, −1, 9)` + 50% features |

Draw order in `build`: top-0 variant, top-1 variant, first, second, primary, backdrop.

### 4.3 Fish generation (`VS 61–128`)

```
schedule(i):                         # i = day % 100
  i % 10 == 0 → 8 if (i/10) odd else 7
  i even      → 5
  i%10 in {1,5} → 3;  i%10 == 3 → 1
  i % 20: 7 → 2, 9 → 0, 17 → 6, 19 → 4;  else 5

_variant(f): rare = r%30 == 0; seed = r%1000; variant = true          # 2 draws

make_fish(r, mode, excl, cap):
  if mode != 0 and r%100 < 76:                                         # basic fish
      cls = GUPPY if r&1 == 0 else OSCAR
      if r%100 < 76: _variant(f)
      return f                                                         # excl/cap not checked
  repeat 100: roll = r%100; walk WEIGHTS cumulative
      [26 Starcatcher, 25 Grubber, 25 Gekko, 10 Breeder, 5 Ultravore, 3 Bi-Fish, 3 Ball Fish, 3 Sylvester]
      if cls == excl or not eligible(cap, cls): continue
      if cls == BIFISH: r.next()                                       # 1 extra draw
      return new fish
  return make_fish(r, mode, −1, 9)

eligible(cap, cls): 1 → not Ball/Starcatcher; 4 → not Starcatcher/Grubber/Ball;
                    5 → not Ball; 6 → not Starcatcher/Grubber; else any
```

Family weights sum to 100 (`VS WEIGHTS` 30 = `VM FAMILIES` 30–39).

### 4.4 Features ("traits")

Flags carry the original's object offsets as names. Meanings come from the shopkeeper lines
(`ST BY_CATEGORY` 10–20); behaviour in parentheses is what the remaster implements:

| Flag | Category | Shop line | Guess at meaning | Remaster effect |
|---|---|---|---|---|
| `fc` | 0 | "You've never seen a fish like this!" | unusual look | none (not even saved) |
| `f104` | 1 | "This fish is a voracious eater." | `+0x104` (also the slurp-sound byte, `starcatcher.md`) | primal scream near aliens (§3.8) |
| `ff6` | 2 | "This fish goes from 0 to 60 in 1.3 seconds!" | fast swimmer | none (not saved) |
| `f110` | 3 | "This fish is a musical genius!" | sings (`fishsongs/`, 72 songs, `docs/re/assets/overview.md`) | none |
| `ff5` | 4 | "This fish is "forwardly challenged" but it's great otherwise!" | swims backwards | none (not saved) |
| `f0` ∈ {3,4,5} | 5 | "This fish has developed a taste for exotic food!" | eats VT food 3/4/5 | feed option 6/7/5 |
| `f0` ∈ {1000,1005,1006} | 6 | "This fish has a very special diet." | unknown | feed option 0/3/4 |
| ≥ 2 of the above | 7 | "This fish is extremely rare. …" | | |
| named special | 8 | same as 7 | | |

```
add_features(r, f, day, forced):            # VS 224–241, up to 100 tries
  e = forced ? schedule(day % 100) : EFFECT_WEIGHTS roll
      EFFECT_WEIGHTS = [48→5, 20→1, 10→3, 5→2, 5→0, 5→6, 5→4, 2→7]  (r%100, cumulative)
  0 fc | 1 f104 | 2 ff6 | 3 f110 | 4 ff5 | 5 f0=[3,4,5][r%3] | 6 _loc_1000 | 7,8 _combo
  if _valid(f): return;  reset all;  after 50 tries forced = false
_loc_1000: f0 = [1000,1005,1006][r%3], retried so that Ultravore ≠ 1005 and
           Carnivore/Grubber/Bi-Fish ≠ 1000; Sylvester Fish forced to 1000     (VS 147–161)
_combo: r%7 picks a pair/triple (fc+f104, fc+f110, f104+f110, ff5+ff6, f104+ff6, fc+f104+f110)
        or (6) one random flag plus (r&1 ? _loc_345 : _loc_1000)                (VS 185–220)
_valid: f104 needs eligible(1); ff5 needs eligible(4); f0 3/4/5 needs eligible(5);
        f0 1000s needs eligible(6)                                              (VS 164–176)
```

Named specials (`VS SPECIAL` 36–42, `special_fish` 45–58; each can be owned once, tracked by `sid`):

| sid | Name | Class | Fields |
|---|---|---|---|
| 0 | Rocky | Guppy | f104, f0 1006, variant, colours [0x2288FF, 0xFFFFFF] |
| 1 | Ludwig | Carnivore | f110, variant, colours [0x000000, 0x8DF5BE, 0x009FFA] (`VS 38`: 9303486) |
| 2 | Cookie | Gekko | f0 6 ("Cookie will feed your more exotic fish." — no such behaviour; f0 6 isn't a diet key) |
| 3 | Johnny V. | Carnivore | f0 3, variant, random seed `r % 1000` |
| 4 | Kilgore | Ultravore | f104, f110 |

### 4.5 Prices (`VS price` 278–293, `BASE_PRICE` 28)

| Category | Price |
|---|---|
| 9 (no feature) | base: Guppy 25 (variant 500, rare variant 2500); Carnivore 100 (variant 1000, rare 5000); Ultravore 10000; Gekko 3500; Starcatcher 2500; Grubber 2500; Breeder 5000; Sylvester 15000; Ball Fish 20000; Bi-Fish 10000; then `max(10, base/5·5)` |
| 0, 3, 6 | 30000 |
| 1, 2, 4, 5 | 25000 |
| 7 | 40000 |
| 8 (named) | 50000 |

Upgrades: Bubbulator 20000, Alien Attractor 50000, Food Upgrade 20000 (`VM UPGRADES` 25–29).
Backdrop **15000**, resale **10000** (`VM 10–11`).

### 4.6 Buying, selling, sold slots

- Click a slot (`VV _buy` 353–365): shells < price → `SOUND_BUZZER`, dialog "Not Enough Shells":
  "Sorry, but you need more Shells to purchase %s.\n\nKeep playing to earn more!" with "this fish",
  "this backdrop", "the Bubbulator", "the Alien Attractor", "this upgrade" (`ST 82–100`).
- Fish: tank at capacity → buzzer, "Fishtank is Full": "You'll need to free up some room in your
  tank before you can buy another fish." + (no Bubbulator) " You can either buy a bubbulator or
  sell a fish back to us." (`ST 119–122`). Else "Name Your Fish" dialog (400×225): "Please choose a
  name for your fish.", a 32-char line edit, "Note: All fish come with a one day\nmoney back
  guarantee.", OK/Cancel (`VV 419–446`). OK buys; a non-blank name replaces the default.
- Upgrade/backdrop: "Confirm Purchase" with `ST confirm` (102–116) ("Would you like to\nbuy The
  Bubbulator?", "… the Alien Attractor?", "… upgrade your fish food?", "… buy this backdrop?"),
  Buy/Cancel.
- `VM buy` (344–367): re-checks shells, ownership, capacity; upgrade sets its flag (+ setting);
  backdrop is added, sorted, and **selected**; fish appended (§2.2). Shells −= price. View:
  mark the slot sold for today (`soldDay = day`, `soldSlots += index`, `VV 394–401`),
  `SOUND_BUY`, save, "Thanks for shopping at\nthe Fish Emporium!" for 108 ticks (`ST 6–7`).
- Sold slots show "SOLD" and can't be clicked until the day changes (`VV _sold` 390–391).
- **Sell fish** (fish screen): refund `max(1, purchasePrice)` at any time (the "one day"
  guarantee isn't enforced), `SOUND_BUY` (`VM sell` 370–372, `VV 528–541`). Breeder note: "Note
  that selling the mama fish will not sell her baby fish."
- **Sell backdrop** (setup screen): only ids < 6, owned, and if ≥ 2 owned; +10000; if it was
  selected, select the first owned (`VM 375–382`).
- Capacity: 10 fish, 20 with the Bubbulator (`VM 7–8`).

### 4.7 Shopkeeper speech (`ST item` 24–40, `fish` 44–78, `VV _draw_speech` 1439–1463)

Shown after hovering a slot for 15 ticks (or the thanks text): `IMAGE_SPEECHBUBBLE` at (390, 220),
lines in `ContinuumBold12` black centred on x 493, first line y 235 (250 if one line; +10 if < 3
lines; −5 if > 3), step = font height + 1. Texts: sold-out "Sorry, this is sold out.\nCheck back
tomorrow!"; backdrop "Keep your fish happy\nwith this beautiful\nnew backdrop!"; Bubbulator "Want to
keep more fish\nin your tank?  Buy\nThe Bubbulator!"; Alien Attractor "Need more
excitement\nin your tank?  Buy\nthe alien attractor!\nTrust me.  It's safe!"; Food Upgrade "Your fish
will\ngrow faster with\nthis food upgrade!"; named "This is %s." (Cookie has its own line);
categories 0–8 (§4.4); per class otherwise — Guppy "These adorable little\nfish are a mainstay\nof
any aquarium!" / variant "Choose from a dazzling\narray of colors.  C'mon!\nyou know you want one!" /
rare "This one's pretty\ncool, isn't it?"; Carnivore "Specially trained not\nto eat
store-bought\nguppies.  I promise!" (rare variant: "pretty cool"); Ultravore "Many regard this\nto
be the\nSUV of fish!"; Starcatcher "Isn't this little guy\njust the cutest?\nAnswer: Yes."; Grubber
"It won't eat\nyour guppies, but\nwatch your fingers!"; Breeder "Take care of this fish,\nand she'll
give you a\nbaby fish at\nno extra charge!"; fallback "All of our fish come\nwith a free plastic
bag!\nTake one home today!". These read like the original's strings; check them against the exe.

### 4.8 Backdrops (`VM BACKDROP_NAMES` 45, `GD VT_BACKDROPS` 38)

| Id | Name | Remaster file | Original resource | Notes |
|---|---|---|---|---|
| 0 | Aquarium 1 | `aquarium1` | `IMAGE_AQUARIUM1` | owned at start |
| 1 | Aquarium 2 | `aquarium2` | `IMAGE_AQUARIUM2` | |
| 2 | Aquarium 3 | `aquarium_castle` | `IMAGE_AQUARIUM3` (castle) | |
| 3 | Aquarium 4 | `aquarium3` | `IMAGE_AQUARIUM4` (pagoda) | |
| 4 | Aquarium 5 | `aquarium4` | `IMAGE_AQUARIUM5` (treasure) | |
| 5 | Aquarium 6 | `aquarium6` | `IMAGE_AQUARIUM6` (boss tank) | rare: offered only on `r % 5 == 0` |
| 6 | Tank 5 | `aquarium5` | none (remaster tank-6 art) | remaster-only: granted when "6-1" is done, unsellable |

(Matched by eye; the remaster's file names are shuffled relative to the original's ids, as
`README.md`'s pack builder already handles.) Store thumbnails: `IMAGE_STOREBACKDROPS`
(`storeaquariums`, 6 cols, 121×71 each), drawn 132×82 at (484, 335) from region `id·121`
(`VV 1386`), in the same id order. The Rust app's `backdrop_images` (tank → AQUARIUM id) is reusable
with a VT id → `IMAGE_AQUARIUMn+1` map and the matching `TANKMASK`.

## 5. Drawing, UI, sounds, music

Coordinates are the 640×480 frame (the remaster adds `wx`/`_rx()` offsets on wide screens; drop
them, the Rust `--wide` path keeps the play area at 640).

### 5.1 Tank screen (`VV _draw_tank` 1256–1292), back to front

1. Backdrop (§4.8).
2. Decor (`_draw_decor` 1031–1040): with the attractor, `aa_bottom` at anchor − (14, 13),
   `aa_top1` at anchor + (12, −24), and while `alienEffect > 0` `aa_glow` at anchor − (24, 58),
   alpha `alienEffect/35`. Bubbulator (§3.6).
3. Fish records not hidden (§5.3); then feeder guppies (`smallswim` row 0, cel = twin cel, 80 px,
   centred at twin + (40, 40), mirrored by turn/face); then twin-board pellets (`food` sheet, row =
   nutrition, cel = anim, alpha by remove countdown); then feed-bar foods (`food` row = kind, 17 px —
   rows ≥ 5 don't exist, unfinished); drops (`shells` sheet, cel `(ms/60) % 20`, row 0, 32 px at
   +16,+16); bubbles; "+N" messages (16 px, rise 30 px/s, fade 1.2 s).
4. Pets and the fight are drawn by two Adventure board views layered in (`VV 1075–1086`, 1216–1221).
5. Texts: alien/warning lines (§3.7); names when `showNames`: `name.to_upper()`, 11 px, gold
   (1, 0.85, 0.2) with a brown outline, centred at (x, y + 42).
6. Menubar (§5.2), feed bar, alert line, first-visit hint: at tick 150 with **0 shells**, "Here
   you'll be able to build your own custom fish tank!" for 185 ticks, `ContinuumBold14` (180, 250,
   90) on outline (0, 75, 0), centred x 318, y 447 (`VV 782–785`, 877–885).

### 5.2 Menubar and feed bar (`VV 945–1006`)

- Bar: `virtualbar` 640×75 at (0, 0): a remaster image (copper bar with "Virtual Tank" plaque, six
  bays, "Menu" and shells boxes). Not in `resources.xml`; `docs/re/sim/shop-bar.md` says mode 5
  "can use an alternate bar image" and colours the money text (250, 155, 150) with a profile value
  (shells). Port: `IMAGE_MENUBAR` + that colour until the original's VT bar is identified.
- Six bays centred at `BAY_X = [99.7, 173.6, 246.9, 320.4, 393.9, 467.1]`, icons from
  `virtualicons` (282×40 sheet; rects STORE (98,0,45,40), FISH (146,0,47,40), PETS (195,0,45,40),
  FEED (44,0,53,40), TANK (243,0,39,40), BACK (0,0,42,40)) centred at y 24; labels "STORE",
  "FISH", "PETS", "FEED", "TANK", "BACK" in `Pix118Bold` scaled to ≤ 46 px, (0.72, 1, 0.75), at
  y 52. Hit rects `(BAY_X − 29, 3, 58, 60)`. No original ids for these icons (remaster art).
- Shells: `"%d"` in `JungleFever10outline`, white, left-aligned at (554, 50).
- Feed bar (when toggled): `screentitle` 3-slice strip at (0, 68, 640, 46); "Select Food" in
  `JungleFever12outline` (1, 0.78, 0) centred at (66, 91); n option discs (`petbtnu` 48×48)
  centred at `(300 − 28n + 26 + 56i, 90)` with icons per §3.2; hit `(300 − 28n + 56i, 69, 52,
  40)`; "Close" button (536, 77, 94, 28).

### 5.3 Fish sprites (`VV _fish_sheet` 1296–1312, `_draw_variant` 1317–1332, `_draw_fish` 1335–1346)

| Key | Sheet (original id) | Row | Size |
|---|---|---|---|
| guppy | `IMAGE_SMALLSWIM`, `IMAGE_HUNGRYSWIM` when the twin's hunger < 500 | `[0,1,2,3,3][stage]` | 80 |
| oscar | `IMAGE_SMALLSWIM` | 4 | 80 |
| penta | `IMAGE_STARCATCHER` | 0 | 80 |
| grubber | `IMAGE_GRUBBER` | 0 | 80 |
| gekko | `IMAGE_GEKKO` | 0 | 80 |
| breeder | `IMAGE_BREEDER` / `IMAGE_HUNGRYBREEDER` | 0 | 80 |
| ultra | `IMAGE_ULTRA` | 0 | 160 |
| bifish/ballfish/sylvester_fish | `IMAGE_SMALLSWIM` row 3 tinted (0.8, 0.7, 1) | placeholder | 80 |

Cel = twin cel; mirrored when `vx > 0`. Guppy/carnivore show `IMAGE_SMALLEAT` while the twin eats
(`eat > 0` or `c108 > 100`). Colour variants (`trait`): guppy = `IMAGE_SIMSWIM1` row `min(stage,2)`
plus additive `IMAGE_SIMSWIM2` tinted colour B and `IMAGE_SIMSWIM3` tinted colour A; carnivore =
`IMAGE_SIMCARNIVORE` row 3 plus additive rows 0, 1, 2 tinted A, B, C. Colours: the offer's
`colors` (0xRRGGBB) or `fish_palettes.json[kind][layer][seed % n]` (guppy 30 entries per layer,
carnivore 12). `docs/re/objects/carnivore.md` agrees on 4 colourised `IMAGE_SIMCARNIVORE` layers and
a VT colour draw `grand() % 12 + 30` (12 colours). Variants never show hungry/eating art in the
remaster (the original selects rows by turn/eat state: `IMAGE_SIMTURN*`, `IMAGE_SIMEAT*` exist).
`docs/re` also has VT-only `IMAGE_ZZZ` sleepy pets (`pet-clyde.md`, `pet-nimbus.md`), unused here.

### 5.4 Store screen (`VV _draw_store` 1365–1413)

1. `storebg` (behind the windows), then hover highlights: `storehilight_left` at
   `PLATE_LEFT = [(7,7), (7,144), (7,284)]`, `storehilight_top` at `PLATE_TOP = [(187,35.5),
   (296,35.5), (408,35.5), (520,35.5)]`, `storehilight_right` at (486, 332).
2. Item art: left at `LEFT_ITEMS = [(62,65), (62,197), (62,345)]`, top at `(TOP_X[i], 93)` with
   `TOP_X = [241, 347, 463, 567]`, backdrop thumbnail (§4.8) or a fish at (547, 372). Fish icons are
   cel 2 of the species sheet (variant layers at stage 1), ≤ 90 px; upgrades `aa_store` /
   `bubbulator_store` centred (Food Upgrade reuses `bubbulator_store`).
3. `storescreen` overlay at (0, 0) (= `IMAGE_STORESCREEN`, `store.jpg` + alpha; the remaster split
   it into `storebg` + `storescreen`).
4. Prices: `IMAGE_STORESHELL` 16 px at price pos + (−26, −5) and the number in
   `JungleFever12outline` (0.7, 1, 0.4) left-aligned at + (−12, −5); positions left `(68,
   LEFT_PRICE_Y = [127, 264, 403])`, top `(TOP_X, 155)`, right (547, 433); "SOLD" in
   `JungleFever10outline` white instead when sold. Shell total `JungleFever12outline` (1, 0.95, 0.8)
   at (290, 449). "Back" button (10, 443, 100, 28). Speech bubble (§4.7).
5. Hit rects: left `(LEFT_ITEMS − 40, 80×100)`, top `(TOP_X − 50, 61, 100, 120)`, right
   (500, 338, 110, 110) (`VV 1417–1424`).

Original ids: `IMAGE_STORESCREEN`, `IMAGE_STORELEFTHILIGHT`, `IMAGE_STORETOPHILIGHT`,
`IMAGE_STORERIGHTHILIGHT`, `IMAGE_STORELEFTBUTTON/TOPBUTTON/RIGHTBUTTON` (not used by the
remaster; probably the plate buttons), `IMAGE_STOREBACKDROPS`, `IMAGE_STORESHELL`,
`IMAGE_SPEECHBUBBLE`, `IMAGE_BUBBULATOR_STORE`, `IMAGE_AA_STORE`.

### 5.5 Fish setup ("Fish Setup", `VV 505–562`, 1706–1740)

Copper frame (`_draw_copper` 1575–1587: blue fill, `IMAGE_SCREENBACK` 9-slice, `IMAGE_SCREENTITLE`
3-slice at (22, 0, 596, 40), title in `JungleFever15outline` (1, 0.78, 0) at (318, 16)). 20 slots:
`SLOT_X = [68, 163, 469, 564]`, `SLOT_Y = [81, 164, 247, 331, 414]`, slot i at column
`i%2 + (i ≥ 10 ? 2 : 0)`, row `(i%10)/2`; `IMAGE_PETBUTTONRING` + `IMAGE_PETBUTTON` (state 0 empty,
1 filled, 2 selected) + `IMAGE_PETBUTTONREFLECT`, fish at cel 2, ≤ 72 px, alpha 0.4 if hidden;
hit 86×86. Info card `IMAGE_FISHBOX` 9-slice (224, 51, 192, 334): name (320, 72)
`JungleFever15outline` (1, 0.88, 0.1); sprite (320, 125) ≤ 56 px; then from y 174, step 38:
"Purchase Date" (`"Mon DD YYYY"`, `VM purchase_date` 262–265), "Hometown", "Mental State" (§2.3),
then "Additional Notes" (wrapped "Likes …", 160 px, 12-px lines). Empty: "No fish yet." / "Visit the
Store." Buttons: Hide/Show (226, 390, 64, 28), Rename (290, 390, 72, 28; line edit at (232, 133,
180, 28)), Sell (362, 390, 54, 28) → "Sell Fish?" Yes/No, "Hide All" (502, 6, 100, 28; hides all if
any visible, else shows all), "Return to Tank" (226, 431, 190, 28).

### 5.6 Pets ("Add/Remove Pets", `VV 567–601`, 1590–1632) and Tank Setup (`VV 605–648`, 1642–1703)

- Pets: every earned pet (`PR earned_pets` 179–192) in `PET_ORDER` slots (`_pet_slot_of`); click
  toggles display; limit **3**, or **7** after buying the bonus-store item "7 Pet Virtual Tank
  Limit" (45000, `PR BONUS_STORE` 195–202, `prog.store ≥ 6`). Card (222, 52, 193, 192) with the
  hovered (or first displayed) pet's `scl_` animation, name and description; else "Choose N more
  pet(s)" / "to display in your tank" or "Your tank is full of pets.". "Return to Tank" (226, 246,
  190, 30). Displayed pets run the **Adventure** pet AI on the twin board (their coins are deleted;
  Iris gems skipped in VT, `tank6_pets.gd` 346). `docs/re` has many VT pet branches (prefer them):
  Meryl interval 4320; Vert, Shrapnel, Nostradamus intervals `Sexy::Rand() % 200 + 1080`; Brinkley
  digest 108; Zorf's Brinkley rhythm 4; Amp no +200; Gash hunger clock 0; Walter never tires; Presto
  recharge 0; Clyde/Nimbus/Rufus "sleepy" flag (`ZZZ`, `Sexy::Rand() % 60`); Rhubarb motionless;
  Stinky `+0x24 = id + 1000`. Original pet-screen cap is 4 outside VT (`pet-screen.md`); the
  bonus screen's 6th offer is the VT pet limit (`bonus-screen.md`).
- Tank Setup: copper "Tank Setup"; help line at the top (y 68, `JungleFever10outline` (1, 1,
  0.667)) by hover (`SETUP_HELP` 1642–1648, `_setup_help` 1652–1662); creases at y 104/402 and x 310;
  "Current Backdrop" (168, 129); preview frame (66, 141, 202, 128), image (76, 150, 184, 110);
  Prev (72, 275, 64, 28) / Sell (136, 275, 66, 28) / Next (202, 275, 64, 28); "Screensaver..."
  (78, 322, 180, 28) and "The Screensaver is enabled/disabled" (168, 368); checkboxes
  (`IMAGE_CHECKED`/`IMAGE_UNCHECKED` at (352, y)) "Show Fish Names", "Show Bubbulator", "Enable
  Alien Attractor", "Allow Fish To Drop Shells", "Always Show When Fish Are Hungry" at
  `CHECK_Y = [159, 204, 249, 294, 344]`, labels at x 383 (split in two lines if > 26 chars), greyed
  and unclickable when the upgrade isn't owned; hit (335, y − 18, 280, 36). "Return to Tank"
  (224, 420, 180, 30).

Buttons (`_draw_buttons` 1500–1554): `IMAGE_FISHBOXBUTTON` 9-slice frame behind wide buttons and
segmented groups; `IMAGE_MAINBUTTON` (3 cols: normal/hover) 9-slice for single buttons;
`IMAGE_LEFTBUTTON`/`IMAGE_RIGHTBUTTON` (center = a 16-px slice of `leftbutton`) for segmented
groups; labels `JungleFever10outline` (1, 0.96, 0.5).

### 5.7 Welcome dialog (`VV 450–480`)

"WELCOME TO VIRTUAL TANK!" (530×380): "Customize your very own virtual aquarium!" and three tips
with icons (STORE bay icon, `IMAGE_HELPSHELL`, TANK bay icon): "Buy all sorts of fish in the
Store. Virtual fish never die, but try to take good care of them." / "Use shells to buy fish -- you
can earn shells in every game mode!" / "Make Virtual Tank your screensaver! Click on the Tank button
to set it up." The original has `IMAGE_WELCOMETO`, `IMAGE_WELCOMEBACK`, `IMAGE_HELPSCREENSAVER`
(unused by the remaster) — probably its own VT welcome art.

### 5.8 Sounds and music

| Event | Remaster name | Original |
|---|---|---|
| drop pellet / feeder / feed-bar food | `drop` | `SOUND_DROPFOOD` |
| twin ate a pellet / ate prey | `slurp` / `eat` | `SOUND_SLURP` / `SOUND_CHOMP` (original: slurp variants `r % 5`, `starcatcher.md`) |
| collect diamond | `diamond` | `SOUND_DIAMOND` |
| pick up a shell drop | — (silent) | ? |
| purchase / sell | `buy` | `SOUND_BUY` |
| can't afford / tank full | `buzz` | `SOUND_BUZZER` |
| f104 scream | `primalscream` | `SOUND_PRIMALSCREAM` (`bigchomp`) |
| alien fight | Adventure alien sounds via the combat view | |

Music: `Audio.play_music("vtank")` = Insaniq2 **order 49** then chained to **order 50** looping
(`audio_manager.gd` 66, 73); the menu restarts its own song on return. In the original's remap
table (`docs/re/assets/music.md`) `(4, 49)`/`(4, 50)` are the results of `(2, 54)`/`(2, 5)`, the
hatch/bonus song family. **`docs/re` disagrees**: `PlayTankMusic` stops all music in mode 5.
Prefer silence (`MusicState::stop_all`) by default; offer the remaster's song behind
`--music remaster` like `music-fixes.md` does.

### 5.9 Port status: pets screen, Tank Setup, naming fish

Built from the remaster's code (`static` against `VV`; nothing here is traced against Deluxe).
Reference tests: T2541, T3551–T3564, T3571, T3592–T3594, T3602–T3616, T3619–T3629.

- **Naming a fish when buying it** (`VV _buy`, `_name_new_fish`, `static`): a fish slot that passes
  the shells and capacity checks opens "Name Your Fish" (`VtDialog::NameFish`) instead of "Confirm
  Purchase"; upgrades and backdrops still confirm. OK (or Enter) buys; a typed name that is not
  blank after trimming replaces the default name; Cancel buys nothing. Default names are the
  remaster's `FISH_NAMES`, so a Guppycruncher is "Grubber" and a Beetlemuncher "Gekko" (T3556).
- **Rename** (`VV _begin_rename`, `static`): the fish screen's Rename button (290, 390, 72, 28) opens
  an edit on the current name at (232, 133, 180, 28). Enter keeps a non-blank trimmed name; any other
  fish-screen input closes the edit unchanged (the remaster rebuilds its UI); Escape cancels.
- **Text entry**: the app turns key presses into `VtInput::Char` / `Backspace` / `Enter` (Escape is
  the dialog's Cancel), applied at the start of the next tick like clicks, so a replay of the input
  list is deterministic. Control characters are ignored; at most 32 characters (`LineEdit.max_length`).
- **Pets screen** (`VV _build_pets`, `_draw_pets`, `VM toggle_pet`, `static`): bubbles for pet ids
  0–23 (`_pet_slot_of`: ids 0–19 in the fish screen's four columns, five each; 20–23 in two pairs
  under the card); only pets the profile owns are clickable; a click takes the pet out of the tank
  or puts it in while fewer than the limit are shown (3; 7 once the profile has made 6 bonus-store
  purchases, `PR _pet_limit`). The card shows the hovered owned pet, else the first displayed one,
  else "Choose N more pet(s) / to display in your tank", else "Your tank is full of pets.". Return
  to Tank puts the displayed pets on the board (`Board::vt_set_pets`, `AddPet` draws). The tank-6
  pets (24+) are remaster-only and not offered.
- **Pets in the tank** (`guess` for the details): pets run their Adventure update with no coins to
  collect, no aliens and no owned fish as prey; whatever they make that pays in Adventure is dropped
  (the remaster deletes every twin-board coin). Zorf's food falls as a pellet (within the 6-pellet
  limit), Brinkley eats pellets, Prego's babies become feeder guppies. The original's VT pet
  branches (§5.6 list) are not applied, and pets 20–23 have no Rust body yet (`board.rs` TODO).
- **Tank Setup** (`VV _build_setup`, `_draw_setup`, `_setup_help`, `static`): five checkboxes at
  `CHECK_Y`, hit (335, y − 18, 280, 36); Show Bubbulator / Enable Alien Attractor are greyed and
  ignore clicks until bought; "Screensaver..." toggles `settings.screensaver` only (the screensaver
  itself is out of scope); Prev/Next cycle the owned backdrops with wrap-around; Sell sells the shown
  backdrop (+10000, falls back to the first owned; refused for the last one) and plays BUY even when
  refused, with no confirmation; Return to Tank. The help line follows the pointer (`SetupHelp`):
  checkbox, Screensaver, Sell, Prev/Next, else the welcome line.
- **Help texts are not in the repo**: the app finds them in the install's `Insaniquarium.exe` by an
  FNV-1a hash of each string (`crates/insaniquarium-app/src/vt_text.rs`); without the exe the line is
  empty.
- **Deluxe differences** (from the exe's strings only, `static`; the remaster's behaviour is
  implemented): Deluxe asks "Are you sure that you want to sell this backdrop?" with the refund value
  and refuses the only backdrop with a "Not Allowed" dialog; clicking a greyed checkbox shows an
  "Unavailable" dialog ("You must buy the bubbulator/alien attractor in order to use this option.");
  "Hide All" has a "Show All" label; the fish card has "Resale Value"/"Full Refund" lines; the setup
  screen has a "User: %s" line. None of these are ported.

### 5.10 Port status: model tables, drop positions, purchase flow, RNG

`remaster` (read from `VM`/`VV`/`VS`, checked by the remaster's tests named; nothing here is traced
against Deluxe, and no Deluxe trace or replay test covers the Virtual Tank, so these follow the
remaster without a `Rules` gate):

- **Food options** (`VM food_option`, T2473, T2474, T2476): `Species::food_option` follows
  `CLASS_OPTION` (Bi-Fish 0, Sylvester Fish 4, Ball Fish 7) and `VtFish::food_option` lets a special
  diet (`SPECIAL_DIET_OPTION`, `virtual_tank::diet_option`) override it. `VirtualTank::feed_options`
  is the remaster's list (0–7); the feed bar uses `feed_bar_options`, the same list without 4–7,
  whose foods aren't built (§3.2), so the virtual-only species still eat click pellets.
- **Drop interval** (T2491): the mood is capped at 6 but a negative mood is not raised to 0, so it
  lengthens the interval (`mini(MOOD_MAX, mood)`).
- **Shell value** (T2520): the Guppycruncher's `shell_value` is 0; its larva worth 7 comes from the
  drop step, as before.
- **Growth** (T2527): only guppies grow from meals (`VM feed`); Breeders no longer do (their births
  are deleted by the remaster's twin board anyway, §3.9).
- **Ludwig** (T2581): colour 0x8DF5BE.
- **Drop positions** (T2549–T2562): the remaster's record position is the twin's centre (`VV 1155`);
  ours is the body's top-left, so drops now offset from `VtFish::centre()` (top-left + 40, + 80 for
  the 160-px Ultravore): shells at centre + (5, 10) (Ultravore + (40, 90)), larvae at centre + (4,
  −10), the Starcatcher's 5-shell reward at centre + (5, −12). They used to sit 40 px up-left.
- **Purchase flow** (T2704, T3551–T3564, T3571, T3587): `vt_store::confirm` has no question for a
  fish (""), a fish slot opens "Name Your Fish" whose prompt is `vt_store::NAME_PROMPT` (the app shows
  it above the edit line, without Deluxe's guarantee note), and the thank-you counter is decremented
  before a tick's inputs, so it reads the full 108 ticks (3.024 s) right after a purchase.
- **Hint banner** (T3519): set at tick 150 and counted down from the next tick (`VV 782–785`'s
  `elif`), so it reads 185 on tick 150.
- **Godot RNG** (C45, T2548): `virtual_tank::GodotRng` is Godot 4's `RandomNumberGenerator`
  (PCG32: `pcg32_srandom_r(seed, PCG_DEFAULT_INC_64)`, `randi` = `pcg32_random_r`); `tick_drops`
  takes any `DropRng`. The remaster seeds its VT stream with `randomize()`, so no seed reproduces
  a remaster session. Since §5.11 the screen's `vt_rng` is one of these (with `randf`).

Not done here: the Bubbulator puffs and Alien Attractor (T2565–T2570, T3521–T3543), VT screensaver
mode (T3452, T3453).

### 5.11 Port status: feed-bar foods, the twin board's stream, small fixes (C48, C45)

`static` (read from `VV`/`VM`/`NT`), checked by the remaster tests named; the twin-board stream of
T3494 was also compared tick by tick against a trace printed from the remaster exe (`confirmed` for
that test). No Deluxe behaviour is known for any of this (the Deluxe VT foods are only a hypothesis,
§3.2), so, like §5.10, it follows the remaster without a `Rules` gate, except the one fish draw
noted below.

- **Feed-bar foods 1–7** (T3473–T3486): `VirtualScreen::foods` holds `VtFood { x, y, nutrition,
  kind }`, not board objects. `drop_special(tank, kind)` (the feed bar's `Feed(o)` calls it) puts one
  at `x = 71 + randf·475`, y 120, nutrition 1 with the Food Upgrade, no limit, DROPFOOD. Each tank
  tick, after the shell-drop counters, foods sink 0.65 px (clamped at 399); then every record with
  meals left today steers its body toward the nearest food of its option (0.55 / 0.45 along the unit
  vector) and, if that food was within 24 px, `VtFish::feed` with the food's nutrition: the food is
  removed and the Starcatcher's 5-shell reward drops at the post-move centre + (5, −12); then foods at
  the floor are gone (so a food lives 430 ticks). The port's earlier star coins, larvæ and feeder
  carnivores for options 1–3 are gone; the board's `coins`/`larvae`/`feeder_carnivores` stay empty in
  VT mode. The feed bar still offers 0–3 (`feed_bar_options`); kinds 4–7 can be dropped but nothing
  offers them. The app draws a food as `IMAGE_FOOD` column 0, row = kind (5–7 use row 4), 17 px,
  centred (`VV _draw_tank`).
- **Feeder guppies** (T3484, T3494): `NT spawn_bought_guppy`'s draws (x, y, the guppy constructor,
  splash vy 18–22 from y 30, damping timer), then moved to `x = 60 + randf·440` (unrounded).
- **Twin spawns** (T3493, T3494): a record's body is made by its species' bought spawner (x and y
  draws, constructor, splash-vy draw, damping-timer draw), then put on the record with vy 0
  (`VV _nb_ensure`). The view's lights now draw from the board's global stream, so the board stream
  starts with the spawns. `VirtualScreen::reseed_twin(tank, seed)` rebuilds the bodies on a seeded
  stream: the remaster tests do `seed(82)` and the board takes the first `randi() & 0x7fffffff`; the
  harness rig does the same and sets `vt_rng = GodotRng::new(82)` (`v._rng.seed = 82`).
- **The view stream** (`vt_rng`, `GodotRng` with `randf`): shell-drop baselines and the feed-bar x
  come from it, as in `VV`. The app seeds it from the board seed.
- **Update order** (T3494): owned guppies, carnivores, then the feeder guppies (the remaster's one
  fish list has the owned twins first, feeders after), then the other kinds as before. The World's
  `remaster` flag now follows `Board::rules`.
- **No bubble draws under remaster rules** (`fish.rs` `clamp_and_bubbles`, `// remaster: C48`): `NT
  update_fish` has no splash-bubble draws, so a fish rising out of a splash draws nothing. This is
  behind `w.remaster`, so Deluxe is unchanged; it also fixed the Adventure test T158.
- **Real cause of T3493/T3494**: not the Godot RNG of §5.10 but the twin board: its seed, the spawn
  draws above, feeders updated before carnivores, and the bubble draws. With those, the first meal
  comes on tick 115 / 255 as in the remaster.
- **Fish screen** (T3589): clicking an empty slot keeps the selection.
- **"+N" popup** (T3516): at the drop's top-left x (not + 16), drawn left-aligned on its baseline.

### 5.12 Port status: record fields, refusals, store draws and the shared layout (t_70/t_82)

`static` (read from `VM`/`VS`/`VV`/`ui/dlg.gd`), checked by the remaster tests named. Like §5.10
the Virtual Tank follows the remaster without a `Rules` gate (no Deluxe behaviour is specified);
the only Deluxe-shared code touched is `bonus::Offer::name` (the bonus store's names, moved out of
the app's `menus.rs` unchanged).

- **Record fields** (T2482, T2507, T2508, T2541, T3449): `VtFish` gains `special` (bought from a
  named special offer: category ≠ 9), `vx` (±0.35 by id parity: odd ids face left), `vy` 0.12,
  `frame`, `ticks`; `VirtualTank` gains `pet_counters` (pet id → counter: a pet put in starts at 0,
  one taken out loses its entry), `active_alien` (none) and `alien_effect` (0). All are saved. Each
  tank tick the record's `vx` (facing ±1, a turn counting as the side it turns to) and `frame` (the
  body's sprite column) follow its board body. Nothing reads `ticks` or the counters yet: the
  records' own motion (`VM step`) is the board's here (§6).
- **Refusal reasons** (T2530–T2536): `BuyError::reason` gives "Not enough shells." / "Your tank is
  full." / "Already owned.". `VirtualScreen::finish_buy` (`VV _finish_buy`): a refused purchase
  buzzes and floats the reason at (220, 300) as a `Popup` with `reason`, no dialog (T3574); the slot
  click's own checks still open "Not Enough Shells" / "Fishtank is Full". Popups now age on every
  screen (`VV _process`), and the store draws them too.
- **Store draws** (T2641–T2660, T2672): `Stock::draws` is how many numbers `vt_store::build` took
  from its generator (`VS last_draws`), counted by replaying a fresh generator to the final state.
- **Twin board** (T3488, T3496): `board.wave_countdown = 1 << 30`, `board.laser = 2`, and the
  board's `food_level` set from the Food Upgrade before each pellet (`VV _nb_ensure`, 848).
- **Shared layout** (`insaniquarium-app/src/vt_layout.rs`, Bevy-free, included by the functest
  harness like `vt_text.rs`): the hit boxes moved out of `vt_scene.rs`, plus
  - `hits(v, tank)`: the clickable spots in the remaster's build order: the 6 bays and the Menu box,
    the feed bar's foods and Close; unsold store slots and Back (a sold slot is no longer clickable;
    hovering it still gets the shopkeeper's line); the 20 fish slots and the fish buttons; earned
    pets and Return; the enabled Tank Setup checks and the 5 buttons (T3448, T3470, T3471, T3549,
    T3550, T3573, T3588, T3602, T3613–T3615). `button_at` is its topmost hit.
  - `buttons(v, tank)` (`VV _btn_art`): label and rect in creation order; the fish screen's
    Hide/Show, Rename and Sell exist only while a fish is selected (T3468, T3588, T3590).
  - `dialog_frame(d)` (`Dlg.make`, `VV _store_dialog`): Welcome 530×380 (20 px low), Not Enough
    Shells 360×240, Fishtank is Full 360×230 (one button spanning the panel less 26 px a side),
    Confirm Purchase 330×170 Buy/Cancel, Name Your Fish 400×225 at (218, 200) OK/Cancel, Sell Fish?
    340×200 Yes/No; buttons 96×33, 8 apart, centred, tops 67 px above the bottom (T3447,
    T3551–T3560, T3566–T3569). The app draws and hit-tests the VT dialogs at these rects
    (`Layer::VtDialog::frame`); other dialogs keep the board layout.
  - `SCREEN_SIZE` 640×480 (T3461–T3466, T3588, T3600) and `vt_backdrop_images` (T3649–T3654: the
    harness names the original's IMAGE_AQUARIUM1–6 by the remaster's sheet names for the same
    pictures, aquarium1, aquarium2, aquarium_castle, aquarium3, aquarium4, aquarium6).
- **Music** (T3447): read from `Game::open_virtual`'s main track (order 49, the remaster's `vtank`).
- **Left failing, no counterpart**: see §5.13.

### 5.13 Port status: the pet layer, bonus records, remaining t_70/t_82 gaps

`static` (read from `VV`, `PR`, `VM`, `VS`, `ST`), checked by the remaster tests named.

- **Hidden board and pet layer** (T3490, T3496, T3607): `VirtualScreen::twin_built` is the
  remaster's `_nb` existing. `VV _nb_ensure` makes the hidden board and its pet layer
  (`_pet_view`) lazily: on the first tank tick (`_nb_step`), on a pellet click with fish in the
  tank (`VV 847`), on a feeder drop (`_drop_special(0)`), or for a combat (which runs in a tick).
  A click in an empty tank doesn't make it. `pet_layer_visible()` = made and on the tank view;
  `VV _show_screen` / `_tick` keep `_pet_view.visible = (_screen == "tank")`, so this always
  holds. Under the remaster rules `vt_scene.rs` draws the VT pets only when the layer is
  visible, so pets wait behind the welcome dialog of an empty tank until the first tank tick.
  The functest rig's `board()` (`seed(82)` + `_nb_ensure`) is `Rig::board` → `reseed_twin`.
- **Bonus-round records** (T2749, T2752–T2754, see also players.md and
  remaster-rules-screens.md §10): `Profile::complete_bonus(tank, shells)` (`PR complete_bonus`)
  records the tank's round once, banks the shells and sets the next level to the first of the
  next tank whatever it was (finishing again changes only the shells); tank 4 → 5-1; tanks
  outside 1–4 return `None`. `finish_bonus_round` under the remaster rules calls it with the
  profile's tank (same result as before for one call). `Profile::pending_bonus()` is the
  remaster's `pending_bonus`: our profile marks a pending round by level 6, the remaster by
  keeping "t-5" and setting this field.
- **Left failing, no counterpart** (strict comparison):
  - T2505 backdrop 6 "Tank 5" (tank 6), and the unknown fish key "kraken" (T2505); unknown
    species 99 (T2637), upgrade "warp_drive" and kind "hat" (T2675, T2704). These are dictionaries
    the test makes up. The remaster's own offers come from fixed tables every day
    (`VM daily_offers`, `VS build`) and are never saved or loaded, so these values never happen
    in its game. Our offers are typed enums.
  - T2714: tank-6 (`t6_*`), Time Trial / Challenge (`tt_best`, `challenge_*`), pending hatch /
    story / final boss and the stage `done` list aren't in our profile. T2749: the same `done`
    list, and tank 4's round leads to 5-1, not "6-1". T2715 "file written", T2717 (the stored
    active-name text, the backup file, the dictionary's field count): app file I/O
    (`players_store.rs`, tested there) or the remaster's JSON layout.
  - T2799–T2801 `digest`: the MD5 of Godot's JSON text of NativeTank's board dictionary (its
    own field names). Our Board is another structure. `draws` (the resumed board's generator count
    from seed 77) is reported and matches.
  - T2805, T2812, T2825: story pages 33–39 are the remaster's tank-6 pages (`t6_story`).
  - T3490 now matches. T3565 `edit_rect`: our name dialog draws the typed name in the dialog's
    text, with no edit box. T3592–T3594 `rect`: our `RENAME_EDIT` is the remaster's requested
    180×28; Godot's LineEdit minimum height (from its theme font) makes it 31. Taking 31 would mean
    copying the observed number, so it stays at 28.
  - T3576–T3585 `hover_time`: `VV _process` adds the frame's real delta. The test calls it with
    0.3 s three times (reset, +0.3, +0.3 = 0.6). Our timer counts 28 ms ticks with the same
    0.42 s threshold, so an elapsed hover is a multiple of 0.028 s and 0.6 s can't be reached.

### 5.14 Port deviations: tank-6 pet column, swimming preview

- **Tank-6 pets on the pets screen.** The remaster puts pets 24–28 at x = 258 plus the left
  anchor's shift (`VV _pet_slot_of`); in its wide layout that shift also moves the left columns
  aside, and at 640 the card covers them. Our pets screen keeps the 640 layout, so the column is
  drawn and hit-tested in the widescreen view's left margin (`vt_layout::TANK6_PET_X`, x = −54).
  Without `--wide` those five bubbles are off screen.
- **Fish Setup preview.** The card's fish (320, 125) cycles the 10-cel swim animation, one cel
  every 2 ticks, as a fish in the tank does. The remaster draws a still cel 2; animated at the
  user's request (2026-11-15). The slot icons stay still.

`static`

## 6. Mapping to the Rust engine

| VT feature | Reuse | New |
|---|---|---|
| Menu entry | `game.rs` `MenuButton`, `step_menu`, `MenuOut`; menu art per `game-selector.md` | `MenuButton::VirtualTank`, `MenuOut::StartVirtual`; "N Shells" line |
| Screens | `game.rs` `Screen` | `Screen::Virtual(Box<VirtualScreen>)` with a sub-state `Tank / Store / Fish / Pets / Setup` (+ dialogs) |
| Persistent state | `profile.rs` `Profile::shells` (`+0x48`), `to_text`/`parse`; app `save.rs` (`profile.txt`, in progress) | `virtual_tank.rs`: `VirtualTank` (§2.2) and `VtFish`, serialised the same way |
| Days | — | `day_number(unix, tz_bias)` passed in from the app (keep the sim clock-free) |
| Mood/feeds/drops | — | pure functions from `VM` (§2.3, §3.4) on `VtFish` |
| Fish motion and eating | `fish.rs` `Fish::new`, `new_carnivore`, `new_breeder`, `new_ultravore`, `new_beetlemuncher`; `starcatcher.rs`, `guppycruncher.rs`; `Board` lists `guppies`, `carnivores`, `breeders`, `ultravores`, `beetlemunchers`, `starcatchers`, `guppycrunchers` | `Board.virtual_mode: bool` (= `app+0x87c == 5`): no starvation death, no game over (`add_random_guppy`/last-fish dialog off), no prey kills between owned fish, no shop bar/money, free food, `max_food = 6`, `wave_countdown` disabled, no Adventure coin drops (or VT intervals per `docs/re`), VT hunger thresholds for the hungry look; an `id` on board objects to map to `VtFish` |
| Feeder guppies | `Board::add_guppy_at`, carnivore prey logic | a `feeder` flag; carnivores only target feeders in VT |
| Feed-bar foods | `food.rs` `Food` | new VT food kinds (§3.2), 0.65 px/tick fall, steer-to-food from §3.3 (or the original's kinds 3/4/5 once specced) |
| Shell drops | `coin.rs` `Coin` (fall/rest), `larva.rs` `Larva` | a VT shell coin (`IMAGE_SHELLS`, 20×4 cels), value per §3.4; larva rising 1 px/tick worth 7 |
| Aliens | `alien.rs` `Alien::new/update/hit`, `bilaterus.rs`, the board's laser click | VT alien health/fall/no-missile branches from `docs/re` (§3.7); attractor countdown and spawn at the anchor |
| Pets | `pet.rs`, `Board::add_pet_at` | done: `VirtualScreen` pets view, `VirtualTank::toggle_pet`, `Board::vt_set_pets` and the VT pet pass (§5.9); VT branches per pet (§5.6) still open |
| Store | `sexy_core::rand::MtRand` (= `NativeRand`) | `vt_store.rs`: `build(day, seed, upgrades, backdrops, owned_specials)` exactly as §4 (testable against the GDScript with fixed seeds) |
| Music | `music.rs` `MusicState::stop_all`, `play_now` | `MusicState::virtual_tank(remaster: bool)` |
| Sounds | `sound.rs` `Sound::{DropFood, Slurp, Chomp, Diamond, Buy, Buzzer, …}` | `PrimalScream` if missing |
| Drawing | `insaniquarium-app/src/scene.rs` (`backdrop_images`, tank cels), `menus.rs` buttons, `hd.rs` | VT menubar, feed bar, store/fish/pets/setup screens, variant colour layers (additive tint) |

## 7. Porting plan

Each phase is playable on its own. Mark guesses `// remaster:` as in tank 4.

1. **Phase 0 — saving.** Adventure profile saving is in progress in the working tree
   (`crates/insaniquarium-app/src/save.rs`: `<config dir>/openinsaniquarium/profile.txt`, the text
   of `Profile::to_text`/`Profile::parse` in `profile.rs`). Extend it with a `virtual` section (or a
   sibling `vtank.txt`) holding §2.2, written on the events in §2.1. Files: `profile.rs` (or the new
   `virtual_tank.rs` with its own `to_text`/`parse`), `save.rs`.
2. **Phase 1 — MVP tank.** Menu button → `Screen::Virtual`; `virtual_tank.rs` with
   `VirtualTank`/`VtFish`, `day_number`, `reconcile`, `feed`, `drop_interval`, `shell_value`,
   capacity 10; a `Board` in `virtual_mode` holding guppies and carnivores (id-mapped); click
   pellets (6, free), feeder guppies (≤ 4), shell drops + pickup (shells → `Profile::shells`),
   names, hungry art, menubar (STORE/FISH/FEED/BACK), welcome dialog, silence/`vtank` music.
   A minimal store: the left column (Guppy 25, Carnivore 100) with the name dialog, capacity and
   shells checks; fish screen with sell/rename/hide. Files: `game.rs`, new `virtual_tank.rs`,
   `board.rs` (mode flag and its guards), `fish.rs` (no death / no prey in VT), `coin.rs` (shell
   coin), `music.rs`, `lib.rs`; app `scene.rs`, `menus.rs`, new `vt_scene.rs`.
3. **Phase 2 — the real store.** `vt_store.rs` = §4 (`schedule`, `make_fish`, `add_features`,
   `price`, specials, sold slots, speech texts, thanks timer); colour variants and their drawing
   (`fish_palettes` data: take the original's VT colour table if `docs/re` gets it, else the
   remaster's JSON); bio data (hometowns/interests — find the original strings in the exe). Unit
   tests: GDScript `VS.build` outputs for a few (seed, day) pairs.
4. **Phase 3 — species.** Starcatcher, Guppycruncher (+ larvae), Beetlemuncher, Breeder (decide on
   babies, §8), Ultravore; the feed bar and VT food kinds; penta's every-3rd-meal reward. Files:
   `starcatcher.rs`, `guppycruncher.rs`, `larva.rs`, `fish.rs`, `food.rs`, `board.rs`,
   `virtual_tank.rs`.
5. **Phase 4 — upgrades and aliens.** Bubbulator (capacity 20, animation, bubbles), Food Upgrade
   (pellet level 1), Alien Attractor (countdown 3000, warning at 33, spawn at the anchor, VT alien
   rules from `docs/re`, 5-shell diamond, persisted `activeAlien`), f104 scream. Files:
   `virtual_tank.rs`, `alien.rs`, `bilaterus.rs`, `board.rs`, `sound.rs`.
6. **Phase 5 — backdrops, setup, pets.** *(Built, §5.9: the Tank Setup screen, the pets screen and pets in the tank, fish naming; the per-pet VT branches remain.)* Backdrops 0–5 (buy/select/sell, rare id 5), the Tank Setup
   screen and its five settings, the Pets screen with the 3/7 limit and the VT pet branches from
   `docs/re`. Files: `virtual_tank.rs`, `pet.rs`, `pet_screen.rs` (slot layout reuse), app scenes.
7. **Phase 6 — Virtual-only fish and features.** Bi-Fish, Ball Fish, Sylvester Fish and the
   `fc/ff5/ff6/f110` features (singing from `fishsongs/`), exotic foods (pizza/ice cream/chicken),
   the 1000-series diets: **needs RE of the original first** (new `docs/re/objects/*.md`); the
   remaster has nothing to port beyond store data.
8. **Phase 7 (optional) — screensaver.** `/s` launch into the tank with UI hidden, quit on input.

## 8. Open questions, remaster-only inventions and bugs

1. **Away time.** The remaster only reconciles whole days (no catch-up). The original's VT
   probably has a clock: `pet-clyde.md` mentions a "ticks since last fed" difference vs **6480**
   and `carnivore.md` a "VT feeding clock" `0x004d6f90`. RE the original's VT state (`+0xac`,
   `0x004d69d0`, `0x004d6bd0`, `0x004d70b0`, `0x004d71d0`, `0x004d6f90`) before trusting §2.3.
2. **Mood decay** compounds when reconciled daily (1, 2, 3, …) but not when away for a stretch
   (`VM 296`): likely unintended.
3. **Death.** Help text says VT fish can't die; `docs/re` has VT starving thresholds. Confirm.
4. **Shell-drop formula** (mood × 540 off a 4320–4519 base) is remaster; `docs/re` only confirms
   the base interval. The VT drop gate (`0x004d6bd0`: carnivore needs hunger ≥ 1) suggests drops
   depend on being fed, not on mood.
5. **Food Upgrade** does nothing for growth (`nutrition ≥ 2` test vs values 0/1, `VM 329`).
6. **Grubber and Bi-Fish can't be fed**; **grubber/ultra twins eat other owned fish** and freeze
   their records; **breeder babies vanish**; **Sylvester Fish always 20, Ball Fish always 1**
   (no growth for non-guppies) — remaster bugs.
7. **Twin diamonds** from carnivores (§3.5) — remaster artefact.
8. **Bilaterus (kind 8)** can't be spawned by `new_alien` (no `ALIEN_STATS[8]`).
9. **Features** `fc`, `ff5`, `ff6` are generated, priced and described but dropped on purchase;
   `f110` (musical) does nothing; Cookie's "feeds your more exotic fish" isn't implemented;
   `alwaysShowHungry` and `petCounters` are never read; `_open_pets`/`_open_options` (705–740),
   `_draw_pellet` (1239–1253), `VM daily_offers`/`_weighted_native` are dead code.
10. **Food icons 4–7** are bare digits; the `food` sheet has 5 rows but kinds go to 7.
11. **Virtual-only species** have no art or AI in the remaster; their class ids 34–36 and the
    original's resources must be found in the binary (no `IMAGE_*` in `resources.xml` names them).
12. **Store seed formula** differs from the original's (`rng.md`); stock won't match the original
    for the same profile/day even with the same RNG. Exact parity needs the original's
    `0x0052fea0` and the generator itself (the remaster's `make_fish`/`add_features`/`_combo` look
    like a port of it, judging by the `r & 1`, `% 76` and 100-try loops, but are unverified).
13. **Backdrop 6 "Tank 5"** and its grant on "6-1": remaster-only (tank 6). Don't port.
14. **The 7-pet VT limit** is the 6th bonus-store item in both (agrees with `bonus-screen.md`).
15. **Music**: remaster plays Insaniq2 49→50; `docs/re` says mode 5 stops all music.
16. **Menubar**: `virtualbar`/`virtualicons` are not in `resources.xml`; the original's mode-5 bar
    image and money colour are only noted in `shop-bar.md`. Find the original's VT bar art.
17. **Starting shells**: remaster profiles start with 200; Rust `Profile::default` has 0.
18. **Shell pickup sound** and **shell sprite row** (`IMAGE_SHELLS` has 4 rows; the remaster uses
    row 0 only) — check the original.
19. **Day boundary** uses local midnight; the original's rule (local vs UTC, `GetLocalTime`?) is
    unknown.
20. Original VT fish behaviour (`docs/re/objects/starcatcher.md`): the Starcatcher eats **silver
    and gold coins** (kinds 1/2) and drops on every eat once its counter is > 2, death message "The
    purple guys eat coins!" (under `app+0x880`, assumed VT). The remaster feeds it a "star" food
    instead. Also `app+0x880` vs `app+0x87c == 5`: `docs/re` uses both for "Virtual Tank"; resolve
    which flag is which before porting VT branches.
