# Tank 6 (levels 6-1 to 6-5), from the remaster

Tank 6 is remaster-only content: the remaster's own sixth tank, which it calls "Tank 5" and plays
after tank 4's bonus round and before the final battle. It exists only under `rules.remaster`. The
Deluxe rules never reach it: `Board::start_level_with` only takes the tank-6 branch with
`rules.remaster`, and the Deluxe profile never moves to tank 6. `static`

Sources (decompiled GDScript, `Remastered/tools/functest/build/src/`): `native/tank6.gd` (the
creatures), `native/tank6_waves.gd`, the tank-6 branches of `native/native_tank.gd` (`start_level`,
`update_fish`, `_feed`, `_timed_drop`, `mouse_down`, `update_board`, `_reroll_selector`,
`_spawn_wave`, `SHOP`, `shop_price`, `_buy`, `purchase_unlock`), `shell/profiles.gd`,
`shell/game_data.gd` and `main.gd`. The remaster's tests are `src/t_50a_tank6.gd` (T1667-T1795,
helper `src/h_50_t6.gd`). `static`

Code: `crates/insaniquarium-sim/src/tank6.rs` (constants, creature state, geometry, pure
helpers), `crates/insaniquarium-sim/src/tank6_board.rs` (a child module of `board`: level start,
buying, the creatures' update, pearls, clicks, the dead-end check),
`crates/insaniquarium-app/src/t6_data.rs` (loads the geometry and hint lines). Tests:
`crates/harness/src/bin/remaster_functest/t50/tank6.rs`. `static`

## 1. Data loaded at run time

Tank 6's geometry and its hint lines are remaster content and are not in this repository. The app
(`--remaster-project` / `INSANIQUARIUM_REMASTER_PROJECT`) and the functest harness read them from
the decrypted remaster project at startup and hand them to the sim (`tank6::install_geometry`,
`tank6::install_texts`), once:

- `data/tank6_geometry.json`: per creature sheet (`bubblefin`, `coralback`, `bellconch`) the clip
  table (`frames`, `fps`, `loop` for swim, turn, eat, produce, hungry, dead), the mouth point per
  frame, the Coralback's three pearl slots per frame, the draw width and the Bubblefin's scale per
  growth stage. Points are in 320-px sprite-cell pixels.
- `data/lang/vi_tank6.json`: its keys are the English lines. Only the 64-bit FNV-1a hashes of the
  six tank-6 hint lines (ids 100-103, 108, 109) are in the code; the line whose hash matches is
  used, as `view_fx::LossTexts` does.

Without the project the sim uses a fallback table (the remaster's clip timing, every point at the
cell centre, no Bubblefin scaling) and empty hint lines, so the game still runs. `static`

## 2. Level start

`start_level` for tank 6 (`start_tank6`): two Bubblefin, each at x = r % 520 + 20, y = r % 265 +
105, made by `Tank6.make` (below). Their growth counter is 1; from stage 2 they start medium (`g` =
1, growth 4). Every shop slot is locked, then only the Bubblefin slot (12) unlocked; the tank-6
state is created; on 6-1 hint 100 is shown. Per stage 1-5: first wave selector
`[3, 28, 28, 29, 29]`, first wave timer `[5400, 5400, 5900, 7000, 8000]`, money
`[200, 200, 300, 400, 500]`. The level start returns there (no Deluxe tutorial or pet setup
beyond the pets). Confirmed by T0107-T0111 and T1667-T1671. `confirmed`

## 3. Shop

`Shop::adventure(6, stage)`: bays 0-5 hold Bubblefin (slot 12) $200, food quality $200, food
quantity $300, Coralback (13) $1000, BellConch (14) $10000 and the weapon $5000, then the egg
piece. The egg prices are tank 4's `[3000, 25000, 50000, 75000, 99999]` (scaled by difficulty like
the others). On 6-1 the BellConch and weapon bays are empty. Buying 12-14 pays and drops the
creature in from the top (`Tank6.spawn_bought`: x = r % 520 + 20, one more draw unused, then
`make` with y = 30, vy = r % 5 + 18, `imp_v` = r % 10 + 45). Buying a Coralback shows hint 102 on
6-1; from 6-2 it also unlocks the BellConch and weapon bays and shows hint 103
(`purchase_unlock(13)`). Confirmed by T1679-T1681, T1392, T0414-T0424. `confirmed`

## 4. Creatures

Bubblefin, Coralback and BellConch live in `Board::guppies` with their own `FishKind`s and a
`Fish::t6` record (`T6Fish`: growth `g`, clip, frame, action, pearls, BellConch state). The
remaster's field names map to ours as listed in `t50/tank6.rs`. `Tank6.make` is `new_fish` (6
draws, the next id) plus: Bubblefin reserve 600 + r % 200, stage 0; Coralback reserve 800 + r %
200, ceiling y 125, stage 2, each pearl slot waiting r % 357 ticks; BellConch reserve 1500, stage
2. The coin interval is 8 s (286 ticks). Seconds are converted with `round(s · 1000 / 28)`.
Confirmed by T1682-T1699. `confirmed`

### 4.1 Update

Each creature's update replaces the guppy's when `t6` is set (`update_t6_fish`, the remaster's
`update_fish` with its tank-6 branches): hunger (a Bubblefin uses the guppy's hunger and feeding,
then `bub_growth`; the others `Tank6.hunger`), swim modes unless seeking, the timers, the timed
drop only without aliens, damping, bounds, `Tank6.animate`, the move. After the coin pass,
`Tank6.update_board` runs (bubbles, pearls, BellConch digestion, stale pearl claims), then the
level is over if no fish is left or `dead_end` holds. Confirmed by T1672-T1677. `confirmed`

### 4.2 Hunger and steering

Coralback and BellConch: one reserve per tick without aliens (floor -1000), dead at < 1 (corpse
class 21 / 22, "starved" record), below 300 the hungry hint (108 / 109) once while no hint shows,
below 700 they seek. `steer` waits until `t1` > 2, then steps the speed toward the target from the
mouth (fixed steps; faster when the reserve is under 301). A Coralback claims the nearest free
nutrient bubble and eats it within 16 px (+600, cap 1100, eat action); a BellConch targets the
nearest ripe free pearl, claims it within 20 px and starts its bite. Confirmed by T1700-T1729
except the cheat and Brutal tests (§7). `confirmed`

### 4.3 Pearls and the BellConch

A Coralback with reserve ≥ 250 grows its pearls: a wait, then 20-30 s of growth (one draw), then
ripe (record `t6_pearl_ripe`, produce action). Eight ticks into a bite the BellConch eats the
pearl if still its claim (+450, cap 1600; digestion 10 s starts if idle; the slot restarts empty
with a new generation and a 0-6 s wait). Three pearls and digestion done start its produce
action; 9 ticks in it spits a pearl cluster (coin kind 21, $2500) at its mouth. Clicking a ripe
free pearl (within 11 px + slop of a point 8 px above it) pays $400 (counted as earned); a click on
any grown pearl is swallowed. The pearl click is tried before food is dropped. Confirmed by
T1730-T1769, except T1742's coin launch (§7). `confirmed`

### 4.4 Bubblefin

Growth: medium at 4 food points, adult at 10 (`grew` record, 10-tick flash); the first adult
unlocks food quality, food quantity and the Coralback and shows hint 101. A medium or adult drops
a silver or gold coin every 8 s (35 ticks while Meryl sings); an adult starts blowing a nutrient
bubble every 11 s once idle, the bubble appearing 9 ticks in, 24 px in front of its centre and 4
px above. A star potion counts as top-quality food and gives no nose. Bubbles drift toward y = 175
(up 0.22, down 0.6 per tick), sway, and pop after 15 s. Confirmed by T1745-T1754 and T1781.
`confirmed`

### 4.5 Animation

`Tank6.animate`: a turn clip when moving faster than 0.25 px/tick against the facing, else the
action's clip, the hungry clip under 300, or swim; the frame is `anim_t · fps · 28 / 1000` into
the clip (looped or held, a reversed turn when turning left), and one-shot clips end the action.
Confirmed by T1755-T1763. `confirmed`

## 5. Dead end and waves

`dead_end`: no Bubblefin, less money (coins on their way included) than a Bubblefin costs, no
bubble afloat and no pearl ripe or growing on a fed Coralback (other fish lists count as fish).
Wave selectors per stage (`Tank6Waves.reroll`): 6-1 always 3, 6-2 always 28, 6-3 28 or 4, 6-4 29
or 11 (`r & 1`), 6-5 29 / 30 / 8 (`r % 5`: 0-1, 2-3, 4). Selector 29 is a Jaw at A plus a Balrog
at B, 30 a Jaw plus a Destructor (its y forced to 280). Confirmed by T1770-T1792. `confirmed`

## 6. Game flow and the profile

Under the remaster rules (`profile.rs`): tank 4's bonus round leads to 6-1 (`complete_bonus`).
A won 6-x (`complete_remaster_stage`) is added to the `done` list; a first win records its pet
(`pending_hatch`: Momo 24, Iris 25, Taro 26, Riff 27, Puck 28) and opens 6-(x+1); 6-5 leads to
tank 6's bonus round (our level 6-6). That round has a token (`begin_bonus_t6`), its shells are
banked once (`complete_bonus_t6`), `pending_story` becomes 6 and, until the game is beaten, the
final battle (5-1) is next with `pending_final_boss`. Winning the final battle clears it. The hatch
screen's Continue clears `pending_hatch`. `done` records every won stage of tanks 1-4 too. The new
save keys (`done`, `pending_final_boss`, `pending_hatch`, `pending_story`, `t6_story`,
`t6_bonus_count`, `t6_bonus_run`) are written only once set, so older saves read and write as
before; `t6_ver` is the constant 1. The preview-end checks order tank 6 between tank 4 and the
final battle (`profile::play_order`). Confirmed by T2714 (its tank-6 fields), T2749, T2752-T2756,
T3751, T3753-T3757 and T3761. `confirmed`

## 7. Not ported

- The remaster's `qa_immortal_fish` cheat (T1678, T1704, T1709): skipped as remaster-only,
  as elsewhere. Brutal difficulty exists in the sim (`tank6-jaw-pets.md` §1) and T1710 runs.
- Tank 6's Story Time (the remaster's extension pages 33-39 and `t6_story`): after tank 6's bonus
  round our game goes to the menu (T3752 fails on its page).
- The replay dialog "Stage 5-x complete!" after winning a cleared 6-x again (T3758-T3760): ours
  shows the hatch screen again.
- Coins have no sideways launch, so the cluster's `vx_launch` is left out (T1742 fails).
- The Abyss Jaw (alien 28) and pets 24-28 are in `tank6-jaw-pets.md`. The Jaw comes from
  `new_alien(…, 28)` with its own stats and state. Taro and Momo act on the creatures through
  `t6_creature_starve_step`, `t6_starve_delta` and `t6_extra_tick` (§1.2 there).
- Angie does not revive tank-6 corpses (the remaster remakes them with `Tank6.make`).
- The tank-6 view (art, drawing, sounds) is not part of this package; the app falls back to the
  existing art. `static`
