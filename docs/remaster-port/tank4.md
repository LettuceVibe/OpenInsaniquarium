# Tank 4 (levels 4-1 to 4-5), from the remaster

Status: every claim here is **`remaster`**: read from the decompiled GDScript of the Godot
"Insaniquarium Remaster" (`Remastered/decompiled/scripts/`), not from the original binary and not
traced against a recording. Line numbers are in `native/native_tank.gd` unless another file is
named (`native_view.gd` = drawing and sounds). Where the binary-derived specs in `docs/re/` already
say something about the same thing, the two are compared; where they disagree, **prefer `docs/re/`**
(the remaster is a reimplementation, see §0).

Scope: default difficulty (0), Adventure mode, 640-wide tank. Tank 6, the Virtual Tank, Time
Trial/Challenge, Brutal and widescreen branches are left out.

## 0. How the remaster's sim relates to the original (read first)

- **RNG.** `NativeRand` (`native/native_rand.gd`) is MT19937 with PopCap's 31-bit output: seed 0 →
  4357, the standard init (`1812433253`), standard twist, standard tempering written with
  pre-shifted masks (`(y & 0xFF3A58AD) << 7` ≡ `(y << 7) & 0x9D2C5680`; `(y & 0xFFFFDF8C) << 15` ≡
  `(y << 15) & 0xEFC60000`), result `& 0x7FFFFFFF`. **Bit-identical to `sexy_core::rand::MtRand::next_u31`.**
  `r.next() % n` = `next_range(n)`. There is **one** stream (the app RNG); there is no
  `global_rng`. View-side randomness (blood splats, slurp variants) uses Godot's `randi()` and is
  cosmetic.
- **The remaster does not reproduce the original's draw *counts*.** It omits the Board-ctor light
  draws (3 × `r % 640`), every `Shadow` ctor draw (`r % 5`), and `PlaySplash` (`r % 3`), all of
  which the Rust sim already makes (`level-start.md`, `board.md#shadows`, `shop-bar.md`). The
  remaster also draws wave kinds after the fish, not in `SetupShop`. So the draw lists below are
  the **object-level** draws; when porting, wrap them in the Rust engine's existing conventions
  (shadow per object, splash per purchase) rather than copying the remaster's totals.
- **Lists and update order.** The remaster keeps guppies, breeders, carnivores and Ultravores in
  **one** `board.fish` list (insertion order) and iterates a copy, so an object born this tick does
  not update until the next. The original keeps typed vectors and walks them in
  `RebuildZOrder` order (`board.md#boardrebuildzorder-0x0053aa40-order-back--front`): guppy
  `+0xa0`, Oscar `+0xa4`, Larva, Gekko, **Ultra `+0xd4`**, **Breeder `+0xc0`**, …, Alien `+0xb8`,
  **Bilaterus `+0xf4`**, pets, missiles — and objects created during the pass *do* update in it.
  Use the original's lists (`Board::ultravores`, `Board::breeders`, `Board::bilaterus`) and order.
  Remaster update order per tick (`update_board` @ 1824): wave step → food → fish (one list) →
  boss → aliens → Bilaterus → missiles → dead aliens → dead fish → pets → coins.
- **Field names.** The remaster's `reserve` = Rust `hunger` (`+0x9c`-style counter: high = fed),
  `progress` = growth counter (`+0x1a4`), `thresh` = growth threshold, `div` = speed divisor,
  `t1`/`t2` = steer/mode-reroll timers, `state` = swim mode, `drop_cnt`/`drop_thr` = coin timer,
  `eat` = eat-animation countdown, `turn` = turn countdown (±20), `col` = sprite cel, `rt` = 10-tick
  "just grew" timer, `imp_v` = vertical impulse damping timer, `weapon` = laser level (starts 2,
  = Rust `laser`).

## 1. Level setup

### 1.1 Board defaults (`new_board` @ 52)

Same as tanks 1–3: money **200**, food price 5, food quality 0, food quantity 1, laser 2, wave
countdown **3000**, egg pieces 1 (complete at 4). Nothing tank-4-specific. `remaster`.

### 1.2 Population (`start_level` @ 290, tank-4 branch @ 325–329)

In order:
1. Bubble burst: `n = (r & 3) + 3`, then `n` × 2 draws (same as other tanks; Rust already has it).
2. Chosen pets in id order (`spawn_pet`).
3. **One Breeder instead of two guppies:** `x = r % 520 + 20`, `y = r % 265 + 105`, then the
   Breeder ctor (§2.1, 6 draws) at (x, y) in place (vy −0.5, no fall-in), then **progress = 2**.
4. Reveal slot **1 (Breeder)** (`unlock_bay(board, 1)`), no pop animation in the remaster.

Matches `level-start.md` step 4 ("Tank 4: one breeder via `0x005471e0` at a random position
(2 draws), with its `+0x1a4 = 2`"). In the Rust port add the Breeder's shadow draw (type 0,
`board.md#shadows`) after the ctor like the guppies. **How the original reveals the Breeder
button at level start is not in `docs/re/`**; the remaster shows it from tick 0.

No welcome message on any tank-4 level (none in the remaster). `remaster`.

### 1.3 Shop (`SHOP` @ 5827, `BAY_ITEM` @ 5844, `shop_price` @ 5877, `shop_available` @ 5898)

| Slot | Bar pos | Price |
|---|---|---|
| `Breeder` (1) | 0 | 200 |
| `FoodQuality` (2) | 1 | 200 |
| `FoodQuantity` (3) | 2 | 300 |
| `Carnivore` (4) | 3 | 1000 |
| `Ultravore` (9) | 4 | 10000 |
| `Weapon` (10) | 5 | 5000 |
| `EggPiece` (11) | 6 | per level |

`Guppy` (0) is **unmapped** on tank 4 (no price; its "unlocked" flag is set but `shop_price`
returns −1, so it never shows). `StarPotion`, `Starcatcher`, `Guppycruncher`, `Beetlemuncher`
unmapped.

| Level | Egg price | Unmapped at start (besides 0, 5–8) | Wave kind at start | Reward (hatch) |
|---|---|---|---|---|
| 4-1 | 3000 | 9, 10 | 3 | Nimbus (15) |
| 4-2 | 25000 | – | **8** | Amp (16) |
| 4-3 | 50000 | – | 4 | Gash (17) |
| 4-4 | 75000 | – | **8** | Angie (18) |
| 4-5 | 99999 | – | **8** | none (boss reveal) |

This is **identical** to `shop-bar.md` (tank-4 branch of `SetupShop`, `static`) — prices, positions,
egg prices, 4-1 unmapping 9 and 10, and the start kinds 3/8/4/8/8. No RNG at setup for any
tank-4 level (`start_level` @ 353: `[3, 8, 4, 8, 8][stage-1]`, no draw). Rewards from
`project/data/rules.json` (tank 4 stages) and `hatch-screen.md` agree. `remaster`.

Caps (`shop_available`): food quality < 2, quantity < 9, weapon < 12, egg pieces < 4. No Breeder
or Ultravore cap.

### 1.4 Reveal chains

From `growth_unlock` @ 1211 (called by a **guppy's** stage-up, `_after_growth_check` @ 1271) and
`purchase_unlock` @ 1243 (called after every successful buy, `buy` @ 5925):

- Any guppy reaches **stage 1** (medium): reveal 0 (no-op, unmapped) and, on tank 4, **1**.
- Any guppy reaches **stage 2** (large): reveal **2, 3, 4**. Matches `shop-bar.md` (OnStageUp,
  tank 4: 2, 3, 4, no messages).
- A **Breeder** growing does *not* call `growth_unlock`; its own stage-1 step reveals 1 (§2.3).
  So food upgrades and the carnivore appear only once a baby guppy grows large.
- Buy **Carnivore (4)**: on levels > 1 reveal **9**; on levels > 1 reveal **10**; always reveal
  **11**. (4-1: only 11; 9 and 10 are unmapped there anyway.) Matches `shop-bar.md`.
- Buy **Ultravore (9)**: reveal **10, 11**. Matches `shop-bar.md`.
- Buy **Breeder (1)**: no reveal.
- Blip (pet 13), at board tick > 200 (`_fpet_engage` @ 4120): reveals slots 0..11 — on tank 4 that
  shows every mapped slot at once.

### 1.5 Purchases (`_buy` @ 5937)

- **Breeder (1)** (@ 5949): `try_pay(200)` → `spawn_bought_breeder` (§2.1) → sound GROW.
  Original (`shop-bar.md`): TrySpend → `0x005470a0` → `SOUND_GROW` → `PlaySplash` (1 draw). Keep
  the original's splash draw.
- **Ultravore (9)** (@ 5987): `try_pay(10000)` → `spawn_bought_ultra` (§3.1) → sound GROW.
  Original: `0x00544e60` → reveal 10, 11 → `SOUND_GROW` → `SOUND_SPLASHBIG` (no RNG).
  **Remaster quirk:** it plays SPLASHBIG after buying a *Carnivore* (`buy` @ 5933: `action == 4`)
  and not after an Ultravore. Follow the original.
- Carnivore, food, weapon, egg: as on earlier tanks.

### 1.6 Waves

- **Initial countdown 3000** on every tank-4 level (default, not overridden). **Between waves
  3000.** The countdown runs only while no alien, no Bilaterus and no boss is present
  (`_step_wave` @ 5350). Same as tank 3.
- At countdown 275 (`_step_wave`): warning event, then **4 draws** for the two spawn points:
  `A = (r % 450 + 20, r % 195 + 105)`, `B = (r % 450 + 20, r % 195 + 105)` (A.x, A.y, B.x, B.y).
  Same as Rust `update_waves`.
- With **Blip** in the tank, from countdown 225 down to 1: `A.y = 280`; also `B.y = 280` when
  the kind is 11. So with Blip a Bilaterus spawns at y 280.
- At countdown < 1: spawn (`_spawn_wave` @ 5431), `waves += 1`, countdown = 3000, then
  **re-roll** (`_reroll_selector` @ 5394, tank-4 branch @ 5414):

| Level | Re-roll after each wave | Draws |
|---|---|---|
| 4-1, 4-2 | none (stays 3 / 8) | 0 |
| 4-3 | `kind = 4 if (r & 1) != 0 else 10` | 1 |
| 4-4 | `kind = 8 if (r & 1) != 0 else 11` | 1 |
| 4-5 | `v = r % 5`: v 0–1 → 10, v 2–3 → 11, v 4 → 8 | 1 |

  The original's tank-4 re-roll is **not in `docs/re/`**; the remaster's tank-1/2/3 re-rolls match
  the Rust code exactly (incl. `4 if r&1 else 5` ≡ `(!r & 1) | 4`), which makes this table
  plausible but unverified. Place it where Rust's tank-3 re-roll sits (after the spawns, before
  `waves += 1`; same draw position).
- **Pair kinds** (`_spawn_wave`): **10 = kind 7 at A, then kind 3 at B**; **11 = kind 5 at A,
  then kind 6 at B** (kinds 5 and 6 force y = 280 in their ctor). Kind 12 = 3 at A + 8 at B
  exists in the table but no tank-4 Adventure path selects it. Each member is spawned in full
  (ctor, then the next) as Rust does for kind 9. These match the pair numbering in
  `alien-sylvester.md#per-tick-countdown` (6 pairs to 11, 7 pairs to 10).
- **Kind 8** spawns a Bilaterus at A (§4.1); arrival: no roar in the remaster (the sound switch
  has no case for 8); warp effect drawn at (A.x − 10, A.y − 70) (`native_view.gd` @ 667) instead of
  the alien's (x + 30, y − 40).
- Warning text: the remaster only ever draws "ENEMY APPROACHING" (`native_view.gd` @ 1143). The
  original's text for kind 8 (and Rust's TODO about 4-4) **cannot be determined from the remaster.**
- Music state (`music_state` @ 3070): "alien" while any alien **or Bilaterus** is present or at
  countdown 1; "alien_intro" for countdown 2..275; else the tank song. Tank-4 song: the remaster
  plays `insaniq2_o37.ogg` (order 37), which is what `music.rs` already derives for tank 4
  ((2, 45) → remap → (MAIN, 0x25 = 37)).

### 1.7 Presentation

- Backdrop: `aquarium4` (`GameData.scene_index(4) = 4`, `shell/game_data.gd`).
- Label "Tank 4-N" at (15, 454) in the default colour (165, 140, 80) (`native_view.gd` @ 828,
  `_label_color` @ 1988).
- Shop icons (`_slot_art`, `native_view.gd` @ 1909): Breeder `scl_breeder`, Ultravore `scl_ultra`
  (40×40 cels, 10 frames, loop, frame delay 2; `sheets.json`).

## 2. Breeder (new fish; original `Sexy::Breeder`, type 0x0a, list `+0xc0`)

A guppy-like fish that **eats food and gives birth to small guppies** instead of dropping coins.
Three stages (0 small, 1 medium, 2 large); no star or king stage. Kind string `"breeder"`.

### 2.1 Spawn

**Ctor** (`new_breeder` @ 2368). Fields as a guppy (`new_fish` @ 251): 80×80, vx 0, vy −0.5,
face +1, dir 1, ymin 95, ymax 370, xmin 10, xmax 540, progress 0, stage 0, t1 40, t2 0, swim/eat/
turn/col/phase/rt 0, drop_cnt 0, no tutorial flag. **6 draws, in order:**

1. `r & 1`: if 0 → vx = −0.1, face = −1.
2. `r % 3` → div = 2.0 / 1.8 / 1.6 (0 / 1 / 2).
3. hunger (`reserve`) = `r % 200 + 400`.
4. growth threshold = `(r & 1) + 4` (4 or 5). (A guppy's is `r % 3 + 4`.)
5. swim mode `state` = `r % 10`.
6. **birth threshold** `birth_thr` = `r % 400 + 1000`.

(The guppy ctor's 6th draw is its coin threshold; the Breeder has no coin threshold.)

**Bought** (`spawn_bought_breeder` @ 2401): `x = r % 520 + 20`, `y = r % 265 + 105` (y unused),
ctor (6), then `vy = r % 5 + 18`, y = 30 (iy 30), `imp_v = r % 10 + 45` — 10 draws, the same
shape as a bought guppy (Rust: + shadow + `PlaySplash`).

**At level start:** §1.2.

### 2.2 Per-tick update

The generic fish update (`update_fish` @ 408) — the one Rust already runs for guppies — with these
Breeder branches:

1. **Hunger** (`_hunger_slot82` @ 829 → `_breeder_hunger` @ 1191):
   - If no alien/Bilaterus present: hunger −1, floored at −1000.
   - If hunger < 1: **starve** (§2.5); stop.
   - If hunger < 500, and not (aliens present and the first alien is kind 4): **seek food**.
   - No tutorial-hint branch (Breeders never have the 1-1 flag).
2. **Seek food** (`_seek_food` @ 1023): exactly the guppy routine, with the mouth at
   `(x + 40, y + 45)` (`_seek_y_offset` @ 1016: 45 for Breeders, 40 guppies, 50 Oscar). Target =
   nearest valid food by `(food.ix + 20, food.iy + 20)`; valid (`_food_valid` @ 990) = not
   consumed, `blocked == 0`, and category 0 (or category 2 if stage < 3 and hunger < 108). Steering
   bands as the guppy's. Then the Breeder's own eat test.
3. **Eat test** (`_breeder_eat_test` @ 1090), mouth `(sx, sy) = (x + 40, y + 35)`, food in list
   order:
   - **Eat** if `fx < sx < fx + 40` and `fy < sy < fy + 35` (strict), food category ≠ 2 and
     `blocked == 0` (consumed flag not checked): feed (below), remove the food, `eat = 8` if it was
     0; stop.
   - Else if `eat == 0` and `fx − 15 < sx < fx + 55`, `fy − 5 < sy < fy + 40`, `blocked == 0`:
     `eat = 20` (keep looping).
   - Compare the guppy's eat box `fx + 5 < sx < fx + 35`, mouth y + 40. Quirk: a very hungry
     Breeder may *steer* to category-2 food (Nostradamus's) but never eats it.
4. **Feed** (`_feed` @ 1126): a star potion (nutrition 3) counts as nutrition 2 for a Breeder (no
   star effect, no death). Nutrition 0: hunger +500 (cap 800), progress +1; 1: +700 (cap 1000),
   +2; 2: +1100 (cap 1400), +3. Event "eat" (sound SLURP). Then growth (§2.3).
5. Idle movement, `t1`/`t2` timers, mode re-roll (`t2 > 20`: `r % 10`, and if 0 `state = r % 9 + 1`),
   impulse damping, the `ymax < 321` drift (not taken: ymax 370), clamps, `_animate`, integration —
   **identical to the guppy**. Gumbo-follow (`_gumbo_follow` @ 672) applies to Breeders too.
6. **Births** (when no alien/Bilaterus is present; `_timed_drop` @ 1298 → `_breeder_births` @
   2415): only at stage ≥ 1. `drop_cnt += 1`; if `drop_cnt >= birth_thr`: `drop_cnt = 0`, add a
   **new guppy** with the plain guppy ctor at `(ix + 5, iy + 10)` (6 draws; in place, vy −0.5,
   stage 0, no fall-in, no splash; Rust: + its shadow), event "birth".
   The Breeder drops **no coins**.

### 2.3 Growth (`_breeder_growth` @ 2426, called from `_feed`)

If `progress >= thresh` and stage < 2:
- stage += 1.
- **→ stage 1:** `drop_cnt = 900`; new `thresh = r % 5 + 5` (1 draw); reveal slot 1.
- **→ stage 2:** `birth_thr = r % 200 + 500` (1 draw).
- progress = 0, `rt = 10`, event "grew" (sound GROW).

Timing that follows: a medium Breeder keeps its ctor `birth_thr` (1000–1399) but starts at 900,
so the **first baby comes 100–499 calm ticks after reaching medium**, then every 1000–1399; a
large one every 500–699. No stage beyond 2 (no `15 × thresh` king rule).

### 2.4 Clicks

Nothing: clicking a Breeder drops food like any tank click.

### 2.5 Death and corpse

Starvation (`_kill_fish` @ 871): remove, event "starved" (sound DIE), **corpse** class
`10 + stage` (`_make_dead_fish` @ 892): 80×80, vx kept, `vy = vy − 2` (or −1 if y < 115 or
vy < −3), life 125, revive 100. Corpse motion as the guppy's (`update_dead_fish` @ 912: floor
380, life ticks down once y > 370 or life > 105). No death hint.
Eaten (alien, Bilaterus, Gash): removed, no corpse.
**Angie** revives a class-10..12 corpse (`_revive_fish` @ 953) with a fresh Breeder ctor (6
draws) at the corpse's (ix, iy) and **stage = class − 10**; thresholds/birth timer are the fresh
ctor values (stage-1/2 rerolls are not redone, `drop_cnt` 0). Matches the table in
`pet-angie.md` (Breeder sub-kind = kind − 10).

### 2.6 Drawing (`_draw_fish_pass`, `native_view.gd` @ 1680; `breeder_sprite` @ 171)

80×80 cel `col` (from `_animate`, as the guppy), centred on (x + 40, y + 40), mirrored when
`turn > 0` (turning) or `face > 0` (not turning). Hungry = hunger < 301 (and the hunger flash,
`_hunger_flash` @ 374, as for guppies). `s = min(stage, 2)`:

| State | Not hungry: sheet `breeder` (10×9) | Hungry: sheet `hungrybreeder` (10×12) |
|---|---|---|
| swimming | row `3s` | row `3s` |
| turning | row `3s + 1` | row `3s + 1` |
| "eating" | row `3s + 2` | row `9 + s` |
| corpse | – | row `3s + 2` (class·3 − 28) |

**Quirk:** the remaster's "eating" flag for Breeders is `rt > 0` (the 10 ticks after a stage-up),
not `eat > 0`; while actually eating it stays on the swim row with the eat columns
(`col = 9 − eat/2`). Probably the original's third row is a growth/birth pose; unverified.
Corpse cel: `revive ≤ 10` → `revive`; life ≥ 106 → `9 − (life − 106)/2`; 103–105 → 8; 101–102 → 7;
else 6; alpha `min(1, life/30 + 0.2)`, sinks `(90 − life)/2` px below life 90 (same as guppies).
Shadow type 0 (original table).

### 2.7 Sounds

GROW on stage-up; SLURP on eating; DIE on starving. Birth: the remaster plays `"punch"` → file
`sfx.ogg` (`native_view.gd` @ 764, `audio_manager.gd` @ 48), which looks like a placeholder;
**the original's birth sample is unknown** (Prego's births use `"baby"`).

## 3. Ultravore (new fish; original `Sexy::Ultra`, type 0x06, list `+0xd4`)

A 160×160 fish that **eats Carnivores** and drops **treasure chests** (coin kind 7, $2000).

### 3.1 Spawn

**Ctor** (`new_ultra` @ 2458): the guppy ctor first (6 draws, `new_fish` @ 251: facing `r & 1`,
div `r % 3`, hunger `r % 200 + 400`, thresh `r % 3 + 4`, mode `r % 10`, coin threshold
`r % 200 + 150`), then overrides: stage 6, **160×160**, **ymax 310, ymin 75, xmin 0, xmax 480**,
then **hunger = `r % 200 + 600`**, **coin threshold = `r % 250 + 200`**. **8 draws.**

**Bought** (`spawn_bought_ultra` @ 2444): `x = r % 520 + 20`, `y = r % 265 + 105` (unused), ctor
(8), `vy = r % 5 + 25`, y = 40 (iy 40), `imp_v = r % 10 + 45`. **12 draws** (Rust: + shadow type 2;
SPLASHBIG has no draw).

### 3.2 Per-tick update

Generic fish update with:

1. **Hunger** (`_oscar_hunger` @ 3359, shared with Carnivore/Beetlemuncher): calm ticks −1
   (floor −1000); hunger < 1 → starve; hunger < 500 → seek (`_oscar_seek` @ 3393 → `_ultra_seek`).
2. **Target** (`_ultra_target` @ 2475): nearest **Carnivore** (`kind == "oscar"` only; guppies,
   Breeders and other Ultravores are ignored). Mouth `(gx, gy) = (trunc(x + 80), trunc(y + 90))`;
   distance² from `(c.ix + 40 − gx, c.iy + 40 − gy)`, ints, best starts at 10⁸, strictly smaller
   wins.
3. **Steer** (`_ultra_seek` @ 2492), only when `t1 > 2` (then `t1 = 0`); with no target, return
   "not seeking" (idle swim). `tx = target.ix`. First matching rule per axis:
   - **hunger < 301** — x: `tx+44 < gx` → vx −1.5 (if vx > −5); `gx < tx+36` → +1.5 (if < 5);
     `tx+42 < gx` → −0.2; `gx < tx+38` → +0.2; `tx+40 < gx` → −0.05; `gx < tx+40` → +0.05 (caps ±5).
     y (`ty = target.iy + 40`): `ty < gy` → vy −1.3 (if vy > −3); `gy < ty` → +1.3 (if vy < 4).
   - **else** — x: same bands with steps 1.5 / 0.2 / **0.1** and caps ±4. y (`ty2 = target.iy`):
     `ty2+43 < gy` → −0.8 (if > −3); `gy < ty2+37` → +1.3 (if < 4); `ty2+40 < gy` → −0.3;
     `gy < ty2+40` → +0.5.
   - Then `swim += 1` if < 5.
   Whenever a target exists (every tick, regardless of `t1`), run the contact test.
4. **Contact** (`_ultra_contact` @ 2552), mouth as floats `(x + 80, y + 90)`, Carnivores in list
   order:
   - **Eat** if `c.ix − 40 < mx < c.ix + 120` and `c.iy < my < c.iy + 80` (strict): hunger +900
     (cap 1300), drop the victim's homing missile, remove the Carnivore (**no corpse**), event
     "eaten" (sound EAT + blood), `eat = 8` if 0; stop.
   - Else if `eat == 0` and `c.ix − 70 < mx < c.ix + 150`, `c.iy − 20 < my < c.iy + 100`:
     `eat = 20`; **stop** (unlike the Breeder/guppy tests, the loop returns here).
   - No "eat" event/sound for the Ultravore itself (Oscar's feed plays one; this path doesn't).
5. Generic motion. Note the generic **`ymax < 321` rule**: every tick `y −= 0.25` (ymax 310), a
   constant upward drift, clamped by ymin 75 (only when `imp_v < 1` or vy ≤ 0) and ymax 310.
   Idle-swim turn-around x thresholds (175/250) are the guppy's, not adjusted for the width.
6. **Coins** (calm ticks only, `_timed_drop` @ 1319): `drop_cnt += 1`; at `drop_cnt >= threshold`:
   `drop_cnt = 0`, coin **kind 7** (chest, $2000; Rust `coin.rs` already values 7 → 2000) at
   `(ix + 40, iy + 90)`. No draws.

No growth (stage 6 fixed; `_after_growth_check` is never reached because it never eats food).

### 3.3 Interactions as prey

- Aliens (kinds 1–4, 7): eat box half-extents **70 / 85** for an Ultravore (vs 45 / 65),
  centres `ix + w/2` (`_alien_contact` @ 4760). Matches `alien-sylvester.md`.
- Bilaterus contact: half-extent **70** (vs 30) (§4.4).
- Missile sweep (`_missile_sweep` @ 5543): the missile centre kills an Ultravore when
  `ix + 8 < cx < ix + 140` **and** `iy + 8 < cy < iy + 140`. `alien-kind5.md` has `ty + 4` for the
  y lower bound; prefer the original. Homing toward an Ultravore target uses the plain
  `tx + 0..80` bands in the remaster; `alien-kind5.md` documents wide bands for type 6 — prefer
  the original.
- Walter's glove pushes Ultravores (power 5, like guppies/Oscar/Gekko); Rhubarb flings them;
  Gash eats them when hungry (he takes any fish); Wadsworth does not shelter them.

### 3.4 Death and corpse

Starvation → event "starved", corpse **class 6**: **160×160**, floor y **310**, life ticks down
once y > 300 (or life > 105) (`update_dead_fish` @ 912). Angie targets it with offset 80 and
radius 60 (`_angie_target` @ 4218, `_angie_seek`) — `pet-angie.md` says the original's *distance*
uses +40 even for the Ultravore; the remaster uses +80. Revival: fresh Ultravore ctor (8 draws),
`vx = ±1` by the corpse's facing, `face = vx`.

### 3.5 Drawing (`native_view.gd` @ 1676)

Sheet `ultra` (160×160, 10×4). Row **0** swim, **1** eat (`eat > 0`), **2** turn (`turn ≠ 0`),
**3** corpse. Cel `col` from `_animate` (guppy rules). Centre (x + 80, y + 80), size 160, same
mirroring as the guppy. **Hungry (hunger < 301): tinted (250, 215, 95)** (multiply) — the
remaster has no hungry art for it; whether the original tints is unknown. Shadow drawn at
`ix + 40` (shadow type 2 in the original).

## 4. Bilaterus — new alien, **kind 8** (original `Sexy::Bilaterus`, type 0x17, list `+0xf4`)

Kind number **8** is already the original's wave kind for it (`shop-bar.md`: 4-2/4-4/4-5 = 8,
pair 12 = 3 + 8), and the remaster also uses 8. It is **not** an `Alien`: a chain of two heads and
six bones, each 80×80. Only the **leading head** (`head_a`) can be damaged; it chases fish, and
the bones eat whatever they touch. Every 1000 ticks the two heads swap roles. Killing both heads
kills it.

Suggested Rust shape: `bilaterus.rs` with `Bilaterus { delay, swap_t, one_head, head_a:
Option<Part>, head_b: Option<Part>, bones: [Part; 6] }`, in `Board::bilaterus` updated after
`aliens`.

### 4.1 Spawn (`create_bilaterus` @ 2595, `_bil_part` @ 2580)

Every part starts at the spawn point (A) with: x/y = A, vx 0, vy −0.5, tvx/tvy 0, face +1,
**div 0.8**, ymin 95, ymax 370, xmin 10, xmax 540, `dir 0`, `t70 0`, hp 100, `hit_cd 0`,
**`contact_cd 100`**, `samp 12`, `idx 0`, `sx/sy/tx/ty 0`. Each `_bil_part` makes **1 draw**:
`r & 1` == 0 → vx = −0.1, face = −1.

Draws in order (**11**):
1. head_a part (1), `head_a.role = true` (leader).
2. `head_a.dir = r % 10` (1).
3. head_b part (1), role false.
4. `head_b.dir = r % 10` (1).
5. Both heads hp = 100 (× difficulty scale 1.0).
6. Six bones (1 each), `idx = 0..5`, hp 0.
7. `r & 1`: if 0 → an immediate **swap** (§4.3); either way one RATTLE sound.

`delay = 15`, `swap_t = 0`, `one_head = false`. Event "alien" kind 8 (warp effect only, §1.6).
Original extras (shadow, arrival sample) unknown.

### 4.2 Per-tick update (`update_bilaterus` @ 2874)

1. If `delay ≠ 0`: `delay −= 1`; return (15 frozen ticks).
2. `swap_t += 1`; if not `one_head` and `swap_t > 999`: swap (§4.3), `swap_t = 0`.
3. Update `head_a` (leader, §4.2.1), then bones 0..5 (§4.2.3), then `head_b` (follower, §4.2.2).
4. If `head_a.hp <= 0`: head death (§4.6).

#### 4.2.1 Leading head (`_bil_head` @ 2734, `role` true)

- Store px/py.
- If any fish exists: **target** = nearest fish (`_bil_target` @ 2664): head centre
  `(ix + 40, iy + 40)`, fish centre `(ix + w/2, iy + h/2)`, int distance², best 10⁸, strictly
  smaller; **skips sheltered fish** (Wadsworth: shelter count ≠ 0, guppy, stage < 2;
  `_sheltered` @ 4629). If found ("hunting"):
  - x: compare `x + 40` with `target.ix + 40` (note +40 even for a 160-wide Ultravore): if
    less and vx < 1.8 → vx += 0.1; if greater and vx > −1.8 → vx −= 0.1.
  - y: same with `y + 40` vs `target.iy + 40`, ±0.1, caps ±1.8.
  - If `contact_cd < 1`: contact test (§4.4).
- If not hunting: wander. `dir` 0 → tvx = −1.5; 1 → tvx = +1.5; 2 → tvy = −1.5; 3 → tvy = +1.5;
  4..9 → targets unchanged. Then vx moves 0.1 toward tvx and vy 0.1 toward tvy.
  `t70 += 1`; if `t70 > 20`: `t70 = 0`; **draw `r % 5`**; if 0, **draw `dir = r & 3`**.
- Bounds (both heads): x < 10 → x = 10, tvx = 1.5, vx = 0; x > 540 → x = 540, tvx = −1.5, vx = 0;
  y > 370 → y = 370, vy = 0; y < 95 → y = 95, vy = 0.
- Integrate (`_bil_integrate` @ 2727): `x += vx / 0.8`, `y += vy / 0.8` (f32), `ix/iy = trunc`.
- `hit_cd −1` if > 0; `contact_cd −1` if > 0; if vx ≠ 0, face = vx (sign is what matters).

#### 4.2.2 Following head (`role` false)

- `samp += 1`; if `samp > 11`: `samp = 0`, `(sx, sy) = bones[5].(vx, vy)`. Always
  `(tx, ty) = bones[5].(x, y)`.
- vx moves 0.02 toward sx, vy 0.02 toward sy.
- Leash: clamp x to `[tx − 40, tx + 40]`, y to `[ty − 20, ty + 20]`.
- Then the same bounds/integrate/counters/facing as the leader. It never targets or eats.

#### 4.2.3 Bones (`_bil_bone` @ 2827), in index order 0..5

- Store px/py; `samp += 1`; `prev = head_a` for bone 0 else `bones[idx − 1]` (already updated
  this tick); if `samp > 11`: `samp = 0`, `(sx, sy) = prev.(vx, vy)`; always
  `(tx, ty) = prev.(x, y)`.
- vx/vy move 0.02 toward sx/sy.
- Leash: `d = 40` for bone 0, else 30: clamp x to `[tx − d, tx + d]`, y to `[ty − 20, ty + 20]`;
  then clamp to the bounds (no velocity change); integrate.
- `contact_cd −1` if > 0; if `contact_cd < 1`: **contact test** (§4.4). So from tick 100 after the
  warp-in every bone eats every tick, with or without a target.

`samp` starts at 12, so every part resamples on its first live tick and then every 12 ticks.

### 4.3 Swap (`_bil_swap` @ 2621, `_bil_head_aim` @ 2654)

1. RATTLE sound.
2. Exchange heads: new `head_a` = old `head_b`, new `head_b` = old `head_a`. If either is null
   (one-headed), stop here.
3. `head_a.role = true`, `head_b.role = false`; negate both faces; both vx = 0.
4. For each head: `left = (head.x − bones[5].x) < 0` (bones[5] *before* reversal = the bone next
   to the new leader).
5. Reverse the bone array; re-number `idx = 0..5`.
6. Aim the new leader: vx = −1.5 if `left` else +1.5; `(sx, sy) = bones[5].(vx, vy)`;
   `(tx, ty) = bones[5].(x, y)`; then `left = !(x − bones[5].x >= 0)`.
7. Bones 0..4 (not 5): `(sx, sy) = prev.(vx, vy)`, `(tx, ty) = prev.(x, y)` (prev = head_a for
   bone 0), negate face, vx = 0.
8. Aim the new follower the same way as step 6.

No RNG.

### 4.4 Contact / eating (`_bil_contact` @ 2690)

Part centre `(ix + 40, iy + 40)`. Fish in list order: `lim` = **70 for an Ultravore, else 30**;
`dx = cx − f.w/2 − f.ix`, `dy = cy − f.h/2 − f.iy`; if `|dx| < lim` and `|dy| < lim`: drop the
fish's homing missile, remove it (**no corpse**), event "eaten"; stop (one fish per part per
tick). **No shelter check here** — Wadsworth-sheltered guppies are only safe from the head's
*targeting*, not from bones brushing them. Eats every fish type (guppy, Breeder, Carnivore,
Ultravore, Gekko…). Pets are only eaten with a boss present (tank 5; ignore).

### 4.5 Taking damage

**Laser** (`bilaterus_hit` @ 2914, from `fire_laser` @ 5323; `mouse_down` @ 1752 fires the laser
when there are no aliens but a Bilaterus): only `head_a`. Miss if the click is not strictly inside
`(x, x + 80) × (y, y + 80)` or `hit_cd >= 1`. Otherwise knockback by zone (`d = div = 0.8`,
`fx, fy` = click; `e1 = x + 30`, `e2 = x + 50`, `t = y + 30`, `b = y + 50`; first match):

| Zone | Condition | Velocity set |
|---|---|---|
| top-left | `fx < e1`, `fy < t` | vx = 3.5d, vy = 3.5d |
| mid-left | `fx < e1`, `t ≤ fy < b` | vx = 4d |
| bottom-left | `fx < e1`, `fy ≥ b` | vx = 3.5d, vy = −3.5d |
| top-centre | `e1 ≤ fx < e2`, `fy < t` | vy = 4d |
| bottom-right | `fx > e2`, `fy > b` | vx = −3.5d, vy = −3.5d |
| top-right | `fx > e2`, `fy < t` | vx = −3.5d, vy = 3.5d |
| right | `fx > e2` (remaining) | vx = −4d |
| bottom-centre | `fx ≤ e2`, `fy > b` | vy = −4d |
| centre | otherwise | none |

(The same nine-zone shape as kind 7's `hit_alien` knockback with 30/50 instead of 60/100.)
Then `hp −= laser × 2 + 2` (6 at laser 2, 24 at laser 11), `hit_cd = 10`, HIT effect/sound; if
hp ≤ 0 → head death. Returns "hit", which stops the Bilaterus loop.

**RNG quirk:** a Bilaterus hit records a "hit" event, not a "laser" event, so `fire_laser`'s
fallback still makes the **2 shot draws** (`r & 1` ZZAM, `r % 10 == 0` RICOCHET) and plays the
plain zap. A miss makes the same 2 draws. Alien hits make the same 2 draws inside `hit_alien`.
So every laser click costs 2 draws either way.

No invulnerability flash other than `hit_cd` (10 ticks, drawn as the "hit" row).

**Gash** (`_gash_target` @ 4284, `_gash_contact` @ 4349): targets the nearest of every
Bilaterus's `head_a` (centre +40) and the aliens (+80), by truncated Euclidean distance (< 10000).
Bite when `|cx − (h.ix + 40)| < 20` and `|cy − (h.iy + 40)| < 20`: hp −3, punch sound (cooldown 9),
head death at ≤ 0 (no `hit_cd`, no knockback). Within 30 px: Gash's bite animation (`c1c8 = 10`).
Matches `pet-gash.md` ("3 HP per tick", Bilaterus death `0x004fb4c0`).

**Ignore the Bilaterus** (remaster): Itchy, Rufus, Stanley (balls and interceptions), Shrapnel's
bombs, kind-1 redirected missiles. Gumbo has no alien to hide behind, but guppies/Breeders still
follow him while a Bilaterus is present (`_gumbo_follow` checks "aliens present", which includes
it). Clicking coins over a Bilaterus collects the coin without firing.

### 4.6 Head death (`_bil_head_dies` @ 2894)

- **First head:** swap (§4.3 — RATTLE, the surviving head becomes `head_a`), then `head_b = null`
  (the dead head disappears), `one_head = true`, EXPLOSION event at the **new** `head_a`
  position. (Probably a remaster slip: the explosion appears on the surviving head, not the dead
  one.) No more swaps; bones keep following `head_a`, the tail end dangles.
- **Second head:** coin **kind 4** ($200, Rust kind 4) at `(head.ix + 25, head.iy + 25)`; remove the
  Bilaterus; EXPLOSION (big boom effect at head + 80, sounds EXPLODE + EXPLOSION1). **No debris
  draws and no dead-alien corpse** (unlike `_alien_death_effects`). The wave is over when no
  alien/Bilaterus remains.

### 4.7 Drawing (`_draw_bilaterus`, `native_view.gd` @ 1300)

Sheet `bilaterus` (80×80, 10 cols × 8 rows). Draw order back → front: `head_b` (row **0**),
bones 5 → 0 (row **6**), `head_a` (row **3**). Heads use row + 1 (1 / 4) while `hit_cd > 0`.
Column **9** if `face > 0`, else **0**; no mirroring, no animation; centred on (x + 40, y + 40),
size 80. Rows 2, 5, 7 and columns 1–8 are unused by the remaster — most likely turn/animation
cels the original uses; **the original's Bilaterus draw is not recovered.** No Blip health bar in
the remaster (`pet-blip.md` says the original draws one on the head).

### 4.8 Sounds

Spawn: RATTLE (no roar). Swap: RATTLE. Laser hit: HIT (+ zap). Gash: PUNCH. Head death:
EXPLODE + EXPLOSION1 (+ RATTLE on the first, from the swap). Eating a fish: EAT.

## 5. Interaction rules tank 4 adds to existing objects

- **Carnivore (Oscar)** is now prey for the Ultravore (§3.2). Its own diet is unchanged (stage-0
  `"fish"` only, so it eats Breeder babies, never Breeders).
- **Aliens** (all kinds) and the **Bilaterus** treat Breeders, Carnivores and Ultravores as prey
  (§3.3, §4.4); the alien/kind-5/6 missile prey filter already covers types 5..10.
- **Game over** when the fish list is empty: Breeders, Carnivores and Ultravores count as fish.
- **Pets** (remaster):
  - Zorf (4) spits food when any guppy **or Breeder** has hunger < 300 (`_fpet_ability` @ 4566).
  - Angie revives Breeders (with stage) and Ultravores (§2.5, §3.4).
  - Rhubarb flings any fish below y 260/270, incl. Breeders and Ultravores (`_rhubarb_move` @ 3923).
  - Walter's glove: guppy, Oscar, Ultravore, Gekko (not Breeder) (`_glove_update` @ 3275).
  - Wadsworth shelters only guppies (stage < 2), not Breeders.
  - Amp's discharge kills only guppies (`_pet_click` @ 3816), not Breeders/Ultravores.
  - Gash: §4.5; Itchy/Rufus/Stanley/Shrapnel ignore the Bilaterus.
  - Prego's births add guppies as on other tanks.
  - Blip: §1.4 (all slots) and §1.6 (spawn y 280).
- **Gus (kind 4, 4-3 and pairs):** while the first alien is kind 4, Breeders, like guppies, do
  not chase food (`_breeder_hunger`). Matches `alien-kind4.md` (`0x004f13e5`).
- **Clicks during a Bilaterus-only wave** fire the laser (no food); see §4.5.

## 6. RNG summary for the new objects (remaster order)

| Event | Draws, in order |
|---|---|
| Breeder ctor | `&1` face, `%3` div, `%200` hunger, `&1` thresh, `%10` mode, `%400` birth timer |
| Bought Breeder | `%520` x, `%265` y, ctor (6), `%5` vy, `%10` imp_v (+ Rust shadow, splash) |
| Level-start Breeder | `%520` x, `%265` y, ctor (6) (+ Rust shadow) |
| Breeder stage → 1 / → 2 | `%5` thresh / `%200` birth timer (inside the feed, in the fish's hunger step) |
| Breeder birth | guppy ctor (6) (+ Rust shadow), in the fish's timed-drop step |
| Ultravore ctor | guppy ctor (6), `%200` hunger, `%250` coin timer |
| Bought Ultravore | `%520`, `%265`, ctor (8), `%5` vy, `%10` imp_v (+ Rust shadow) |
| Breeder / Ultravore each tick | the guppy's mode re-roll only (`t2 > 20`: `%10`, then `%9` if 0) |
| Bilaterus spawn | 11 (§4.1) |
| Bilaterus leader, not hunting | every 21 ticks `%5`, then `&3` if 0 |
| Bilaterus laser hit/miss | 2 (`&1`, `%10`) via `fire_laser` |
| Wave re-roll 4-3 / 4-4 / 4-5 | `&1` / `&1` / `%5` (§1.6) |
| Angie revival | the ctor's draws (6 Breeder, 8 Ultravore) |

Within a fish's update the order is: hunger/seek/eat (growth draws) → idle swim → mode re-roll →
timed drop (birth draws). The Bilaterus updates after all aliens.

## 7. Open questions (not answerable from the remaster)

- Tank-4 wave re-roll in the original (`0x00548cb0` region) — the remaster's table is the only
  source.
- Warning-line text for kinds 8, 10, 11 on tank 4.
- How the original reveals the Breeder button at level start.
- Bilaterus: original sprite rows/cels and animation, arrival sample, shadow, Blip health bar,
  whether the explosion on the first head death is at the dead head, and whether bones ignore
  Wadsworth's shelter.
- Breeder birth sound; whether the Breeder's third sprite row is an eat or a birth pose.
- Ultravore hungry look (the remaster's yellow tint), and the remaster's SPLASHBIG on the wrong
  purchase (§1.5).
- Draw counts of the original's Breeder/Ultravore ctors (`pet-angie.md` open question); the
  remaster's 6 / 8 are a guess at them.
