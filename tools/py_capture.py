#!/usr/bin/env python3
"""RE tooling only: capture the original's state after every logic update.

Usage: sudo python3 tools/py_capture.py <pid> [ticks] [out] [gpos]
  pid:   game process PID
  ticks: number of updates to capture (default 6000)
  out:   output file (default /tmp/capture.jsonl)
  gpos:  state file for tools/autoplay_tank11.py (default /tmp/gpos)

Same fields as ce_capture.lua, but it doesn't poll. A hardware breakpoint
(ptrace, debug register 0 of the game's main thread) stops the game at the
end of SexyAppBase::UpdateApp; the state is read while it is stopped. So no
update is missed in a catch-up burst and no read is torn, however slow the
machine is. Nothing is written into the game's memory.

`tick` is the update count (app+0x484), as is `u`. Snapshots taken by
ce_capture.lua use app+0x47c for `tick`; replays re-key by the board clock.
"""
import ctypes, json, os, signal, struct, sys

pid = int(sys.argv[1])
max_ticks = int(sys.argv[2]) if len(sys.argv) > 2 else 6000
out_path = sys.argv[3] if len(sys.argv) > 3 else "/tmp/capture.jsonl"
gpos_path = sys.argv[4] if len(sys.argv) > 4 else "/tmp/gpos"

APP_PTR = 0x5EB680
GLOBAL_RAND = 0x5EB928
UPDATE_END = 0x48030F       # the `ret` of SexyAppBase::UpdateApp (0x4802d0)
UPDATE_END_BYTES = b"\x5e\xc3"  # pop esi; ret, at UPDATE_END - 1

mem = os.open(f"/proc/{pid}/mem", os.O_RDONLY)

def rb(a, n):
    b = os.pread(mem, n, a)
    if len(b) != n: raise OSError(f"short read at {a:#x}")
    return b
def rd(a): return struct.unpack("<i", rb(a, 4))[0]
def u32(a): return struct.unpack("<I", rb(a, 4))[0]
def f64(a): return struct.unpack("<d", rb(a, 8))[0]
def f32(a): return struct.unpack("<f", rb(a, 4))[0]
def u8(a): return rb(a, 1)[0]
def hex_block(a, n): return rb(a, n).hex()
def vec_ptrs(vec):
    if not vec: return []
    first, last = struct.unpack("<II", rb(vec + 4, 8))
    if last <= first or last - first > 4096: return []
    n = (last - first) // 4
    return list(struct.unpack(f"<{n}I", rb(first, 4 * n)))
def rand_state(base):
    return {"mt": list(struct.unpack("<624I", rb(base, 0x9c0))), "mti": rd(base + 0x9c0)}

# In-order walk of an MSVC std::map: header `head`, root +4, left +0,
# right +8, isnil byte at nil_off.
def map_nodes(head, nil_off):
    res = []
    if not head: return res
    def walk(n, depth):
        if not n or n == head or depth > 64 or u8(n + nil_off): return
        walk(u32(n), depth + 1)
        res.append(n)
        walk(u32(n + 8), depth + 1)
    walk(u32(head + 4), 0)
    return res

# -- Breakpoint -------------------------------------------------------------
libc = ctypes.CDLL(None, use_errno=True)
libc.ptrace.argtypes = [ctypes.c_ulong] * 4
libc.ptrace.restype = ctypes.c_long
PT_POKEUSER, PT_CONT, PT_DETACH = 6, 7, 17
PT_GETSIGINFO, PT_SEIZE, PT_INTERRUPT = 0x4202, 0x4206, 0x4207
DEBUGREG = 848              # offsetof(struct user, u_debugreg), x86-64
TRAP_HWBKPT = 4

def ptrace(req, addr=0, data=0):
    if libc.ptrace(req, pid, addr, data) == -1:
        e = ctypes.get_errno()
        raise OSError(e, f"ptrace {req:#x}: {os.strerror(e)}")

def is_breakpoint(status):
    if os.WSTOPSIG(status) != signal.SIGTRAP or status >> 16: return False
    info = ctypes.create_string_buffer(128)
    ptrace(PT_GETSIGINFO, 0, ctypes.addressof(info))
    return struct.unpack_from("<i", info, 8)[0] == TRAP_HWBKPT

class Gone(Exception): pass
class Stop(Exception): pass

def wait():
    _, status = os.waitpid(pid, 0x40000000)  # __WALL
    if not os.WIFSTOPPED(status): raise Gone
    return status

def resume(status):
    """Continue, handing the game any signal that isn't ours."""
    sig = 0 if status >> 16 or is_breakpoint(status) else os.WSTOPSIG(status)
    ptrace(PT_CONT, 0, sig)

def attach():
    if rb(UPDATE_END - 1, 2) != UPDATE_END_BYTES:
        sys.exit("not the reference build: no UpdateApp epilogue at %#x" % UPDATE_END)
    ptrace(PT_SEIZE)
    ptrace(PT_INTERRUPT)
    status = wait()
    ptrace(PT_POKEUSER, DEBUGREG, UPDATE_END)
    ptrace(PT_POKEUSER, DEBUGREG + 7 * 8, 1)  # DR7: slot 0, execute
    return status

def detach(status):
    """Clear the breakpoint: left set, the next update would crash the game."""
    if status is None:
        ptrace(PT_INTERRUPT)
        status = wait()
    sig = 0 if status >> 16 or is_breakpoint(status) else os.WSTOPSIG(status)
    ptrace(PT_POKEUSER, DEBUGREG + 7 * 8, 0)
    ptrace(PT_DETACH, 0, sig)

# -- State ------------------------------------------------------------------
LISTS = [
    (0xa0,"guppy"),(0xa4,"oscar"),(0xd4,"ultra"),(0xcc,"gekko"),(0xd0,"penta"),
    (0xc4,"grubber"),(0xc0,"breeder"),(0xb0,"pet_other"),(0xb4,"pet_fish"),
    (0xb8,"alien"),(0xbc,"alien_boss"),(0xf4,"bilaterus"),(0xa8,"coin"),
    (0xe8,"coin_b"),(0xec,"coin_c"),(0xac,"food"),(0xc8,"larva"),(0xdc,"missile"),
    (0xe0,"missile_b"),(0xd8,"shot"),(0x98,"dead_fish"),(0x9c,"dead_alien"),
    (0xe4,"shadow"),(0xf0,"warp"),(0xf8,"special"),
]
RAW_LISTS = [
    (0xac,"food",0x200),(0xa8,"coin",0x200),(0xe8,"coin_b",0x200),(0xec,"coin_c",0x200),
    (0xb8,"alien",0x210),(0xbc,"alien_b",0x210),(0xd8,"shot",0x170),(0x9c,"dead_alien",0x1a8),
    (0x98,"dead_fish",0x1a8),(0xf0,"warp",0x170),(0xb0,"pet_other",0x1d0),(0xb4,"pet_fish",0x268),
    (0xe4,"shadow",0x170),(0xa4,"oscar",0x230),(0xd0,"penta",0x1b0),(0xd4,"ultra",0x230),
    (0xcc,"gekko",0x230),(0xc4,"grubber",0x1b0),(0xc0,"breeder",0x230),(0xc8,"larva",0x178),
    (0xdc,"missile",0x200),(0xe0,"missile_b",0x200),(0xf8,"special",0x200),
]
SCREENS = [
    (0x730,"board"),(0x814,"hatch"),(0x80c,"pets"),(0x81c,"interlude"),
    (0x818,"bonus"),(0x738,"selector"),(0x834,"help"),
]

def presentation(app):
    music, tracks = u32(app + 0x374), []
    if music:
        for n in map_nodes(u32(music + 8), 0x41):
            tracks.append({"id": rd(n + 0x10), "vol": f64(n + 0x20), "fade": f64(n + 0x28),
                "max": f64(n + 0x30), "stop": u8(n + 0x38), "h": u32(n + 0x18)})
    pres = {
        "music": {"track": rd(app + 0x88c), "order": rd(app + 0x890), "tracks": tracks},
        "dialogs": [rd(n + 0xc) for n in map_nodes(u32(app + 0x328), 0x15)],
        "screens": [name for off, name in SCREENS if u32(app + off)],
    }
    prof = u32(app + 0x8b8)
    h = u32(app + 0x814)
    if h:
        pres["hatch"] = {"t": rd(h + 0x94), "pet": rd(h + 0x98), "jx": rd(h + 0x9c),
            "jy": rd(h + 0xa0), "boss_y": rd(h + 0xa4)}
        if prof:
            pres["prof"] = {"tank": rd(prof + 0x1c), "level": rd(prof + 0x20),
                "shells": rd(prof + 0x48), "owned": rd(prof + 0x18), "presto": u8(prof + 0x13),
                "beaten": rd(prof + 0x50), "losses": rd(prof + 0x54), "completed": u8(prof + 0x59),
                "progress": u8(prof + 0x58), "best51": rd(prof + 0x108)}
    bs = u32(app + 0x818)
    if bs:
        pres["bonus"] = {"t": rd(bs + 0x28), "price": rd(bs + 0xd0), "anim": rd(bs + 0xd4),
            "purchased": u8(bs + 0xe0)}
    ps = u32(app + 0x80c)
    if ps:
        buttons = [u32(ps + 0x9c + 4 * i) for i in range(24)]
        pres["petscreen"] = {"raw": hex_block(ps, 0x200), "owned": hex_block(prof, 24),
            "chosen": hex_block(prof + 0x5a, 24),
            "buttons": "".join("%02x" % (u8(b + 0x130) if b else 0) for b in buttons)}
    return pres

def board_state(app, b):
    s = {
        "money": rd(b + 0x3f0), "clock": rd(b + 0x28), "tank": rd(b + 0x3c8),
        "level": rd(b + 0x3cc), "paused": u8(b + 0x94) != 0, "eggs": rd(b + 0x43c),
        "revealed": hex_block(b + 0x3a4, 12), "flash": rd(b + 0x450), "ticks": rd(b + 0x444),
        "wave": {"kind": rd(b + 0x2bc), "countdown": rd(b + 0x2c0), "t2c4": rd(b + 0x2c4),
            "lockout": rd(b + 0x2c8), "ax": rd(b + 0x2cc), "ay": rd(b + 0x2d0),
            "bx": rd(b + 0x2d4), "by": rd(b + 0x2d8), "waves": rd(b + 0x45c)},
        "laser": rd(b + 0x3e4), "food_level": rd(0x5e89dc), "max_food": rd(0x5df58c),
        "shot_x": rd(b + 0x3d0), "shot_y": rd(b + 0x3d4), "larvae_caught": rd(b + 0x4a8),
    }
    if u8(b + 0x2a5):
        s["bonus"] = {"started": u8(b + 0x2a4), "mark": rd(b + 0x2a8), "chain_kind": rd(b + 0x2ac),
            "chain_count": rd(b + 0x2b0), "elapsed": rd(b + 0x3b0), "m3b4": rd(b + 0x3b4),
            "base_ms": rd(b + 0x3b8), "limit": rd(b + 0x3bc), "total": rd(b + 0x3f4),
            "end": rd(b + 0x3f8)}
    mw = u32(b + 0x118)
    if mw:
        t = mw + 0x8c           # std::string
        n = rd(t + 0x14)
        p = u32(t + 4) if rd(t + 0x18) >= 16 else t + 4
        text = rb(p, n).split(b"\0")[0].decode("latin-1") if n > 0 else ""
        s["msg"] = {"t": rd(mw + 0xd0), "flash": u8(mw + 0xd4), "hint": rd(mw + 0xd8),
            "text": text.replace('"', "").replace("\\", "")}
    s["lights"] = [f32(b + 0x3d8), f32(b + 0x3dc), f32(b + 0x3e0)]
    s["hints"] = hex_block(b + 0x4b0, 0x36)
    prof = u32(app + 0x8b8)
    if prof:
        s.update({"owned": hex_block(prof, 24), "beaten": rd(prof + 0x50),
            "boss_losses": rd(prof + 0x54), "completed": u8(prof + 0x59),
            "boss_fight": u8(b + 0x4ee), "boss_defeated": u8(b + 0x4f4)})
    s["samples"] = hex_block(b + 0x1a4, 0x100)
    return s

def guppy(p):
    return {"x": f64(p + 0x158), "y": f64(p + 0x160), "vx": f64(p + 0x168), "vy": f64(p + 0x170),
        "div": f64(p + 0x180), "hunger": rd(p + 0x9c), "mode": rd(p + 0x1ac),
        "mode_t": rd(p + 0x1b0), "reroll_t": rd(p + 0x1b4), "stage": rd(p + 0x1a0),
        "coin_t": rd(p + 0x220), "coin_iv": rd(p + 0x224), "ptr": p, "raw": hex_block(p, 0x230)}

def worm(w):
    """One Bilaterus: worm, lead head, tail head (zeros once lost), 6 bones."""
    parts = [hex_block(w, 0x178)]
    for off in (0x158, 0x15c):
        h = u32(w + off)
        parts.append(hex_block(h, 0x208) if h else "00" * 0x208)
    bones = vec_ptrs(u32(w + 0x160))
    for i in range(6):
        parts.append(hex_block(bones[i], 0x1f0) if i < len(bones) else "00" * 0x1f0)
    return "".join(parts)

def raw_lists(b):
    raws = {}
    for off, name, size in RAW_LISTS:
        items = [hex_block(p, size) for p in vec_ptrs(u32(b + off))]
        if items: raws[name] = items
    worms = [worm(w) for w in vec_ptrs(u32(b + 0xf4))]
    if worms: raws["bilaterus"] = worms
    boss = u32(b + 0x110)
    if boss: raws["boss"] = [hex_block(boss, 0x210)]
    return raws

def snapshot(app):
    u, b = rd(app + 0x484), u32(app + 0x730)
    counts = {n: len(vec_ptrs(u32(b + off))) for off, n in LISTS} if b else {}
    return {
        "tick": u, "u": u, "board": board_state(app, b) if b else None,
        "pres": presentation(app), "counts": {k: v for k, v in counts.items() if v},
        "guppies": [guppy(p) for p in vec_ptrs(u32(b + 0xa0))] if b else [],
        "raw": raw_lists(b) if b else {},
        "rng_mti": {"app": rd(u32(app + 0x7b0) + 0x9c0), "global": rd(GLOBAL_RAND + 0x9c0)},
    }

def gpos(app, b):
    """The state autoplay reads; line formats as in ce_capture.lua."""
    xy = lambda o: f"{rd(o + 0x30)} {rd(o + 0x34)}"
    objs = lambda off: vec_ptrs(u32(b + off))
    L = [f"S {u8(b + 0x94)} {rd(b + 0x3f0)} {rd(b + 0x43c)} {u8(b + 0x3a4)} {u8(b + 0x3af)} {len(objs(0xac))}"]
    L += [f"G {xy(o)} {rd(o + 0x9c)} {rd(o + 0x1a0)}" for o in objs(0xa0)]
    L += [f"F {xy(o)} {rd(o + 0x194)} {u8(o + 0x185)}" for o in objs(0xac)]
    L += [f"C {xy(o)} {u8(o + 0x198)} {rd(o + 0x194)}" for o in objs(0xa8)]
    L += [f"A {xy(o)} {rd(o + 0x1ec)}" for o in objs(0xb8)]
    boss = u32(b + 0x110)
    if boss: L.append(f"X {xy(boss)} {int(f64(boss + 0x1f0) // 1)} {rd(boss + 0x200)}")
    L += [f"N {xy(o)} {rd(o + 0x200)}" for o in objs(0xbc)]
    for w in objs(0xf4):
        h = u32(w + 0x158)
        if h: L.append(f"W {xy(h)} {int(f64(h + 0x1d8) // 1)} {rd(w + 0x170)}")
    L += [f"B {xy(o)} {rd(o + 0x9c)}" for o in objs(0xc0)]
    L += [f"K {xy(o)} {rd(o + 0x9c)}" for o in objs(0xcc)]
    L += [f"L {xy(o)} {u8(o + 0x55)} {u8(o + 0x174)}" for o in objs(0xc8)]
    L += [f"U {xy(o)} {rd(o + 0x9c)}" for o in objs(0xd4)]
    L += [f"M {xy(o)} {rd(o + 0x17c)} {rd(o + 0x19c)}" for o in objs(0xdc)]
    L += [f"C {xy(o)} {u8(o + 0x198)}" for off in (0xe8, 0xec) for o in objs(off)]
    L += [f"O {xy(o)} {rd(o + 0x9c)}" for o in objs(0xa4)]
    L += [f"P {rd(o + 0x234)} {xy(o)} {rd(o + 0x220)} {rd(o + 0x224)} {u8(o + 0x230)} {rd(o + 0x238)}" for o in objs(0xb4)]
    L += [f"Q {rd(o + 0x1c4)} {xy(o)} {u8(o + 0x1c8)} {rd(o + 0x1ac)}" for o in objs(0xb0)]
    L.append(f"R {hex_block(b + 0x3a4, 12)}")
    for n in map_nodes(u32(app + 0x328), 0x15):
        d = u32(n + 0x10)
        L.append(f"D {rd(n + 0xc)} {xy(d)} {rd(d + 0x38)} {rd(d + 0x3c)}")
    return "\n".join(L) + "\n"

# -- Main loop ----------------------------------------------------------------
def on_signal(*_): raise Stop
signal.signal(signal.SIGTERM, on_signal)
signal.signal(signal.SIGINT, on_signal)

app = u32(APP_PTR)
if not app: sys.exit("app not found: is the game running?")
out = open(out_path, "w")
captured, why = 0, "done"
status = None               # the stop we are holding the game in, if any
def release():
    global status
    held, status = status, None
    resume(held)
try:
    status = attach()
    while captured < max_ticks:
        if status is not None: release()
        status = wait()
        if not is_breakpoint(status): continue
        snap = snapshot(app)
        state = gpos(app, u32(app + 0x730)) if snap["board"] else None
        if captured == 0:
            out.write(json.dumps({
                "format": "insaniquarium-trace", "version": 1, "source": "original",
                "build": "f54c2c6ee54b00ae6da7f4bde15feb90d0a867aba6b4151b0277c1f81da3ff66",
                "start_tick": snap["tick"], "exact": True,
                "rng": {"app": rand_state(u32(app + 0x7b0)), "global": rand_state(GLOBAL_RAND)},
                "fields": ["board.money", "counts", "guppies", "rng_mti"],
            }, separators=(",", ":")) + "\n")
        captured += 1
        # The game runs on while the snapshot is written out; if it reaches
        # the end of the next update first, it waits there.
        release()
        out.write(json.dumps(snap, separators=(",", ":")) + "\n")
        out.flush()
        if state:
            with open(gpos_path + ".tmp", "w") as g: g.write(state)
            os.rename(gpos_path + ".tmp", gpos_path)
except Gone:
    why = "the game exited"
except Stop:
    why = "stopped"
finally:
    if why != "the game exited":
        try: detach(status)
        except (Gone, OSError) as e: print(f"detach: {e}", file=sys.stderr)
out.close()
print(f"{why}: {captured} updates to {out_path}", file=sys.stderr)
