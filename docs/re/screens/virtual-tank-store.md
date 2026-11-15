# Virtual Tank store (Deluxe Fish Emporium, `Sexy::StoreScreen`)

The Virtual Tank's shop. It is a full-screen widget over the paused VT board. It has 8 item slots: 3 down the left, 4 across the top, and 1 backdrop slot at the bottom right. There is also a shell counter, a Back button, and Meryl, who blinks and talks in a speech bubble when you hover an item. The stock depends on a per-profile seed and the day number. Each slot can be bought once per stock day.

Class `Sexy::StoreScreen`: vtable `0x005a1654`, listener vtable `0x005a1630`, object size `0xbb0`, held at `app+0x810`. The item buttons are `Sexy::StoreButtonWidget`: vtable `0x005a719c`, size `0x160`. Offsets are raw and relative to `this`. `app = [0x5eb6a4]`, `profile = app+0x8b8`, `board = app+0x730`, game mode `app+0x87c` (5 = VT). RNG primitives are in `framework/rng.md` (`MTRand::SRand` @ `0x0040ae50`, `Next` @ `0x0040aeb0`, 31-bit output, unsigned modulo).

Confidence: `static` throughout. Everything here comes from reading the disassembly; nothing has been checked against a capture.

## Function map

`static`

| Address | What |
|---|---|
| `0x0054bca0` | `App::ShowStore`: kills dialogs, removes the old store, pauses the board (`0x53db80(1)`), imports screensaver shells (`0x514b00`), then builds, sizes, adds and focuses the new store |
| `0x0052b2d0` | `StoreScreen` ctor (widgets, layout, blink timer, music) |
| `0x0052ff90` | slot 20 `AddedToManager`: adds the children, then `Generate(0)` |
| `0x0052fea0` | `Generate(dayDelta)`: seeds and builds the stock |
| `0x00519eb0`, `0x00519f70`, `0x0052fe10`, `0x0052f0d0` | slot generators (see the generator below) |
| `0x0051b260` | `MakeFish(mode, excludeType, cap)` |
| `0x00519e00` | `BasicFish()` |
| `0x00519890` | `Variant(fish, allowRare)` |
| `0x00519a00` | `Schedule(forced)` |
| `0x00519d30` | `AddFeatures(fish, forced)` |
| `0x005199a0` / `0x005198f0` / `0x00519be0` | food-345, food-1000s and combo feature helpers |
| `0x00519650` / `0x00519700` | feature validity check / feature reset |
| `0x005195e0` | `Eligible(cap, type)` |
| `0x00519730` | `Price(fish)` |
| `0x00501060` | `Category(fish)` (shared with the fish screens) |
| `0x0052fb80` | `Special()`: picks a special fish |
| `0x0052b800` | `MakeSpecial(id)` |
| `0x0051c0b0` | `TankHasSpecial(id)` |
| `0x0051a1b0` | slot 22 `Update` |
| `0x0051a120` | slot 52 `MouseMove` |
| `0x0051a260` | slot 50 (clears the stuck selection) |
| `0x0052bb50` | overlay draw (slot 44) |
| `0x0051b9e0` / `0x0051b790` | `Line(button)` / `FishLine(fish)` (speech text) |
| `0x0052bf90` | listener `ButtonDepress` |
| `0x0052bd70` | `Buy()` |
| `0x0054eec0` | App dialog-button handler: naming OK |
| `0x0054cc70` | name easter eggs |
| `0x00533a40` | `FishNamingDialog` ctor |
| `0x005331a0` | `StoreButtonWidget` ctor |
| `0x00537230` / `0x00537290` / `0x005372f0` / `0x005363d0` / `0x00536350` | `SetItem` / `SetFish` / `SetSold` / `Enable` / `SetPrice` |
| `0x00531a60` / `0x00531c30` | button Draw (slot 26) / button price and highlight (slot 44) |

## Fields

`static`

StoreScreen:

| Offset | Meaning | Initial |
|---|---|---|
| `+0x94` | overlay widget (vtable `0x5a1514`, 640×480, not mouse-visible); its draw calls store slot 44 | |
| `+0x98` | Back button, id `0x63` | |
| `+0x9c..+0xb8` | the 8 `StoreButtonWidget`s, ids 0..7 | |
| `+0xbc` | the selected (pending-purchase) button | null |
| `+0xc0` | shell counter label | |
| `+0x1c4`, `+0x1c8` | top-row x origin 192 and pitch 111 | |
| `+0x1cc` | Meryl blink timer (anim time; counts down) | `appRNG%150 + 100` |
| `+0x1d0` | the store's own `MTRand` (the **store stream**) | seeded in `Generate` |
| `+0xb98/+0xb9c` | `seed64`, the stock day (int64) | |
| `+0xba0` | thanks timer | 0 |
| `+0xba4` | bought-something flag (Back saves when set) | 0 |
| `+0xba8` | hovered slot, −1 for none | −1 |
| `+0xbac` | ticks since the hover changed | 0 |

StoreButtonWidget:

| Offset | Meaning |
|---|---|
| `+0xb0` | plate image (2-cel strip; normal cel = left half, over/down cel = right half) |
| `+0x120` | app |
| `+0x124` | fish object (kind 1) |
| `+0x128` | price |
| `+0x12c` | price text |
| `+0x148` | selected (swaps the normal and over cels, `0x532ec0`) |
| `+0x14c` | kind: 0 sold, 1 fish, 2 Bubbulator, 3 backdrop, 4 Alien Attractor, 5 Food Upgrade |
| `+0x150`, `+0x154` | price anchor (x, y), local to the button |
| `+0x158` | param (the backdrop id) |

Profile fields used here (reset `0x00501530`, sync `0x00503730`):

| Field | Meaning |
|---|---|
| `+0x48` | shells (200 at reset) |
| `+0x72..+0x77` | backdrop owned ×6 (backdrop 0 owned at reset) |
| `+0x90` | Bubbulator owned |
| `+0x94` | Alien Attractor owned |
| `+0x98` | store seed: one `gMTRand` `Rand()` (`0x0040f9e0`) drawn at profile reset |
| `+0xa0` | the stock day the sold flags belong to (int64; the sync saves only the low dword) |
| `+0xa8..+0xaf` | sold flag per slot |
| `+0xb0` | bonus-store purchase count (`bonus-screen.md`) |

The global `0x005e89dc` is the VT food level; the store sets it to 2. The board serializer saves it (`0x00546853`); see `sim/virtual-tank-sim.md`.

## Stock day and seed

`static`

`Generate(d)` @ `0x0052fea0` is called once, from `AddedToManager` with `d = 0`.

```
seed64 = (int64)[0x5e8f1c] + app.day64[app+0x748] + d      // stored at +0xb98
store.rng.SRand( (u32)(low32(seed64) + profile[+0x98]) )     // no mask
profile.ResetSoldIfNewDay(seed64)                            // 0x00501490
run the slot generators, then enable/sell each slot
```

- `0x005e8f1c` is a debug day offset in `.data`. Its initial value is 0, and no code writes it.
- `DayNumber()` @ `0x005005b0` computes the day:
  - `t = _time64()`, clamped to ≥ 0; `tm = localtime64(t)`.
  - `midnight = t − 3600·hour − 60·min − sec`.
  - `day = midnight / 86400` (signed 64-bit) + `[0x5e8f1c]`.
  - So the day is local midnight counted in UTC days.
- `app+0x748` (the store day) is written only at app init (`0x0054db85`) and when the registry value `ldinfo` is loaded (`0x00552000`), as `max(realDay, ldinfo)`.
  - `ldinfo` is the last day seen (`app+0x740`, saved at `0x0054e22c`).
  - App Update (slot 42 @ `0x0054c9c0`) moves `+0x740` forward but never touches `+0x748`.
  - So **the stock day is fixed for the whole run**. It changes only on the next launch, and it never goes back below the last saved day: winding the clock back doesn't bring back an old stock.
- `ResetSoldIfNewDay` (`0x00501490`): if `profile+0xa0 ≠ seed64`, it stores `seed64` there and zeroes `+0xa8..+0xaf`.
- Closing and reopening the store on the same run rebuilds the same stock from the same seed, and the sold flags carry over.

## Generator

`static`

`N()` means `store.rng.Next()` (store stream `+0x1d0`). Fish constructors are the ordinary object ctors. Any RNG they use (app stream / Fish::Init) belongs to the fish package; the store-stream draws listed here are the only ones on `+0x1d0`.

**1. `0x00519eb0`: slots 0 and 1.**
- Slot 0 is a plain guppy (ctor `0x4eef00`); slot 1 is a plain Oscar (ctor `0x4efda0`).
- No store draws.

**2. `0x00519f70`: slots 3 and 4.**
- Make a guppy and an Oscar, then `Variant(guppy, 1)` → slot 3 and `Variant(oscar, 1)` → slot 4.
- `Variant(f, allowRare)` @ `0x00519890`:
  ```
  rare = allowRare ? (N()%30 == 0) : 0
  seed = N()%1000
  f->vfunc[0x168/4](seed, rare)      // sets variant=1, colour seed, rare
  ```

**3. `0x0052fe10`: slots 5 and 6.**
```
first = MakeFish(0, -1, 9)                       // slot 5
sel   = Schedule(forced=1)                        // no draw
second = null
if sel == 8: second = Special()
if !second: second = MakeFish(1, first.type, sel); AddFeatures(second, forced=1)
slot 6 = second
```

**4. `0x0052f0d0`: slot 2 (featured) and slot 7 (backdrop).**

Slot 2 is the first case that applies:

| Condition | Slot 2 |
|---|---|
| `profile+0x90 == 0` | Bubbulator, kind 2, 20000 |
| `profile+0x94 == 0` | Alien Attractor, kind 4, 50000 |
| `[0x5e89dc] == 0` | Food Upgrade, kind 5, 20000 |
| no tank object has special id 2 | `MakeSpecial(2)` |
| otherwise | `f = MakeFish(0,-1,9)`; then `if (N() & 1) == 0: AddFeatures(f, 0)` |

Slot 7:
```
cands = []
for i in 0..5:
  if profile.backdrop[i] == 0:
    if i < 5 or N()%5 == 0: cands.push(i)     // the draw happens only when backdrop 5 is unowned
if cands: kind 3, param = cands[seed64 % len], price 15000     // seed64, not N()
else:     f = MakeFish(1,-1,9); if (N()&1)==0: AddFeatures(f,0)
```

**5. Enable or sell.** For each slot i in 0..7: if `profile.sold[i] == 0` and the button's kind ≠ 0, call `Enable` (`0x5363d0`: mouse-visible, price text); otherwise call `SetSold`.

### MakeFish(mode, excl, cap) @ `0x0051b260`

`static`

```
if mode and N()%100 <= 75:
    f = BasicFish()                    // N()&1: 0 guppy, 1 Oscar
    if N()%100 <= 75: Variant(f, 1)
    return f
repeat 100 times:
    r = N()%100
    type = cumulative pick over [Penta 26, Grubber 25, Gekko 25, Breeder 10,
                                 Ultra 5, BiFish 3, BallFish 3, Sylvester 3]   (no hit → first)
    if type == excl or !Eligible(cap, type): continue
    construct (Ultra 0x4f02a0, Gekko 0x4ef9a0, Penta 0x4ec0f0, Grubber 0x4ea7b0,
               Breeder 0x4ee530, Sylvester 0x4f01e0, BallFish 0x4f0570, BiFish 0x4f0630)
    if BiFish: f+0x230 = N() & 1       // draw form (store icon row, see Item art)
    return f
return MakeFish(mode, -1, 9)
```

`Eligible(cap, type)` @ `0x005195e0`:

| cap | Excluded types |
|---|---|
| 1 | BallFish, Penta |
| 4 | Penta, Grubber, BallFish |
| 5 | BallFish |
| 6 | Penta, Grubber |
| other | none |

### Schedule(forced) @ `0x00519a00`

`static`

A 100-entry table is built once (guard `0x5e9220`, table `0x5e9090`). For index i, the first rule that applies gives the entry:

1. `i%10 == 0` → 8 if `(i/10)` is odd, else 7.
2. i even → 5.
3. `i%10 ∈ {1,5}` → 3.
4. `i%10 == 3` → 1.
5. `i%20` → `{7: 2, 9: 0, 17: 6, 19: 4}`.

`forced` → `table[seed64 % 100]` (signed 64-bit remainder, no draw). Otherwise `r = N()%100` picks cumulatively over weights 48→5, 20→1, 10→3, 5→2, 5→0, 5→6, 5→4, 2→7.

### AddFeatures(f, forced) @ `0x00519d30`

`static`

```
for try in 0..100:
    if try >= 50: forced = 0
    e = Schedule(forced)
    0: set +0xfc   1: set +0x104   2: set +0xf6   3: set +0x110   4: set +0xf5
    5: f0 = [3,4,5][N()%3]
    6: Food1000
    7,8: Combo
    if Valid(f): return
    Reset(f)
```

- `Food1000` (`0x005198f0`) loops `f0 = [1000,1005,1006][N()%3]`:
  - Ultra re-rolls on 1005.
  - Oscar, Grubber and BiFish re-roll on 1000.
  - Sylvester is forced to 1000.
- `Combo` (`0x00519be0`): `k = N()%7`:

  | k | Features |
  |---|---|
  | 0 | fc + 104 |
  | 1 | fc + 110 |
  | 2 | 104 + 110 |
  | 3 | f5 + f6 |
  | 4 | 104 + f6 |
  | 5 | fc + 104 + 110 |
  | 6 | one of fc/104/f6/110/f5 by `N()%5`, then `N()&1` → 0: Food1000, 1: food-345 |

  Combo has its own 100-try validity loop.
- `Valid` (`0x00519650`):
  - `+0x104` needs `Eligible(1)`.
  - `+0xf5` needs `Eligible(4)`.
  - `f0 ∈ 3..5` needs `Eligible(5)`.
  - `f0 ∈ {1000, 1005, 1006}` needs `Eligible(6)`.

### Category and price

`static`

`Category` @ `0x00501060`:
- `+0x124 ≠ −1` (special) → 8.
- Otherwise count the set features: fc→0, 104→1, f6→2, 110→3, f5→4, f0 3..5→5, f0 1000s→6. More than one → 7; none → 9.
- Category 0's fish draws with a pulsing alpha (`0x4d6d10`).

`Price` @ `0x00519730`, by category:

| Category | Price |
|---|---|
| 0, 3, 6 | 30000 |
| 1, 2, 4, 5 | 25000 |
| 7 | 40000 |
| 8 | 50000 |
| 9 | `(base/5)*5`, or 10 if ≤ 0 |

Base prices:

| Type | Base |
|---|---|
| guppy | variant ? (rare ? 2500 : 500) : 25 |
| Oscar | variant ? (rare ? 5000 : 1000) : 100 |
| Ultra, BiFish | 10000 |
| Gekko | 3500 |
| Penta, Grubber | 2500 |
| Breeder | 5000 |
| Sylvester | 15000 |
| BallFish | 20000 |
| other | 100 |

An add of +5000 for category ≠ 9 is dead code: the category price overwrites it.

### Specials

`static`

`Special()` @ `0x0052fb80`:
- The excluded set starts as {5, 2}, plus the `+0x124` of every object in the VT board's master set (`board+0x104`). So a special is "owned" exactly while it lives in the tank; selling it brings it back.
- Candidates are the ids 0..5 not excluded. Pick `cands[N()%n]`; none → null.
- `MakeSpecial(id)` @ `0x0052b800` sets `+0x124 = id` and gives the fish a preset name (std::string at `+0xb0`).

| id | Fish | Setup | Name string |
|---|---|---|---|
| 0 | guppy | variant (not rare), colours `+0x1d8` 0x2288ff, `+0x1e8` 0xffffff, `+0x104`, f0 1006 | `0x5a5774` |
| 1 | Oscar | variant, `+0x110`, colours 0x000000 / 0x8df5be / 0x009ffa | `0x5a576c` |
| 2 | Gekko | f0 6 | `0x5a5764` |
| 3 | Oscar | `vfunc+0x168(N()%1000, rare=1)`, a **rare** variant, f0 3 | `0x5a5758` (ends in '.') |
| 4 | Ultra | `+0x104` + `+0x110`; drawn tinted 0xffaaff | `0x5a5750` |
| 5 | guppy | name easter egg, never stocked (see Buying) | |

Special 2 is also the slot-2 fallback, while no tank object has id 2 (`TankHasSpecial` `0x0051c0b0`).

## Update and input

`static`

Update (slot 22 @ `0x0051a1b0`), once per 28-ms tick:
```
if --blink <= 0:
    r = appRNG.Next()
    blink = (r%7 == 0) ? appRNG.Next()%15 + 15 : appRNG.Next()%150 + 100
MarkDirty(); hoverTicks(+0xbac)++
if thanks:
    if hovered >= 0: thanks = 0 else thanks--
```
- `appRNG` is the app stream at `app+0x7b0`. The ctor also draws once (`%150 + 100`).
- Buttons' Update calls the fish's slot 78 (store animation counter `+0x12c`).

MouseMove (slot 52 @ `0x0051a120`):
- If `thanks > 0`: `thanks = max(0, thanks−3)` and `hovered = −1`. Moving the mouse speeds up the thank-you.
- Otherwise `hovered` = the first slot whose button rect contains the point (sold slots too, via widget slot 68 `0x46e800`), or −1.

The button's own MouseEnter (slot 50) sets `store.hovered = id` and `+0xbac = 0`; MouseLeave (slot 51) sets `hovered = −1`. Store slot 50 (`0x0051a260`) unselects and clears a leftover `+0xbc`. Slot 30 (`0x0051a0c0`) brings the children to the front.

Clicks go to listener slot 1 (`0x0051a6f0`, button click sound) and then ButtonDepress (see Buying). Sold buttons are mouse-invisible, so they can't be clicked; but they still count for hover through `MouseMove`.

## Layout and drawing

`static`

Ctor `0x0052b2d0`:

| Widget | Rect (x, y, w, h) | Image / font |
|---|---|---|
| slot 0 | (1, 5, 109, 140) | `IMAGE_STORELEFTBUTTON` (170×90 strip, 2 cels) |
| slot 1 | (1, 143, 109, 140) | same |
| slot 2 | (1, 282, 109, 140) | same |
| slot 3..6 | (193 + 111·k, 38, 98, 140) | `IMAGE_STORETOPBUTTON` (188×89) |
| slot 7 | (489, 339, 121, 100) | `IMAGE_STORERIGHTBUTTON` (242×76) |
| Back, id `0x63` | (6, 440, 113, dialog-button h) | `IMAGE_DIALOGBUTTON` (`0x506760`), label `0x5a5748`, `FONT_JUNGLEFEVER10OUTLINE`, label colour (255, 240, 0) |
| shell counter | (238, 439, 80, font h) | `FONT_CONTINUUMBOLD12`, colour (250, 155, 150), right-justified, mouse-invisible; text `"%d"` of `profile+0x48` |

- The children are added in this order: 8 buttons, overlay, Back, counter.
- Price anchor `(+0x150, +0x154)`:
  - default (13, 108);
  - slots 3–6: x = 0;
  - slot 7: y = 84.
- Music: stop all, then play song (2, 0), which `assets/music.md` remaps to (4, 45), looped.

Overlay draw (slot 44 @ `0x0052bb50`), in this order:
1. `IMAGE_STORESCREEN` at (0, 0).
2. Each button's slot 44, translated by the button's position.
3. `IMAGE_MERYLBLINK` via `DrawImageAnim` (`0x456a00`) at (255, 289), with time = the blink timer.
   - The anim plays once: frames 0,1,2,1,0 with delays 3,2,3,1,1 (11 ticks total). Outside that window nothing is drawn.
   - Cels are 55×25.
4. Speech, shown if (`0 ≤ hovered ≤ 7` and `+0xbac > 15`) or `thanks ≠ 0`:
   - text = thanks ? string `0x5a577c` : `Line(button[hovered])`;
   - `nl` = count of '\n' in the text;
   - draw `IMAGE_SPEECHBUBBLE` (207×114) at (390, 220);
   - `y = 235`; if `nl < 1` then `y = 250`; then `nl < 2` → `y += 10`, `nl ≥ 3` → `y −= 5`;
   - WriteWordWrapped (widget slot 64): black, `FONT_BLAMBOTPRO8`, rect (393, y, 200, 300), line spacing 20, justification 0.

The store's own Draw (slot 26) is empty.

Button Draw (slot 26 @ `0x00531a60`):
1. The plate (ButtonWidget::Draw), translated by (15, 4) on left buttons, (0, 5) on top buttons and (0, 0) on the right button.
   - Cel 0 is normal. Cel 1 is used when over, down, or selected.
2. If the button is mouse-visible (not sold), the item art. Coordinates are local to the button and not offset by the plate translation:

   | Kind | Art |
   |---|---|
   | fish | fish slot 79 (`+0x13c`)(g, sizeClass): 0 left, 1 top, 2 right |
   | Bubbulator | `DrawImageCel(IMAGE_BUBBULATOR_STORE 43×67, 35, 23, cel 0)` |
   | Alien Attractor | `DrawImage(IMAGE_AA_STORE 58×68, 30, 20)` |
   | Food Upgrade | `DrawImageCel(IMAGE_FOOD, 40, 40, col = (updateCount+0x28 / 4) % 10, row 2)`, an animated food pellet |
   | backdrop | `DrawImageCel(IMAGE_STOREBACKDROPS, 0, 0, cel = id)`, 121×71 cels, unscaled; when over, down or selected, drawn again additive with colorize (50, 50, 50) |

Button slot 44 (`0x00531c30`), the price:
- `FONT_CONTINUUMBOLD12OUTLINE`, colour (110, 250, 110); `x = +0x150 − textW/2 + 45`.
- If not sold: `IMAGE_STORESHELL` (23×21) at (x − 20, +0x154 + 3).
- If sold: colour 0xcccccc and `x −= 5`. The text is then string `0x5a7ca4` (4 chars), set by `SetSold`.
- Text drawn at (x, +0x154 + ascent). `SetPrice` formats it as plain `"%d"`, with no separators.
- If over, down or selected: colorize (240, 255, 193) and draw the highlight. Positions are button-local:
  - `IMAGE_STORELEFTHILIGHT` (109×102) at (4, 4);
  - `IMAGE_STORETOPHILIGHT` (102×109) at (−7, −2);
  - `IMAGE_STORERIGHTHILIGHT` (128×81) at (−4, −3).
- Resulting screen positions:

  | Element | Screen position |
  |---|---|
  | left highlights | (5, 9), (5, 147), (5, 286) |
  | top highlights | (186 + 111·k, 36) |
  | right highlight | (485, 336) |
  | left price shell | (37 − w/2, 116 / 254 / 393) |
  | top price text | x = 238 + 111·k − w/2 |

## Item art (fish icons)

`static`

Fish slot 79 draws an 80×80 cel at button-local (dx, dy) with no scaling. The frame is `+0x130 = (+0x12c / 2) % 10`; slot 78 (`0x4df070` for the Fish classes, `0x4d9000` for Penta/Grubber/Breeder) increments `+0x12c`, so the icons swim. Exceptions:
- Ball uses `(c/4) % 10`.
- BiFish wraps c at 20: form 0 uses c/2; form 1 ping-pongs `|c − 10|`.

| Class | Image / row | left | top | right |
|---|---|---|---|---|
| guppy (plain) | SMALLSWIM, row by stage (stage 3 → 2, 4 → 3) | (19, 20) | (10, 17) | (19, 0) |
| guppy (variant) | SIMSWIM1 white, then additive SIMSWIM2 tinted `+0x1e8`, SIMSWIM3 tinted `+0x1d8` | same | same | same |
| Oscar plain | SMALLSWIM row 4 | (17, 17) | (7, 17) | (17, 0) |
| Oscar variant | SIMCARNIVORE row 3 white, then additive rows 1 (`+0x1e8`), 0 (`+0x1d8`), 2 (`+0x1f8`) | same | same | same |
| Ultra | ULTRA row 0 (tint 0xffaaff if special 4) | (13, −22) | (3, −22) | (3, −42) |
| Gekko | GEKKO row 0 | (23, 20) | (15, 17) | (20, 0) |
| Penta | STARCATCHER | (20, 17) | (5, 17) | (15, −5) |
| Grubber | GRUBBER | (19, 17) | (5, 13) | (15, −5) |
| Breeder | BREEDER row 3·stage | (18, 20) | (7, 20) | (15, 0) |
| Sylvester stage 1 | MINISYLV (80 px) | (20, 17) | (15, 17) | (18, 0) |
| Sylvester other | SYLV (160 px) | (−20, 0) | (−25, 0) | (−20, −10) |
| BallFish | BALLS (50 px), row: stage 1 → 2, stage 2 → 1, else 0 | (35, 35) | (20, 30) | (30, 10) |
| BiFish | BILATERUS, row 5 (form 0) / 2 (form 1) | (15, 20) | (5, 15) | (15, 5) form 0 / (15, 0) form 1 |

Size classes 3 and 4 belong to the fish-setup and info screens (other packages).

## Speech lines

`static`

`Line(button)` @ `0x0051b9e0`:

| Kind | Line |
|---|---|
| 0 (sold) | `0x5a1f70` |
| 2 (Bubbulator) | `0x5a1f34` |
| 3 (backdrop) | `0x5a1efc` |
| 4 (Alien Attractor) | `0x5a1ea8` |
| 5 (Food Upgrade) | `0x5a1e74` |
| 1 (fish) | `FishLine` |

`FishLine` @ `0x0051b790`:
1. If the fish has a name (length `+0xc4` > 0):
   - special 2 → `0x5a1e3c`;
   - otherwise the name is formatted into `0x5a1e30` if its last char is '.', else into `0x5a1e24` (buffer `0x5e9228`).
2. Else, if category < 9, table `0x51b95c`:

   | Category | Line |
   |---|---|
   | 0 | `0x5a1e00` |
   | 1 | `0x5a1de0` |
   | 2 | `0x5a1db4` |
   | 3 | `0x5a1d94` |
   | 4 | `0x5a1d54` |
   | 5 | `0x5a1d20` |
   | 6 | `0x5a1cfc` |
   | 7, 8 | `0x5a1cb8` |

3. Else by type:

   | Type | Line |
   |---|---|
   | guppy | variant ? (rare ? `0x5a1c90` : `0x5a1c48`) : `0x5a1c0c` |
   | Oscar | variant && rare ? `0x5a1c90` : `0x5a1bcc` |
   | Ultra | `0x5a1aec` |
   | Penta | `0x5a1b98` |
   | Grubber | `0x5a1b64` |
   | Breeder | `0x5a1b18` |
   | Sylvester | `0x5a1a88` |
   | BallFish | `0x5a1abc` |
   | BiFish | `0x5a1a4c` |
   | Gekko / other | `0x5a1a08` |

The thank-you line is `0x5a577c`.

## Buying

`static`

ButtonDepress @ `0x0052bf90`:

**Back (`0x63`).**
- If `+0xba4` is set and the mode is VT: save (`0x54aff0` → `0x54afd0` + board `0x5497a0`).
- Then board PlayTankMusic (`0x538940`), App RemoveStore (`0x54ad10`), and unpause the board (`0x53db80(0)`).

**Slot 0..7.**

1. If `price > shells`, show dialog `0xe` (mode 3, OK footer): header `0x5a27ec`, body format `0x5a5970` with a noun:

   | Item | Noun |
   |---|---|
   | fish | `0x5a5a08` |
   | Bubbulator | `0x5a59f8` |
   | backdrop | `0x5a59e8` |
   | Alien Attractor | `0x5a59d4` |
   | Food Upgrade | `0x5a59c4` |
   | other | `0x5a59bc` |

   `price == shells` is allowed. No sound plays.
2. Else `+0xbc = button` and `SetSelected(1)`.
   - **Fish:** `slot = board.FindFreeVTSlot()` (`0x53a890`). Capacity is 20 with the Bubbulator, else 10; the slots in use are the objects' `+0xac`.
     - −1 → dialog `0xe`, header `0x5a58c8`, body `0x5a58e0` (no Bubbulator) or `0x5a5878` (with it).
     - Else `fish+0xac = slot` and open the naming dialog `0x54c800(prompt 0x5a5850, isBreeder (unused), &fish.name, showNote=1)`.
   - **Kinds 2–5:** confirm dialog `0x23` (`0x54fdd0`): header `0x5a92f4`, width 350, yes/no buttons with yes label `0x5a92f0`.
     - Bodies: Bubbulator `0x5a5828`, backdrop `0x5a57a8`, Alien Attractor `0x5a57fc`, Food Upgrade `0x5a57d0`.
     - Yes → `0x54b900(1)` → `Buy()`. No closes the dialog.

**FishNamingDialog** (`0x00533a40`):
- Header `0x5a73f8`.
- Edit box `+0x160`: max 12 chars (`+0xf0`), max 170 px (`+0xf4`), `FONT_JUNGLEFEVER15OUTLINE`. It accepts `isprint` or space (`0x5302e0`). Enter acts as OK.
- The edit box sits at (dlg.x + 48, dlg.y + 80, dlg.w − 96, 24). The note `0x5a7408` is word-wrapped at y = 120.
- Placement is (218, 200, 400, h) while the store is open.
- The edit box starts with the fish's current name: empty for random fish, the preset name for specials.
- Cancel closes it. The button stays selected; store slot 50 clears it.

**Naming OK** (`0x0054eec0`):
- Trim `" \t\r\n"` (`0x54d040`). If the result is empty → dialog `0xe` (`0x5a90dc` / `0x5a90ec`) and the naming dialog stays open. **There are no default names.**
- Otherwise:
  ```
  kill dialog 0xf
  fish = store.Buy(); fish.name = trimmed
  EasterEggs(fish)            // 0x54cc70, case-insensitive compare 0x56592e
  board.AddFish(fish, 1)      // 0x544940
  bring the store to the front
  ```
- EasterEggs:
  - name equal to `0x5a8c2c` (12 chars) → set `+0x110`;
  - name equal to `0x59dbc0` (5 chars), on a plain guppy with no special, and no special 5 in the tank → special 5: variant, colours `+0x1d8` white, `+0x1e8` 0xff0000, `+0x1f8` white, `+0x110`, `+0x1a8 = 1`.

`Buy()` @ `0x0052bd70`:
```
thanks = 108
b = +0xbc; if !b: return
+0xba4 = 1; profile.sold[b.id] = 1
AddShells(-price)            // 0x501200, clamps to [0, 9999999]; counter refreshed
kind 1: detach fish from the button (0x531990(1)); fish+0xd0 = _time64(); VT init 0x4d6720
kind 2: profile+0x90 = 1; board+0x4fd = 1; board+0x448 = 0
kind 4: profile+0x94 = 1; board+0x4fe = 1
kind 5: [0x5e89dc] = 2
kind 3: profile.backdrop[param] = 1; board.SetBackdrop(param+1)   // 0x538a10, selects it
SetSold(b)
```
- `SetFish` (`0x537290`) already stored `fish+0xe0 = price` (the purchase price, used for refunds).
- **Sounds:** none for buying, refusing or a full tank. The button click from listener slot 1 is the only store sound. `SOUND_BUY` is used only by the hatch screen (`0x520836`); `SOUND_BUZZER` has no users.

## Selling (fish and backdrops)

`static`

Selling isn't done in the store; it happens on the VT setup screens.

**Fish** (Fish Setup, button `0x67` → confirm `0x54fc90` → `0x0052a090`):
- `refund = Resale() > 0 ? Resale() : fish+0xe0`; AddShells(refund); remove the fish (`0x4d6830`).
- A Breeder's baby (slot = mother's slot + 100) takes over the mother's slot. Note `0x5a5164` is appended to the confirm text when a baby exists.
- Resale (base slot 72 @ `0x4d68d0`):
  - −1 ("full refund", label `0x5a5078`) while `+0x111` is set, the debug offset ≤ 0, and `now − fish+0xd0 ≤ 86400` s. `0x4d6780` clears `+0x111` after 86400 s.
  - Otherwise `price / 2`.
- Overrides:
  - Fish `0x4df130`: `+0x22a` turns the full refund into half. With `+0x229`, a positive value is ×2 at stage 1, ×3 at stage 2, ×5 at stage 4.
  - Breeder and BallFish `0x4dcfd0`: ×2 at stage 1, ×3 at stage 2.
  - Sylvester `0x4d9630`: ×3 at stage 2.

**Backdrops** (Tank Setup, button id 2):
- Exactly one owned → dialog "not allowed" (`0x5a5684` / `0x5a5690`).
- Otherwise confirm (`0x5a5638`, quoting 10000) → `0x00519470`:
  - unown the current backdrop (`board+0x3e8 − 1`);
  - add 10000 shells;
  - select the next owned backdrop going forward, with wrap.
- Prev and Next (ids 0 and 1) cycle through the owned backdrops.
- Backdrop i draws as `IMAGE_AQUARIUM(i+1)`; the store thumbnail is `IMAGE_STOREBACKDROPS` cel i.

## Pet limit item

`static`

The bonus store's 6th item ("7 pet limit") only increments `profile+0xb0` (`bonus-screen.md`). No `profile+0xb0` comparison was found in the store code. Its consumer is the VT pet display (pet dialog) and is left to that package.

## Differences from the port (port now → Deluxe)

`static`

- Seed: `(store_seed + day) & 0x7FFFFFFF` → `(u32)(low32(day) + profile+0x98)`, no mask (Stock day and seed).
- Day: local-midnight day re-evaluated live, stock swaps at midnight → fixed at launch as `max(realDay, ldinfo)` (Stock day and seed).
- Specials: special 3 is a non-rare variant → a rare variant (Specials).
- BiFish: the extra `N()&1` draw is discarded → kept as the draw form `+0x230` (MakeFish, Item art).
- Special 5 (name easter egg) and the 12-char `+0x110` name egg: absent → applied on naming (Buying).
- RNG side streams: store stream only → the ctor and Update also draw from the app stream for Meryl's blink (Update and input).
- Name: 32 chars, any → 12 chars and 170 px, isprint/space (Buying).
- Name prefill: empty → the special's preset name (Buying).
- Blank name: falls back to the species name → refused with an error dialog; no default names (Buying).
- Sounds: BUY on purchase, BUZZER on refusal → none, only the button click (Buying).
- Fish refund: full price, at any time → full only within 86400 s of purchase, else `price/2` with stage multipliers (Selling).
- Selling the selected backdrop: selects `owned[0]` → the next owned backdrop going forward, with wrap (Selling).
- Food Upgrade art: Bubbulator image → animated `IMAGE_FOOD` row 2 at (40, 40) (Layout).
- Backdrop thumbnail: scaled 132×82 at (484, 335) → unscaled 121×71 at the button origin (489, 339), plus an additive highlight copy (Layout).
- Fish icons: static cel, scale 1 centred → animated swim frames at the per-class offsets in the table (Item art).
- Highlights: half-alpha additive at the remaster plate spots → drawn when over/down/selected at the button-local offsets (Layout).
- Speech: remaster font and offsets → `FONT_BLAMBOTPRO8`, bubble at (390, 220), rect (393, y, 200, 300), line spacing 20 (Layout).
- Hover delay: ≥ 15 ticks → > 15 ticks since MouseEnter (Layout).
- Thanks: a plain 108-tick countdown → cancelled by a hover, cut by 3 per mouse move (Update and input).
- Shell counter: JungleFever at (290, 449) → ContinuumBold12 (250, 155, 150), right-justified in (238, 439, 80, h) (Layout).
- Back: (10, 443, 100, 28) → DialogButton (6, 440, 113, h), JungleFever10 outline (Layout).
- Sold text: separate font → price font in grey 0xcccccc, x − 5, no shell icon (Layout).
- Hit rects: remaster rects → the button rects in the layout table (Layout).
- Music: the remaster's store song → (2, 0), remapped to (4, 45) (Layout).
- Opening the store imports `scr%d.dat` shells (Function map; `sim/virtual-tank-sim.md`). The port has no equivalent.

## Port deviations (after the Deluxe port, 2026-11-15)

`static`

The port (`vt_store.rs`, `virtual_screen.rs`, `vt_scene.rs`, `vt_layout.rs`, `vt_text.rs`) follows this spec. Where it still differs, and why:

- **App-stream draws of the fish constructors** in the generator are not made (they belong to the fish package; see Open questions). The store stream is exact; the app stream after opening the store is not.
- **Category 0's pulsing alpha** (`0x4d6d10`) on the store icon is not drawn: the pulse formula is not in this spec.
- **Selling:** `VtFish::resale` applies the gold-capable flag (`+0x22a`, the record's `gold`: a full refund becomes half) to guppies, then the `+0x229` stage multipliers, taken as set on every guppy (Oscar and Gekko clear `+0x229`; for Ultra and BiFish it is unknown, so no multiplier). `Resale` itself only compares `now − d0 ≤ 86400`; a clock set behind the purchase is the reconcile's (`0x4d6780` clears the money-back flag, `sim/virtual-tank-sim.md`).
- **Renaming** (Fish Setup, `0x68`) uses the same FishNamingDialog and OK as buying: 12 printable characters, a blank name refused with dialog `0xe`.
- **Special 5** gets its id, variant, colours and `+0x110`; its `+0x1a8 = 1` is not applied (a growth field the VT sim package owns).
- **BiFish draw form** is kept on the offer (the store icon), not on the fish record.
- **Naming:** the 170-px limit is checked by the app as keys are typed; the sim checks 12 printable characters. The naming dialog is drawn with the port's generic VT dialog panel (the edit box and note positions are approximate).
- **Mouse modality:** a modal dialog over the store is taken as a MouseLeave of the button under the mouse; store slot 50 (clear the stuck selection) is taken as any mouse move over the store outside an unsold button.
- **Stock day:** `ldinfo` is the file `vt-last-day.txt` beside the settings, shared by every player; `ldaccum` is not modelled. The real day is passed in by the app at launch.
- **Saving:** the port saves whenever the tank changed, not only when something was bought (same result).
- **Screensaver shells** (`scr%d.dat` import on opening the store) are skipped: the port has no screensaver.
- **Anim time units:** `IMAGE_MERYLBLINK`'s frame is taken from the blink timer in ticks; WriteWordWrapped's justification 0 is drawn centred (guess, as above).

## Open questions

- Fish constructors' draw counts on the app stream (Fish::Init) and VT init `0x4d6720`'s global-stream draws belong to the fish package. They decide whether the app stream stays in sync with Deluxe.
- Units of `ldaccum` (`app+0x750`) were not followed. It affects only `ldinfo`, not the stock day.
- WriteWordWrapped's justification value 0 is taken as centred (guess).
- The pet-limit consumer (see Pet limit item).
