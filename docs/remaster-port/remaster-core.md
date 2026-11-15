# Remaster core bookkeeping (`remaster_core.rs`)

The remaster's board (`NativeTank.new_board`) and its objects carry a few fields the Deluxe
board has no use for. The core-loop tests (`t_10a_rng_board` to `t_10d_coins_input`) read
them. Where they are real state, the sim now keeps them. They live in
`crates/insaniquarium-sim/src/remaster_core.rs` (a child module of `board`) and in small
additions to the object structs. Everything that changes behaviour is gated by
`rules.remaster`. Deluxe paths are unchanged. `static`

## 1. Board counters (`RemasterState`)

`Board::remaster_state` is written only under `rules.remaster`. `static`

| Field | Remaster | Updated by |
|---|---|---|
| `earned` | `_credit(…, earned = true)` | coins and pearls banked by the coin pass, the final battle's banking, and pet pickups (value × multiplier). Refunds and the level-end settling do not count. Not capped. |
| `last_click_ms` | `last_click_ms` | a press that reaches the feeding path, Gus's free food or the laser: `tick × 28`. −100000 before the first. |
| `potion_kills` | `potion_kills` | a star potion eaten by a small or medium guppy (stage 0/1) that it kills. |

These are checked by T0037–T0041 (`earned`, `last_click_ms`), T0475 (`earned` 35),
T0496/T0503/T0505 (`last_click_ms` 1400/280/560) and T0387–T0391 (`potion_kills`). `confirmed`

## 2. Object ids (`next_id`)

The remaster numbers every new object with `next_id`. We already number fish in insertion
order (`seq`, `stamp_new`). `stamp_new` now also numbers foods, coins, pearls, notes and dead
fish. `Board::next_id()` is `next_seq + 1`. `start_level_with` stamps the level's starting
objects, so a new tank-1 board's `next_id` matches the remaster's (T0037, T0086–T0105).
`new_fish` and `new_food` take the next id when they create the object, as the remaster
does (T0129–T0133, T0336–T0339). Aliens, missiles and the Bilaterus take no id here. The
remaster numbers them too, so a test that counts ids across an alien would differ.
`confirmed`

## 3. Single-step hooks (C10, extended)

Same idea as `remaster-rules.md` §4: one remaster helper, alone. `static`

| Hook | Remaster |
|---|---|
| `new_fish(x, y)` | `new_fish`: a guppy from the board RNG with the next id, not added. A tutorial board marks it (`flag228`). |
| `new_food(x, y, launch)` | `new_food`: one draw, next id, not added |
| `spawn_food(x, y, delay)` | `spawn_food`: a player pellet without paying. Over the limit gives the refund. |
| `stage_up_only(stage)` | `growth_unlock`: the shop reveals for a fish growing to `stage` |
| `update_foods_only()` | the food pass alone (star potion burst, removals) |
| `update_coins_only()` | the coin and pearl passes alone, banking into `money` and `earned` |
| `Fish::update_stanley_only` | Stanley's tick without the calm-tick idle count (`_stanley_fire`) |

## 4. Object fields

- `Fish::prev`, `Food::prev`: the position before this tick's move (`px`, `py`). Set at the
  start of the remaster update. T0143–T0147, T0340. `confirmed`
- `DeadFish::seq` and `DeadFish::size()` (160 for kind 6, else 80): the corpse's id and box.
  T0291, T0293–T0305. `confirmed`
- `Food::SIZE` (40), `Coin::SIZE` (72): the hit boxes the sim already used, now named.
  T0336, T0446. `confirmed`
- `Coin::landed()`: the coin is resting on the floor (`floor_time > 0`). Never true for kinds
  15, 16 and 20. T0446, T0472–T0474. `confirmed`
- `Coin::ticks_left(long_rest, seymour)`: the remaster's `coin_ticks_left` and blink window,
  derived from our floor timer (expiring: 20, pearl: 217, else rest total − floor time + 5;
  window min(54, total × 3/4 + 5)). T0472–T0474, T0478, T0485. `confirmed`

## 5. Behaviour changes under `rules.remaster`

- **Star potion sparks:** the potion's burst and `star_explosion` push their sparks
  directly (`alien::push_spark`: delay 0, r 255, cap 20), with no `r % 200` draw. T0342,
  T0387–T0391. `confirmed`
- **Potion turning a guppy into a nose:** `feed_only` with a star potion (food kind 2)
  turns a guppy at stage 2 or below into a nose, as `eat_check` does (`turn_into_nose`).
  T0382–T0385. `confirmed`
- **Idle ability counter (C34):** Blip, Brinkley and Walter count it too (nothing reads it).
  Stanley counts it as well, on top of `_stanley_fire`'s own count, so with no aliens his ball
  counter runs at two a tick (T0184). `confirmed`

## 6. Known deviations

- The remaster's `_fpet_ability` returns early in tank 5, so the C34 idle count does not run
  there. Ours does not check the tank: `PetCtx` has no tank number. No test covers it.
  `static`
- A Breeder's growth does not unlock bay 1 (the remaster's `_breeder_growth` calls
  `unlock_bay(1)`). T0406 is left partial. `static`

## 7. Not modelled

These tests stay FAIL because the field has no counterpart in the port: `static`

- Godot dictionary size (`keys`), time-trial clock (`tt_ticks_left`), the board fields only the
  remaster's UI reads: T0037–T0041, T0043.
- The wide view (1120 px): T0059–T0063, T0495.
- Tank 6 (left alone by design): T0072, T0086–T0106 (`has_t6`, tank-6 pets 24–28), T0381
  (bubblefin), T0414–T0424 (levels 6-1/6-2), T0427–T0434 (`boost_now`), T0552.
- The remaster's virtual-mode coin values and sounds: T0447–T0466. Our Virtual Tank has no
  per-coin value.
- Touch slop and tank-5 virtual-mode mouse: T0502, T0508.
- Godot digests in the marks: T0541–T0549.
- T0328/T0329: the deliberate double-revive deviation.
