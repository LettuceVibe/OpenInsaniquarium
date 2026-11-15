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

- The remaster view's own effect lists: laser beams, sparks, blood, booms, floating texts
  ("Recharging..."), shot marks drawn as crosshair glows, the red alarm wash after the wave
  warning (`_alarm`), and its Amp charge glow. Our shots are the original's effect shots.
- Its 853-px wide view (`world_w`, `wallet_x`), game speed, mode clock label, time trial and
  challenge modes.
- Shop icon regions (`icon_region`, `laser_icon_x`, `food_icon_y`): rects in the remaster's
  own HD sprite sheets.
- A money counter in the bonus round (the remaster's reads "0"; ours draws none).
- The game-over dialog's loss summary text, the applause 0.6 s after a win, hover tracking of
  the pointer.
