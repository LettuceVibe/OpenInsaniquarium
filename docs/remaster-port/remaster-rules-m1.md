# Remaster rules: strict pass on t10/t20/t30/t40 (package m1)

Status: everything here is **`static`**. It was read from the decompiled GDScript of the Godot
remaster (`native/native_tank.gd`, called NT here, and `native_view.gd` for drawing) and checked
against the remaster functest suite under strict comparison. None of it is traced against the
original binary. Deluxe stays the default. Every change is guarded by `rules.remaster` (or a
flag copied from it, such as `World::remaster` or `PetCtx::remaster`) and marked `// remaster:`
in the code.

## 1. Pet glow (pets 11, 12, 16, 18)

NT keeps a `glow` value on each fish-shaped pet and steps it in the pet update, but only while
the pet is not turning: Shrapnel +0.1; Gumbo +0.1 while an alien or a Bilaterus is in; Amp
+0.1 while charged (`drop_cnt >= drop_thr`) and +0.5 otherwise; Angie +0.01. At 1.0 or more it
wraps to -1.0. The port keeps this in `Fish::glow` (`itchy.rs`, `step_glow`). The value is 0 under
Deluxe rules. `static`

The view (`_draw_fpet`) draws an additive glow at alpha |glow|. Shrapnel gets his own cel, only in
the last 50 ticks before a drop. Gumbo gets `gumbolight`, tinted yellow, while an alien or a
Bilaterus is in. Amp gets the 160×60 `ampcharge` cel centred at (x+80, y+30), at twice the
glow. It shows while he is charged, tinted by his clicks (0: pale yellow, 1: orange, 2: red),
and also while he is discharged and the tank is calm. Angie always gets `halo`. The app draws
these in `scene.rs` (`remaster_glow_cel`). Deviation: NT draws its glow layer above the whole
tank, but the port puts each glow just above its own pet. `static`

## 2. The Presto-change flag (`c230`)

NT sets `c230` only on a pet made by a Presto change, and never on a pet bought or revived. It
drives the smoke puff (`c248`, which also counts for Nostradamus), and Blip never scans while it
is set. The port's `presto` flag also covers pets started with Presto in the roster, so it is
not the same thing. Under the remaster, `Board::presto_change` sets `Fish::changed`. The puff
(sim and app) and Blip's scan read `changed` instead of `presto`. This fixes T1041 and T0957.
`static`

## 3. Inert fields that NT reports

Several NT fields exist and show in the suite's snapshots, but nothing ever changes them. The
port now carries them with their NT start values. `Fish::abil2` and `Fish::angie_cd` are
always 0. `Food::special` is 0. Starcatcher and Guppycruncher get `stage` 0 and a fixed size of
80. Guppycruncher also gets `facing`, which is updated after his eat animation. This fixes
T0858–T0879, T0955 and the shop buys T1474–T1535. `static`

## 4. Starcatcher and Guppycruncher revive: the double entry

NT's revive (kinds 8/9) appends the new creature to the fish list a second time. So it updates
twice a tick, and its death leaves one entry behind as a ghost. The port gives each one
`entries` (1, or 2 after a remaster revive) and a `ghost` flag. `update_one_fish` runs a
two-entry creature a second time. On death, it keeps the body as a ghost with one entry. A dead
ghost is then dropped with no effects. An alien that eats a two-entry Starcatcher also leaves a
ghost. Deviation: counts of the list's size elsewhere (for example Prego's fish count) still
see only one entry. This fixes T0328 and T0329. `static`

## 5. Breeder growth unlocks its bay

In NT, a Breeder that reaches stage 1 reveals the Breeder slot (bay 1). The port's
`breeder_growth` pushes `BREEDER_GREW` on `World::stage_ups`, and `remaster_stage_up` turns it
into `shop.reveal(Breeder)`. This fixes T0406. `static`

## 6. Virtual-tank coin values and sounds

In the Virtual Tank, NT values coins by kind: 1/8/18 → 1, 2/9 → 2, 3/10 → 3, 4/5/11/12/17 → 5,
6/13/15 → 10, 7/14 → 20, anything else → 0 (`Coin::value_virtual`,
`RemasterCore::coin_value`). On a virtual board, the points sound is always plain Points, after
the usual draw. Kinds 7 and 14 play BonusCollect. The bonus-round collect table maps 4/5/11/12 to
diamond, 6/13 to pearl and 7/14 to bonuscollect. This fixes T0447–T0466. `static`

## 7. Touch slop and the tank-5 virtual click

NT's touch hit test widens coin and pearl hits by a slop (14 px for touch, 0 for the mouse).
`Board::click_touch(x, y, slop)` takes it, and `click` is `click_touch(x, y, 0)`. The final
battle's click takes the slop too. A water click in the final battle under the remaster
starts a feed hold and records the click time, as NT's mouse-down does. A virtual-mode board
skips the tank-5 route. The app still sends mouse clicks only, with no touch input yet. This
fixes T0502 and T0508. `static`

## 8. Nimbus: engage result and launched pellets

`_fpet_engage` returns whether Nimbus had a target this tick. The port keeps that in
`Fish::engaged`. NT's `_nimbus_target` and `_nimbus_toss` skip any pellet whose `launch` is not
0. That field never goes back to 0, so a pellet Nimbus has tossed is never chased or tossed
again. Under the remaster, the port's target scan and toss both skip `tossed` pellets. This
fixes T1018. `static`

## 9. Smaller items

- Nostradamus's potion is made with `blocked` (the port's `delay`) 0. `static`
- A new alien that is not kind 7 starts its NT state timer at 200 with period 400 (T1046–T1053
  `ptimer`/`pthr`). `static`
- T0911 (Stinky collects a coin): the run's `earned` and its event list are now reported,
  stepping through `advance_clock` and `update_pet_only`. `static`

## 10. Deviations and tests left failing

These still fail under strict comparison, and no value was made up for them:

- Fields that are Godot internals: dictionary `keys`, `has_t6`, `has_jaw_state` and the state
  digests (T0086–T0106, T0541–T0549, T0733, T1046–T1053). T0542–T0549 also have real
  event/draw differences in their scripts that were not looked into.
- The wide view (853/1120 px): `world_w`, `wallet_x`, `home_1120` (T0037–T0041, T0059–T0063,
  T0495, T0885–T0906).
- The time trial (`tt_ticks_left`), which the port lacks.
- Tank 6 and its creatures, pets and items (T0072, T0106, T0381, T0414–T0434, T0552, T0739,
  T0740, T0756, T0951, T1059, T1238, T1288, T1392, T1648).
- Bonus-round money (T0043) and missile kinds 3+ (T1383), which have no counterpart in the
  port.
