# Bonus rounds (level 6) and tank 5 (final battle, 5-1), from the remaster

Status: `remaster` throughout. Every claim here was read from the decompiled GDScript of the
Godot "Insaniquarium Remaster" (`Remastered/decompiled/scripts/`). Nothing in this file is
replay-tested against the original. Where the original's RE specs (`docs/re/`) already say
something different, the difference is listed under **Deviations**. Where the remaster looks
like it invented something, it is marked **remaster-only**.

Scope: difficulty 0 only (`hp_scale = 1.0`, no Brutal), 640-wide tank (`TankBounds.extra = 0`),
Adventure mode. The remaster-only tank 6 (`tank6*.gd`), its pets (ids 24–28) and its alien
(the Abyss Jaw, type 28) are left out except where tank 5 code reaches them.

Sources (path relative to `Remastered/decompiled/scripts/`; line numbers are for the decompiled file):

| File | What |
|---|---|
| `native/native_tank.gd` | the sim: `new_board` 52, `start_level` 290, `_coin_snd` 1512, `update_coin` 1587, `mouse_down` 1725, `BONUS_SHELLS`/`_update_bonus` 1796/1800, `update_board` 1824, `FINAL_PETS` 2963, `_boss_counters` 2968, `_spawn_selector` 2994, `_boss_death` 3008, `music_state` 3070, `spawn_pet` 3497, `ALIEN_STATS`/`new_alien` 4579/4584, `_alien_target` 4649, `_missile_target` 4688, `_alien_contact` 4716, `_lose_pet` 4775, `_alien_hunt` 4820, `update_alien` 4836, `_alien_animate` 5038, `_alien_death` 5123, `_alien_death_effects` 5145, `_update_dead_alien` 5174, `hit_alien` 5209, `fire_laser` 5323, `_step_wave` 5350, `_spawn_wave` 5431, `SHOP`/`BAY_ITEM` 5827/5844, `shop_price` 5877, `_buy` 5937, `_complete_level` 6023 |
| `native/native_rand.gd` | `NativeRand` (the one board RNG) |
| `native_view.gd` | ticking, music choice, input, drawing: `start` 70, `boss_damage`/`pets_saved`/`bonus_shells` 134–144, `_process` 193, `_unhandled_input` 307, `can_save` 357, `_consume_events` 629, `_draw_glass` label 828, `_draw` 1003, `_draw_bonus_*` 1198–1271, `_draw_dead_alien` 1320, `_draw_alien` 1336, `_build_hud` 1795 |
| `main.gd` | screen flow: `_choose_pets_then_play` 338, `_play` 441, `_on_level_done` 467, `_finish_boss` 544, `_after_hatch` 563, `_play_bonus` 573 |
| `shell/profiles.gd` | `complete_stage` 225, `complete_bonus` 317, `record_final_boss_loss` 337, `complete_final_boss` 344 |
| `ui/bonus_results.gd`, `ui/ending_screen.gd`, `ui/hatch_screen.gd`, `shell/story.gd`, `audio_manager.gd` | the screens around them |

Units: one tick = `TICK_MS` = 28 ms. Coordinates are the 640×480 game frame, objects by top-left.

---

## 0. RNG

`native/native_rand.gd`. `remaster`.

`NativeRand` is MT19937 with 31-bit output and **the same algorithm as `sexy_core::rand::MtRand`**:

- seed 0 → 4357; init `mt[i] = 1812433253 · (mt[i−1] ^ (mt[i−1] >> 30)) + i` (mod 2³²); index starts at 624.
- twist: `y = (mt[i] & 0x8000_0000) | (mt[i+1] & 0x7FFF_FFFF)` (written as `((a^b) & 0x7FFFFFFF) ^ a`), `mt[i] = mt[i+397] ^ (y >> 1) ^ (y & 1 ? 0x9908B0DF : 0)`.
- tempering: `y ^= y>>11; y ^= (y & 0xFF3A58AD) << 7; y ^= (y & 0xFFFFDF8C) << 15; y ^= y>>18`, all masked to 32 bits, then `& 0x7FFFFFFF`. The masks look different from `MtRand`'s `(y<<7) & 0x9D2C5680` and `(y<<15) & 0xEFC60000` but are equivalent (the extra high bits shift out of 32 bits). So `next() == next_u31()`.
- Call sites use `next() % n` and `next() & m`, like the original.

Differences from the original's RNG model (affect replay parity, not behaviour):

- **One stream.** The remaster has a single board stream (`board["rand"]`, seeded from the clock). It has no separate global `Sexy::Rand` stream, no shadow draws, no ambient bubble draws during a level and no hatch/bonus-screen draws. Sound and effect choices in the view use Godot's `randi()`, not the board stream.
- Cosmetic draws the original makes are mimicked by bare `next()` calls ("burn" draws) in several places below. Their counts follow the original's shapes; treat them as **probably** matching, not verified.

Draws are listed in order per section, written `r%n`, `r&m`, or `burn k` (k discarded draws).

---

## 1. Bonus round (level 6 after tanks 1–3)

### 1.1 Setup

`new_board` (52), `start_level` (290), `native_view.start` (70). `remaster`.

- The board is created with `stage = 6`, so `bonus = true`, `bonus_shells = 0`, `bonus_ticks = 0` (never used).
- `start_level` with `bonus`: **money = 0 and return at once.** No draws at all (no start-bubble burns, no pets, no fish). `alien_type` stays 0, `wave_timer` stays 3000, so no wave ever runs.
- No pets: `_play_bonus` (main 573) never passes `selected_pets`.
- **No shop:** `_build_hud` creates shop buttons only when `stage != 6` (view 1804). (`shop_price` would index `eggs[5]` out of range, so the HUD must not ask.) The money label still shows `0`. Game speed is not restored from `remembered_speed` on a bonus round.
- Background: `aquarium{scene_index(tank)}`, i.e. the tank's own backdrop (`GameData.scene_index` is the identity for tanks 1–4).
- Not saveable (`can_save` is false for stage 6).

### 1.2 Per tick

`update_board` (1824) → `_update_bonus` (1800). `remaster`.

```
update_board:
  if won or over: return
  tick += 1; if hint_t > 0: hint_t -= 1; if shake != 0: shake -= 1
  _update_bonus(); return            # nothing else runs: no waves, no food, no pets

_update_bonus:
  for c in copy(coins): update_coin(c)          # §1.4 (may remove coins)
  seconds = [10, 15, 20, 25][clamp(tank-1, 0, 3)] + 5      # 15 / 20 / 25 s for tanks 1/2/3
  active  = tick > 160
  expired = active and float(tick-160) * 28 / 1000.0 > seconds
  if active and not expired and tick % 10 == 0:
      n = 1 + (r & 1)                                   # 1 or 2 coins
      repeat n:
          x    = r % 520 + 20                           # 20..539
          y    = r % 10 + 50                            # 50..59
          v    = 1.0 + 0.3 * (r % 10)                   # 1.0..3.7 px/tick
          roll = r % 100
          kind = roll<20 ? 1 : roll<40 ? 2 : roll<70 ? 4 : roll<90 ? 6 : 7
          c = add_coin(x, y, kind)        # 72×72 box, no draws
          c.bvy = v
  if expired and coins is empty:
      won = true; event bonus_done(shells)    # the view doesn't use this event
```

Timeline (the countdown "3, 2, 1" is the first 160 ticks, §1.6):

| Tank | `seconds` | expires at tick (first `tick−160 > seconds/0.028`) | spawn ticks | spawns |
|---|---|---|---|---|
| 1 | 15 | 696 | 170, 180, …, 690 | 53 |
| 2 | 20 | 875 | 170 … 870 | 71 |
| 3 | 25 | 1053 | 170 … 1050 | 89 |
| 4 (remaster-only, §3) | 30 | 1232 | 170 … 1230 | 107 |

After expiry the round ends on the first tick when the coin list is empty (falling shells reach the floor and vanish 5 ticks later; collected ones must finish flying to the wallet).

Coin kinds and shell values (`BONUS_SHELLS`, 1796): kind 1 → 1 shell (20 %), 2 → 2 (20 %), 4 → 5 (30 %), 6 → 10 (20 %), 7 → 20 (10 %). Mean 6.1 shells per coin, 1.5 coins per spawn.

### 1.3 What the player does

`mouse_down` (1725), view `_unhandled_input` (307). `remaster`.

Clicks only collect shells. A press with y ≤ 75 is ignored by the view. Otherwise:

1. Hit test every coin in list order: not collected, kind ≠ 16, `ix ≤ x < ix+72`, `iy ≤ y < iy+72`. The **last** matching coin wins.
2. No hit on a bonus board → return (no laser, no food, no money spent).
3. Hit → `collect_coin`: `collected = true`, event `coin` with the sound from `_coin_snd` (§1.7, may draw). The alien-laser check after it finds no aliens.

The hit box is the generic 72×72 coin box although the shell is drawn 32 px wide at the box's top-left (§1.6). **Looks like a remaster inaccuracy**; check the original's bonus coin size.

Remaster-only option: with `GraphicsSettings.hover_collect`, moving the mouse over a coin collects it (`hover_collect`, 1778).

### 1.4 Coin movement on a bonus board

`update_coin` (1587). `remaster`. Only the parts reached by kinds 1/2/4/6/7:

```
px, py = x, y
t16c += 1; t170 += 1; if t16c > 79: t16c = 0          # animation counter
if expire != 0:
    if not collected: expire -= 1; if expire == 0: remove; return
    else: expire = 0                                   # collected while resting: fly
if not collected:
    y += bvy
    if y >= 370: y = 370; expire = 5                   # rests 5 ticks, then removed
    ix, iy = trunc(x), trunc(y); return
# collected: fly to the wallet
x -= (x - wallet_x) / 7          # wallet_x = 550
y += (30 - y) / 7
if iy < 40:                      # iy from the previous tick
    remove; bonus_shells += BONUS_SHELLS[kind] (default 1); return
ix, iy = trunc(x), trunc(y)
```

So shells are counted only when the flying coin arrives, not on click. No money is ever credited.

### 1.5 End and what carries over

View `_consume_events` (775), main `_play_bonus` (573), `Profiles.complete_bonus` (317). `remaster`.

- On `won`, the view waits 0.8 s, then `level_done(true)`.
- `complete_bonus(tank, shells)`: add `tank` to `bonuses`, `pending_bonus = 0`, **`shells += bonus_shells`** (no cap here), set the profile level to the next tank's first level (`(tank+1)-1`; after tank 4 the remaster's `6-1`). Save.
- Then **BonusResults** (§3.2) → Story page → main menu.

### 1.6 Drawing

`native_view._draw` (1003), `_draw_bonus_back` (1216), `_draw_bonus_front` (1254), `_draw_shell_coin` (1207), `_draw_glass` (828). `remaster`. Sizes are destination widths in game pixels; sprites are drawn centred.

Layer order: background, glass/waves, **bonus back**, (food, fish, pets: none), coins, effects, **bonus front**, hint, pause.

- Bottom-left label: `"Bonus Round"` (ContinuumBold14 at (15, 454)) instead of "Tank t-s".
- **Bonus back** (every tick):
  - From tick 130: `bonusbucket` (122×176, one cel) centred at (321, 349 + rise), `rise = 176·(150−tick)/20` for tick < 150, else 0 (it slides up over 20 ticks).
  - Title `"BONUS ROUND"`, JungleFever17outline, yellow, horizontally centred, y 209; alpha `fade = clamp(tick/10, 0, 1)`.
  - Subtitle "Collect as many shells as you can!", ContinuumBold14 (180, 250, 90) over a ContinuumBold14outback shadow (0, 38, 0), centred, y 240, alpha `fade`.
  - Legend: 5 icons at x = 179 + 60·i + 16 + slide, y 281, `slide = 520·(16−tick)/16` for tick < 16 (slides in from the right). Icons 0–3 are `shells` cel 0, rows 0/1/2/3, 32 px; icon 4 is the `bag` sprite. Under each, its value 1/2/5/10/20 in JungleFever12outline, white, centred, y 318.
  - From tick 150: the running `bonus_shells` count, JungleFever17outline, colour (240, 163, 59), centred at x 321, y 394 (on the bucket).
  - Title, subtitle and legend stay up for the whole round.
- **Coins**: kinds 1/2/4/6 → `shells` sheet (20 cols × 4 rows of 32×32), cel `(t16c/2) % 20`, row `{1:0, 2:1, 4:2, 6:3}`, 32 px centred at (ix+16, iy+16). Kind 7 → `bag` (36×44) at width `32·36/44` centred at (ix+16, iy+16).
- **Bonus front**:
  - Ticks 0..160: countdown image `bonus3`, `bonus2`, `bonus1` (step = min(2, tick/54); `bonus{3−step}`), centred at (316, 148), width = its `frame_w`·0.5 (frame sizes 87/94/59 × 112), alpha `min(1, (54−ph)/20) · min(1, (ph+4)/8)` with `ph = tick − 54·step`. (The half width is odd; may be an HD-pack scaling artefact.)
  - Always: `"Time Remaining: m:ss"`, ContinuumBold12outline, white, at (461, 458). `left = seconds` until tick 160, then `max(0, seconds − (tick−160)·0.028)`, shown as `ceil(left)`.
- HUD: no shop slots (§1.1); money label "0".

### 1.7 Sound and music

`_coin_snd` (1512), view `_process` (234). `remaster`.

- Collect sounds (each sound id has a 3-tick cooldown, `_snd_gate`): kind 4 → `diamond` (id 278); kind 6 → `pearl` (299); kind 7 → **`bonuscollect`** (271) on a bonus board (`chest` elsewhere); kinds 1/2 → id 300 gate, and **if the gate passes, one draw `r & 3`** whose result is ignored on a bonus board: always `points` (never `points2..4`). This draw happens at click time, in input handling, between ticks.
- Music: `music_state` returns `"world"` (no aliens, `alien_type` 0) and the view maps it to **`"bonus"` = `insaniq2_o58.ogg`**, i.e. Insaniq2 order 58 = 0x3a. In the Rust remap table that is `remap(0, 0x0d) → (MAIN, 0x3a)`, so the original request is probably `(0, 0x0d)` (`hatch-screen.md` says the board turns into a bonus round with music (2, 54); check which is right).

### 1.8 RNG per bonus tick

1. `update_coin` for each coin: no draws.
2. On spawn ticks: `r&1`, then per coin `r%520`, `r%10`, `r%10`, `r%100`.

Clicks between ticks may add one `r&3` (kinds 1/2, §1.7).

---

## 2. Tank 5: the final battle (5-1)

### 2.1 Level setup

`start_level` (290), `spawn_pet` (3497), view `start` (70), main `_choose_pets_then_play` (338). `remaster`.

- **No pet screen**: 5-1 is always played with `selected_pets = []`.
- Board: `money = 200`, weapon 2 (raised to 10 when the boss arrives), `food_cost` 5, `wave_timer` 3000 → set to **300**, `alien_type = 21`, **`egg_pieces = 3`**, `boss_relief` = profile `relief` (§2.9).
- Draws, in order:
  1. Start-bubble burns: `n = (r&3) + 3`, then `burn 2n`.
  2. For each id in `FINAL_PETS = [0..17, 24..28]` in that order: `x = r%265 + 105`, `y = r%520 + 20` (yes, the ranges look swapped; the original's `AddPet` draws `r%265+105` then `r%520+20` the same way), then the pet ctor's draws (per-pet specs). Niko (1) is then moved to `NIKO_HOME[5] = (160, 176)`.
  3. Nothing else: **no fish** on tank 5.
- Ids 0..17 are Stinky … Gash: **Angie (18) sits out**, as the ending text says. Ids 24..28 are the remaster-only tank 6 pets; for the port use **0..17 (18 pets)**, which matches `sim/level-start.md` ("all 18 pets `0..0x11`").
- Background `aquarium6` (`scene_index(5) = 6`). Label "Final Battle" (colour (165, 140, 80)).

### 2.2 Shop and feeding

`SHOP[5]`, `BAY_ITEM[5]` (5827/5844), `shop_price` (5877), `mouse_down` (1771), `update_board` (1845). `remaster`.

- The only shop item is **egg piece (action 11), slot 6** (x = 436 + 29). Price `eggs[0] = 0`. Hidden until unlocked; `_boss_death` unlocks it. Buying it makes `egg_pieces = 4` → `_complete_level` → `won`.
- **No feeding** on tank 5 (`mouse_down` and the held-mouse auto-feed both skip `tank == 5`). Money is unused.
- No laser upgrade slot. The boss's arrival sets `weapon = 10` directly (laser icon would be cel 9).

### 2.3 Per tick (tank 5)

`update_board` (1824). `remaster`. Order, with what runs on tank 5:

```
tick += 1; hint_t, shake countdowns
(no auto-feed on tank 5)
_step_wave()                         # §2.4, until the boss exists
food (none), fish (none)
if boss: update_alien(boss)          # §2.5
for a in copy(aliens): update_alien(a)          # minis and summoned aliens, §2.6
for bc in copy(bil): update_bilaterus(bc)       # tank-4 spec; with a boss it hunts pets
for m in copy(missiles): update_missile(m)
for d in copy(dead_aliens): _update_dead_alien(d)
dead fish (none)
for p in copy(pets): update_pet(p)              # §2.8
for c in copy(coins): update_coin(c)
Tank6Pets.update_cores()             # remaster-only, no-op here
if pets is empty and boss != null: over = true; event over      # lose (§2.10)
```

There is no "no fish → game over" check on tank 5.

### 2.4 Wave countdown and boss arrival

`_step_wave` (5350), `_spawn_wave` (5431), `_reroll_selector` (5394). `remaster`.

Runs while `alien_type != 0`, no aliens/Bilaterus and no boss:

```
wave_timer -= 1; t = wave_timer
(t == 30: screen shake is skipped on tank 5)
if t == 275: event warning; wave_xy = [r%450+20, r%195+105, r%450+20, r%195+105]   # 4 draws
(Blip's spawn marker, t in 1..225, is skipped on tank 5)
if t < 1:
    boss = new_alien(wave_xy[0], wave_xy[1], 21)     # §2.5 ctor, 2 draws
    weapon = 10; alien_type = 0
    event alien(kind 21) at (x, y)
    wave_count += 1; wave_timer = 3000; _reroll_selector()   # tank 5: no draws, keeps 0
```

So the warning comes at tick 25 and **the boss appears on tick 300** (11.2 s). The view shows "ENEMY APPROACHING" (JungleFever12outline, red (255, 25, 25), centred, y 454, blinking every 10 ticks) while `2 ≤ wave_timer ≤ 275`, plus a 3 s red alarm wash (alpha 0.12, blinking at 4 Hz) from the warning event.

### 2.5 The boss (Cyrax, alien type 21)

#### Constructor

`new_alien` (4584), `ALIEN_STATS[21] = [2.0, 5000.0]`. `remaster`.

| Field | Value |
|---|---|
| size | 160×160 |
| divisor `div` | 2.0 |
| hp, hp0 | `5000 − (rel·2500)/20` (integer division), `rel = clamp(boss_relief − 1, 0, 20)`; 5000 on a fresh profile (§2.9) |
| vx, face | draw 1: `r&1 == 0` → vx −3.0, face −1.0; else vx +3.0, face 1.0 |
| phase (wander mode) | draw 2: `r % 10` |
| delay (warp-in) | 15 |
| grace (eat delay) | 100 (unused: the boss never calls the contact test) |
| inv (hit cooldown) | 0 |
| c1d4, c1d8 | 40, 20 |
| `c1dc` (summon-wave counter), `c1e0` (mini counter) | 0, 0 |
| tvx, tvy, vy, turn, aphase, atk | 0 |
| col | 1 |

The original's alien field table lists the boss timers as `+0x1dc..+0x1e8 = 0, 0, 300, 75` (`alien-sylvester.md`), which matches `c1dc`, `c1e0` and the thresholds 300 and 75 below.

#### Update

`update_alien` (4836), `_alien_hunt` (4820), `_boss_counters` (2968). `remaster`.

```
(Tank6Pets.paralysed / alien_speed / tick_alien: remaster-only Riff effects; speed factor 1 without them)
px, py = x, y
shake = 0
if delay != 0:
    if delay < 11: shake = (vx >= 0) ? 3 : -3
    delay -= 1
    if delay > 8: return              # frozen for the first 6 ticks of life
# hunt step: only while pets exist (or fish)
if fish or pets non-empty:
    _boss_counters()                  # below; the boss never steers at prey
# wander (always, because the boss's hunt returns false)
phase 0: tvx = −1.5;  1: tvx = +1.5;  2: tvy = −1.5;  3: tvy = +1.5;  4..9: no change
vy steps 0.1 toward tvy; vx steps 0.1 toward tvx      (f32 arithmetic)
c1d4 += 1
if atk == 0:
    c1d8 += 1
    if c1d8 > 20: c1d8 = 0; if r%10 == 0: phase = r & 3
clamp x to [−10, 490], y to [85, 290]
x = f32(f32(vx / 2.0) + x) + shake
y = f32(f32(vy / 2.0) + y)
if inv > 0: inv −= 1
if grace > 0: grace −= 1
ix, iy = trunc(x), trunc(y)
(_alien_shoot: nothing for type 21)
_alien_animate()                      # below
if hp <= 0: _alien_death → _boss_death
```

`_boss_counters` (2968), each hunt tick:

```
clear = aliens empty and bil empty          # minis count as aliens
if clear:
    c1dc += 1
    if c1dc >= 300:
        c1dc = 0
        sel = r%6 + 4                       # 4..9
        x = r%450 + 20
        y = r%195 + 105
        if r%5 == 0: sel = 28               # remaster-only: the Abyss Jaw
        _spawn_selector(sel, x, y)
c1e0 += 1
if c1e0 >= 75:
    c1e0 = 0
    aliens.append(new_alien(boss.ix, boss.iy, 20))      # mini, §2.6 (3 draws). No event, no sound.
```

`c1dc` is **not reset** when the tank isn't clear; it only counts clear ticks. `_spawn_selector`: 4 Gus, 5 Destructor, 6 Ulysses, 7 Psychosquid, 8 Bilaterus (`create_bilaterus`), 9 Sylvester (type 1) at (x, y) plus Balrog (type 3) at (clamp(x+120, 20, 469), y); each spawn adds event `alien(kind)` (arrival sound + warp effect). Those aliens use their normal specs, except as noted in §2.6.

**Flag:** the `r%5 == 0 → Jaw` roll is remaster-only. Whether the original makes a 4th draw here is unknown; without it, sel 4..9 and the three draws above are the likely original shape.

The boss itself has **no attack**: it never steers at prey and never runs the contact test. It only summons. Pets die to the minis and summoned aliens.

#### Animation

`_alien_animate` (5038). `remaster`.

```
if face > 0 and vx < 0: turn = 10          # (face <= 0 or vx >= 0) false
elif face < 0 and vx > 0: turn = −10
turn steps 1 toward 0
(atk stays 0 for the boss)
if turn == 0: aphase = (aphase + 1), wrap >19 → 0; col = aphase / 2      # 10 cels, 2 ticks each
elif turn > 0: col = 9 − turn
else: col = turn + 10
if vx != face and vx != 0 and face != 0: face = vx
```

### 2.6 Minis (type 20) and summoned aliens while the boss lives

`new_alien`, `_alien_target` (4649), `_alien_contact` (4716), `_missile_target` (4688), `_alien_death` (5123). `remaster`.

- **Mini** (`ALIEN_STATS[20] = [0.8, 1.0]`): 80×80, hp 1. Ctor draws: `r&1` (vx ±3), `div = (r%5)/10 + 0.8` (0.8..1.2), `r%10` (phase). `grace = 40`, `inv = 30` (can't be shot for 30 ticks), delay 15. Spawned at the boss's top-left (`ix, iy`).
  Clamp x [10, 540], y [95, 370]. Steering uses half-size 40.
- **Prey while a boss exists**: every hunter (minis, Sylvester, Balrog, Gus, Psychosquid, Bilaterus heads) targets the nearest **pet** (squared distance between centres; fish come first but tank 5 has none). Destructor and Ulysses missiles target the **farthest** pet without a missile.
- **Contact** (only when `grace < 1`): pet centre within ±30×±30 of a mini's centre, or ±45 (x) × ±65 (y) for 160-px aliens → `_lose_pet`. Bilaterus heads: ±30×±30.
- **Missile hit** on a pet → `explosion` event, `_lose_pet`.
- `_lose_pet(p)`: drop its missile, remove it from `pets`, append its id to `pets_lost` (once), event `eaten` (sound `eat` + blood).
- **Deaths** while the boss lives drop **no diamond** (`_alien_death` adds the coin only when `boss == null`).
- Mini death effects (`big = true` for type 20): `n1 = (r&1) + 2` → burn 4 each; `n2 = r%3 + 4` → burn 6 each; `n3 = (r&1) + 2` → burn 6 each; event `snd_explosion4`; no dead-alien corpse.
- Other kinds: `big` only for Gus (4). Non-Gus kinds leave a corpse (§2.7).
- Unleashed Ulysses missiles (kind 1, redirected by a click) damage only `aliens`, **never the boss** (`_update_missile_core`).

### 2.7 Damage: the laser

`mouse_down` (1725), `fire_laser` (5323), `hit_alien` (5209). `remaster`.

A press (y > 75 in the view):

1. Coin hit test (rare on tank 5: no Niko pearls, no diamonds while the boss lives).
2. `_pet_click` (Amp's discharge / Walter): Amp's charge never fills on tank 5 (abilities are off), Walter isn't in `FINAL_PETS`. Effectively no-op.
3. **Boss present → `fire_laser(x, y)`**; return.

`fire_laser`: if y ≤ 40 return. Then **the boss**, then the first alien hit (stop at the first that returns "dead"), then the first Bilaterus hit, then the first missile click. If none of these produced a `laser` event: draws `r&1` (zz) and `r%10 == 0` (ricochet), event `zap`.

`hit_alien(boss, x, y)`:

```
if not (x > ax and x < ax+160 and y > ay and y < ay+160): return false    # ax, ay = float position
if inv > 0: return false                    # no damage, no laser event
hp -= weapon·3                              # = 30 with weapon 10 (Iris multiplier remaster-only)
draws: zz = r&1 != 0, rico = r%10 == 0; event laser
knockback (d = div = 2.0), zones by click point relative to the alien's top-left:
   L: fx < ax+60   M: ax+60 ≤ fx ≤ ax+100   R: fx > ax+100
   T: fy < ay+60   C: ay+60 ≤ fy ≤ ay+100   B: fy > ay+100
   L-T: vx = vy = +2.5d        M-T: vy = +3d        R-T: vx = −2.5d, vy = +2.5d
   L-C: vx = +3d               M-C: nothing          R-C: vx = −3d
   L-B: vx = +2.5d, vy = −2.5d M-B: vy = −3d        R-B: vx = vy = −2.5d
   (boundaries exactly as written: L uses <, the M/R split uses ≤ e2, the C/B split uses ≤ ay+100;
    the L column's T/C/B split is fy < ay+60, then fy < ay+100)
if hp <= 0: _alien_death (→ _boss_death); return true
inv = 10
```

So the boss takes at most one hit per 10 ticks: 5000 HP needs **167 hits, ≥ 1660 ticks (≈ 46.5 s)** of clicking. A click while `inv > 0` also tests the minis and other aliens.

**Pets never damage the boss** (§2.8).

### 2.8 Pets on tank 5

`update_pet` (3630), `_hunger_slot82` (829), `_fpet_ability` (4515), `_pet_counters` (3999). `remaster`.

Pets are bait: they swim, and the player protects them.

- Fish-shaped pets (`fpet`): the gate `_hunger_slot82` returns false on tank 5 (no chasing, no hunting) and `_fpet_ability` returns at once (no drops, songs, bombs, coins, shelter, charge). They only run idle swimming. Matches the original (`pet-*.md`: "not on tank 5").
- Stinky (0): skips its whole move step on tank 5. Clyde (5): never collects on tank 5. Rhubarb (14): skips its move step. Niko (1): no pearl timer.
- **Rufus (7): deviation.** The remaster still runs his alien chase on tank 5 (`_rufus_move`, targets `aliens` only, never the boss); while a boss exists his punch does **no damage** (just the `itchy` punch event). The original doesn't call his gate on tank 5 at all (`pet-rufus.md`).
- Pet wander rerolls still draw: `c198 > 20` (or at a wall) → `r%10`, and on 0 `r%3` (Rufus/Rhubarb `r%9`).
- Gumbo's "fish follow me" (`_gumbo_follow`) only affects fish; none here.

### 2.9 Boss relief ("boss gets weaker after losses")

`new_alien` (4609), `Profiles.record_final_boss_loss` (337), main `_play` (441). `remaster`, **possibly remaster-only**.

- Profile `relief` (0 on a new profile). On every loss of 5-1 where the boss had taken **more than 1000 damage** (`hp0 − hp`), `relief = min(21, relief + 1)`.
- At the boss ctor: `rel = clamp(relief − 1, 0, 20)`, `hp = hp0 = 5000 − rel·125`. So the first qualifying loss changes nothing; each later one takes 125 HP off, down to 2500 after 21.
- Nothing in `docs/re` mentions this. Check the original's kind-0x15 ctor before porting it; if absent, use a flat 5000.

### 2.10 Ending the battle

#### Boss death

`_boss_death` (3008), `_alien_death_effects` (5145), `_update_dead_alien` (5174). `remaster`.

```
boss = null
aliens.clear()      # erased silently: no death effects, no draws, no coins
bil.clear()
_alien_death_effects(boss):     # type 21, big = false
    n1 = r&1      → burn 4 each
    n2 = r%3      → burn 6 each
    n3 = r&1      → burn 6 each
    event explosion (sounds explosion + explosion1, 150-px explosion anim at x+80, y+80)
    dead_aliens += {x, y, vx 0, vy 0, type 21, col, flip = face >= 0, cnt 125, fade 1.0}
boss_defeated = true            # written, never read
unlock egg slot (action 11)
```

- **Missiles in flight are not removed**: a Destructor/Ulysses missile already homing on a pet still kills it after the boss dies, and that pet counts as lost.
- The corpse (`_update_dead_alien`, every tick until removed): `cnt −= 1`; below 105, `fade −= 0.02` (min 0); when `cnt % 5 == 0 and cnt > 50`: event `snd_explode`; when `cnt % 7 == 0 and cnt > 50`: **burn 16**; vx decays 0.03 toward 0, vy += 0.05 up to 2.0; x clamped [−10, 490]; moves by (vx, vy). Removed when `cnt < 1` (126 ticks). Drawn with `boss` row 0, cel `col`, 160 px, flipped by `flip`, alpha `fade`, plus 5 additive white copies while `cnt > 115` with alpha `min(1, (cnt−115)·20/255)`.
- Music: no threat and `alien_type` 0 → `"world"` → `"world5"`, which isn't in the remaster's music table, so **the music fades to silence** (remaster quirk).

#### Win

The player clicks the egg slot ($0): `egg_pieces` 3 → 4 → `_complete_level`: `money += pending coin value`, `won = true`, event `won` (sound `won`, then `applause` 0.6 s later). The view calls `level_done(true)` 0.8 s later. `update_board` stops on `won`.

#### Lose

`pets` empty while the boss lives → `over = true`, event `over` (sound `starved`). The view shows its generic **"Oops!"** dialog ("All of your fish have died!" + loss summary, button Retry → `level_done(false)`). Then main `_finish_boss(false)`: `record_final_boss_loss(hp0 − hp)` (§2.9) and a dialog **"THE PETS WERE DEVOURED!"** / "Cyrax had N hit points left." (N = trunc(hp)), buttons Try again (replay 5-1) / Main menu. The intermediate "Oops!" text is a remaster quirk; the original presumably shows its own game-over dialog.

#### After winning

main `_finish_boss` (544), `Profiles.complete_final_boss` (344), `ui/ending_screen.gd`. `remaster`.

- `saved = len(FINAL_PETS) − len(pets_lost)` (23 in the remaster; **18 for the port**).
- Profile: `final_boss_done = true`, `pending_final_boss = false`, **`presto = true`** (Presto unlocked), `final_boss_pets = max(old, saved)`, **`shells += 5000`**. (The remaster pays this on every win, replays included; the original instead goes to the Bonus screen when 5-1 is replayed, `bonus-screen.md`.)
- **EndingScreen** with `pets_lost = 23 − saved` (port: 18 − saved): a credits crawl. Background colour (25, 105, 195); text starts at y 540 and scrolls up 42 px/s; a click skips it; it ends when the last line passes y −20. Content in order:
  1. Congratulations block (JungleFever17outline heading, ContinuumBold14 lines, (215, 255, 255) over a ContinuumBold14outback shadow (0, 25, 102)), including the note that Angie sat the fight out.
  2. A comment chosen by `pets_lost`: 0, 1, 2–3, 4–5, 6–10 each have their own lines; **more than 10 adds nothing**. (Exact strings: `ending_screen.gd` lines 22–43; they look like the original's InterludeScreen text, so take the strings from the original's resources where possible.)
  3. "Thanks for playing" lines, then the cast: each creature with its animated sprite (sheet, row, size): guppy, carnivore, Starcatcher, Guppycruncher, Beetlemuncher, Breeder, Ultravore, the 7 aliens, Bilaterus (row 3), **Cyrax (`boss`, row 0, 110 px)**, pets Stinky … Presto, then the 4 store pets (or "?" for unbought ones), then the credits blocks. Sprite cel = `(ms/80) % cols`.
- Then a dialog "CONGRATULATIONS!" with the saved count, the 5000 shells and Presto's unlock → main menu.

The original instead shows the hatch screen with Presto (id 0x13, "awarded 5000 shells"), and its Continue/Menu goes to the InterludeScreen (`hatch-screen.md`, `profile.rs::finish_level`). Keep the original flow; the remaster's crawl is only a reference for the ending's content.

### 2.11 Drawing the boss and HUD

`_draw_alien` (1336), `ALIEN_SHEET[21] = "boss"`. `remaster`.

- Sheet `boss`: 10 cols × 2 rows of 160×160 (`sheets.json`). Row 0 = swim, row 1 = turn.
- Row/flip: `turn != 0` → row 1, flip = `turn > 0`; else row 0, flip = `face >= 0` (sprites face left). Cel = `col` (skip drawing if outside 0..9). Drawn 160 px centred at (x+80, y+80), position interpolated between ticks.
- Hit flash: while `inv > 0`, an additive white copy with alpha `min(1, inv·25/255)`.
- **Health bar, always for the boss** (other aliens only with Blip, never on tank 5): at (x+10, y+157), `healthbar` (127×15) cropped to width `clamp(trunc(127·hp/hp0), 0, 127)`, then `healthbartube_fixed` (127×15) over it.
- Mini: `minisylv` 10×2 of 80×80, same row/flip rules, 80 px, no hit flash.
- Warp-in: the `alien` event adds a warp effect at (x+30, y−40) for non-mini kinds (Bilaterus at (x−10, y−70)).
- HUD: only the egg slot (after unlock), label "Final Battle".

### 2.12 Sounds and music

`_consume_events` (629), `music_state` (3070), `audio_manager.gd` `MUSIC`. `remaster`.

| Event | Sound |
|---|---|
| warning (t = 275) | `warning` + 3 s alarm wash |
| boss arrives (`alien`, kind 21) | `evillaff` |
| summoned 1/2/3 · 4 · 5 · 6 · 7 | `roar` · `guffaw` · `interfer` · `roar2` · `roar3` |
| mini spawn | none |
| laser hit | `zap`, `hit`, plus `zzam` if zz, `ricochet` if rico |
| miss (`zap`) | `zap` (+ `zzam`/`ricochet`) |
| mini death | `explosion4` |
| other death / boss death | `explosion` + `explosion1` |
| boss corpse, every 5 ticks while cnt > 50 | `explosion` + `explosion1` |
| pet eaten | `eat` |
| missile launch | `missile` (Destructor) / `unleash` (Ulysses) |
| win | `won`, then `applause` |

Music (`music_state`): `"alien"` (`alien_o3.ogg`, loop offset 17.28 s) while `wave_timer == 1` or any alien/Bilaterus/boss exists; `"alien_intro"` (`alien_o0.ogg`) while `2 ≤ wave_timer ≤ 275` and `alien_type != 0`; otherwise `"world"` → `"world5"`, which has no file (silence). So: silence for the first 25 ticks, alien intro, then the alien song for the fight, silence after the boss dies. In Rust terms that's `Music::Alien` at t = 275-ish and `AlienFight` at t = 1, with no tank song for tank 5. What the original plays on tank 5 outside the fight is not known from this source.

### 2.13 RNG per tank-5 tick (in order)

1. `_step_wave`: t = 275 → 4 draws; t < 1 → boss ctor 2 draws.
2. Boss: `_boss_counters` (only once the 6-tick freeze is over): when `c1dc` hits 300 → `r%6`, `r%450`, `r%195`, `r%5`, then the spawned aliens' ctors (Bilaterus: its own spec); when `c1e0` hits 75 → mini ctor 3 draws. Then wander reroll: every 21st tick `r%10`, and on 0 `r&3`.
3. Each alien in list order: its own update draws (wander rerolls, shooting `r%50` intervals, missile ctor `r&3` per missile, death effects).
4. Bilaterus, missiles (each homing missile: `r%3`, and on 0 `burn 2`), dead aliens (`burn 16` on `cnt%7 == 0, cnt > 50`).
5. Pets in list order: wander rerolls and per-pet draws.

Between ticks, each click: boss hit `r&1`, `r%10`; alien hits likewise; a miss `r&1`, `r%10`.

---

## 3. Screen flow

### 3.1 Remaster flow

main `_on_level_done` (467), `_after_hatch` (563), `_play_bonus` (573), `Profiles.complete_stage` (225). `remaster`.

```
t-5 won (t = 1..4) → complete_stage: done += t-5, pending_bonus = t, profile level unchanged
  → HatchScreen (pet for t-5; for 4-5 the reward is "" → "Stage complete! No new pet this time.")
  → bonus round t (stage 6)              # remaster-only for t = 4
  → complete_bonus(t, shells): shells added, level = next tank's 1st level (after 4: remaster-only 6-1)
  → BonusResults screen → Story page (Story.unlock_for_tank) → main menu
... remaster tank 6 → bonus 6 → level = 5-1
main menu → Adventure → 5-1 directly (no pet screen) → win → EndingScreen → "CONGRATULATIONS!" → menu
                                                    → lose → "THE PETS WERE DEVOURED!" → retry / menu
```

BonusResults (`ui/bonus_results.gd`): title "BONUS RESULTS", "You collected / N Shells! / You now have M Shells.", the store offer (`Profiles.BONUS_STORE`: Brinkley 20000, Nostradamus 25000, Stanley 30000, Walter 35000, 4-pet limit 40000, 7-pet VT limit 45000) with Yes/No confirm, and "Click for Story Time". This is the remaster's version of the original BonusScreen, which Rust already has (`bonus.rs`, `bonus-screen.md`, prices `(n+4)·5000`).

### 3.2 What to do in the port (original flow, from `docs/re`)

| Step | Original (`docs/re`) | Remaster |
|---|---|---|
| after t-5, t = 1..3 | hatch → `NextLevel` → profile level 6 → **bonus round board** (`0x00537e20` instead of `PopulateLevel`) | same idea |
| bonus end | time up and coins gone, then counter `board+0x3f8` runs **100 more ticks**, then advance profile and record result, **BonusScreen** (`bonus-screen.md`) → Continue → `NextLevel(1,1)` → pet screen → next tank | ends at once (+0.8 s), BonusResults, story, menu |
| after 4-5 | hatch with **999 boss reveal** (`SOUND_EVILLAFF`, boss rising) → 5-1, **no bonus round** (`profile.rs::advance`) | no reveal, a bonus round 4, then the remaster-only tank 6 |
| 5-1 won | egg piece → hatch screen with Presto (+5000 shells) → InterludeScreen (ending) | EndingScreen, dialog |
| 5-1 replayed after completion | BonusScreen | ending again, +5000 again |
| 4-5 itself | nothing boss-related in the board code | nothing boss-related |

Rust today: `game.rs::next_level` skips the bonus board (advances past level 6 and shows the BonusScreen). To port: build the bonus board from §1, run it, then do the existing advance + BonusScreen after the 100-tick tail.

---

## 4. Deviations and open questions

1. **Bonus coin hit box** 72×72 vs a 32-px shell sprite (§1.3). Check the original's coin size on a bonus board.
2. **Bonus end tail**: the original waits 100 ticks (`board+0x3f8`) after the last coin; the remaster doesn't.
3. **Bonus music**: remaster order 58 (= remap `(0, 0x0d)`); `hatch-screen.md` mentions music (2, 54) for the in-place bonus conversion. Unverified which the normal bonus path uses.
4. **Bonus setup in the original** (`0x00537e20`): start bubbles, any bonus-round draws, initial money, HUD contents are not in `docs/re`; the remaster's version (money 0, no draws, no shop) is the only source here.
5. **Bonus round after tank 4** and **tank 6**: remaster-only.
6. **Boss relief** (§2.9): possibly remaster-only.
7. **Jaw roll** in the summon (`r%5`): remaster-only; whether the original has a 4th draw there is unknown.
8. **FINAL_PETS**: remaster 23 (with tank-6 pets 24..28); original 18 (ids 0..17). Use 18 and "of 18" counts.
9. **Rufus on tank 5** chases and punches (no damage) in the remaster; the original skips his gate on tank 5.
10. **Music on tank 5** outside the fight: silence in the remaster (`world5` missing); the original's choice is unknown.
11. **Lose dialogs**: the remaster shows its generic "Oops! All of your fish have died!" before "THE PETS WERE DEVOURED!".
12. **Win flow and replays**: original = Presto hatch screen → InterludeScreen; replays → BonusScreen. Remaster = ending crawl + dialog every time, +5000 shells every time.
13. The ending crawl's per-`pets_lost` text and thresholds (0, 1, 2–3, 4–5, 6–10, >10) look like the original's; verify against the original's InterludeScreen.
14. RNG parity in general: one stream, no shadow/bubble/global draws; the remaster's burn counts are best-effort mimicry.
15. `_boss_pet_target` (4634) is dead code; `boss_defeated` and `bonus_ticks` are written but never read.
