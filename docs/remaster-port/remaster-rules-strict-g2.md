# Remaster rules: strict pass on t20/t30/t40 (package g2)

Status: the claims here are **`static`**. They were read from the decompiled GDScript of the
Godot "Insaniquarium Remaster" (`native/native_tank.gd`, called NT here) and checked against
the remaster functest suite under strict comparison. None of it is traced against the original
binary. Deluxe stays the default path. Every behaviour change below is guarded by
`rules.remaster` (or a flag copied from it) and marked `// remaster: Cxx` in the code. The
shared hooks are listed in `remaster-rules.md` §4.

## 1. Effect shots draw from the cosmetic stream (C04)

Deluxe's `EffectShot` draws a radius (and sometimes a delay) from the board stream for every
debris shot. The remaster draws its effects in the view, with no board draws. Under the
remaster, `Board::add_effect_shot` therefore takes its draws from `global_rng`. The shots still
exist, so the app still shows the debris. Only the board stream changes. This fixes the
`rand_next` after a big alien's death (Gus, the mini) and after the wreck's debris bursts
(T1200, T1204, T1214–T1216). The Gus star-potion blast keeps its six bare draws per round, and
its shots now go through the same path. `static`

## 2. Alien shot helper (C10)

`alien_shoot_only` is the remaster's `_alien_shoot` alone. In the remaster, the update animates
separately afterwards (`_alien_animate`). Our `Alien::finish_volley` animates right away,
because Deluxe postponed that step into the volley. So the hook calls
`Alien::reset_volley`, which is `finish_volley` without the animation step. The full update is
unchanged: shot followed by animation in the same tick, in both rules. This fixes `atk` 10 vs 9
and the wind-up's 40 vs 39 (T1165–T1168, T1171). `static`

## 3. Gumbo's flee speeds up his swim (C10 note)

In the remaster, each steering step of `_gumbo_seek` (once every 5 ticks while an alien is in)
raises the swim level by one, up to 5. Deluxe's flee doesn't. Under the remaster,
`Fish::update_gumbo` does the same after a steering step (`Fish::flee` now returns whether it
steered). This fixes T1034. `static`

## 4. Alien eats a fish with a missile on it

`_alien_contact` drops the missile homing on its victim (`_drop_missile`: the missile's
"explode") before the "eaten" record. Under the remaster, the board explodes that missile at
the meal. `static`

## 5. Gus slurp

In the remaster, the view plays Gus's slurp sample. Under the remaster, the board's Gus meal
uses slurp variant 0 and makes no draw for it. `static`

## 6. Object ids

The remaster numbers fish, pets, Bilateruses, missiles and food from one counter
(`board["next_id"]`). Ours (`Board::next_id`, `take_id`) counts fish, pets, Bilateruses and
missiles. Food takes no id here, so `next_id` matches only where no pellet was made in between.
Missiles now carry `Missile::seq`, and a new pet is stamped when it is added. `static`

## 7. Starcatcher facing

The remaster's `update_penta` keeps a `face`: the last non-zero `vx`, starting at 1.0. Ours is
`Starcatcher::facing`, updated only under the remaster, before the move. `static`

## 8. Fields the tests now report

These come from existing sim state: `static`

- Fish pet spawn: `h` (`Fish::widget_h`, 80), `c248` (smoke-puff counter `puff`), `morph_cd`
  (`recharge`), Gash's `c1c8` (`eat_timer`), Stanley's `shot_cd` (`timer_23c`).
- Walking pet spawn: `w`, `h` (`Pet::widget_size`, 80 × 80).
- Both: `seymour` (the Seymours in the tank plus `seymour_left`, C30), `next_id`.
- Fish pets with an alien in: `c248` and `swim` (`anim_frame`, the swim speed level).
- Food: `blocked` (`Food::delay`, ticks until edible).
- Missiles: `w`/`h` (`Missile::size`), `life` (`shot_duration`), `id` (`seq`), `age`
  (`shot_progress`).
- Boss: `c1dc`/`c1e0` (`boss_summon`/`boss_mini`).
- Tutorial: `shown` (the indices set in `Board::hints`).

## 9. Left failing (no counterpart)

These tests still fail on purpose: `static`

- Tank 6 and its pets, aliens and items: T0756, T1046–T1053 (`has_jaw`), T1059, T1238 (types
  22–28), T1288 (start pets 24–28), T1392, T1648 (items 12–14), T0951 (`t6bub`), T0739/T0740
  (the Abyss Jaw; the Jaw's draw is made, see `remaster-rules.md` §2.3).
- The 853/1120-px wide view: T0885–T0889, T0894–T0906.
- Godot internals: T0733 (a Godot digest), T1244 (`last_click_ms`), T1383 (missile kinds 3+).
- Inert remaster fields that nothing reads: `abil2`, `angie_cd`, food `special`, and
  Starcatcher/Guppycruncher `stage`. These block T0858–T0879, T0955, and the shop's
  starcatcher/guppycruncher purchases (T1474, T1482, T1490, T1498, T1505, T1511, T1519, T1527,
  T1535). The fish-pet spawns also need `glow`: real view state (an alpha pulse stepped for
  pets 11, 12, 16 and 18) that is not modelled.
- T0911 needs the remaster's `earned` counter, which is not modelled.
- T1018 needs `_fpet_engage`'s return value and object identity.
- T1041: a Presto spawned directly counts his smoke puff up to 20 in ours, as Deluxe flags him
  at spawn. The remaster counts it only for a pet a change made (`c230`). This is a real
  difference. It is left because the flag also drives Presto's dialog.
