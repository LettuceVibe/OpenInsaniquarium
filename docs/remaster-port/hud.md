# Tank HUD and glow passes (remaster port)

The tank screen's shop bar, money counter, "Tank n-m" label and the additive flashes over
aliens and warps, as the app draws them, and where the remaster's in-level view
(`native_view.gd`) differs. Code: `crates/insaniquarium-app/src/hud.rs` (Bevy-free, used by
`scene.rs` and included by path in the remaster functest, `t80.rs`), drawing in `scene.rs`.
Deluxe behaviour is in `docs/re/sim/shop-bar.md#button-art` and
`docs/re/objects/alien-sylvester.md#7-drawing-and-sound-presentation`.

Remaster sources: `native_view.gd` `_update_hud`, `_slot_art`, `_label_color`, `_draw_alien`,
`_draw_warp`, `_consume_events`; `native/native_tank.gd` `shop_available`, `new_alien`;
`shell/game_data.gd` `scene_index`, `VT_BACKDROPS`.

## 1. Shop buttons

`static` (both readings are from code; no frame of either game is compared).

- **MAX** (`hud::maxed`, `hud::price_text`): food quality at 2, food quantity at 9 and, in
  both rule sets, the laser at 12 (`shop-bar.md` says the button goes to MAX at 12; the app
  used to keep showing the price). remaster: an armed star potion also reads MAX until it is
  dropped (`shop_available` 5: `not potion_armed`). A MAXed button is disabled
  (`hud::disabled`): no hover or pressed art.
- **Food-quantity number** (`hud::quantity_digit`): Deluxe `min(qty + 1, 9)`, none at MAX.
  remaster: `qty + 1` always, so the capped button shows "10" over MAX (`_slot_digit`).
- **Dimmed buttons** (`hud::dimmed`), remaster only: a button whose item is MAXed or costs more
  than the money in hand draws its icon tinted (140, 140, 153) at alpha 204 and the button
  (153, 153, 179) (`_slot_icon` / `_slot_disc` modulate (0.55, 0.55, 0.6, 0.8) and
  (0.6, 0.6, 0.7, 1)). Deluxe draws them alike.
- **Position** (`hud::slot_x`): `BUTTON_X` of the slot's bar position.

## 2. Labels and backdrop

`static`.

- The money counter's text is the money in decimal (`hud::money_text`).
- The backdrop per tank (`hud::backdrop`): 1, 2, 4, 5, 6 for tanks 1–5. The remaster's files
  are the same pictures under other names (its aquarium3 is the original's aquarium 4,
  aquarium4 is 5, aquarium_castle is 3).
- The "Tank n-m" label colour (`hud::label_colour`) is keyed by **backdrop**, as the comment at
  the draw always said and as the remaster's `_label_color` reads the original
  (`[1, 2, 4, 5, 6][tank − 1]`): backdrop 2 → (220, 150, 150), 3 → (125, 200, 215),
  4 → (60, 180, 80), else (165, 140, 80). The app had keyed it by tank, so tank 3 drew
  (125, 200, 215) and tank 4 (60, 180, 80); now tank 3 is (60, 180, 80) and tank 4
  (165, 140, 80). This applies to both rule sets.

## 3. Glow passes

`static`.

`hud::alien_glow`, `hud::warp_glow`; `hud::creature_glows` lists them in draw order (warps,
Cyrax, aliens), which is what the functest compares with the remaster's `glow_calls`.

- **Hit flash**: the alien's cel again, additive white, alpha `25 · cooldown` (not Gus, whose
  cooldown is his gulp, nor a mini). Unchanged.
- **Destructor fire flash** (new, both rule sets): with no hit flash and `0 < fire_anim < 10`,
  alpha `k · 255 / 5`, `k = fire_anim` or `10 − k` above 5 (`alien-kind5.md`, drawing: a
  9-frame pulse per volley). The app did not draw it before.
- **Warp glow**: `IMAGE_WARPGLOW` frame `17 − counter / 2`; frames outside the sheet's 17 cels
  draw nothing (the warp's first and last tick).
- **Warp-in**, remaster only (`hud::alien_warping`): Deluxe shrinks a new alien in from its
  warp hole while its warp counter runs; the remaster's `_draw_alien` ignores the arrival
  delay and draws it at full size (with its flash) from the first frame. Under
  `rules.remaster` the app does the same.

## 4. Not ported (the functest fields that stay missing)

`static`.

- Amp's charge glow (`ampcharge`, T3121) and the other pet glow passes (Shrapnel, Gumbo's
  light, Angie's halo): they need the remaster's per-pet `glow` pulse (`_glow_step` in the
  pet swim pass), which our fish pets don't have yet.
- Its 853-px wide view (`world_w`, `wallet_x`, the game-over dialog's `dlg_x`), game speed
  (`speed`, `speed_shown`), the mode clock label (`info_label`), time trial and challenge
  modes.
- Shop icon regions (`icon_region`, `laser_icon_x`, `food_icon_y`): rects in the remaster's
  own HD sheets, which are 4× the original (`smallswim` region 48, 64, 224, 192; `lazergunz`,
  `scl_*`). Our HD pack is 2× the original's sheets and the app's shop icons are Deluxe's
  button art, so no code of ours computes these rects.
- Presto's right-click menu of pet names (T3123 `items`): the app shows Deluxe's PRESTO
  CHANGE-O icon grid.

## 5. View effects

`static` (read from `native_view.gd`; the remaster functest compares the lists, not frames).

`view_fx.rs` (Bevy-free; included by path in the functest next to `hud.rs`) holds the
remaster view's own state for one level, fed from the board's event log
(`remaster-rules.md#5-board-events`). The app (`openinsaniquarium.rs` `step_view_fx`) gives it
each step's records, then ages it by one 28-ms tick, also while paused; a new level clears it
(`restart`), but pending timers outlive the tank screen, as the remaster's scene-tree timers
outlive its view. Ages are in seconds (`TICK` = 0.028 per step) with the remaster's limits.

| record | effect |
|---|---|
| `alien` | a warp hole (kind 8: at x − 10, y − 70; kind 20: none; else x + 30, y − 40, kinds 5/6 at y 280 − 40); 36 ticks |
| `warning` | alarm wash for 3 s |
| `laser`, `hit` | a beam (0.18 s), a shot mark (14 ticks) and a spark (0.6 s) |
| `zap` | a shot mark |
| `explosion`, `amp_boom` | a boom at x + 80, y + 80 (0.6 s) |
| `explode` | a spark |
| `eaten` | 2–4 blood puffs at +15..34 px (0.12 s; a view-only stream), counts a fish eaten |
| `starved` | counts a fish starved |
| `recharging` | "Recharging..." floats up from x + 20, y − 10 (1.1 s) |
| `won` | the applause 0.6 s later |

After the records: a lost board raises the game-over dialog; a won one schedules the view's
`level_done(true)` 0.8 s later (kept as state; our `Game` moves to the hatch screen itself).
With 28-ms steps the applause fires on the 22nd step after the win.

Drawing under remaster rules (`scene.rs` `fx_cels`, `Fonts::fx_text`): the board's effect
shots are not drawn; instead each shot mark draws `IMAGE_CROSSHAIR` additively, frame
`age / TICK / 2` while below 5, tinted by laser level (`_shot_tint`); sparks and booms draw
`IMAGE_EXPLOSION` frame `min(9, age · 40)` (boom `age · 22`) 50 or 150 px wide, centred;
blood `IMAGE_CHOMP` frames 0–4 from its second tick, 30 px wide at +15, +15; the alarm is a
640×480 (255, 0, 0) layer at alpha 0.12 while `floor(alarm · 4)` is even; floating texts in
ContinuumBold14 rise 36 px a second. Deviations: floating texts don't fade (our text layers
have no alpha), warp holes are still drawn from the board's warps (the same picture), and
the wash also covers the menu bar.

The view also keeps the pointer (`mouse`, the remaster's `board.mouse_x/y`): the app passes
cursor moves over a running remaster tank, not while paused, under the in-game menu, or
once the level is won or lost (`takes_input`).

The money counter shows in the bonus round too: the remaster's bonus board zeroes its money
at start (`start_level`) and its view still draws the counter, so `BonusRound::money` (0,
nothing pays into it) is drawn where the tank draws its counter.

The game-over dialog under remaster rules is "Oops!", "All of your fish have died!" and the
loss summary (`_loss_summary`: "%d starved, %d eaten." and a tip for the bigger cause), with
a Retry button. The strings are the remaster's: `view_fx::LossTexts` finds them by FNV-1a
hash among the English keys of `<project>/data/lang/vi.json` (`--remaster-project`); without
the project the dialog stays Deluxe's.

The music follows the threat (`NativeTank.music_state`, in `Game::step_tank`): with aliens,
a Bilaterus or Cyrax in the tank and no alien fight playing, the fight is cued, as when a
threat arrives without the wave's own cue.
