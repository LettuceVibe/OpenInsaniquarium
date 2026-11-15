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
- The app (`openinsaniquarium`) defaults to `Rules::REMASTER`. `--rules deluxe` gives the Deluxe
  rules; any other value exits with status 2.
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
| `update_dead_fish_only()` | the dead-fish fade only |
| `boss_counters_only()` | the final-battle boss counters only |
| `stamp_new()`, `fish_order()`, `find_fish(seq)`, `no_fish()` | the insertion order helpers |

## 5. Open questions

- How the remaster's ghost update behaves for fish eaten by the Bilaterus or by missiles
  outside the fish pass (not covered by tests). `guess`
- The functest's fish-helper tests (`_feed`, `_eat_test`, `_seek_food`, Stanley's intercept,
  Prego/Zorf ability-only) still step a whole `Fish::update`. They need hooks inside `fish.rs` and
  `pet.rs`. `guess`
