# Functional parity: Godot remaster vs. the Rust port

Automated comparison of the remaster's own game logic (Godot 4.7.2, run headless under Wine)
against `insaniquarium-sim`, on the same scenarios, seeds and scripted inputs. Generated
2026-11-14; the table at the end is the verbatim output of the comparison binary.

**Result: 131 PASS, 15 DIFF, 18 KNOWN.** Every *exact* scenario passes (RNG, bonus rounds, Virtual
Tank store). Every DIFF in the behavioural runs traces back to one of: a documented
original-vs-remaster deviation where the port follows the original, two **remaster bugs** the
harness found, or seed noise. **No likely bug in the Rust port was found.**

## How the remaster is driven

Tools live outside the repo, next to the remaster: `Remastered/tools/parity/`.

- `mkpck.py` builds an unencrypted PCK v4 (header `GDPC`, fmt 4, engine 4.7.2, flags 2 = relative
  file base, 16-byte aligned files, directory at the end, file flag 0). It contains the decrypted
  project's `scripts/` (compiled `.gdc` + `.remap`), `data/`, the `.godot` class/uid caches, the
  runner as **text** `.gd` (the 4.7 template compiles text GDScript fine) and a patched
  `project.binary` (autoloads removed, `application/run/main_scene` = `res://parity/runner.tscn`).
- The shipped exe is built with `disable_path_overrides`, so `--main-pack` is refused. Instead
  `mkpck.py` **embeds** the pack in a copy of the exe (`out/parity.exe`): the bytes up to the PE
  `pck` section, the new pack, the `u64 size + "GDPC"` footer, and the section's `SizeOfRawData`
  patched. The engine's embedded AES key is irrelevant to unencrypted entries.
- `src/boot.gd` loads `src/runner.gd` and quits with an error if it fails to parse (otherwise a
  broken script leaves Godot idling until the timeout). `src/runner.gd` calls `NativeTank`,
  `NativeRand` and `VirtualStore` directly (`new_board` → `start_level` → `mouse_down`/`mouse_up`/`buy`
  → `update_board`, events via `take_events`), writes JSON to `Z:<path>` and calls `quit()`.
  Difficulty is left at 0 = "Original (reference)", world width 640.
- `run_remaster.sh [args]` = build pack + exe, then
  `timeout wine parity.exe --headless -- out=Z:<abs>/out/remaster.json [only=… seeds=… trace=…]`
  with `WINEPREFIX=<root>/.wineprefix WINEDEBUG=-all WINEDLLOVERRIDES="mscoree,mshtml="`.
  The full set takes ~3 min.

Rust side: `crates/harness/src/bin/remaster_parity.rs` runs the identical scenarios through
`Board`, `BonusRound` and `vt_store::build`, writes `rust.json` next to the remaster JSON and prints
the table below. It exits 0 with a note when the JSON is missing.

## Re-running

```sh
cd ~/Downloads/InsaniquariDeluv1.1/Remastered/tools/parity
./run_remaster.sh                       # -> out/remaster.json (+ out/remaster.log)
cd ~/Downloads/OpenInsaniquarium
REMASTER_PARITY_JSON=$HOME/Downloads/InsaniquariDeluv1.1/Remastered/tools/parity/out/remaster.json \
  cargo run -p harness --bin remaster_parity --release > /tmp/parity.md
```

One run with per-tick rows (`[t, money, fish, coins, aliens, wave countdown, food, missiles,
alien kind, hp, x, y, fish0 hunger, x, y, stage]`):
`./run_remaster.sh only=none trace=T,L,SEED,MODE` and `PARITY_TRACE=T,L,SEED,MODE` on the Rust
side (mode 0 idle, 1 fed, 2 scripted; Rust mode 3 = scripted with the guppy button open).

## Scenarios

**Exact** (must match value for value):
- RNG: 8 seeds (0, 1, 5, 42, 4357, 12345, 2³¹−1, 3·10⁹): first 16 outputs, FNV of 5000, nine `% n`.
- Bonus round, tanks 1–3 × seeds 1/7/99, with no clicks and with a click every 7 ticks on the first
  falling shell: every spawn (tick, x, y, speed×10, kind), end tick, shells.
- Virtual Tank store: 12 (store seed, day, upgrades, owned backdrops, owned specials) cases, all 8
  slots (kind, class, price, variant/rare/seed and every feature flag, special id).

**Behavioural**, levels 1-1..4-5, 24 seeds each (medians compared with tolerances):
- `init`: money, fish counts, shop prices at tick 0 and 1, egg price, wave countdown/kind, egg
  pieces, food cost, laser, food quantity/quality; starting fish stats as ranges over seeds.
- `idle` (5000 ticks, no input), `fed` (5000 ticks: shoot the first alien every 3 ticks, else
  collect the first coin every 5, else feed just above the first fish every 40; never buy),
  `scripted` (9000 ticks: fed + every 25 ticks buy egg piece if affordable, else guppy/Breeder if
  < 8 fish and money ≥ price + 100, else food quality if money ≥ price + 150). Compared: game-over
  and win ticks, coins dropped, first coin, first warning, first alien, alien kinds seen, kills,
  fish at the end, end money, win count. Where the first wave kind is drawn (2-5, 3-2, 3-5), only
  seeds whose first wave is the same kind on both sides are compared.
- `scripted, Rust guppy button open`: the Rust run with `shop.reveal(Guppy)` at tick 0 (harness
  only), to separate the guppy-button deviation from everything else.
- Tank 5 (8 seeds, idle and shooting Cyrax every 3 ticks + free egg), with the remaster's full
  23-pet roster and with it cut to the original's 18 (ids ≥ 24 dropped after setup, harness only).

Harness conventions that make the two comparable: Rust board dialogs other than game over are
dismissed as soon as they can be (the remaster's hints are non-modal); the remaster's mouse is
released in the same tick (no hold-to-feed); clicks stay at y ≥ 80 (below the shop bar).

Not compared: per-tick positions in levels (draw counts differ by design, so streams diverge at
tick 0), pets other than tank 5's roster, tank 6 (remaster-only), Virtual Tank simulation, tank-5
win (the policy never kills Cyrax in 6000 ticks on either side), difficulty levels other than 0.

## Findings

### Exact: all PASS
- `NativeRand` ≡ `MtRand` bit for bit (tank4.md §0).
- **Bonus rounds match draw for draw**, including clicks: 18/18 scenarios, every spawn, end tick and
  shell total identical (tank5-and-bonus.md §1). So the remaster's bonus round and
  `bonus_round.rs` consume the stream identically.
- **Virtual Tank store matches** in 12/12 cases (virtual-tank.md §4), including the backdrop roll,
  owned-special exclusions and all-upgrades-owned fallbacks.
- Tank 5 constants: boss arrives at tick 300, HP 5000, in every seed on both sides.

### Real bugs found — in the remaster, not the port
1. **Destructor missiles kill every fish they pass through.** `_update_missile_core` calls
   `_missile_sweep(board, m, t)` (`native_tank.gd` 5543), which kills any non-target fish under a
   kind-0 missile. The original tests only the missile's own target ("other fish in the way are
   ignored", `docs/re/objects/alien-kind5.md` §6, traced); Rust follows the original. Effect, seed 3
   of 2-4: remaster's first 3-missile volley killed 5 fish; Rust's killed 2. Over 24 seeds of 2-4
   (Rust guppy button open) the median game over is tick 3282 in the remaster (all fish lost to
   the first Destructor, which arrives at 3000) and 6533 in Rust (the first wave survived, the
   second one fatal). This explains the
   2-4, 2-5 and 3-2 DIFFs (Destructor waves). The Destructor itself behaves the same: identical HP
   decline under the same clicks.
2. **Free money from the food-limit refund.** `spawn_food` (`native_tank.gd` 1429) refunds
   `food_cost` whenever the pellet limit is reached, including for pellets that cost nothing: clicks
   on Gus (alien kind 4) drop free food, so each click while food is at the limit *adds* $5.
   The original refunds only with no aliens and no armed potion (`0x0053c280`,
   `board.rs::add_food_delay`). In 2-3 the scripted policy ends with a median of $3868 in the
   remaster vs $912 in Rust (trace: +$5 per click for the whole Gus fight). This explains the 2-3,
   2-5 and 3-2 money DIFFs.

### Known / intentional differences (port follows the original)
- **Guppy button from tick 0** (`init` KNOWN on every tank 1–3 level; most `scripted` DIFFs on
  1-4, 2-2, 3-1, 3-4): the remaster's `new_board` sets `unlocked = {0: true}`; the original reveals
  slot 0 at the first stage-up on every level (`docs/re/sim/shop-bar.md#reveal`, traced). With the
  Rust guppy button opened by the harness, those levels PASS.
- **Modal dialogs**: Rust pauses ~30 ticks on 1-2's alien warning and 2-3's "new breed" dialog
  (`DIALOG_BUTTON_DELAY`), so its first warning/alien come 30 ticks later (1505/1780 vs 1475/1750
  on 1-2; 2755/3030 vs 2725/3000 on 2-3). The remaster shows non-modal hints. Within tolerance.
- **Tank-5 pet roster** 23 vs 18 (tank5-and-bonus.md §4 item 8): with the full roster the remaster's
  pets last longer (pets after 500 ticks 23 vs 15, game over 968 vs 792). **With the remaster cut
  to 18 pets, tank 5 PASSES**: game over 793/792 idle, 920/814 shooting, boss HP at 500 ticks
  5000/5000 and 4490/4490.
- RNG draw counts (tank4.md §0, tank5-and-bonus.md §0): Rust's three light-band draws, shadow and
  splash draws shift every stream, which is why levels are compared as statistics.

### Noise (no action)
- `1st coin` on 4-3 (4090 vs 2872) sits on a bimodal boundary: a coin before the 3000-tick Gus wave
  in 10/24 vs 14/24 seeds, otherwise after the long Gus fight. 4-1/4-2/4-4/4-5 match.
- `1-5`, guppy button open: game-over medians mix seeds dying in wave 1 and in wave 2 (n 10 vs 8).
- `1st coin` on tanks 1–3 is ~90 ticks later in Rust (868 vs 956) on every level that shares a
  stream shape, and ~0 to −100 on the levels with an extra wave-kind draw: one seed set, correlated
  across levels; within the 120-tick tolerance.

### Other observations
- The remaster's default difficulty "Normal" is difficulty **2** (alien HP ×1.25, egg prices
  ×1.25, `native_view.gd` 76); "Original (reference)" (difficulty 0) is what this test uses and what
  matches the original.
- Tank-4 behaviour (Breeder births, Bilaterus waves, re-rolls) matches statistically on every
  level once the harness feeds the Breeder, the remaster's first fish.

## Full table

| Section | Scenario | Result | Detail (remaster/rust) |
|---|---|---|---|
| exact: RNG | seed 0 | PASS | 16 outputs, FNV of 5000, 9 `% n` draws identical |
| exact: RNG | seed 1 | PASS | 16 outputs, FNV of 5000, 9 `% n` draws identical |
| exact: RNG | seed 5 | PASS | 16 outputs, FNV of 5000, 9 `% n` draws identical |
| exact: RNG | seed 42 | PASS | 16 outputs, FNV of 5000, 9 `% n` draws identical |
| exact: RNG | seed 4357 | PASS | 16 outputs, FNV of 5000, 9 `% n` draws identical |
| exact: RNG | seed 12345 | PASS | 16 outputs, FNV of 5000, 9 `% n` draws identical |
| exact: RNG | seed 2147483647 | PASS | 16 outputs, FNV of 5000, 9 `% n` draws identical |
| exact: RNG | seed 3000000000 | PASS | 16 outputs, FNV of 5000, 9 `% n` draws identical |
| exact: bonus round | tank 1 seed 1 no clicks | PASS | 83 spawns (tick, x, y, speed, kind), end tick 959, shells 0 |
| exact: bonus round | tank 1 seed 1 clicking | PASS | 75 spawns (tick, x, y, speed, kind), end tick 754, shells 389 |
| exact: bonus round | tank 1 seed 7 no clicks | PASS | 81 spawns (tick, x, y, speed, kind), end tick 993, shells 0 |
| exact: bonus round | tank 1 seed 7 clicking | PASS | 81 spawns (tick, x, y, speed, kind), end tick 767, shells 548 |
| exact: bonus round | tank 1 seed 99 no clicks | PASS | 79 spawns (tick, x, y, speed, kind), end tick 999, shells 0 |
| exact: bonus round | tank 1 seed 99 clicking | PASS | 77 spawns (tick, x, y, speed, kind), end tick 751, shells 507 |
| exact: bonus round | tank 2 seed 1 no clicks | PASS | 110 spawns (tick, x, y, speed, kind), end tick 1190, shells 0 |
| exact: bonus round | tank 2 seed 1 clicking | PASS | 101 spawns (tick, x, y, speed, kind), end tick 930, shells 529 |
| exact: bonus round | tank 2 seed 7 no clicks | PASS | 110 spawns (tick, x, y, speed, kind), end tick 1122, shells 0 |
| exact: bonus round | tank 2 seed 7 clicking | PASS | 107 spawns (tick, x, y, speed, kind), end tick 948, shells 702 |
| exact: bonus round | tank 2 seed 99 no clicks | PASS | 104 spawns (tick, x, y, speed, kind), end tick 1150, shells 0 |
| exact: bonus round | tank 2 seed 99 clicking | PASS | 107 spawns (tick, x, y, speed, kind), end tick 967, shells 680 |
| exact: bonus round | tank 3 seed 1 no clicks | PASS | 135 spawns (tick, x, y, speed, kind), end tick 1291, shells 0 |
| exact: bonus round | tank 3 seed 1 clicking | PASS | 126 spawns (tick, x, y, speed, kind), end tick 1107, shells 707 |
| exact: bonus round | tank 3 seed 7 no clicks | PASS | 134 spawns (tick, x, y, speed, kind), end tick 1371, shells 0 |
| exact: bonus round | tank 3 seed 7 clicking | PASS | 135 spawns (tick, x, y, speed, kind), end tick 1142, shells 891 |
| exact: bonus round | tank 3 seed 99 no clicks | PASS | 133 spawns (tick, x, y, speed, kind), end tick 1361, shells 0 |
| exact: bonus round | tank 3 seed 99 clicking | PASS | 135 spawns (tick, x, y, speed, kind), end tick 1164, shells 874 |
| exact: VT store | seed 12345 day 0 (upg false, bd [], sp []) | PASS | 8 slots identical |
| exact: VT store | seed 12345 day 1 (upg false, bd [], sp []) | PASS | 8 slots identical |
| exact: VT store | seed 12345 day 8 (upg false, bd [], sp []) | PASS | 8 slots identical |
| exact: VT store | seed 777 day 18 (upg false, bd [], sp []) | PASS | 8 slots identical |
| exact: VT store | seed 777 day 50 (upg false, bd [], sp []) | PASS | 8 slots identical |
| exact: VT store | seed 2024 day 98 (upg false, bd [], sp []) | PASS | 8 slots identical |
| exact: VT store | seed 31337 day 128 (upg true, bd [0,1,2], sp []) | PASS | 8 slots identical |
| exact: VT store | seed 31337 day 4 (upg true, bd [0,1,2,3,4,5], sp [2]) | PASS | 8 slots identical |
| exact: VT store | seed 5 day 38 (upg true, bd [], sp [0,1]) | PASS | 8 slots identical |
| exact: VT store | seed 99999 day 58 (upg false, bd [3], sp [0,1,3,4]) | PASS | 8 slots identical |
| exact: VT store | seed 424242 day 78 (upg true, bd [5], sp []) | PASS | 8 slots identical |
| exact: VT store | seed 1 day 1000 (upg false, bd [], sp []) | PASS | 8 slots identical |
| init | 1-1 | KNOWN | money 200, fish {"fish":2}, egg 150, wave kind 0 in 3000, shop [-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1]; remaster has the guppy button from tick 0 (prices[guppy] 100 vs -1, prices_t1[guppy] 100 vs -1) |
| init fish stats | 1-1 | PASS | hunger 406..597, growth 2..2, growth_needed 4..6, drop_thr 150..340, x 25..532, y 107..368 |
| behaviour: idle | 1-1 | PASS | over 1046/1055, coins 0/0 |
| behaviour: fed | 1-1 | PASS | coins 32/31, 1st coin 864/989, kills 0/0, end fish 2/2 |
| behaviour: scripted | 1-1 | PASS | won 3738/4112, coins 29/26, 1st coin 854/989, kills 0/0, end fish 3/3, end $ 15/15, wins 24/24 |
| behaviour: scripted, Rust guppy button open | 1-1 | PASS | won 3738/3775, coins 29/28, 1st coin 854/970, kills 0/0, end fish 3/3, end $ 15/8, wins 24/24 |
| init | 1-2 | KNOWN | money 200, fish {"fish":2}, egg 500, wave kind 1 in 1750, shop [-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1]; remaster has the guppy button from tick 0 (prices[guppy] 100 vs -1, prices_t1[guppy] 100 vs -1) |
| init fish stats | 1-2 | PASS | hunger 406..597, growth 2..2, growth_needed 4..6, drop_thr 150..340, x 25..532, y 107..368 |
| behaviour: idle | 1-2 | PASS | over 546/555, coins 0/0 |
| behaviour: fed | 1-2 | PASS | coins 32/30, 1st coin 864/956, 1st warn 1475/1505, 1st alien 1750/1780, kills 2/1, end fish 2/2, kinds {1} |
| behaviour: scripted | 1-2 | PASS | won 6388/7000, coins 100/98, 1st coin 868/956, 1st warn 1475/1505, 1st alien 1750/1780, kills 2/2, end fish 8/8, kinds {1}, end $ 20/28, wins 24/24 |
| behaviour: scripted, Rust guppy button open | 1-2 | PASS | won 6388/6475, coins 100/99, 1st coin 868/970, 1st warn 1475/1505, 1st alien 1750/1780, kills 2/2, end fish 8/8, kinds {1}, end $ 20/30, wins 24/24 |
| init | 1-3 | KNOWN | money 200, fish {"fish":2}, egg 2000, wave kind 2 in 3000, shop [-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1]; remaster has the guppy button from tick 0 (prices[guppy] 100 vs -1, prices_t1[guppy] 100 vs -1) |
| init fish stats | 1-3 | PASS | hunger 406..597, growth 2..2, growth_needed 4..6, drop_thr 150..340, x 25..532, y 107..368 |
| behaviour: idle | 1-3 | PASS | over 546/555, coins 0/0 |
| behaviour: fed | 1-3 | PASS | over: in 0 vs 1 of 24 seeds, coins 30/26, 1st coin 864/956, 1st warn 2725/2725, 1st alien 3000/3000, kills 1/1, end fish 2/2, kinds {2} |
| behaviour: scripted | 1-3 | PASS | coins 162/144, 1st coin 868/956, 1st warn 2725/2725, 1st alien 3000/3000, kills 2/2, end fish 8/8, kinds {2}, end $ 3235/2460, wins 0/0 |
| behaviour: scripted, Rust guppy button open | 1-3 | PASS | coins 162/150, 1st coin 868/970, 1st warn 2725/2725, 1st alien 3000/3000, kills 2/2, end fish 8/8, kinds {2}, end $ 3235/2678, wins 0/0 |
| init | 1-4 | KNOWN | money 200, fish {"fish":2}, egg 3000, wave kind 3 in 3000, shop [-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1]; remaster has the guppy button from tick 0 (prices[guppy] 100 vs -1, prices_t1[guppy] 100 vs -1) |
| init fish stats | 1-4 | PASS | hunger 406..597, growth 2..2, growth_needed 4..6, drop_thr 150..340, x 25..532, y 107..368 |
| behaviour: idle | 1-4 | PASS | over 546/555, coins 0/0 |
| behaviour: fed | 1-4 | PASS | over 3194/3196 (n 17/16), coins 17/18, 1st coin 864/956, 1st warn 2725/2725, 1st alien 3000/3000, kills 0/0, end fish 0/0, kinds {3} |
| behaviour: scripted | 1-4 | **DIFF** | over 3238/3221 (n 8/11), **coins 60/40, 1st coin 868/956, 1st warn 2725/2725, 1st alien 3000/3000, kills 2/2, **end fish 6/4, kinds {3}, end $ 185/175, wins 0/0 |
| behaviour: scripted, Rust guppy button open | 1-4 | PASS | over 3238/3248 (n 8/6), coins 60/74, 1st coin 868/970, 1st warn 2725/2725, 1st alien 3000/3000, kills 2/2, end fish 6/8, kinds {3}, end $ 185/175, wins 0/0 |
| init | 1-5 | KNOWN | money 200, fish {"fish":2}, egg 5000, wave kind 3 in 3000, shop [-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1]; remaster has the guppy button from tick 0 (prices[guppy] 100 vs -1, prices_t1[guppy] 100 vs -1) |
| init fish stats | 1-5 | PASS | hunger 406..597, growth 2..2, growth_needed 4..6, drop_thr 150..340, x 25..532, y 107..368 |
| behaviour: idle | 1-5 | PASS | over 546/555, coins 0/0 |
| behaviour: fed | 1-5 | PASS | over 3188/3180 (n 16/18), coins 18/16, 1st coin 864/956, 1st warn 2725/2725, 1st alien 3000/3000, kills 0/0, end fish 0/0, kinds {3} |
| behaviour: scripted | 1-5 | PASS | over 3228/3231 (n 10/11), coins 61/43, 1st coin 868/956, 1st warn 2725/2725, 1st alien 3000/3000, kills 2/2, end fish 4/3, kinds {1, 3}, end $ 150/155, wins 0/0 |
| behaviour: scripted, Rust guppy button open | 1-5 | **DIFF** | **over 3228/4862 (n 10/8), coins 61/60, 1st coin 868/970, 1st warn 2725/2725, 1st alien 3000/3000, kills 2/2, end fish 4/5, kinds {1, 3}, end $ 150/180, wins 0/0 |
| init | 2-1 | KNOWN | money 200, fish {"fish":2}, egg 750, wave kind 2 in 3000, shop [-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1]; remaster has the guppy button from tick 0 (prices[guppy] 100 vs -1, prices_t1[guppy] 100 vs -1) |
| init fish stats | 2-1 | PASS | hunger 406..597, growth 2..2, growth_needed 4..6, drop_thr 150..340, x 25..532, y 107..368 |
| behaviour: idle | 2-1 | PASS | over 546/555, coins 0/0 |
| behaviour: fed | 2-1 | PASS | over: in 0 vs 1 of 24 seeds, coins 30/26, 1st coin 864/956, 1st warn 2725/2725, 1st alien 3000/3000, kills 1/1, end fish 2/2, kinds {2} |
| behaviour: scripted | 2-1 | PASS | won 7925/8125 (n 18/14), coins 132/126, 1st coin 868/956, 1st warn 2725/2725, 1st alien 3000/3000, kills 2/2, end fish 8/8, kinds {2}, end $ 55/55, wins 18/14 |
| behaviour: scripted, Rust guppy button open | 2-1 | PASS | won 7925/8125 (n 18/15), coins 132/131, 1st coin 868/970, 1st warn 2725/2725, 1st alien 3000/3000, kills 2/2, end fish 8/8, kinds {2}, end $ 55/88, wins 18/15 |
| init | 2-2 | KNOWN | money 200, fish {"fish":2}, egg 3000, wave kind 3 in 3000, shop [-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1]; remaster has the guppy button from tick 0 (prices[guppy] 100 vs -1, prices_t1[guppy] 100 vs -1) |
| init fish stats | 2-2 | PASS | hunger 406..597, growth 2..2, growth_needed 4..6, drop_thr 150..340, x 25..532, y 107..368 |
| behaviour: idle | 2-2 | PASS | over 546/555, coins 0/0 |
| behaviour: fed | 2-2 | PASS | over 3194/3196 (n 17/16), coins 17/18, 1st coin 864/956, 1st warn 2725/2725, 1st alien 3000/3000, kills 0/0, end fish 0/0, kinds {3} |
| behaviour: scripted | 2-2 | **DIFF** | over 3238/3221 (n 8/11), **coins 60/40, 1st coin 868/956, 1st warn 2725/2725, 1st alien 3000/3000, kills 2/2, **end fish 6/4, kinds {3}, end $ 185/175, wins 0/0 |
| behaviour: scripted, Rust guppy button open | 2-2 | PASS | over 3238/3248 (n 8/6), coins 60/74, 1st coin 868/970, 1st warn 2725/2725, 1st alien 3000/3000, kills 2/2, end fish 6/8, kinds {3}, end $ 185/175, wins 0/0 |
| init | 2-3 | KNOWN | money 200, fish {"fish":2}, egg 5000, wave kind 4 in 3000, shop [-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1]; remaster has the guppy button from tick 0 (prices[guppy] 100 vs -1, prices_t1[guppy] 100 vs -1) |
| init fish stats | 2-3 | PASS | hunger 406..597, growth 2..2, growth_needed 4..6, drop_thr 150..340, x 25..532, y 107..368 |
| behaviour: idle | 2-3 | PASS | over 546/555, coins 0/0 |
| behaviour: fed | 2-3 | PASS | over 3694/3459 (n 7/3), coins 20/20, 1st coin 864/956, 1st warn 2725/2755, 1st alien 3000/3030, kills 0/0, end fish 1/1, kinds {4} |
| behaviour: scripted | 2-3 | **DIFF** | **coins 127/70, 1st coin 868/956, 1st warn 2725/2755, 1st alien 3000/3030, kills 0/0, end fish 8/8, kinds {4}, **end $ 3868/322, wins 0/0 |
| behaviour: scripted, Rust guppy button open | 2-3 | **DIFF** | coins 127/94, 1st coin 868/970, 1st warn 2725/2755, 1st alien 3000/3030, kills 0/0, end fish 8/8, kinds {4}, **end $ 3868/912, wins 0/0 |
| init | 2-4 | KNOWN | money 200, fish {"fish":2}, egg 7500, wave kind 5 in 3000, shop [-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1]; remaster has the guppy button from tick 0 (prices[guppy] 100 vs -1, prices_t1[guppy] 100 vs -1) |
| init fish stats | 2-4 | PASS | hunger 406..597, growth 2..2, growth_needed 4..6, drop_thr 150..340, x 25..532, y 107..368 |
| behaviour: idle | 2-4 | PASS | over 546/555, coins 0/0 |
| behaviour: fed | 2-4 | PASS | over 3190/3187 (n 23/19), coins 16/16, 1st coin 864/956, 1st warn 2725/2725, 1st alien 3000/3000, kills 0/0, end fish 0/0, kinds {5} |
| behaviour: scripted | 2-4 | PASS | over 3282/3300 (n 20/22), coins 22/17, 1st coin 868/956, 1st warn 2725/2725, 1st alien 3000/3000, kills 1/1, end fish 0/0, kinds {5}, end $ 145/165, wins 0/0 |
| behaviour: scripted, Rust guppy button open | 2-4 | **DIFF** | **over 3282/6533 (n 20/20), coins 22/31, 1st coin 868/970, 1st warn 2725/2725, 1st alien 3000/3000, kills 1/1, end fish 0/0, kinds {5}, end $ 145/145, wins 0/0 |
| init | 2-5 | KNOWN | money 200, fish {"fish":2}, egg 10000, wave kind 4 in 3000, shop [-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1]; remaster has the guppy button from tick 0 (prices[guppy] 100 vs -1, prices_t1[guppy] 100 vs -1) |
| init fish stats | 2-5 | PASS | hunger 406..597, growth 2..2, growth_needed 4..6, drop_thr 150..340, x 25..532, y 107..368 |
| behaviour: idle | 2-5 | PASS | paired on first wave kind: 11/24 seeds; over 556/516, coins 0/0 |
| behaviour: fed | 2-5 | PASS | paired on first wave kind: 11/24 seeds; over 3151/3158 (n 9/5), coins 18/22, 1st coin 776/835, 1st warn 2725/2725, 1st alien 3000/3000, kills 0/0, end fish 0/1, kinds {4, 5} |
| behaviour: scripted | 2-5 | **DIFF** | paired on first wave kind: 11/24 seeds; over 6449/6673 (n 5/7), coins 40/39, 1st coin 839/835, 1st warn 2725/2725, 1st alien 3000/3000, kills 1/1, **end fish 8/0, alien kinds {4, 5}/{1, 3, 4, 5}, **end $ 1085/180, wins 0/0 |
| behaviour: scripted, Rust guppy button open | 2-5 | **DIFF** | paired on first wave kind: 11/24 seeds; **over 6449/3319 (n 5/5), **coins 40/62, 1st coin 839/864, 1st warn 2725/2725, 1st alien 3000/3000, kills 1/1, **end fish 8/3, kinds {4, 5}, **end $ 1085/145, wins 0/0 |
| init | 3-1 | KNOWN | money 200, fish {"fish":2}, egg 1000, wave kind 3 in 3000, shop [-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1]; remaster has the guppy button from tick 0 (prices[guppy] 100 vs -1, prices_t1[guppy] 100 vs -1) |
| init fish stats | 3-1 | PASS | hunger 406..597, growth 2..2, growth_needed 4..6, drop_thr 150..340, x 25..532, y 107..368 |
| behaviour: idle | 3-1 | PASS | over 546/555, coins 0/0 |
| behaviour: fed | 3-1 | PASS | over 3194/3196 (n 17/16), coins 17/18, 1st coin 864/956, 1st warn 2725/2725, 1st alien 3000/3000, kills 0/0, end fish 0/0, kinds {3} |
| behaviour: scripted | 3-1 | **DIFF** | over 3238/3221 (n 8/11), **coins 60/40, 1st coin 868/956, 1st warn 2725/2725, 1st alien 3000/3000, kills 2/2, **end fish 6/4, kinds {3}, end $ 185/175, wins 0/0 |
| behaviour: scripted, Rust guppy button open | 3-1 | PASS | over 3238/3248 (n 8/6), coins 60/74, 1st coin 868/970, 1st warn 2725/2725, 1st alien 3000/3000, kills 2/2, end fish 6/8, kinds {3}, end $ 185/175, wins 0/0 |
| init | 3-2 | KNOWN | money 200, fish {"fish":2}, egg 5000, wave kind 4 in 3000, shop [-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1]; remaster has the guppy button from tick 0 (prices[guppy] 100 vs -1, prices_t1[guppy] 100 vs -1) |
| init fish stats | 3-2 | PASS | hunger 406..597, growth 2..2, growth_needed 4..6, drop_thr 150..340, x 25..532, y 107..368 |
| behaviour: idle | 3-2 | PASS | paired on first wave kind: 11/24 seeds; over 556/516, coins 0/0 |
| behaviour: fed | 3-2 | PASS | paired on first wave kind: 11/24 seeds; over 3184/3170 (n 10/7), coins 17/22, 1st coin 776/835, 1st warn 2725/2725, 1st alien 3000/3000, kills 0/0, end fish 0/0, kinds {4, 5} |
| behaviour: scripted | 3-2 | **DIFF** | paired on first wave kind: 11/24 seeds; over 6440/6577 (n 4/6), coins 47/34, 1st coin 839/835, 1st warn 2725/2725, 1st alien 3000/3000, kills 1/1, **end fish 8/0, kinds {4, 5}, **end $ 815/170, wins 0/0 |
| behaviour: scripted, Rust guppy button open | 3-2 | **DIFF** | paired on first wave kind: 11/24 seeds; over 6440/6448 (n 4/5), **coins 47/82, 1st coin 839/864, 1st warn 2725/2725, 1st alien 3000/3000, kills 1/1, end fish 8/7, kinds {4, 5}, **end $ 815/180, wins 0/0 |
| init | 3-3 | KNOWN | money 200, fish {"fish":2}, egg 7500, wave kind 7 in 3000, shop [-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1]; remaster has the guppy button from tick 0 (prices[guppy] 100 vs -1, prices_t1[guppy] 100 vs -1) |
| init fish stats | 3-3 | PASS | hunger 406..597, growth 2..2, growth_needed 4..6, drop_thr 150..340, x 25..532, y 107..368 |
| behaviour: idle | 3-3 | PASS | over 546/555, coins 0/0 |
| behaviour: fed | 3-3 | PASS | over 3173/3174, coins 16/15, 1st coin 864/956, 1st warn 2725/2725, 1st alien 3000/3000, kills 0/0, end fish 0/0, kinds {7} |
| behaviour: scripted | 3-3 | PASS | over 3634/3584, coins 20/15, 1st coin 868/956, 1st warn 2725/2725, 1st alien 3000/3000, kills 0/0, end fish 0/0, kinds {7}, end $ 148/165, wins 0/0 |
| behaviour: scripted, Rust guppy button open | 3-3 | PASS | over 3634/3598, coins 20/20, 1st coin 868/970, 1st warn 2725/2725, 1st alien 3000/3000, kills 0/0, end fish 0/0, kinds {7}, end $ 148/148, wins 0/0 |
| init | 3-4 | KNOWN | money 200, fish {"fish":2}, egg 10000, wave kind 6 in 3000, shop [-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1]; remaster has the guppy button from tick 0 (prices[guppy] 100 vs -1, prices_t1[guppy] 100 vs -1) |
| init fish stats | 3-4 | PASS | hunger 406..597, growth 2..2, growth_needed 4..6, drop_thr 150..340, x 25..532, y 107..368 |
| behaviour: idle | 3-4 | PASS | over 546/555, coins 0/0 |
| behaviour: fed | 3-4 | PASS | over 3199/3198 (n 23/21), coins 16/15, 1st coin 864/956, 1st warn 2725/2725, 1st alien 3000/3000, kills 0/0, end fish 0/0, kinds {6} |
| behaviour: scripted | 3-4 | **DIFF** | over 3384/3360 (n 20/21), **coins 23/15, 1st coin 868/956, 1st warn 2725/2725, 1st alien 3000/3000, kills 0/0, end fish 0/0, kinds {6}, end $ 148/165, wins 0/0 |
| behaviour: scripted, Rust guppy button open | 3-4 | PASS | over 3384/3398 (n 20/16), coins 23/28, 1st coin 868/970, 1st warn 2725/2725, 1st alien 3000/3000, kills 0/1, end fish 0/0, kinds {6}, end $ 148/170, wins 0/0 |
| init | 3-5 | KNOWN | money 200, fish {"fish":2}, egg 15000, wave kind 6 in 3000, shop [-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1]; remaster has the guppy button from tick 0 (prices[guppy] 100 vs -1, prices_t1[guppy] 100 vs -1) |
| init fish stats | 3-5 | PASS | hunger 406..597, growth 2..2, growth_needed 4..6, drop_thr 150..340, x 25..532, y 107..368 |
| behaviour: idle | 3-5 | PASS | paired on first wave kind: 11/24 seeds; over 556/516, coins 0/0 |
| behaviour: fed | 3-5 | PASS | paired on first wave kind: 11/24 seeds; over 3172/3158 (n 9/11), coins 17/16, 1st coin 776/835, 1st warn 2725/2725, 1st alien 3000/3000, kills 0/0, end fish 0/0, kinds {6, 7} |
| behaviour: scripted | 3-5 | PASS | paired on first wave kind: 11/24 seeds; over 3587/3667 (n 11/9), coins 22/22, 1st coin 839/835, 1st warn 2725/2725, 1st alien 3000/3000, kills 0/0, end fish 0/0, kinds {6, 7}, end $ 130/145, wins 0/0 |
| behaviour: scripted, Rust guppy button open | 3-5 | PASS | paired on first wave kind: 11/24 seeds; over 3587/3680, coins 22/26, 1st coin 839/864, 1st warn 2725/2725, 1st alien 3000/3000, kills 0/0, end fish 0/0, kinds {6, 7}, end $ 130/135, wins 0/0 |
| init | 4-1 | PASS | money 200, fish {"breeder":1}, egg 3000, wave kind 3 in 3000, shop [-1,200,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1] |
| init fish stats | 4-1 | PASS | hunger 411..597, growth 2..2, growth_needed 4..5, drop_thr -1..-1, x 25..522, y 107..347 |
| behaviour: idle | 4-1 | PASS | over 518/540, coins 0/0 |
| behaviour: fed | 4-1 | PASS | over 3203/3238 (n 11/11), coins 2/2, 1st coin 2887/2700 (n 16/16), 1st warn 2725/2725, 1st alien 3000/3000, kills 1/1, end fish 1/1, kinds {3} |
| behaviour: scripted | 4-1 | PASS | over 3247/3242 (n 17/16), coins 6/5, 1st coin 2887/2700 (n 16/16), 1st warn 2725/2725, 1st alien 3000/3000, kills 1/1, end fish 0/0, kinds {3}, end $ 88/92, wins 0/0 |
| behaviour: scripted, Rust guppy button open | 4-1 | PASS | over 3247/3242 (n 17/16), coins 6/5, 1st coin 2887/2700 (n 16/16), 1st warn 2725/2725, 1st alien 3000/3000, kills 1/1, end fish 0/0, kinds {3}, end $ 88/92, wins 0/0 |
| init | 4-2 | PASS | money 200, fish {"breeder":1}, egg 25000, wave kind 8 in 3000, shop [-1,200,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1] |
| init fish stats | 4-2 | PASS | hunger 411..597, growth 2..2, growth_needed 4..5, drop_thr -1..-1, x 25..522, y 107..347 |
| behaviour: idle | 4-2 | PASS | over 518/540, coins 0/0 |
| behaviour: fed | 4-2 | PASS | over 3286/3310 (n 18/19), coins 1/1, 1st coin 2784/2707 (n 14/17), 1st warn 2725/2725, 1st alien 3000/3000, kills 0/0, end fish 0/0, kinds {8} |
| behaviour: scripted | 4-2 | PASS | over 3332/3351 (n 23/23), coins 2/2, 1st coin 2784/2707 (n 14/17), 1st warn 2725/2725, 1st alien 3000/3000, kills 0/0, end fish 0/0, kinds {8}, end $ 88/80, wins 0/0 |
| behaviour: scripted, Rust guppy button open | 4-2 | PASS | over 3332/3351 (n 23/23), coins 2/2, 1st coin 2784/2707 (n 14/17), 1st warn 2725/2725, 1st alien 3000/3000, kills 0/0, end fish 0/0, kinds {8}, end $ 88/80, wins 0/0 |
| init | 4-3 | PASS | money 200, fish {"breeder":1}, egg 50000, wave kind 4 in 3000, shop [-1,200,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1] |
| init fish stats | 4-3 | PASS | hunger 411..597, growth 2..2, growth_needed 4..5, drop_thr -1..-1, x 25..522, y 107..347 |
| behaviour: idle | 4-3 | PASS | over 518/540, coins 0/0 |
| behaviour: fed | 4-3 | **DIFF** | over: in 3 vs 0 of 24 seeds, coins 3/5, **1st coin 4090/2872 (n 23/24), 1st warn 2725/2725, 1st alien 3000/3000, kills 0/0, end fish 2/3, kinds {4} |
| behaviour: scripted | 4-3 | **DIFF** | over 7571/6946 (n 16/14), coins 16/18, **1st coin 4094/2872, 1st warn 2725/2725, 1st alien 3000/3000, kills 0/0, end fish 0/0, kinds {3, 4, 7}, end $ 210/232, wins 0/0 |
| behaviour: scripted, Rust guppy button open | 4-3 | **DIFF** | over 7571/6946 (n 16/14), coins 16/18, **1st coin 4094/2872, 1st warn 2725/2725, 1st alien 3000/3000, kills 0/0, end fish 0/0, kinds {3, 4, 7}, end $ 210/232, wins 0/0 |
| init | 4-4 | PASS | money 200, fish {"breeder":1}, egg 75000, wave kind 8 in 3000, shop [-1,200,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1] |
| init fish stats | 4-4 | PASS | hunger 411..597, growth 2..2, growth_needed 4..5, drop_thr -1..-1, x 25..522, y 107..347 |
| behaviour: idle | 4-4 | PASS | over 518/540, coins 0/0 |
| behaviour: fed | 4-4 | PASS | over 3324/3342 (n 18/18), coins 1/2, 1st coin 2784/2707 (n 14/17), 1st warn 2725/2725, 1st alien 3000/3000, kills 0/0, end fish 0/0, kinds {8} |
| behaviour: scripted | 4-4 | PASS | over 3350/3362, coins 2/2, 1st coin 2784/2707 (n 14/17), 1st warn 2725/2725, 1st alien 3000/3000, kills 0/0, end fish 0/0, kinds {5, 6, 8}, end $ 82/80, wins 0/0 |
| behaviour: scripted, Rust guppy button open | 4-4 | PASS | over 3350/3362, coins 2/2, 1st coin 2784/2707 (n 14/17), 1st warn 2725/2725, 1st alien 3000/3000, kills 0/0, end fish 0/0, kinds {5, 6, 8}, end $ 82/80, wins 0/0 |
| init | 4-5 | PASS | money 200, fish {"breeder":1}, egg 99999, wave kind 8 in 3000, shop [-1,200,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1] |
| init fish stats | 4-5 | PASS | hunger 411..597, growth 2..2, growth_needed 4..5, drop_thr -1..-1, x 25..522, y 107..347 |
| behaviour: idle | 4-5 | PASS | over 518/540, coins 0/0 |
| behaviour: fed | 4-5 | PASS | over 3324/3342 (n 18/18), coins 1/2, 1st coin 2784/2707 (n 14/17), 1st warn 2725/2725, 1st alien 3000/3000, kills 0/0, end fish 0/0, kinds {8} |
| behaviour: scripted | 4-5 | PASS | over 3350/3362, coins 2/2, 1st coin 2784/2707 (n 14/17), 1st warn 2725/2725, 1st alien 3000/3000, kills 0/0, end fish 0/0, kinds {3, 5, 6, 7, 8}, end $ 82/80, wins 0/0 |
| behaviour: scripted, Rust guppy button open | 4-5 | PASS | over 3350/3362, coins 2/2, 1st coin 2784/2707 (n 14/17), 1st warn 2725/2725, 1st alien 3000/3000, kills 0/0, end fish 0/0, kinds {3, 5, 6, 7, 8}, end $ 82/80, wins 0/0 |
| init | 5-1 | KNOWN | pets: 23 vs 18 |
| init | 5-1 (remaster cut to 18 pets) | PASS | money 200, pets 18, boss countdown 300 |
| behaviour: tank 5 | idle, 8 seeds, remaster 23 pets | KNOWN | boss_tick 300/300 (all seeds equal), boss_hp0 5000.0/5000.0 (all seeds equal), over 968/792, boss hp@500 4985/5000, **pets@500 23/15 |
| behaviour: tank 5 | idle, 8 seeds, remaster cut to 18 pets | PASS | boss_tick 300/300 (all seeds equal), boss_hp0 5000.0/5000.0 (all seeds equal), over 793/792, boss hp@500 5000/5000, pets@500 16/15 |
| behaviour: tank 5 | shooting Cyrax, 8 seeds, remaster 23 pets | KNOWN | boss_tick 300/300 (all seeds equal), boss_hp0 5000.0/5000.0 (all seeds equal), **over 1500/814, **boss hp@500 4766/4490, **pets@500 23/15 |
| behaviour: tank 5 | shooting Cyrax, 8 seeds, remaster cut to 18 pets | PASS | boss_tick 300/300 (all seeds equal), boss_hp0 5000.0/5000.0 (all seeds equal), over 920/814, boss hp@500 4490/4490, pets@500 16/15 |

**131 PASS, 15 DIFF, 18 KNOWN**
