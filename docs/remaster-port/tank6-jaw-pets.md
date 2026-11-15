# Tank 6: the Abyss Jaw and the tank-6 pets (remaster port)

The remaster's sixth tank brings a boss alien, the **Abyss Jaw** (alien type 28), and five
pets, ids 24-28: **Momo**, **Iris**, **Taro**, **Riff** and **Puck**. All of it is remaster
content. It exists only under `rules.remaster` and the Deluxe path is unchanged. This file
covers the Jaw (including the final-boss variant Cyrax can summon) and the pets. The tank-6
levels, shop, waves 28-30 and the creatures (Bubblefin, Coralback, BellConch) are in
`tank6.md`; §1.2 lists where the two meet.

Remaster sources: `build/src/native/tank6_jaw.gd`, `tank6_pets.gd`, and the tank-6 branches
of `native_tank.gd` (`new_alien`, `update_alien`, `_alien_death`, `hit_alien`,
`fire_laser`, `mouse_down`, `spawn_pet`, `presto_morph`, `update_fish`, `start_level`).
The tests are `src/t_50b_jaw.gd` (T1796-T1855) and `src/t_50c_pets.gd` (T1856-T1922), with
the helper `src/h_50_t6.gd`.

Code:

- `crates/insaniquarium-sim/src/abyss_jaw.rs` is the Jaw. It is a child module of
  `board`.
- `pets_t6.rs` holds the pets, also a child module of `board`.
- `t6_world.rs` holds the pets' board state, the aliens' tank-6 counters and Godot's
  `Vector2`.
- `t6_assets.rs` holds the run-time data (§1.1).
- The harness side is `crates/harness/src/bin/remaster_functest/t50/{h6,jaw,pets6}.rs`.

## 1. Board state and data

`static`

- **`Board::t6w`** (`T6World`) holds these fields. They are empty on every board that is not
  playing tank-6 pets:
  - the tank-6 pets;
  - Puck's cores (`None` until the first one drops, as the remaster's `st.has("cores")`) and
    the aliens that already left one;
  - his traps;
  - the tags of aliens made off tank 6.
- The creatures are `Board::guppies` with their `Fish::t6`. The nutrient bubbles and the
  one-time hint ids (100 and up) are in `Board::t6` (`tank6.md`). The Jaw's hints share
  that list.
- **`Alien::t6`** (`AlienT6`) holds an alien's tank-6 counters:
  - `id`, the remaster object id;
  - `jaw`, the Jaw's skill state (`a["j"]`, every key the remaster keeps);
  - `slow_t`, Riff's aura;
  - `par_t`, paralysis;
  - `iris`, the marked clicks left.
- **Alien ids.** The remaster gives every alien the next object id. The port did not, and
  giving them ids would shift the ids of everything made after them on tanks 1-5. So an alien
  made on a tank-6 board (`tank == 6`) takes `Board::take_id()`. Anywhere else, a pet that
  aims at an alien tags it with an id above 2^40 (`T6World::tag`), which never collides and
  leaves `next_id` alone.
- **Vectors.** Godot's `Vector2` is single precision. `V2` reproduces it in `f32`, and every
  position the remaster puts in a `Vector2` goes through it: the mouth, the aim, the dash,
  the suction pull, the pet centres and the trap spot. Plain GDScript floats stay `f64`.
- **Difficulty.** The Jaw reads difficulty code 3 ("the hardest", hp ×2.5).
  `Difficulty::Brutal` was added for it (`difficulty.rs`). `from_code` still maps only the
  Deluxe codes, so no menu can choose it yet.

### 1.1 Run-time data (never committed)

`static`

The following come from the remaster's sprite sheets:

- the Jaw's mouth point in each frame of each clip, and each clip's frame count;
- the creatures' body boxes and drawn widths, and the Bubblefin's stage scales;
- the pets' clip tables and attachment points.

These live in `<project>/data/tank6_geometry.json`. The Jaw's hint lines are the remaster's
text: the English keys of `data/lang/vi_tank6.json`. Both are remaster content.

Whoever has the decrypted project parses the files and calls `t6_assets::install` once:

- The app's loader `insaniquarium-app/src/t6_data.rs` does this, next to the creatures'
  geometry. The app calls it with `--remaster-project` or `INSANIQUARIUM_REMASTER_PROJECT`;
  the functest harness calls it with that variable or `<functest>/../../project`. Tests that
  need the data are skipped when it is missing.
- Hints are looked up by the FNV-1a hash of the English line. The sim commits only the
  hashes.
- Without the data, the mouth falls back to the body centre and the hints are empty. The
  sim stays free of I/O.

### 1.2 Where the pets and the Jaw meet the creatures

`static`

- A creature's remaster fields are the fish's (`tank6.md`): reserve is `hunger`, eat is
  `eat_timer`, the frame, stage, act and Taro's accumulator (`boost_acc`) are `T6Fish`.
- **Starving** (`_starve_step`): `t6_creature_starve_step` for a Coralback or BellConch
  (`Tank6.hunger`). It skips a point on Taro's skip ticks and takes one more every second
  tick on Brutal. A Bubblefin starves on the guppy path, so `t6_bub_hunger` first adds the
  difference between the two (`t6_starve_delta`).
- **Taro's boost** (`extra_tick`): `t6_extra_tick` is called from `_timed_drop`
  (`t6_timed_drop`, a Bubblefin's coin and bubble timers) and from `_update_pearls`.
- **Feeding.** Momo's pellet for a Bubblefin goes through `t6_feed_only`, the tank-6 `_feed`
  with `bub_growth`. His bubble for a Coralback gives +600 (capped at 1100) and starts its eat
  act.
- **The Jaw's prey** are the live creatures in `guppies`. Its swallow drops the creature's
  missile and removes it. Its beam kills through `t6_kill`: the corpse (`DEAD_CLASS` 20-22),
  "starved" and the sound.
- The test helpers make creatures with `Board::t6_make` (`Tank6.make`).

## 2. The Abyss Jaw

`confirmed`

T1796-T1855 pass with the data present, except T1808 (§4).

### 2.1 Creation and update

- **`new_alien(…, 28)`.** The Jaw has hp 300 (×2.5 on the hardest difficulty) and speed
  divisor 1.5. The ctor sets the usual delay of 15, grace 100 and the psychosquid timers.
  `JawState::new` then sets:
  - first skill after 250 ticks;
  - 6 pellets to choke (9 on the hardest);
  - beam width 65 (85);
  - beam 1400 px;
  - core-break threshold 9999.
- **`Board::update_jaw`** replaces the alien's own update. `update_alien_at` dispatches to
  it, and so does the final battle's alien pass. Each tick runs in this order:
  1. Paralysis (§3.4) freezes the Jaw. It is defeated if it reaches 0 health while frozen.
  2. The flash cooldown, the grace period and the entrance delay count down. It moves with
     cap 0 during the delay.
  3. On the hardest difficulty it regenerates 1 hp every 28th board tick, up to full.
  4. The core cooldown and the state clock tick, and Riff's slow factor is applied.
  5. The current state runs.
  6. The position is clamped to x −10..490 and y 85..290.
  7. Contact is checked.
  8. The animation advances.
  9. It is defeated at 0 health.

### 2.2 Movement and prey

- **Swimming.** The Jaw drifts toward the nearest prey's centre, offset 60 px ahead. It turns
  through the 10-frame turn clip, which plays in reverse toward the left. After the skill
  cooldown it starts a skill. With no prey it looks again in 2 s.
- **`_integrate`.** Speed is capped, multiplied by the slow factor and divided by 1.5.
- **Prey.** Normally the tank-6 creatures. While Cyrax is in the tank it hunts every pet
  instead: walking, fish and tank-6 pets, sorted by id. The pets are removed through
  `lose_pet`, which records the loss.
- **Contact.** While swimming, touching prey (|dx| < 45, |dy| < 65 from its centre) eats it.
  Then 14 ticks pass before the next bite.

### 2.3 Skills

- **Order.** On stage 2 of tank 6 the first skill is suction and the second the charge beam.
  Otherwise the skill is drawn from a bite/suction/charge/charge bag with the last skill
  removed once.
- **Bite.**
  1. A 20-tick warning while it holds still.
  2. A homing dash of 11 px/tick (14 on the hardest) that chains through prey.
  3. Recovery after its kills or after 39 ticks.
  
  In the final battle a bite aimed at a pet falls straight into recovery.
- **Suction.**
  - It lasts 161 ticks (136 on the hardest).
  - It pulls pellets 6.5 px/tick inside a 190-px cone (half-height 24 + 0.75 per px) and
    swallows them within 20 px. It ignores star potions and specials, and pellets beyond
    300 px that are outside the stream.
  - Creatures inside the cone are dragged toward the mouth (caps 5 and 4) and eaten there.
  - Swallowing `need` pellets chokes it for 29 ticks, then it is stunned for 71 ticks
    (46 on the hardest).
  - If it is not choked when the suction ends, it is gorged: it heals 3 % of its hp per
    pellet and goes straight to the charge.
- **Charge.**
  - It charges for 89 ticks (68 on the hardest, which fires twice with a 46-tick re-charge).
  - The aim tracks the nearest prey within ±0.6 rad and locks 25 ticks before firing.
  - The beam lasts 23 ticks and kills each prey whose body ellipse touches the lane (a
    creature's box from the sheet, a pet's fixed 28×22). A creature hit by the beam leaves a
    corpse ("starved").
  - Recovery takes 89 ticks (64 on the hardest), then the cooldown is 250-356 ticks.

### 2.4 Clicks, hints and defeat

- **Clicks.** A click within 20 px of the core (16 px ahead of the mouth) or of the mouth while
  it charges cuts the beam by 260 px, down to a minimum of 140, at most once per 5 ticks.
  `shoot` runs this before Cyrax and the aliens, as `fire_laser` does, so the same click also
  shoots the Jaw. While a Jaw sucks, a board click that would fire instead drops a free
  pellet inside the play area (`mouse_down`'s `suction_active` branch), and a click over the
  pellet limit refunds $5.
- **Hints.** Suction shows hint 104 ("Drop food into the suction stream…"), choking shows 107
  and gorging shows 110 as one-time hints. The charge line is a plain message.
- **Defeat.** "t6_jaw_dead", then the usual alien death: a diamond and a wreck. The wreck
  faces the way the Jaw last faced.

### 2.5 Final-boss variant

- Cyrax's summon draw `r % 5 == 0` (the 4th draw) now really summons the Jaw: `summon(28, …)`
  goes through `new_alien`, the warp and the roar.
- On tank 5 it hunts the pets (§2.2) with its own update.

## 3. The tank-6 pets

`confirmed`

T1856-T1922 pass with the data present.

### 3.1 Making and spawning

- **`t6_make_pet`** is `Tank6Pets.make`:
  - it takes the next object id and a fish's six draws;
  - y is clamped to 110..300; Puck sits on the floor at y 358;
  - div 1.1, reserve 9999, start cooldown 3 s.
- **Spawning.** `add_pet_at` creates ids 24-28 under remaster rules, after the two position
  draws, with no shadow draw. They go into `Board::t6w.pets`. A Presto-flagged one gets the
  360-tick recharge.

### 3.2 Updating

- **Update order.** The pets update in the remaster pet pass, interleaved with the walking
  and fish pets by id (`update_pet_pass`). The update is the remaster's `update_fish` for a
  pet:
  1. `engage`, which runs the cooldowns, the action clock, Puck's sinking and the ability;
  2. idle swimming when the pet is not busy;
  3. the fish counters, impulses, drift, clamps and edge turns;
  4. `animate`;
  5. the move (/1.1).
- **Steering** applies only every third tick, in fixed steps. Puck steers only sideways
  unless he wears a shell.
- **Animation.** A turn plays when the swim direction flips (reversed toward the left). Each
  action has its own clip (`clip_name`, `frames_of`). Attachment points come from the
  sheet's sockets and are mirrored when facing right.

### 3.3 Momo, Iris and Taro

- **Momo.**
  - He carries up to two leftovers: pellets, or nutrient bubbles that nothing has claimed.
  - While a fish is hungry he takes only pellets that have reached y ≥ 300, never pellets
    next to an eating fish, and nothing during a Jaw's suction.
  - While a Coralback is hungry he takes only bubbles older than 8 s.
  - He takes whichever of a pellet and a bubble is nearer.
  - He gives a pellet to the hungriest idle eater under 500 reserve. Eaters are guppies,
    Breeders and Bubblefins; the meal goes through `Fish::feed_only` or the creature hook.
  - He gives a bubble to the hungriest Coralback under 700 (+600, capped at 1100).
  - After each delivery he waits 2 s.
- **Iris.**
  - Every 20 s she throws a bead at the nearest unmarked live alien or Cyrax (never a mini).
    The bead flies for 12 ticks.
  - The target's next 4 player clicks do ×1.2 damage. `Alien::hit` uses up one mark per
    click; pet hits never do.
  - Every 9 s she rolls a 35 % chance to drop a diamond. She never does in the Virtual Tank.
- **Taro.**
  - He pulses every 3 s for 11 ticks.
  - Fish within 120 px skip starving on every 5th tick and get +0.3 production ticks per
    tick (`t6_skips_starve_at`, `t6_extra_tick`).

### 3.4 Riff and paralysis

- Live aliens within 150 px of Riff move at 80 % (`slow_t` ≥ 3, worn off one per tick).
- He chases the nearest alien that is not paralysed. Within 70 px he strikes, with a 12 s
  cooldown. 8 ticks into the strike the target is paralysed for 2 s if it is still within
  112 px.
- **Paralysis.** A paralysed alien skips its turn. Only its stun and slow wear off, and it dies
  if its health is gone (`t6_paralysed_turn`, wired into `update_alien_at` and the final
  battle).
- **The slow** scales the move step of every alien (`Alien::update_masked`) and Cyrax's
  (`boss_tail`) by 0.8.

### 3.5 Puck

- **Cores.** While a Puck is in the tank, a dying alien (not a mini, not Cyrax) leaves one core
  at its centre. The core sinks 1.8 px/tick to y 366 and goes after 25 s. Puck claims the
  nearest core by x, walks under it and picks it up once it has sunk to y ≥ 330.
- **Shells.** 9 ticks after the pickup he wears the core as a 15 s shell and swims freely
  (y 100..300). The shell acts by the core's alien type:
  - bite: 12 damage every 0.7 s within 80 px;
  - missile (5): 9 damage every 1 s to the nearest alien;
  - sniper (6): 28 damage every 2.5 s to the healthiest alien;
  - mender (7): +80 reserve every 2 s to eaters under 900;
  - vacuum (28): collects a coin within 200 px every 3 ticks.
  
  Combat shells pause while nothing is there to fight.
- **Traps.** Without a shell, Puck throws a stun trap 18 ticks ahead of the nearest alien that
  is not arriving: first after 5 s, then every 10 s, at most 2 out. A trap paralyses the
  first alien within 45 px for 3 s and does 15 damage; unused traps go after 9 s.
- **Damage.** A pet's hit (`_hurt`) skips corpses, flashing aliens and a healing
  Psychosquid.

### 3.6 Presto

- Presto in a tank-6 pet's form changes through `t6_presto_morph`. While it recharges it is
  refused with "recharging".
- What the pet carries is released: pellets drop at its middle and bubbles float again. A
  tank-6 form replaces the pet in place, keeping its velocity and getting a 360-tick
  recharge. Any other form is added as Presto's pick.
- `presto_change` routes to it when the Presto-flagged pet is a tank-6 one. A change from a
  classic form into a tank-6 pet goes through `add_pet_at`.

### 3.7 The final battle

- Under remaster rules the final battle's pets are 0-17, then 24-28 (`FINAL_PETS_T6`, the
  remaster's `FINAL_PETS`).
- The tank-6 pets keep their abilities on tank 5. Iris marks Cyrax, Riff slows him, Puck
  sets traps and Taro pulses.
- They are prey for the minis, missiles, Bilateruses and the Jaw: list code 6 in
  `pet_views`, `lose_pet`, `link_missile` and `target_pos`.
- They count for game over and for Cyrax's summons.
- The harness tests that empty the pet lists now empty `t6w.pets` too, as the remaster's
  `b["pets"].clear()` does.

## 4. Deviations and open questions

`guess`

- **T1808, third case.** The clamp grows with the remaster's 800-px wide tank. The port has
  no wide view, so the clamp stays at 490 and the test fails honestly.
- **Taro and classic guppies.** In the remaster, `_starve_step` and `_timed_drop` ask Taro
  about every fish. The port asks only for tank-6 creatures. A Taro next to guppies or
  Breeders does not slow their hunger or speed their coins. That would need a new field in
  the fish `World`.
- **Owning pets 24-28.** `PET_COUNT` is 29. A first win of 6-x owns its pet, as the
  remaster's `earned_pets` does from `done`. A save's `pets`/`chosen` lines list 29 flags only
  once a tank-6 pet is owned or chosen, so older saves load unchanged. Reading a save also
  derives the flag from a won 6-x. The remaster pet screen's bubbles 24-28 sit at
  (213, 41 + 83·k), from `slot_pos`. The Virtual Tank's sit at (258, SLOT_Y[k]), from
  `_pet_slot_of`.
- **Not drawn yet.** The app draws no bubble, icon or card text for pets 24-28: the art and
  the description lines are remaster content the port doesn't load. The pets can still be
  clicked and chosen. Presto's dialog keeps Deluxe's 24 buttons, while the remaster offers a
  popup menu of every earned pet.
- **T552 and T756** (the final battle left alone) now see the tank-6 pets and their events.
  They still fail on causes outside this package: the minis' timing and the Itchy events.
