# The remaster ruleset: fish creatures (package WP3)

Status: the claims here are **`static`** unless a section says otherwise. They were read from the
decompiled GDScript of the Godot "Insaniquarium Remaster" (`native/native_tank.gd`, called NT
here) and checked against the remaster functest suite (`remaster_functest`; the tests named are
the ones that now match). None of it is traced against the original binary. Each change is behind
`Rules::remaster` (or a `remaster` flag passed down from it) and marked `// remaster: Cxx` in the
code; the Deluxe path is unchanged. The core loop, RNG and test hooks are in `remaster-rules.md`.

## 1. How the flag reaches the creatures

`static`

- `fish::World::remaster` is set from `Board::rules.remaster` wherever the board builds a
  `World`. The Virtual Tank board (`virtual_board.rs`) sets it to false.
- `Starcatcher::update_remaster` and `Guppycruncher::update_remaster` sit next to the Deluxe
  `update`. `Board::update_starcatcher_at` / `update_guppycruncher_at` pick one by the rules.
- `DeadFish::update_with(remaster)`, `Food::update_with(remaster)`, and the corpse makers
  `DeadFish::starcatcher(s, remaster)` / `guppycruncher(g, remaster)` take the flag as a
  parameter. `update()` without it is the Deluxe behaviour.

## 2. Hunger flash (C25)

`static`; T0136, T0137.

The remaster's `_hunger_flash` runs at the start of every update of a fish, Starcatcher or
Guppycruncher (`fish::hunger_flash`). It compares the hunger now with the hunger at the start of
the previous update (`hunger_prev`, the remaster's `rprev`; the first update compares with
itself):
- falling through 304 (now ≤ 304, before > 304, and less than 5 lower) starts the hungry flash at 1;
- a jump of more than 50 to 301 or more starts the fed flash at 5. Any big meal counts, even when
  the fish did not look hungry;
- then the flash takes its step in the same call: up to 5 and off, or down to 0.

So the hungry flash shows 2 in the update after hunger reached 304, and a meal shows 4 in the next
update. The Deluxe fade (set on the trigger tick, fed fade only from a hungry look) still runs
inside `Fish::update`, but under the remaster rules its result is replaced by the flash.

## 3. Starcatcher (C14, C15)

`static`; T0556–T0558, T0569–T0580, T0587.

- **Ctor.** `Starcatcher::new(x)` is the ctor alone: y = `r % 5 + 360`, the divisor
  (`[2.7, 2.5, 2.6][r % 3]`), hunger `r % 200 + 900`, mode `r % 10`. A bought one is the x draw,
  then this ctor, then y 65 (unchanged). The ctor matches the Deluxe re-creation in
  `docs/re/objects/starcatcher.md#re-creation`.
- **Update** (`update_remaster`, NT `update_penta`):
  - the flash (§2);
  - hunger −1 when no alien or Bilaterus is in, floor −1000;
  - starving at hunger < 1: it dies, and **the rest of the update does not run**. There is no
    re-roll draw that tick. Deluxe runs the rest of the update;
  - the star chase and the swim modes, as Deluxe;
  - **animation (C14):** at |vx| ≥ 1 a 40-step phase moves ±1 by direction and cel = phase / 4;
    slower, a 20-step phase always moves +1 and cel = phase / 2. Deluxe has it the other way
    round.

## 4. Guppycruncher (C13, C15)

`static`; T0163, T0590, T0592–T0594, T0599, T0601–T0611, T0615.

The remaster's grubber is its own creature, not a Starcatcher copy. `update_remaster` (NT
`update_grubber`):
1. The flash, the hunger step and the starving rule, as the Starcatcher (§3).
2. Below hunger 900 it seeks (`Guppycruncher::seek`, public for the tests):
   - **Prey:** the nearest baby guppy (stage 0), by the squared distance between the 80 × 80
     centres.
   - **Steering** every 5th update, against the prey's corner x `tx`, with the mouth at x + 40.
     Starving (hunger < 301):
     - mouth > tx + 48: −1.5 (if vx > −4);
     - mouth < tx + 24: +1.5 (if vx < 4);
     - mouth in tx + 24 … tx + 48: ±0.8 toward tx + 36 (cap 2.5).

     Hungry: ±0.8 outside (cap 2.5), ±0.6 inside (cap 1.5).
   - **Leap:** on the floor (y ≥ 355) with the prey's x box over its centre and its centre y
     inside (prey y − 20, prey y + 240 − 80), vy = −14.
   - **Bite:** the first baby guppy with the centre in (gx, gx + 80) × (gy + 10, gy + 70). It
     gives +1000 hunger (cap 1400) and bite animation 12, and the guppy leaves (its missile goes
     with it). Otherwise, with one in (gx, gx + 80) × (gy − 20, gy + 160), the mouth opens (20).
3. When not seeking: the swim table mode → target vx `{0: −0.5, 1: 0.5, 2: −1, 3: 1, 4: 0, 5: 0,
   6: −2.5, 7: 2.5}` (8 and 9 keep the last one), and vx ±0.1 toward it.
4. The re-roll (every 21 updates or at x ≤ 10 / x ≥ 540) happens only while the bite animation
   is 0: `r % 10 == 0` then mode = `r & 7`.
5. **Beetle:** only while no alien is in, the drop counter counts up; at its interval a Beetle
   appears at (ix + 4, iy − 10) (§6).
6. Walls x 10 … 560, floor 355 (vy 0 there), the splash bubbles and the ceiling 95, edge braking,
   gravity 0.4 above 355, the bite animation −1. Then cel = (phase + 1 mod 20) / 2 and the move.

`Guppycruncher::new(x)` is the ctor alone (5 draws, y on the floor, as §3 plus the drop interval
`r % 200 + 300`).

## 5. Corpses and revival (C16, C17)

`static`; T0301, T0302, T0315, T0320–T0332.

- A Starcatcher's or Guppycruncher's corpse starts from the body's own vy with the usual rule
  (vy − 2 at y ≥ 115 and vy ≥ −3, else vy − 1). Deluxe starts it from vy 0
  (starcatcher.md#death, `traced`).
- A Guppycruncher corpse (class 9) rests like a Starcatcher's: its age counts below y 365, and it
  stops at y 370.
- Angie's revival (`Board::update_dead_fish`) under the remaster rules:
  - guppies (classes 0–4) keep the ctor's vx and facing;
  - Carnivores (5), Ultravores (6) and Beetlemunchers (7) are rebuilt from their ctors with vx ±1
    by the corpse's facing;
  - Starcatchers (8) and Guppycrunchers (9) come from their ctors (§3, §4): x kept, y on the
    floor;
  - Breeders, as before.

  Under the Deluxe rules classes 5, 7, 8 and 9 still do not come back (TODO in the code).

**Deviation:** the remaster appends a revived Starcatcher or Guppycruncher to its fish list twice:
the ctor appends it and the revival appends it again, so the one object updates twice per tick.
We add it once. T0328 and T0329 differ only in `tank_entries`.

## 6. Beetles as coins (C22, C24)

`static`; T0466, T0599, T0618, T0619, T0621, T0671, T0675, T0676.

The remaster's Beetle is a coin of kind 20, worth $150 (`Coin::value`). Under the remaster rules,
a Guppycruncher drops `Coin::new_bug` (kind 20, vy 1.0) instead of a `Larva`:
- an uncollected one rises at its vy each update (no spin, no age);
- it is removed above y 64;
- it is kept at x ≤ 530;
- a click collects it like any coin.

Deluxe keeps its `Larva` objects. Kind 21 (the tank-6 pearl cluster) is remaster-only (T0467
skipped).

A Beetlemuncher under the remaster rules hunts these coins (`Fish::chase_beetle`, NT
`_gekko_seek`):
- **Target:** the nearest uncollected kind-20 coin, by `(coin corner + 20) − widget centre`
  (integers).
- **Steering** every 3rd update, from the mouth (ftol(x + 40), ftol(y + 45)) against the coin
  corner (tx, ty).
  - Horizontal: the thresholds are tx + 40 / 32 / 38 / 34 / 36. Starving (< 301) uses steps
    1.3 / 0.2 / 0.05 with cap 4. Hungry uses 1.0 / 0.1 / 0.05 with cap 3.
  - Vertical, starving: ±1.3 toward ty + 36 (cap 4).
  - Vertical, hungry: ±1.0 outside ty + 33 … ty + 39, ±0.5 inside toward ty + 36 (cap 3).
- **Bite:** the mouth (x + 40, y + 40) in (cx + 18, cx + 54) × (cy + 18, cy + 54) eats the coin:
  +700 hunger (cap 1000), bite animation 8. In (cx − 4, cx + 76) × (cy + 6, cy + 66) the mouth
  opens (20). There is no chomp-variant draw.

The app does not draw kind-20 coins yet (it did not draw Larvae either).

## 7. Food pellets (C18)

`static`; T0336–T0340.

- `Food::new(x, y, motion)` is the ctor alone (the remaster's `new_food`): level 0, edible after
  20 ticks, vx 3 for motion 2 and −3 otherwise, vy −2, one draw. `new_pellet` and `new_thrown`
  are this ctor plus `AddFood`'s overrides (delay 0, the level). They are unchanged for motions
  0–2.
- Under the remaster rules, a pellet that sinks past y 410 is **not** put back at 410. It rests
  where it is (410.5 for a 1.5-px step) while its 15-tick fade runs.

## 8. RNG draws (C02, C04)

`static`; T0406, T0632. Eight of the nine scripted runs T0541–T0549 now match the remaster's
draw count at tick 300; T0542 (1-2) does not.

- **Meals:** the slurp makes no `r % 5` variant draw. This covers a guppy's or Breeder's pellet
  and a guppy's potion. The sound still plays, as variant 0.
- **Nose:** the nose Nostradamus makes from a potion makes no shadow draw.
- **Beetle:** a Beetlemuncher eating a Beetle makes no chomp draw.

## 9. Single-step hooks for the functest (C10)

`static`

The remaster's tests call one helper of the fish update. These `Fish` methods run the same piece
of ours alone:

| Hook | Remaster helper | Tests |
|---|---|---|
| `Fish::hunger_only(env, w)` | `_hunger_slot82` / `_breeder_hunger` | T0285 |
| `Fish::eat_test_only(w)` | `_eat_test` / `_breeder_eat_test` | T0371, T0375 |
| `Fish::feed_only(food, w)` | `_feed` | T0396–T0398, T0406 |
| `Guppycruncher::seek(guppies, out)` | `_grubber_seek` | T0594 |

The harness `Tank::with_world` runs a closure with the world one fish update sees. The
Starcatcher and Guppycruncher tests (t20/a.rs) now go through `Board::update_one_fish`, so they
get the board's handling too: the star coin, the Beetle coin, the corpse.

## 10. Deviations and open questions

- The revived Starcatcher or Guppycruncher listed twice (§5). `static`
- Guppycruncher deaths still have no message chain (`HINTS_CRUNCHER_DIED`, cause C19, package
  WP2). `static`
- The remaster works in f32 (`f32()` on every speed and position update); we stay in f64. The
  functest's 1.5e-4 tolerance hides the difference over the tested spans. `guess`
- T0543 (a scripted 1-5 run) got worse: its draw count now matches the remaster's at tick 300.
  Its later course (the alien phase) differs for other causes, and the game-over it used to match
  no longer happens. `guess`
