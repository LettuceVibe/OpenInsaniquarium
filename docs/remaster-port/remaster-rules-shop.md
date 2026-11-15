# The remaster ruleset: shop, messages and difficulty

Status: the claims here are **`static`**. They were read from the decompiled GDScript of the
Godot "Insaniquarium Remaster" (`native/native_tank.gd`, called NT; `native_view.gd`, called NV)
and checked against the remaster functest suite (`remaster_functest`). None of it is traced
against the original binary. This file covers package WP2 (causes C05, C06, C07, C19, C20,
C21, C23, C40, C41 and C43's 3108/3122). The switch, the update order and the RNG draws are in
`remaster-rules.md`. Every change below is guarded by `rules.remaster` and marked
`// remaster: Cxx`, unless the section says it applies to both rule sets.

## 1. Shop unlocks (C05, C21)

- `Shop::unlocked` is the remaster's `unlocked` set. `Shop::reveal` adds the slot to it whether
  or not the level has a bay for it; the button itself (`revealed`) still needs a bay. Deluxe
  rules never read `unlocked`. `static`
- A new board unlocks the guppy slot on every level (`new_board`: `unlocked = {0}`), including
  tank 4 and tank 5, which have no guppy bay (`Shop::unlock_at_creation`, called by
  `start_level_with`). Where the bay exists the button shows from tick 0, without a pop-in.
  `static`
- A guppy growing (`Board::remaster_stage_up`, NT `growth_unlock`) unlocks, bay or not:
  - to stage 1: the guppy, and on tank 4 also the Breeder;
  - to stage 2: tank 1-1 the egg piece; 1-2 food quality; 1-3+ quality, quantity, carnivore;
    tank 2 quality, quantity, star potion, then the egg piece on 2-1 or the Starcatcher after;
    tank 3 quality, quantity, Guppycruncher; tank 4 quality, quantity, carnivore. `static`
- A purchase (`Board::remaster_bought`, NT `purchase_unlock`) unlocks: food quality on 1-2 →
  quantity and the egg piece; carnivore → on tank 4 past level 1 the Ultravore, the weapon
  except on 4-1, the egg piece; Starcatcher, Beetlemuncher, Ultravore → weapon and egg piece;
  Guppycruncher → the egg piece on level 1, else the Beetlemuncher. `static`
- The Deluxe bar's arrows keep their Deluxe triggers (shown the first time a slot appears).
  `guess` (the remaster draws no arrows).

## 2. Purchases (C23, C40, C41)

- Nothing sells once the level is won (`level_complete`) or lost (the game-over dialog), and
  the egg piece is not for sale at 4 pieces (`_buy` / `shop_available`). `static`
- A buy that cannot be paid gives no feedback: no buzzer, no money flash, no tutorial
  out-of-money dialog (`try_pay`). Coins already clicked and still flying count toward the
  price, as in Deluxe. `static`
- Sounds, in this order and not throttled (NT `buy`, NV `_consume_events`): BUY for every
  purchase; GROW for a creature (guppy, Breeder, carnivore, Starcatcher, Guppycruncher,
  Beetlemuncher, Ultravore); SPLASHBIG for the carnivore only. There is no splash sound and so
  no splash draw (the Ultravore's SPLASHBIG is Deluxe's). The winning egg piece also plays the
  hatch sample (`won`) at once; the remaster's applause 0.6 s later is not ported. `static`
- Food quality on 1-2 shows "Upgrade Food Quantity…" (one-time id 0xc) on every buy, not only
  the first. `static`
- **Both rule sets:** the Beetlemuncher (slot 8) can be bought (`Board::buy_beetlemuncher`):
  x `r%520+20`, y `r%265+105`, the Gekko ctor (7 draws), vy `r%5+23`, y 40, damp `r%10+45`, its
  shadow, then under Deluxe rules reveal 10 and 11, GROW and the splash draw. This is the Deluxe
  `BuyBeetlemuncher` of `docs/re/objects/beetlemuncher.md` (`static` there); before, the port
  ignored the slot. The remaster's `spawn_bought_gekko` makes the same draws. `static`

## 3. Messages (C07, C19, C20)

- No Deluxe welcome line at the level start ("Welcome to the Insaniquarium!", the next level,
  the second tank) and no level-tick-150 lines. The message line starts idle (timer 0; the
  remaster's `hint_t` 0, where the Deluxe widget starts at 185). `static`
- The message countdown runs at the start of the tick (`update_board` decrements `hint_t`
  first), so a line shown during a tick reads its full time (185) at the end of it. The Virtual
  Tank's 150-tick hint is likewise not counted down on the tick it appears. `static`
- Growth lines (`_after_growth_check`) are shown whenever no other message is up at the moment a
  guppy grows, not only on the first reveal: 1-1 stage 1 "Your fish has grown!" (id 9), 1-1
  stage 2 "Buy 3 egg pieces…" (id 7), 1-2 stage 2 "Upgrade Food Quality…" (id 0xb). Each is
  one-time; a line skipped while the message was busy can still show on a later growth.
  `static`
- A Guppycruncher that starves on 3-1 shows the chain ids 37, 38, 39 (`HINTS_CRUNCHER_DIED`,
  `message::CRUNCHER_DIED`). `static`
- **Both rule sets:** a star potion that kills a small guppy on 2-1/2-2 shows the chain
  0x1e..0x21 (`message::POTION_DIED`, `message::show_chain_desc`), as `docs/re/objects/food.md`
  (level 3) describes Deluxe's calls; the port showed only 0x1e. `static`

## 4. Input (C43)

- The view passes presses on the menu bar (y ≤ 75) only to the shop buttons, and those not while
  the board is paused (`_on_shop`). In our sim this is `apply_inputs`' `Input::Click` (the
  player's path); `Board::click` is the board's own press (the remaster's `mouse_down`) and
  takes y 61..75 like it, but no shop buttons. `Input::Buy` is ignored while paused. `static`
- A right-click on Presto opens the change menu only when an owned pet other than Presto exists
  (`_presto_menu` lists the owned pets; with none it does not open). Then nothing happens, not
  even "Recharging...". `static`
- The Amp's two crackles (EEL3) are not throttled, and the zap plays no death sound. `static`

## 5. Difficulty (C06)

- `difficulty::Difficulty` is its own setting, beside `Rules`: on `Board::difficulty`,
  `Game::difficulty` and `LevelLog::difficulty` (saved as `difficulty=<code>`; saves without
  the line load as `Original`). Only the remaster's codes 0 ("Original (reference)") and 2
  ("Normal") are ported. `static`
- The default: `Difficulty::for_rules`: `Normal` under remaster rules (the remaster's menu
  default maps "Normal" to board code 2, NV `start`), `Original` under Deluxe rules.
  `Game::new_with` applies it; the app takes `--difficulty normal|original`. A bare `Board`
  (and every board-level functest) plays at `Original`, as the remaster's `new_board` does.
  `static`
- `Normal`: alien health ×1.25 for every alien made through `Board::new_alien` (waves, minis,
  summons). Cyrax is not scaled: NT `new_alien` sets his health after the scaling. `static`
- `Normal`: egg pieces cost `round(price × 125 / 1000) × 10` (`_egg_scaled`): $6250, $12500,
  $18750, $125000 for 5000, 10000, 15000, 99999. `Board::set_difficulty` reprices the egg
  piece from the level's table. Coin intervals are unchanged at code 2. `static`
- Not ported: Easy (−1), Hard (1) and SEGS Brutal (3), which also change the drop interval, the
  starving rate and alien moves. `static`

## 6. Functest changes that ask the remaster's question

- The unlock helpers read `Shop::unlocked`; tests that clear the bar call `Shop::lock_all`.
  The `brd`/`bare`/`new_board` helpers unlock the guppy like `new_board`. `static`
- The growth-message tests (400-404) report the timer the first growth left: the remaster
  calls its growth check twice with no tick between. `static`
- The view tests (t_80) run at `Normal`, as the remaster's view does; the drawn-alien tests make
  their alien with `Board::new_alien`. 3108 presses through `apply_inputs`; 3254 leaves out the
  purchase's own BUY (the remaster injects the win event alone). `static`
- The scripted runs (541-549) press the board directly (`Board::click`), like the remaster's
  `mouse_down`. The `buy` helper (the remaster's `spawn_bought_*`) also buys on a board that is
  over. The Presto lookup tests (757, 758) own a pet, so the menu (the proxy for "found") can
  open. `static`

## 7. Open questions

- Whether the remaster's hatch screen plays its own `won` too (it does in `ui/hatch_screen.gd`)
  and so the app should not double it. `guess`
- The remaster unlocks the Breeder slot when a Breeder reaches stage 1; our Breeders do not
  report stage-ups (tank 4 unlocks it from the start anyway). `guess`
