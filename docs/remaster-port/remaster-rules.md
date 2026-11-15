# The remaster ruleset (`Rules::REMASTER`)

Status: the claims here are **`static`**. They were read from the decompiled GDScript of the Godot
"Insaniquarium Remaster" (`native/native_tank.gd`, called NT here) and checked against the
remaster functest suite (`remaster_functest`). None of it is traced against the original binary.
Where the original differs, the Deluxe behaviour is kept under `Rules::CLASSIC`/Deluxe rules and
is described in `docs/re/` (`traced` there). This file covers the core loop and RNG (package WP1).
Other packages add their own files.

## 1. The switch and who uses it

`board::Rules { classic, remaster }` is on every `Board`. Each departure from Deluxe is guarded
by `if self.rules.remaster` and marked `// remaster: Cxx` (Cxx is the cause id from the
functest's diff analysis). Without the flag, the Deluxe path is unchanged, and the replay and
trace tests check that. `static`

- `Game::rules` is set once (`Game::new_with`) and passed to every board the game creates:
  - adventure levels (`level_board` → `Board::start_level_with`);
  - bonus rounds (`BonusRound::rules`);
  - the final battle;
  - the Virtual Tank board (`open_virtual`).
- Saved levels record the rules: `LevelLog::rules`, written as a `rules=<classic> <remaster>`
  line. A resume replays its inputs under the same rules. A log without the line loads with the
  default rules.
- The app (`openinsaniquarium`) picks the rules from Options → **Remastered** (saved as
  `remastered=` in `settings.txt`; on by default, so `Rules::REMASTER`). Off gives `Rules::default()`
  (Deluxe) and the original difficulty. A change applies to new levels and screens; a running level
  or Virtual Tank keeps the rules it started with until it is left. `--rules deluxe|remaster`
  overrides the setting for one session; any other value exits with status 2. `--difficulty`
  overrides the difficulty either way.
- The remaster functest builds its boards with `reg::RULES` (classic and remaster both on). The
  Deluxe replay and trace tests keep their own rules.

## 2. RNG draws (C01, C02, C04)

There is one stream (`Board::rng`), the same MT19937 as Deluxe's. The remaster leaves out some
of Deluxe's draws and adds others. `static`

### 2.1 Level start (C01)

`start_level_with` makes no light-band draws (Deluxe draws 3 × `r % 640`). The tank 2-3 wave
table draw comes after the starting fish rather than in the shop setup
(`Board::tank_2_3_wave_table`). Pets, then fish, then the wave kind: the same order as NT
`start_level`. `static`

### 2.2 Shadows and splashes (C02)

The remaster has no floor shadows, so no `r % 5` is drawn:
- for a created fish or pet (`Board::shadow_draw` returns y 410 with no draw);
- for an arriving alien.

Purchases play the splash with no `r % 3` variant draw (`Board::play_splash`: variant 0).
`static`

The Nostradamus nose shadow in `fish.rs` is dropped too (`World::remaster`; `remaster-rules-fish.md` §8).

The fish update's startle bubbles (`Fish::clamp_and_bubbles`, the `r` rolls while a fish
rises out of a buy or a knock) are dropped too: `update_fish` makes no bubble draws
(T0158, T0161; `World::remaster`). `static`

### 2.3 Draws the remaster adds or moves (C04)

- **Coin pickup sound.** The points family (a 3-tick gate, then an `r & 3` variant) plays for
  every coin kind except 4–7, 11–14 and 21. Deluxe uses a fixed short list.
- **Niko's pearl.** When a pearl appears, 4 bare draws are made.
- **Amp's zap.** Each victim makes 3 bare draws and a shot effect. The free guppy comes only
  when no fish of any kind is left (`Board::no_fish`, all seven lists).
- **Bonus-round pickup sound.** Each sound (points, diamond, pearl, bag) has a 3-tick gate of
  its own (`BonusRound::sound_last`). The points variant is drawn only when its gate is open.
  `BonusRound::collect(i)` is the remaster's `collect_coin` (no hit test); `click` finds the
  last coin under the point and calls it (T0517–T0523).

`static`

## 3. The update order (C03)

With `rules.remaster`, `Board::update` runs `update_remaster` (`remaster_update.rs`) after the
paused, tank-5 and virtual checks. One tick runs in this order (NT `update_board`): `static`

1. counters, the 150-tick messages, money flash, shake, lights and the shop;
2. the wave step (`step_wave`). There is no ambient-bubble draw;
3. food;
4. the fish pass (see 3.1);
5. aliens, the Bilaterus, missiles, then dead aliens (corpses made this tick start fading
   next tick);
6. warps, dead fish, notes;
7. the pet pass (all pets, one list in insertion order);
8. shots, coins and pearls;
9. the game-over check (`check_last_fish`, using `no_fish`) at the end of the same tick. A board
   that is over stops counting `tick` (C40).

### 3.1 One fish list in insertion order

The remaster keeps every fish in one list. It walks a copy of that list, so a fish born during
the pass waits until the next tick. The port keeps Deluxe's typed vectors and gives each object
an insertion number (`seq` on `Fish`, `Pet`, `Starcatcher` and `Guppycruncher`):
- `Board::stamp_new` numbers new objects. It runs after each input and after each object update.
- `fish_order` is the sorted list of seqs taken at the start of the pass.
- `update_fish_pass` updates each seq still present, in that order. `static`

A fish eaten earlier in the pass is still updated once, as a ghost: it is pushed back, updated
and removed again. This copies the remaster, which updates its copy's dead entries. The
Bilaterus picks its prey in insertion order too. `static`

### 3.2 Known deviations

- Objects made between two stamps are numbered in list order (guppies, carnivores, breeders,
  ultravores, beetlemunchers, starcatchers, guppycrunchers), not in true creation order. Tests
  that push objects by hand call `stamp_new` between pushes.
- Pets removed during the pet pass are not ghosted.
- After the Destructor (or another missile-firing alien) dies, the port keeps clicks as shots
  until its last missile is gone, as Deluxe does (alien-kind5.md#41). The remaster's
  `mouse_down` only checks for aliens, so its leftover missiles cannot be shot down and clicks
  feed instead. That is a remaster bug the user asked not to copy (2026-11-15). Test:
  `board::tests::clicks_shoot_missiles_after_the_destructor_dies`.

## 4. Single-step hooks (C10)

The remaster tests call one helper on one object. These public `Board` methods do the same
under any rules, so the Rust tests can ask the same question: `static`

| Hook | Does |
|---|---|
| `start_level_with(rules, …)` | `start_level` with the given rules (set before any draw) |
| `step_wave()` | the wave countdown, spawn and re-roll only |
| `reroll_wave_kind()` | the per-level wave-kind re-roll only |
| `advance_clock()` | inputs, clock and tick counters, no objects |
| `update_one_fish(list, i, ghost)` | one fish with its effects (meals, missiles, births, death) |
| `update_fish_pass()` / `update_pet_pass()` | the remaster's fish or pet pass alone |
| `update_fish_pet_only(i)` | one fish-pet (tank 5: the final-battle pet update) |
| `update_pet_only(i)` / `update_pets_only()` | one walking pet / every pet |
| `update_alien_only(i)` | one alien's update with its effects |
| `alien_shoot_only(i)` | an alien's shot counter and volley, without moving it or stepping the missiles (`Alien::fire_step`) |
| `kill_alien_only(i)` | an alien's death: drop, effects, remains |
| `update_dead_aliens_only()` | the dead aliens' update only |
| `complete_level()` | the level's end: money settled, `level_complete`, paused, "won" |
| `bilaterus_hit(k, x, y)` | a laser click on Bilaterus `k`'s head (with its "hit" record) |
| `update_dead_fish_only()` | the dead-fish fade only |
| `boss_counters_only()` | the final-battle boss counters only |
| `stamp_new()`, `fish_order()`, `find_fish(seq)`, `no_fish()` | the insertion order helpers |
| `next_id()` | the remaster's next object id (fish, pets, Bilateruses, missiles; not food) |
| `alien_contact_only(i)` | an alien's bite alone (Gus's food bite; with Cyrax in, pets first) |
| `bilaterus_contact_only(k)` | a Bilaterus's leading-head bite alone (`Bilaterus::lead_contact`) |
| `spawn_bilaterus_only(x, y)` | `create_bilaterus` alone |
| `create_missile_only(x, y, target, kind)` | `create_missile` alone (target: fish list 0–3, 4 fish pet, 5 pet, 6 alien) |
| `click_missile_only(mi, x, y)` | a laser click on one missile alone |
| `update_boss_only()` / `boss_death_only()` | Cyrax's update / death alone |
| `Fish::contact_only`, `Fish::breeder_growth_only`, `Guppycruncher::contact` | a fish's bite or a breeder's growth alone |

More hooks for the core loop (`new_fish`, `new_food`, `spawn_food`, `update_coins_only`, …) and
the board counters `earned`, `last_click_ms` and `potion_kills`: `remaster-core.md`.

## 5. Board events

The remaster's board keeps `board["events"]`: a list of plain records (`type` plus fields) that
its view drains every frame to play sounds and effects. The sim never reads or clears it. Ours
is `Board::events` (also on `BonusRound`), a `Vec<event::Event>` filled only under
`rules.remaster` (`Board::log`); the Deluxe path never pushes to it. Each record is logged at
the point where the remaster appends it, with the same `type`, field names and order (floats
for `x`/`y`). `take_events()` empties it; the app clears it after every step
(`drain_events`). The functest turns it into the remaster's JSON (`reg::events_json`, and
`ev_types`, `ev_counts`, `ev_tuples` for the tests' other views). `static`

### 5.1 Records and where they are logged

Read from NT (`native_tank.gd`); each row's point is the matching remaster line. `static`

| type | fields | logged |
|---|---|---|
| `starved` | x, y, kind (creature name from the corpse class) | a fish dies (`Fish::die`, missile/bomb kills, starcatcher and guppycruncher deaths) |
| `revive` | x, y | a corpse revived |
| `eat` | food: true, x, y / x, y | a fish eats a pellet; breeders, beetlemunchers, carnivores, starcatchers eat |
| `grew` | x, y, stage | a growth stage-up (meal, potion, breeder) |
| `eaten` | x, y | a fish eaten by a carnivore, Bilaterus or alien (at the victim); a pet lost on tank 5 |
| `birth`, `larva` | x, y | a breeder's birth; a guppycruncher's bug coin |
| `drop` | x, y | a pellet dropped (`add_food`) |
| `coin` | x, y, kind, snd | a coin collected (click, pet pickup, pearl); `snd` names the sample played, `""` when throttled |
| `buy` | action | a shop purchase, then `snd_grow` (creatures) and `splashbig` (a carnivore) |
| `won`, `over` | — | the level's end; no fish left (tank 5: no pets with the boss in) |
| `bonus_done` | shells | the bonus round won |
| `laser`, `hit`, `zap` | x, y (zap: zz, rico) | a laser click: `laser` per alien/boss hit, `hit` for a missile or Bilaterus head; with no `laser` the click's `zap` record. zz/rico are our one zap draw pair |
| `explode` | x, y, kind | a missile explodes |
| `explosion`, `snd_explosion4` | x, y | an alien's death after its debris draws (mini: `snd_explosion4`); the boss's death; a missile hitting its target |
| `snd_explode` | — | every dead alien, each 5th tick above 50 |
| `gus_eat` | x, y | Gus eats a pellet, after a star potion's draws |
| `alien` | kind, x, y | a wave alien, a boss summon, Cyrax's arrival (21), a psychosquid flipping state (7) |
| `warning`, `sonar` | — | the wave warning (countdown 275); Blip's ping (225) |
| `missile`, `unleash`, `snd_grow` | x, y | a Destructor missile, an Ulysses ball, Stanley's ball made |
| `hit` | x, y | Stanley's ball hitting its alien (at the ball's centre) |
| `itchy` | x, y, snd | a pet punch (Rufus, Itchy, Gash; at the alien or head punched); `snd`: PUNCH played |
| `rattle` | — | a Bilaterus made or swapping heads |
| `amp_boom` | x, y | Amp's zap, at Amp, after the victims |
| `recharging`, `presto` | x, y | Presto still recharging; Presto changed (at the new pet) |

### 5.2 Not logged

Tank 6 (`t6_*`) and the time trial (`tt_done`) have no counterpart, so their records are not
logged. These are not logged yet: Walter's `punch`/`glove_hit`, Niko's `niko_open`/`close`,
Amp's `eel2`/`eel3`, Meryl's `sing`, the Virtual Tank's records and `button`. A test
that checks one of them still fails. `static`

### 5.3 Known deviations

- `zap`'s zz/rico come from our click's own two zap draws, so they match only where those
  draws do.
- The game-over check runs at the end of our full update. Remaster tests that call one helper
  (`_bil_contact`, `_alien_contact`) see no `over` record; the contact hooks above make none.

## 6. Open questions

- How the remaster's ghost update behaves for fish eaten by the Bilaterus or by missiles
  outside the fish pass (not covered by tests). `guess`
- The functest's fish-helper tests (`_feed`, `_eat_test`, `_seek_food`, Stanley's intercept,
  Prego/Zorf ability-only) still step a whole `Fish::update`. They need hooks inside `fish.rs` and
  `pet.rs`. `guess`
