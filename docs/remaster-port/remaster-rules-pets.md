# Remaster rules: pets, aliens and missiles (WP4)

Status: the claims here are **`static`**. They were read from the decompiled GDScript of the Godot
"Insaniquarium Remaster" (`native/native_tank.gd`, called NT here) and checked against the
remaster functest suite (`remaster_functest`). None of it is traced against the original binary.
The Deluxe behaviour stays the default path and is described in `docs/re/` (`traced` there).
Every change below is guarded by `rules.remaster` (or a flag the board copies in from it) and
marked `// remaster: Cxx` in the code. This file covers package WP4; the switch itself, the
update order and the shared test hooks are in `remaster-rules.md`.

## 1. Flags the board copies in

Entities can't see the board's rules, so the board copies the flag in. `static`

- `Pet::remaster`: set in `add_pet_at`. `Pet::tank5` and `Pet::boss` are set only for the
  length of one update: tank 5, and "the final boss exists".
- `Alien::remaster`: set before each alien update.
- `Missile::remaster`: set by `Missile::remastered()`, which also resets the cel to 0. It is
  used wherever the board makes a missile or a ball.
- `PetCtx::remaster` and `PetCtx::level_ticks` (the remaster's `board["tick"]`): passed to
  the fish pets' update. The Virtual Tank passes `false` and `0`.

## 2. Fighter pets and punches (C11, C28)

- The remaster logs one "itchy" event for every fighter hit, but Deluxe throttles PUNCH sounds.
  So the board now records each hit in `Board::punch_marks`: the sound index, and whether
  PUNCH played. The record covers Rufus's hits (gap 10), Itchy's stabs (11), and Gash's bites
  and head bites (9). It is only an observation: the sounds don't change. `static`
- In the remaster, the punch comes before the kill (`kill_alien` / `bilaterus_out`). `static`
- While the final boss exists, the remaster blocks fighter damage: `static`
  - Rufus deals no damage.
  - Itchy's stab and Gash's bite don't land, and there is no punch.
  - Rufus's animation skips the punch wind-up (the +4 cycle) and uses the move cycle instead.
- On tank 5, Stinky doesn't wander. Rhubarb doesn't snap, target or drift. `static`
- On tank 5 the walkers get the real alien list and `has_aliens`. Rufus's hits on tank 5
  punch, but they only do damage when there is no boss. `static`

## 3. Walking pets (C26, C27, C30)

- **Niko (C26):** a constructed Niko keeps his position. When he is spawned (no position
  given), his spot comes from the tank: `static`

  | Tank | Position |
  |------|----------|
  | 1    | (96, 250) |
  | 2    | (175, 163) |
  | 3    | (145, 260) |
  | 4    | (67, 185) |
  | 5    | (160, 176) |

- **Slow pets (C27):** the remaster has no ×5 slow divisor, in either `update` or `advance`.
  `static`
- **Presto (C30):** `static`
  - The remaster doesn't sink Presto.
  - A form Presto changes into keeps its constructor position, so walker forms get their
    floor y.
  - A change never undoes the shelter or the Seymour count. Leaving Wadsworth keeps
    `shelter` set. Leaving Seymour adds one to `Board::seymour_left`, and coins stay slow
    while that count is above 0. This happens in both `presto_change` and `presto_revert`.

## 4. Walter (C29)

- **Click:** a click hits Walter's full 80×80 widget and runs `walter_click`. It plays the
  punch sound only when he actually punched. `static`
- **Punch gates:** he punches only if he isn't eating, has no glove out, isn't tired, and
  isn't turning. `static`
- **Facing:** vx < 0 faces left, vx > 0 faces right, and otherwise his facing ≥ 0 decides.
  `static`
- **Glove:** the glove appears at (wx − 20, wy) when he faces right, or (wx − 60, wy) when he
  faces left. `static`
- **Tiring:** off tank 5, every punch counts. After the 5th he is tired for 360 ticks, and the
  count and his mode reset. `static`
- **Glove hits:** these are the remaster's `_glove_update`. `static`
  - Each target's centre comes from its widget size: Ultravores are 160; Amp is 160 × 80.
  - Targets are taken in insertion order: guppies, carnivores, Ultravores and Beetlemunchers,
    sorted by sequence number, then the fish pets except Prego and Walter himself.
  - Power is 5 for Vert, Shrapnel and Amp, and 10 for Nostradamus.
  - The knock-back flip is drawn from the board stream.
  - There is no Presto age rule.
- **Tank 5:** Walter runs his animation only (the glove isn't updated there). The final-battle
  click uses the same Walter path once coins have been checked. `static`

## 5. Fish pets (C31, C32, C33)

- **Brinkley (C31):** `static`
  - He digests for 108 ticks. The timer counts down in an else branch, so he doesn't chase on
    the tick it runs out, which leaves 109 ticks between meals.
  - He has no extra sink of his own.
  - `brinkley_ate_with(.., remaster)` sets the timer.
- **Stanley (C32):** the pick is split out as `Fish::stanley_intercept`, which the update and
  the tests both call. `static`
  - In the remaster he also sees kind-1 missiles, and the board passes him their fish.
  - He ranks missiles: batted kind 1 (`MissileView::bounced`) first, then kind 1, then kind 0.
    Within a rank, the missile closest to its fish wins, and a higher rank always takes over.
  - His rest roll comes from the board stream.
- **Stanley's ball (C32):** `static`
  - The ball steers at 0.2 / 0.6.
  - On the tick it hits, it bounces (÷1.5, reversed) and doesn't move.
  - There is no gravity and no launch countdown.
  - A bounced ball is removed once it has moved out of bounds.
  - It is removed at once if its alien is gone.
- **Nimbus (C33):** `static`
  - He doesn't chase at all while an alien is in, and his divisor stays 0.5.
  - When the target is far below him he climbs by 0.3, not 0.6.
  - He makes one toss per tick: a coin if one is in reach, otherwise a pellet.
  - A tossed coin is replaced in place by its rising kind, with vy −1.
  - A tossed pellet is a new pellet in the old one's place, flagged as tossed. It uses one
    draw, has no limit check and no sound, and doesn't move until the next tick.
  - He also sees and tosses pearls (kind 15, not the "Recharging..." text) and Meryl's notes
    (kind 16). Ours live in `Board::pearls` / `Board::notes`, so his `PetCtx::coins` is the
    coins, then those pearls, then the notes, in list order. A tossed pearl or note is made
    anew in its own list where it was, kind unchanged, vy −1, so its life starts over
    (T1017). `static`
- **Wadsworth (C33):** `static`
  - Any flying missile counts as danger.
  - When he isn't turning, his cel is `level_ticks / 3 mod 10`.
- **Blip (C33):** a Blip that Presto made never scans. `static`
- **Blip's scan (C21):** he scans once a level (`Board::blip_done`) once the level clock is
  past 200, whether or not any bay is still hidden. Every slot joins the shop's `unlocked`
  set, bay or not (T0956, T0957). Deluxe keeps "a positioned slot is still hidden".
  `static`
- **Prego:** in the last 219 ticks before a birth a reversal stops her (vx 0). The remaster's
  `_animate_pet` then turns her face by the speed it read before the stop, so the next
  tick's swim is not a reversal again (`Fish::finish_prego_rules`; T0947). Deluxe keeps the
  face. `static`
- **Meryl:** `new_fish_pet` clears her blink flag, so her first cel-0 tick draws the blink
  roll (T0171, T0953, T1030). Deluxe starts with it set. `static`
- **Ability counter (C34):** `_fpet_ability` counts `drop_cnt` up on every calm tick, even
  for the pets without a timed ability. For Seymour, Presto, Gumbo, Itchy, Angie and Nimbus
  we count `coin_timer` the same way (`Fish::update_fish_pet`); nothing reads it
  (T0958–T0963). Wadsworth (id 9) is skipped there, as in the remaster. Blip, Brinkley,
  Walter and Stanley count it too; Stanley's counts twice a tick with no aliens (T0184,
  `remaster-core.md` §5). `static`
- **Amp (C33):** Amp's diamonds appear at each guppy's own corner, without the +15/+10
  offset. `static`
- **Pets' food (C33):** the remaster's food pass runs before the pets, so these pellets don't
  move on the tick they are made: `static`
  - Zorf's pellet;
  - Nostradamus's potion.

## 6. Aliens and Bilaterus (C35, C36)

- **Gus (C36):** the remaster has no −15 HP / cooldown-10 hook for Gus. `static`
- **Mini's eat box:** the ±30 box applies only to the boss's stand-ins (kind `Itchy`). Other
  aliens use the common 45/65 box. `static`
- **Dead aliens:** a dead alien drifts with `drift_with(true)`, so it stops at the floor after
  its move. `static`
- **Bilaterus head (C35):** the head's 0.1 wander approach steps y first
  (`approach_down_first`). `static`
- **Bilaterus head deaths:** each head's death is an "explosion" event with no sample gate
  (`_bil_head_dies`), so EXPLODE + EXPLOSION1 play for both heads even a tick apart
  (`Board::bilaterus_out`; T1003). Deluxe keeps the 3-tick gate. `static`
- **Laser hit:** `hit_alien` makes no effect-shot draw; only the 2 zap draws (`zz`, `rico`)
  follow (`Board::shoot`; T0543–T0549, checked by per-tick draw counts). Deluxe keeps the
  `EffectShot` draw. `static`
- **Alien warning (C07-like):** the remaster's "warning" event only flashes the tank red and
  plays the sound; no warning line is shown, including the final boss's "FINAL BOSS OF DOOM
  APPROACHING" (`Board` wave 275, `final_battle.rs`; T3045 hint). `static`

## 7. Waves (C38)

- **Countdown pause:** the countdown pauses while aliens are in or the boss exists. Missiles
  don't pause it. `static`
- **Shake:** at countdown 30 the shake is 30, except on tank 5. There is no sneeze. `static`
- **Re-roll:** the re-roll for kinds 3–5 is `odd | 6`. Deluxe keeps `(!odd & 1) | 6`.
  `static`

## 8. Missiles (C37, C39)

- **Creation (C37):** volleys, kind-1 shots and Stanley's ball all draw from the board stream.
  `static`
- **Update (C39):** missiles of kind ≤ 1 go through `update_missile_remaster`. `static`
  - A missile whose target is gone explodes.
  - A batted kind 1 that reaches an alien's box (ix + 30..140, iy + 10..150) does 30 damage,
    sets the alien's cooldown to 10 and explodes. It kills the alien if that brings it to 0.
  - An explosion's sweep kills guppies, carnivores, Ultravores and Breeders in insertion
    order. Each victim's own missile is dropped first.
  - When a missile hits its fish, it explodes first and then kills the fish.
  - A missile in flight makes smoke draws (`r % 3 == 0`, then 2 more). Batted and shot-down
    missiles make none.
  - Homing: the launch timer counts down first, then the missile steers, clamps, moves and
    animates.
  - A batted kind 1 is removed outside x −20..580 or y 45..380.
  - A shot-down missile stays where it is.
- **Click (C39):** a click on a kind-1 missile goes to `Missile::click_bat`. The click lands
  in x + 10..70. Once the launch timer is below 1, the missile is batted: v = (click − middle
  − 40) / −5, at least ±1. The missile keeps its fish link. `static`

## 9. Test hooks added

- `Board::update_missiles_only`: the missile pass alone. `static`
- `Fish::walter_click(tank5)` and `Board::walter_click_remaster`. `static`
- `Fish::stanley_intercept`: Stanley's pick alone, the remaster's `_stanley_intercept`.
  `static`
- `DeadAlien::drift_with(floor_after)`. `static`
- `Board::punch_marks`. `static`
- `Board::seymour_left`: the remaster's `seymour` count is the live Seymours plus this.
  `static`

Harness tests changed because they asked a different question than the remaster test:
`static`
- T0953: the remaster's watch updates only Meryl, so its note keeps its spawn y; we compare
  the note's spawn y with her final y.
- T0956, T0957: the remaster's `unlocked` set (with the guppy slot from `new_board`), not the
  revealed bays.
- T3262: the remaster test feeds the view only the "alien" record, so the Bilaterus RATTLE
  (its own "rattle" record from `create_bilaterus`) is left out of the arrival's sounds.
- T0543–T0549: the scripted run's feed click also runs on non-shooting ticks while an alien
  is in, as in the remaster script (where it fires the laser).

## 10. Known gaps

- **Nimbus and pearls:** a tossed Niko pearl loses nothing in our model, but in the remaster
  the new coin has no `owner`, so Niko's "pearl taken" flag is not set when it is collected.
  Not mirrored. `guess`
- **Ability counter:** the other fish pets keep their own meaning of `coin_timer`; only the
  six pets above count the remaster's idle `drop_cnt`. `static`
- **Blip:** the remaster unlocks all 12 bays. Our lab boards only have the slots they stock
  (T0956, T0957). `static`
- **Swim drift:** Meryl's swim (T0171, T1030, T0953) and Prego's long-run position (T0947)
  still drift. This is likely C34 (the fish-pet idle counter). `guess`
- **Gash explosion sound:** the second boss-head explosion sound is throttled in our sound
  model; the remaster logs every event (T1003). `static`
