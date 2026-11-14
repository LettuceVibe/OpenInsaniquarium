# Remaster port (personal branch `remaster-port`)

This branch layers the fan-made Godot "Insaniquarium Remaster" (whose author allowed
modifying/extending it) on top of OpenInsaniquarium. **Keep it a personal branch:** it relies on
the remaster's art and logic and on PopCap content, which upstream's rules keep out of the repo.
Nothing from either game is committed here; packs are built locally.

## Running

```
openinsaniquarium --data <Deluxe install> --hd-pack <hd-pack dir> --wide [--music original|remaster]
```

| Option | Effect |
|---|---|
| `--hd-pack <dir>` (or `INSANIQUARIUM_HD_PACK`) | Draw with HD art (`crates/insaniquarium-app/src/hd.rs`). The canvas is the pack's scale × 640×480. |
| `--wide` (or `INSANIQUARIUM_WIDE=1`) | 16:9: 107 game pixels of margin each side, filled with the pack's `wide/` art (tank, menu). The play area stays the original 640 wide, so the sim (and its replay tests) are unchanged. |
| `--music remaster` (or `INSANIQUARIUM_MUSIC=remaster`) | Songs restart from their first order at the loop point, like the remaster's pre-rendered tracks. Default `original` keeps the module's own loop (intro once). See `music-fixes.md`. |
| `--start T-L` | Dev: start at level T-L as if all earlier levels were won. |
| `--auto-pets` | Dev: skip the pet screen with the first three owned pets. |
| F11 | Fullscreen. The window is resizable; the picture is scaled to fit. |

The renderer used for the tests (`render::render`, 640×480) is untouched; `render::render_view`
is the HD/widescreen one.

## Building an HD pack

Local tools (outside this repo, next to the remaster): `Remastered/tools/`.

1. `unpck.py` — extract the remaster's encrypted Godot pack (needs its key; personal use).
2. `ctex2png.py <project> <out>` — Godot `.ctex` textures → PNG.
3. `make_hd_pack.py --remaster <out>/assets/images --data <Deluxe install> --out hd-pack --scale 2`
   — matches remaster images to the original's resource ids, checks the shape, resizes to exactly
   2× the original, clamps alpha to the original's mask where it has one, builds the tank
   foreground cut-outs and the `wide/` variants.
4. `gdc.py` — decode the remaster's compiled GDScript (for reading its logic).

Pack format: `pack.txt` (`scale=N`), `<ID>.png` (N × the original), `wide/<ID>.png`
(1120 × h game pixels × N, centred on the 640-wide original).

## Status

- [x] HD art + 16:9 margins, menu over the HD backdrop, fullscreen/resizable window.
- [x] Music: original behaviour by default (already upstream); `--music remaster` option.
- [x] Tanks 2 and 3 unlocked (built and replay-tested upstream); per-tank backdrops drawn
      (upstream drew tank 1's for every tank). `tests/level_smoke.rs` plays 1-1..3-5 randomly.
- [x] Tank 4 (Breeder, Ultravore, Bilaterus, pair waves 10/11, tank-4 re-rolls): spec `tank4.md`;
      `crates/insaniquarium-sim/src/bilaterus.rs`, Breeder/Ultravore in `fish.rs`. Guesses are marked
      `// remaster:`. Known gaps: Gash swallows only guppies; shrapnel misses breeders/ultravores;
      no Blip health bar on the Bilaterus.
- [x] Bonus rounds (level 6 after tanks 1–3): falling shells for 15/20/25 s, shells go to the
      profile, then the bonus screen (`crates/insaniquarium-sim/src/bonus_round.rs`; spec
      `tank5-and-bonus.md` §1). `--start 1-6` jumps straight to one.
- [x] Tank 5 (final battle, 5-1): Cyrax, minis, summoned waves, laser-only damage, free egg →
      Presto + 5000 shells → ending crawl (`final_battle.rs`, `ending.rs`; spec
      `tank5-and-bonus.md` §2–3). Not done: boss relief, the remaster's alarm wash, per-pet swim
      cycles, creature sprites in the ending cast list.
- [x] Title screen: loader bar, then "Click here to play!" (remaster layout), with the Deluxe
      title music (Insaniq2 from order 37, `music-fixes.md`). `--level`/`--start` skip it.

Levels ported from the remaster's logic match the original only as far as the remaster does;
unlike tanks 1–3 they are not replay-tested against the original.
