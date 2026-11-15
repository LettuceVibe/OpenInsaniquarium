# Virtual Tank: simulation and persistent state (Deluxe 1.1)

The Virtual Tank (VT) as the Deluxe 1.1 binary runs it: the board in VT mode, the persistent
per-fish record (mood, feeds, days), shell drops, the Bubbulator / Alien Attractor / Food
Upgrade, feeding, hunger display, and the save files. It replaces the remaster-derived map in
`docs/remaster-port/virtual-tank.md` wherever they differ (difference list at the end).

Ticks are board ticks (28 ms; `framework/timing.md`). "Global stream" = `Sexy::Rand` @ `0x0040f9e0`
(gMTRand `0x5eb928`); "app stream" = the app MTRand at `app+0x7b0`, `Next()` @ `0x0040aeb0`
(`framework/rng.md`). Addresses are VAs in `Insaniquarium.exe` 1.1.

Everything in this file is `static`: read from code only, no capture or dynamic check.

## Mode flags

Confidence: `static`.

- VT is `app+0x87c == 5` (game mode). Every VT branch below tests this.
- `app+0x880` is **not** a VT flag. It is written only as 0, in the app ctor (`0x0054dabd`) and on
  the main menu (`0x0051f18e`), and never set non-zero in this build. Every branch on it is dead:
  the −2160/−4320 starving thresholds in `0x004d69d0` and the carnivore specs, the hunger test in
  the drop gate `0x004d6bd0`, the starcatcher silver/gold VT variant, and so on. Specs in
  `docs/re/objects/*` that call `+0x880` "VT" describe unreachable code.
- Screensaver = `app+0x358` (the `-screensaver` command-line flag), read through `0x0054abe0` →
  `0x00479fc0`. The screensaver runs the VT board (mode 5) with the differences marked
  "screensaver" below.

## Board in VT mode

Confidence: `static`.

### New tank

Confidence: `static`.

`0x0054cbf0` (enter mode 5) tries Board::Load (`0x0054cb20`; save files below). If that fails:
`InitLevel` `0x00541a20` for tank `app+0x888`, level 5, then the new-VT init `0x0053c3f0`:

1. `board+0x2bc = 0`, unpaused, `board+0x4ee = 1` (the "something changed / can save" flag).
2. Board globals reset; `board+0x440 = 0`; tick counter `board+0x444 = 0`;
   `+0x450, +0x454, +0x458, +0x45c = 0`; `+0x3b4 = +0x3b8 = time()`.
3. Show names `board+0x4fc = 1`.
4. `0x005394e0`: first alien pick (below).
5. `0x0053a4f0`: VT setup (below).
6. `0x0053aa00`: the welcome dialog, unless screensaver (uses `0x0053a980`, `board+0x2b8`).

### VT setup `0x0053a4f0`

Confidence: `static`.

Runs on new tank, after load, and again each tick that `board+0x2a7` (object added) is set.

- Weapon level `board+0x3e4 = 8`.
- Max click pellets: global `0x005df58c = clamp(guppyCount (board+0xa0) + breederCount
  (board+0xc0), 5, 9)`.
- `board+0x4fd` (Bubbulator shown) is cleared unless the profile owns the Bubbulator
  (`profile+0x90`). `board+0x4fe` (Attractor on) is cleared unless it owns the Attractor
  (`profile+0x94`).
- Bar buttons: FEED is enabled if any food-census entry is > 0. FISH is enabled if any fish has a VT
  id in 0..107. PETS is enabled if `profile+0x18 > 0`. In screensaver mode every bar widget is
  hidden. (The widgets are in the screens package.)

### What changes in the update

Confidence: `static`.

| System | VT behaviour | Where |
|---|---|---|
| Hunger | −1 per tick as in Adventure, except while singing (`+0x11c != −1`). Clamped at ≥ −1000. | `0x004d6ef0` |
| Death | A VT fish (`+0xac >= 0`) never starves: the starve check returns false. Non-VT objects (feeders) starve at hunger ≤ 0. | `0x004d69d0` |
| Prey | Aliens skip VT fish (`0x004fc070` filters `+0xac >= 0`). Carnivore-type prey must have `+0xac < 0`, so they only eat feeder guppies. | |
| Coins | Drops become shells (value table below). Non-VT objects never drop. | `0x004d7100`, `0x004d53a0` |
| Growth | Only from credited meals (3 per day per fish). | §Growth |
| Food | Click-pellets are free. The max is 5–9 (setup). The level is the global `0x005e89dc`. | `0x00540b30` |
| Hints | The Adventure hint/tutorial calls are skipped. | |
| Aliens | Only with the Attractor on (§Aliens). | `0x00547610` |
| Bubbles | Bubbulator bursts replace the ambient bubbles when shown. | §Bubbulator |
| Reconcile | Every 2048 ticks (`(board+0x444 & 0x7ff) == 0`), `0x0053a450` runs the day reconcile on every object in master list `+0x104`, hidden fish included. | |

Screensaver extra (Board::Update): every 10800 ticks with `app+0x83a` set, a random owned
backdrop other than the current one is picked with a global-stream draw.

## Per-fish persistent record

Confidence: `static`.

The VT record lives on the GameObject itself (no separate struct). Ctor defaults (`0x004e9cb0`):
`+0x8c = −1`, `+0xa4 = 300`, `+0xf4 = 1`, `+0x111 = 1`, `+0xac = −1`, `+0x11c = −1`,
`+0x124 = −1`, mood `+0x14c = 3`, everything else 0.

| Offset | Type | Meaning |
|---|---|---|
| `+0xac` | int | VT id = slot 0..cap−1. −1 = not a VT fish (feeders, pets, aliens). |
| `+0xb0` | string | Name. |
| `+0xd0` | int64 | Purchase time (`time()`). Only the low 32 bits are saved. |
| `+0xd8` | int | Purchase-date variant, `Rand()%12`. |
| `+0xdc` | int | Hometown index, 1..374 (0 for a fish born in the tank). |
| `+0xe0` | int | Purchase price. |
| `+0xe4/e8/ec` | int | Three distinct interests, each 0..330. |
| `+0xf0` | int | Diet / food option (food census). |
| `+0xf4` | bool | Shown in the tank (false = hidden/stored, kept only in list `+0x104`). |
| `+0xf5` | bool | Feature: swims backwards. |
| `+0xf6` | bool | Feature: fast. Fish::Update uses another speed divisor (`0x005c3d18` / `0x005965c0`) when `+0xf8 != 0`. |
| `+0xf8` | int | Reset to 0 on every eat. |
| `+0xfc` | bool | Feature: unusual look. |
| `+0x100` | int | |
| `+0x104` | bool | Feature: voracious. |
| `+0x108`, `+0x10c` | int | Song data (`+0x10c` feeds the singing counter). |
| `+0x110` | bool | Feature: musical. |
| `+0x111` | bool | Money-back flag (full refund while set). |
| `+0x114`, `+0x118`, `+0x11c` | int | Singing state. `+0x11c != −1` = singing. |
| `+0x124` | int | Special-fish id (−1 = plain). Meaning by value is in the store package. |
| `+0x138` | int64 | Last reconciled day (low 32 saved). |
| `+0x140` | int64 | Care-anchor day (low 32 saved). |
| `+0x148` | int | Credited meals today, 0..3. |
| `+0x14c` | int | Mood, 0..6 (3 at birth). |
| `+0x150` | int | Mood-label variant, `Rand()%1000`. |

### VT ids and capacity

Confidence: `static`.

`0x0053a890` returns the first free slot in `0..cap−1`, or −1. `cap = 20` if `profile+0x90`
(Bubbulator owned), else 10. The FISH button's scan uses the bound 108 (0x6c).

### Birth init `0x004d6720`

Confidence: `static`.

The caller sets `+0xd0 = time()` first. Then:

```
day = DayNumber(now)
+0x138 = day ; +0x140 = day - 1 ; mood = 3
+0x150 = Rand() % 1000            // global stream, draw 1
+0xd8  = Rand() % 12              // draw 2
0x004d66a0:
  +0xdc = Rand() % 374 + 1        // draw 3 (written as %(375-1)+1)
  interests: three draws Rand() % 331, each redrawn while it equals an earlier one
```

Callers: store purchase `0x0052bd70` and the breeder's VT baby `0x004f3f00`.

### Day number `0x005005b0`

Confidence: `static`.

`t = time()` (`0x0056411a`); if `t < 0` then 0. Local midnight via `_localtime64_s`:
`day = floor((t − (hh·3600 + mm·60 + ss)) / 86400) + [0x005e8f1c]`. The global `0x5e8f1c` is only
read (always 0), so it is a dead debug day offset.

### Reconcile `0x004d6780(day, now)`

Confidence: `static`.

VT fish only:

```
if +0x111 and (now - d0 >= 86400 or now < d0): +0x111 = 0
if day != +0x138:
    miss = day - anchor(+0x140) - 1
    if miss < 0: anchor = day; miss = 0
    mood -= miss
    feeds = 0
    +0x138 = day
    mood = max(mood, 0)
```

It runs every 2048 ticks (board, all objects in list `+0x104`), on load, on unpause (`0x0053db80`),
and at the start of each meal credit. A day ends with `anchor == day` only if the fish got its
third meal that day. So each fully missed day costs 1 mood. The day after the last full-care day
costs nothing yet, and the rollover past it costs 1 per day. A fresh fish has anchor = day−1, so
mood −1 is due at the first rollover where it wasn't fed 3 times. Hidden fish keep reconciling,
so their mood decays too.

### Meal credit `0x004d6f90`

Confidence: `static`.

```
reconcile(today, now)
if feeds < 3:
    feeds++
    if feeds == 3: mood = min(mood + 1, 6); anchor = today
    return true
return false
```

### Sell value `0x004d68d0`

Confidence: `static`.

Returns −1 (= full refund of `+0xe0`) while `+0x111` is set, `[0x5e8f1c] <= 0` and
`now − d0 <= 86400`. Otherwise `price / 2` (integer).

### Mood label `0x004d65f0`

Confidence: `static`.

Picks a string by mood: 0 → `0x59667c`, 1 → `0x596668`, 2 → `0x596658`, 3 → `0x59664c`,
4 → `0x596644`, 5 → `0x59663c`. For 6, one of five strings `[0x59662c, 0x596620, 0x596610,
0x596600, 0x5965f0]` indexed by `+0x150 % 5`. Any other value → `0x5965e8`.

## Hunger display and eating

Confidence: `static`.

- Hungry trigger `0x004d6920` (hunger reaches `+0xa4 + 4`): does nothing in screensaver. Otherwise
  `+0xa8 = 1` and the hungry-look level `+0xa0 = 1` if `(feeds < 3 or board+0x4ff)`, else 5.
- Hungry look `0x004d6f30`: false in screensaver. Otherwise `hunger <= 300 and +0xa0 == 0 and
  (feeds < 3 or board+0x4ff)`.
- Blip marker `0x004d6980`: `hunger < threshold and board+0x178 and (feeds < 3 or board+0x4ff)`.
- `board+0x4ff` = the "always show hungry" option. With it off, a fish that already had its 3
  meals today doesn't look hungry.
- Eat helper `0x004d6a30(isPotion)`: `+0xf8 = 0`; `board+0x4ee = 1`. If not a potion and it's a VT
  fish, `hunger = max(hunger, 300)`. Musical counter: if `+0x110`, `+0x118++`, and on every 5th eat,
  if `+0x124 != 4 and +0x114 == 0`, `+0x114 = max(+0x10c, 5)`.

## Growth (guppy Eat `0x004f1ba0`)

Confidence: `static`.

`credit = isVT(+0xac>=0) and +0x124 != 0 ? MealCredit() : false`. Growth counters only move when
`credit` is true. The hunger gain applies either way.

| Food level `+0x188` | VT hunger gain / cap | VT growth | Adventure (for reference) |
|---|---|---|---|
| 0 | +500 (+200 more with `+0x228`), cap 800 | +1 | same |
| 1 | +700, cap 1000 | +1 | +2 |
| 2 (Food Upgrade) | +500, cap 800 | +2 | +1100 cap 1400, +3 |
| 3 (star potion) | as Adventure | | |

- Potion kind 2 in VT: `hunger = min(hunger, 30)`, plus a floating 4-char text (string
  `0x598ec4`) at `(x + w/2 − 20, y − 5)`.
- Grow: when counter ≥ `+0x1a8` (VT threshold `Rand()%9 + 12`, global stream, drawn when the
  threshold is set): `stage++` while stage < 2, counter 0, pulse 10, sound GROW `0x122`. The
  Adventure hints `0x004f1840` are skipped.
- Crown: counter ≥ `8 × threshold` in VT (15× in Adventure), stage ≥ 2, ≠ 4, not `+0x1d0` →
  stage 4, sound `0x115`. Reachable in VT.

## Shell drops

Confidence: `static`.

### Interval `0x004d71d0`

Confidence: `static`.

In mode 5 the coin interval passed at construction becomes `Rand()%200 + 4320` (global stream, one
draw per fish when it's built or loaded through the ctor path). Other modes keep the argument.
Guppies use 35 while `0x5e89cc` is set (debug).

### Drop check `0x004d7100(&timer, interval)`

Confidence: `static`.

```
if mode != 5: return timer >= interval
if +0xac < 0: return false
if screensaver and board+0x400 > cap[0x5df590]: return false
eff = interval
if eff > 360: eff = max(360, interval - mood*540)
if board+0x500 == 0:            // "allow fish to drop shells" off
    if timer > eff: timer = 0
    return false
if hunger < 0:
    if timer > eff: timer = eff - 90
    return false
return timer >= eff
```

With mood 6, eff = max(360, 4320..4519 − 3240) = 1080..1279 ticks (≈30–36 s). With mood 0,
4320..4519 (≈121–127 s). A hungry fish (hunger < 0) stays 90 ticks short until fed. With drops
off, the timer keeps resetting, so nothing builds up.

`0x004d70b0` (Penta/breeder gate): VT needs `board+0x500` and (not screensaver or
`board+0x400 <= cap`). `0x004d6bd0` always passes (its only test is on the dead `app+0x880`).

### Shell values `0x004d53a0`

Confidence: `static`.

Used in VT (or when `board+0x2a5` is set). The value is multiplied by the coin's `+0x1c0`
multiplier.

| Coin kind | 1, 8, 0x12 | 2, 9 | 3, 10 | 4, 5, 11, 12 | 6, 13 | 7, 14 | 0x11 | 0xf |
|---|---|---|---|---|---|---|---|---|
| Shells | 1 | 2 | 3 | 5 | 10 | 20 | 5 | 10 |

Grubber larva drop value: 7 (`objects/larva.md`).

### Per-species drop (vtable slot 81, AddCoin `0x00544430`, vy −1.0)

Confidence: `static`.

- Guppy `0x004f1400` (runs if stage > 0 or VT fish), position `(wx+5, wy+10)`:
  - `+0x124 == −1`: kind = stage (1, 2, 4 → shells 1, 2, 5). If gold-capable (`+0x22a`), stage
    1→4, 2→6, 4→7, other→2 (shells 5, 10, 20).
  - `+0x124 == 0` → kind 7. `+0x124 == 5` → kind 7 only at stage ≥ 2.
  - Other special ids → the stage table (gold or plain).
- Oscar: kind 4 at `(wx+5, wy+10)`. Ultra: kind 7 at `(wx+40, wy+90)`. SylvesterFish: kind 6 at
  stage 1, else 7. BallFish: stage 1 → 2, stage 2 → 4, else 1. BiFish: kind 2. Gekko: kind 6.
- Gekko special `+0x124 == 2` instead spawns food every 540 ticks: from the kinds the census
  needs (census − present > 0; index 0 only if `board+0x150 == 0`), choice `Rand()%n` (global),
  via `0x00547530`. Pulse `+0x1cc = 72` at 504 and 36 at the spawn.
- Grubber: larva `0x005445a0` at `(wx+4, wy−10)`, timer `+0x1a8`, interval `+0x1ac`.
- Penta (`0x004d8e70`, per star eaten): counter `+0x1a4`. In VT it drops only on every 3rd eat
  (counter ≥ 3, then reset), behind `0x004d70b0`: kind 5 (5 shells) at `(wx+5, wy−12)`.

### Shell account

Confidence: `static`.

- Shells live on the profile (`profile+0x48`). Add `0x00501200` clamps the total to 0..9,999,999.
- AddMoney `0x0053c1e0` in VT: if not screensaver, `profile shells += v`. Always
  `board+0x400 += v` (shells this session, not saved). Then the label is refreshed (`0x0053a360`,
  format `"%d"` at `0x5adec0`).
- Shells are only earned in the VT and the screensaver. Other modes don't feed them, apart from
  the screensaver merge below.

## Feeding

Confidence: `static`.

- Click food: TrySpend `0x00540b30` always succeeds in VT (free). Bounds and the max-pellets
  rule are as in Adventure, with max = global `0x5df58c` (5–9).
- Food census `0x0053a3c0` / `0x004d7210` over shown fish (`+0xf4`), by diet `+0xf0`:
  - `0` → per class (vtable slot 70): guppy, breeder and pets need nothing. Oscar, Grubber and
    BiFish → 0 (feeder guppy). Penta → 1 (star). Gekko → 2 (larva). Ultra → 3 (feeder Oscar).
    SylvesterFish stage 1 → 3, else 4 (feeder Ultra). BallFish stage 0 → 7, stage 1 → 5, else 6.
  - `1000` → 0. `1005` → 3. `1006` → 4. `3` → 6. `4` → 7. `5` → 5.
  - `0x004d7090` gives 20 when the diet is not in {0, 6}.
- Food spawner `0x00547530(k)` (every result gets `+0x120 = 40`):
  - 0: feeder guppy (`0x00546d70`, GROW sound);
  - 1: star coin kind 3 (`0x00544630`, app and global draws);
  - 2: larva (`0x00544720`);
  - 3: feeder Oscar (`0x00544c00`);
  - 4: feeder Ultra (`0x00544e60`, sounds `0x122` + `0x140`);
  - 5/6/7: Food via `0x00543570` with arg 5/3/4.
- FEED button `0x005492b0`: works out which kinds are short (census > present; presence by
  `0x005397a0`). If more than one is short, it opens FoodDialog (`0x0054c780`). Otherwise it
  spawns each short kind. FoodDialog pick `0x005326c0` spawns if `census[k] > present[k]`, else
  buzzer (`0x5e8c40`). No cost. So the feeder limits come from the census, not a fixed count.
- Breeder (`0x004f4030` / `0x004f3f00`): a VT breeder at stage 2 with a free VT slot and no VT
  baby yet (`+0x1dc <= 0`) makes one VT baby guppy at `(wx+5, wy+10)`. The baby gets birth init,
  a copy of the parent's record (`0x004f21e0`), the parent's name plus a 4-char suffix
  (`0x59910c`), `d0 = now`, hometown 0 and gold-capable 1, and the parent's `+0x1dc++`. Otherwise
  the VT interval is 2160, and at stage 2 it makes a feeder baby (`0x00546ef0`, `+0x120 = 40`, or
  150 with diet 1000) only when feeder guppies are short.

## Store item effects `0x0052bd70`

Confidence: `static`.

`shells −= price (+0x128)`, floored at 0. Then by item type `+0x14c`:

| Type | Effect |
|---|---|
| 1 fish | create (`0x00531990`), `d0 = time()`, birth init |
| 2 Bubbulator | `profile+0x90 = 1`, `board+0x4fd = 1`, `board+0x448 = 0` (raises capacity to 20) |
| 3 Alien Attractor | `profile+0x94 = 1`, `board+0x4fe = 1` |
| 4 Food Upgrade | global food level `0x5e89dc = 2` (saved in the board) |
| 5 backdrop `id = +0x158` | `profile+0x72+id = 1`, select backdrop `id+1` (`0x00538a10`) |

## Bubbulator

Confidence: `static`.

Board::Update `0x00547610`, while `board+0x4fd`:

```
off = board+0x448 % 500
cel (board+0x44c) = off < 60 ? off % 20 : 0
if cel == 13:
    if off < 20: PlaySound(0x110, gap 3)
    n = Rand()%5 + 5                         // global
    repeat n: dx = Rand()%41 - 20; dy = Rand()%10     // global, dx then dy
              bubble at (anchor.x + dx + 25, anchor.y - dy - 15)   // 0x00538ac0
board+0x448++
```

So there are bursts at off 13, 33 and 53 of every 500-tick cycle, and the sound only plays on the
first. Without `+0x4fd`, the Adventure ambient bubbles run instead (app stream: `Next()%1000 == 0`,
then `(Next()&3)+3` bubbles plus sound `0x110`).

Anchor `0x00538b60` by backdrop `board+0x3e8`: 1 (470,300); 2, 3 (550,315); 4 (10,325);
5 (540,315); 6 (360,315); other (480,300). It is drawn in `0x0053bd90` when `+0x4fd`.

## Alien Attractor and aliens

Confidence: `static`.

Attractor anchor `0x00538c10`: 1 (267,320), 2 (255,310), 3 (260,310), 4 (270,345), 5 (292,320),
6 (210,352), other (480,300). The glow is drawn from `board+0x2c0` / `+0x2c4`.

Wave block in VT: runs only with `board+0x4fe` and no aliens, Bilaterus or missiles present. The
countdown goes −1 per tick.

- At 276: the Adventure hints are skipped.
- At 275: `0x0054c480` (VT alien music via `0x0054b020` / `0x0054b1a0`), sound `0x106`, then
  `0x00539330` instead of Adventure's four position draws.
- At 33 (with `+0x4fe`): sound `0x143`.
- At ≤ 0: `board+0x2c4 = 35`, AddAlien(kind, A, sound), then `0x005394e0`, `board+0x45c++`,
  countdown = 3000.

`0x005394e0`: `kind = [2,3,4,5,7,6,8][Rand()%7]` (global), then `0x00539330`.
`0x00539330` (VT only): point A = attractor anchor + (−39, −180), +40 x for kind 8. Point
B = (`Next()%450 + 20`, `Next()%195 + 105`): two app-stream draws, x then y. It is also called on
every unpause (`0x0053db80`), which redraws B.

The first countdown on a new tank is the value InitLevel sets for tank `app+0x888`, level 5
(3000 unless the level table overrides it: not verified). Aliens never target VT fish, so with
the Attractor off nothing threatens them. Alien VT health etc.: `objects/alien-*.md`.

## Save files

Confidence: `static`.

### Files

Confidence: `static`.

All under `userdata\`, profile id `n = profile+0x44`:

- Board save `0x00505880` `"userdata\%s%d.dat"`, prefix by mode: 5 → `sim`, 1 → `tim`,
  4 → `sur`, 3 → `snd`, else `adv`. So the VT is `userdata\sim<n>.dat`.
- `userdata\scr<n>.dat`: shells earned by the screensaver.
- The profile `user<n>.dat` (shells `+0x48`, owned upgrades `+0x90/+0x94`, backdrops
  `+0x72+id`) is saved separately (`0x00514730`).
- Delete profile `0x005059d0` removes `user`, `scr` and the six mode saves.

### Board::Save `0x005497a0` (writer `0x00546990`)

Confidence: `static`.

Written only if `0x00537bf0` (`board+0x4ee` set and mode != 3). Otherwise the file is deleted.

```
int32 version = 0x36 (54)
Board::Sync (below)
int32 time(0)              // save timestamp
```

In screensaver mode, `board+0x400` is added into `scr<n>.dat` (`0x00515910`) and then
`board+0x400 = 0`.

Triggers: KillBoard `0x0054bc30` (leaving the board, app shutdown); `0x0054aff0` when leaving the
Pets / fish-info / setup / store screens; app vtable slot 17 → `0x0054dbf0`.

### Board::Load `0x00546aa0`

Confidence: `static`.

1. If not screensaver: merge `scr<n>.dat` first (`0x00514b00`).
2. Read version. It must be ≥ 0x35 (53), else the load fails.
3. Board::Sync, then the saved timestamp.
4. VT away rule: if `now < saved` or `now − saved > 120` seconds, `0x005437b0` removes every
   object in list `+0x104` except shadows (type 0x1f), coins (0x19) with `+0x190 != 0`, and VT
   fish (`+0xac >= 0`). So feeders, food, aliens, pets-on-board objects and loose coins go. There
   is no other catch-up: timers, hunger and mood don't advance for the time away, except that
   the day reconcile counts missed days.
5. Restore z-order and labels. `board+0x4ee = 1`.
6. Screensaver: cap `0x5df590 = clamp(trunc((board+0x444 / 36) · (1/172.8) + 5000), 5000,
   50000)`.
7. VT: `0x0053e280` (bar UI), `0x0053a4f0` (setup), `0x0053a450` (reconcile all),
   `0x00539ad0(board+0x2a6)`, `0x0053aa00`.

### Board::Sync `0x00546240` field order

Confidence: `static`.

Primitives (the serializer reads when `[obj+4] != 0`): int32 `0x00503010`, int-as-byte
`0x00503040`, bool byte `0x00503070`, raw bytes `0x00502ff0`, double `0x005030a0`, string (u16
length + bytes) `0x00505860`, object ref `0x005122f0`, object registration `0x00512270`, 16-byte
record `0x005036a0`.

1. ints `+0x3c8` tank, `+0x3cc` level. In Adventure on read they must match `profile+0x1c/+0x20`.
2. bools `+0x2a5`, `+0x2a6`. In screensaver with `+0x3ec != −1`, backdrop `+0x3e8` is swapped
   temporarily.
3. Object count, then each object of list `+0x104` except type 0x1f, through vtable slot 80
   (GameObject/Fish Sync below). On read, the factory `0x00537b00` builds each one. Objects with
   `+0xf4` are added to the board (`0x00542ee0`, widget add, `0x00544800`). The others go into list
   `+0x104` only (hidden fish).
4. Object ref `+0x110` (`0x005387f0`); object sync `+0x118` (`0x00530780`).
5. 24 ints `+0x144..`; bool `+0x2a4`; ints `+0x2a8`, `+0x2bc..+0x2dc` (9), `+0x3b0..+0x3c4` (6),
   `+0x3e4`, `+0x3e8`, `+0x3f0..+0x3fc` (4), `+0x2ac`, `+0x2b0`, `+0x43c`; bool `+0x440`; ints
   `+0x444..+0x4ac`.
6. bools `+0x4fc` show names, `+0x4fd` Bubbulator shown, `+0x4fe` Attractor on, `+0x4ff` always
   show hungry, `+0x500` allow shell drops.
7. 0x36 hint bytes `+0x4b0..+0x4e5`; bool `+0x4e6`; ints `+0x4e8`, `+0x4f0`; bool `+0x4f4`.
8. Globals: ints `0x5e89d0`, `0x5e89d4`, `0x5e89d8`, `0x5e89c0`, `0x5e89c4`, `0x5e89c8`; bool
   `0x5e89cc`; int `0x5e89dc` (food level); int `0x5df58c` (max food); `0x5e89e8` via `0x005036a0`.
9. 12 × (ints `+0x2e4+4i`, `+0x314+4i`, `+0x344+4i`, `+0x374+4i`, bool `+0x3a4+i`).

`board+0x400` is not saved.

### GameObject::Sync `0x004d6330`

Confidence: `static`.

registration; ints `+0x8c`, `+0x90`; ref `+0x98`; ints `+0x9c` (hunger), `+0xa0`, `+0xa4`; bool
`+0xa8`; `+0x120` (int as byte); ints `+0x30..+0x3c`; bools `+0x54`, `+0x55`, `+0x56`, `+0x7c`;
int `+0xac`. **If `+0xac < 0`, it stops here.** Otherwise:

- string `+0xb0`; bools `+0xf4`, `+0x111`;
- int `+0xd0` (low 32 bits, high zeroed on read); ints `+0xe0`, `+0xdc`; `+0xd8` (byte); int `+0xf0`;
- bools `+0xf5`, `+0xf6`; int `+0xf8`; bool `+0xfc`; int `+0x100`; bool `+0x104`; ints `+0x108`,
  `+0x10c`; bool `+0x110`;
- ints `+0x114`, `+0x118`, `+0x11c`; `+0x138` (low 32), `+0x140` (low 32); ints `+0x148`, `+0x14c`,
  `+0x150`;
- 4 raw bytes `+0x124`; ints `+0xe4`, `+0xe8`, `+0xec`.

Fish::Sync `0x004de610` continues:

- doubles x `+0x158`, y `+0x160`, vx `+0x168`, vy `+0x170`; ints `+0x178`, `+0x17c`; doubles `+0x180`,
  `+0x188`;
- ints `+0x190..+0x1cc`; bools `+0x1d0`, `+0x1d1`; three 16-byte records at `+0x1d8`, `+0x1e8`,
  `+0x1f8`;
- ints `+0x208`, `+0x220` (coin timer), `+0x224` (coin interval); bools `+0x228`, `+0x229`, and one
  more bool (probably `+0x22a`, gold-capable).

The save is a raw object dump, so a port can't read Deluxe saves without mirroring every class's
Sync. Versioning is the single int (≥ 53 accepted, 54 written).

### Screensaver shells `scr<n>.dat`

Confidence: `static`.

Write `0x00515910`, read `0x005148c0`. Layout: int32 key (= `profile+0x88`), 50 junk int32s
(CRT `rand() % 20000`), int32 shell total, 50 junk int32s. A read only counts if the key matches.

- The screensaver writer reads the existing total (without deleting) and writes `total + n`.
- Merge `0x00514b00` (the game, on VT load): `v = read(delete=1)`, clamped to ≤ 100000. If
  `v > 0`: add it to the shells, `profile+0x88 = Sexy::Rand()` (global draw), save the profile.
- In screensaver, drops stop once the session's `board+0x400` passes the cap `0x5df590`
  (5000..50000, growing with the board tick count).

## Deviations

Confidence: `static`.

- The day number uses the C runtime local time. The port must take local time from the app (the
  sim never reads the clock) and pass the day number and `now` in.
- `0x5e8f1c` (day offset) and `0x5e89cc` (debug drop interval 35) are debug globals that are
  always 0. Don't port them as features.

## Differences from the remaster map / current port

Confidence: `static`.

Port behaviour (from `docs/remaster-port/virtual-tank.md`) → Deluxe:

- Bubbulator cel `(off/3)%20` → `off%20` for off < 60; sound only at off 13 (§Bubbulator).
- New fish care anchor = today → day−1 (§Birth init).
- Food Upgrade does nothing → food level 2: growth +2 per credited meal, hunger +500 cap 800
  (§Growth).
- Guppy shells 0/2/5 → kind by stage: 1/2/5, gold-capable 5/10/20 (§Per-species drop).
- No crown in VT → crown at 8× threshold (§Growth).
- Hungry fish drop normally → hunger < 0 holds the timer 90 ticks short (§Drop check).
- Drops-off leaves the timer → it resets to 0 (§Drop check).
- Fixed max 4 feeders / 6 pellets → census-based feeder limits, pellets 5–9 (§Feeding, §VT setup).
- Weapon 2 → weapon level 8 (§VT setup).
- Alien warning → music + sound `0x106` at 275 and sound `0x143` at 33 (§Aliens).
- Text save `virtual-tank.txt` → binary board dump `sim<n>.dat` v54 plus the profile (§Save files).
- Away time → if away > 120 s (or the clock went back), transient objects are cleared. No other
  catch-up (§Board::Load).
- Hidden fish frozen → hidden fish still reconcile, so their mood decays (§Reconcile).
- Breeder babies deleted / feeders → one VT baby per breeder (copied record), then feeder babies
  only when needed (§Feeding).
- Hunger floor 5 → VT fish have no floor (hunger can go to −1000) but never starve (§What
  changes).
- Starcatcher payout every 3rd star → Penta: kind 5 = 5 shells every 3rd star (§Per-species drop).
- The screensaver shells file is missing → `scr<n>.dat` with key, junk padding and a
  5000–50000 cap (§Screensaver shells).
- Port treats `app+0x880` VT thresholds as live → dead code (§Mode flags).

## Port status

Confidence: `static` for the Deluxe side (this file); the port side describes this repository.

Since 2026-11-15 the port's Virtual Tank (`insaniquarium-sim` `virtual_tank.rs`,
`virtual_board.rs`, `virtual_screen.rs`) follows this file, whatever the Options "Remastered"
toggle says. Everything in §Differences above is done except the save format. What still differs:

- Save: the port keeps its text `virtual-tank.txt` (version 2 adds the birth time, date variant,
  money-back and gold flags, hunger, baby links, the save time and the short-absence objects).
  No `sim<n>.dat`, no `scr<n>.dat`, no screensaver.
- Food kinds 1–7 come from the port's feed strip (positions and speeds are the port's; the
  census rule and the FEED button logic are Deluxe's). Food on the board isn't kept across a short
  absence; dropped shells, larvae and feeder guppies/Oscars are.
- Aliens skip owned fish (`+0xac ≥ 0`) as here, but they don't hunt feeders either; the kind 5/6
  VT fall and the fight start at countdown 1 aren't modelled. Feeders leave no corpse.
- Breeders grow by credited meals like guppies (a guess: §Growth covers the guppy only).
- Gekko's special food takes `board+0x150` as 0; the guppy resale `+0x229` multiplier and the
  census helper's value 20 (`0x004d7090`) aren't modelled.
- In VT the ambient bubbles (no Bubbulator) draw from the app stream.
- The mood label for a mood outside 0..6 (`0x5965e8`) isn't a whole string in the exe and shows
  empty; it is unreachable.

## Open questions

Confidence: `static`.

- The first alien countdown on a new tank: InitLevel's value for tank `app+0x888` level 5 was not
  traced through the level table.
- Exact presence counting in `0x005397a0` (which objects count as "present" food per kind).
- Pets across the 120 s away clear: whether pets are in list `+0x104` with `+0xac < 0` and get
  removed (then re-added by the pets screen) was not followed.
- The meaning of the `+0x124` special ids and the feature fields' effects (`+0xf5`, `+0xfc`,
  `+0x104`, singing `+0x108..+0x11c`): store / bio package.
