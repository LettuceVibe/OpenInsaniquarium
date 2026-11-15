//! Remaster module t_50b_jaw: the Abyss Jaw (alien 28), T1796-T1855.
//!
//! The boards are bare tank-6 boards (see `h6.rs`); the Jaw runs alone
//! through `Board::update_jaw`, as the remaster's tests call
//! `Tank6Jaw.update`.

use super::h6::*;
use crate::reg::Reg;
use insaniquarium_sim::abyss_jaw::{self as jw, JawState};
use insaniquarium_sim::alien::Alien;
use insaniquarium_sim::board::Board;
use insaniquarium_sim::pets_t6::{IRIS, MOMO, TARO};
use insaniquarium_sim::t6_world::V2;
use insaniquarium_sim::tank6::Kind;
use serde_json::{Map, Value, json};
use std::f64::consts::PI;

fn j(a: &Alien) -> &JawState {
    a.t6.jaw.as_deref().expect("a Jaw")
}

fn jmut(a: &mut Alien) -> &mut JawState {
    a.t6.jaw.as_deref_mut().expect("a Jaw")
}

/// The whole `a["j"]` dictionary.
fn jaw_json(s: &JawState) -> Value {
    json!({
        "st": s.st, "t": s.t, "cd": s.cd, "last": s.last, "n_skill": s.n_skill,
        "clip": s.clip, "fi": s.fi, "anim_t": s.anim_t, "turn_dir": s.turn_dir,
        "target": s.target, "dash": v2(s.dash), "swallowed": s.swallowed, "need": s.need,
        "core_hits": s.core_hits, "core_need": s.core_need, "beam_len": s.beam_len,
        "core_cd": s.core_cd, "aim": v2(s.aim), "locked": s.locked,
        "shots_left": s.shots_left, "beam_t": s.beam_t, "beam_hit": s.beam_hit,
        "beam_w": s.beam_w, "suction_t": s.suction_t, "pulse": s.pulse, "munch": s.munch,
        "kills": s.kills, "stun_t": s.stun_t, "defeat_t": s.defeat_t, "slow": s.slow,
        "charge_len": s.charge_len,
    })
}

fn ellipse(e: (V2, f64, f64)) -> Value {
    json!([v2(e.0), e.1, e.2])
}

/// A Jaw as `new_alien` makes it, pushed and readied by hand (the
/// remaster tests that keep its own facing).
fn raw_jaw(b: &mut Board, x: i32, y: i32) -> usize {
    let a = b.new_alien(x, y, jw::KIND);
    b.aliens.push(a);
    b.aliens.len() - 1
}

fn alive(b: &Board, id: u64) -> bool {
    ci(b, id).is_some()
}

fn cid(b: &Board, i: usize) -> u64 {
    b.guppies[i].seq
}

/// Run the Jaw `n` ticks without moving the clock.
fn upd(b: &mut Board, i: usize, n: i32) {
    for _ in 0..n {
        if i >= b.aliens.len() || !b.update_jaw(i) {
            break;
        }
    }
}

pub fn register(r: &mut Reg) {
    assets();
    setup(r);
    swim(r);
    bite(r);
    suction(r);
    charge(r);
    misc(r);
}

fn setup(r: &mut Reg) {
    for (n, diff) in [(1796, 0), (1797, 3)] {
        r.run(n, move || {
            let mut b = board(2, 7);
            set_diff(&mut b, diff);
            let a = b.new_alien(300, 150, jw::KIND);
            json!({"hp": a.health, "hp0": a.max_health, "div": a.divisor, "delay": a.warp,
                "grace": a.eat_delay, "j": jaw_json(j(&a))})
        });
    }
    r.run(1798, || {
        let fps: Map<String, Value> = jw::FPS
            .iter()
            .map(|(k, v)| (k.to_string(), json!(v)))
            .collect();
        json!({"beam_len": jw::BEAM_LEN, "beam_cut": jw::BEAM_CUT, "beam_min": jw::BEAM_MIN,
            "core_cd": jw::CORE_HIT_COOLDOWN, "core_r": jw::CORE_RADIUS,
            "core_fwd": jw::CORE_FORWARD, "fire_s": jw::BEAM_FIRE_S, "max_aim": jw::MAX_AIM,
            "funnel": [jw::FUNNEL_LEN, jw::FUNNEL_SLOPE, jw::FOOD_RADIUS], "fps": fps,
            "loops": jw::LOOPS})
    });
    r.run(1799, || {
        let mut b = board(1, 7);
        let a = jaw(&mut b, 300, 150, -1.0);
        let o = alien(&mut b, 100, 150, 3, -1.0);
        // `is_jaw({})`: a record that is no alien type at all.
        let mut none = b.aliens[o].clone();
        none.kind = 0;
        let mut out = Map::new();
        out.insert(
            "is".into(),
            json!([
                jw::is_jaw(&b.aliens[a]),
                jw::is_jaw(&b.aliens[o]),
                jw::is_jaw(&none)
            ]),
        );
        for st in [
            "swim",
            "bite_warn",
            "bite_dash",
            "suction",
            "choke",
            "stun",
            "charge",
            "charge2",
            "fire",
            "recover",
            "defeat",
        ] {
            jmut(&mut b.aliens[a]).st = st;
            out.insert(
                st.into(),
                json!([j(&b.aliens[a]).charging(), b.jaw_suction_active()]),
            );
        }
        Value::Object(out)
    });
    data(r, 1800, || {
        let mut b = board(1, 7);
        let i = jaw(&mut b, 300, 150, -1.0);
        let a = &mut b.aliens[i];
        let mut out = Map::new();
        for clip in [
            "swim", "turn", "bite", "suction", "choke", "stun", "charge", "fire", "recover",
            "defeat",
        ] {
            jmut(a).clip = clip;
            jmut(a).fi = 0;
            a.last_vx = -1.0;
            let l = jw::mouth(a);
            a.last_vx = 1.0;
            let rr = jw::mouth(a);
            out.insert(clip.into(), json!([v2(l), v2(rr), v2(jw::core_pos(a))]));
        }
        jmut(a).clip = "fire";
        jmut(a).fi = 99;
        a.last_vx = -1.0;
        out.insert("fi_clamped".into(), v2(jw::mouth(a)));
        Value::Object(out)
    });
    r.run(1801, || {
        let mut b = board(1, 7);
        bub(&mut b, 100, 200, 0);
        fish(&mut b, Kind::Coralback, 400, 200, -1.0);
        let g = b.new_fish(300, 300);
        let gid = g.seq;
        b.guppies.push(g);
        pet(&mut b, MOMO, 250, 250, -1.0);
        let normal = b.jaw_prey().len();
        stub_boss(&mut b);
        let boss = b.jaw_prey().len();
        json!({"normal": normal, "boss": boss, "guppy_id": gid})
    });
}

fn swim(r: &mut Reg) {
    r.run(1802, || {
        let mut b = board(1, 7);
        bub(&mut b, 50, 200, 0);
        let i = raw_jaw(&mut b, 300, 150);
        b.aliens[i].vx = -3.0;
        upd(&mut b, i, 16);
        jsum(&b.aliens[i])
    });
    r.run(1803, || {
        let mut b = board(1, 7);
        bub(&mut b, 20, 250, 0);
        let i = jaw(&mut b, 400, 100, -1.0);
        let mut track = Vec::new();
        for t in 0..120 {
            b.update_jaw(i);
            if t % 30 == 29 {
                let a = &b.aliens[i];
                track.push(json!([a.x, a.y, a.vx, a.vy]));
            }
        }
        json!({"track": track, "j": jsum(&b.aliens[i])})
    });
    data(r, 1804, || {
        let mut b = board(1, 7);
        bub(&mut b, 520, 200, 0);
        let i = jaw(&mut b, 50, 150, -1.0);
        let (mut turn_at, mut flip_at) = (-1, -1);
        let mut frames = Vec::new();
        for t in 0..200 {
            b.update_jaw(i);
            let a = &b.aliens[i];
            if turn_at < 0 && j(a).clip == "turn" {
                turn_at = t + 1;
            }
            if j(a).clip == "turn" {
                frames.push(j(a).fi);
            }
            if flip_at < 0 && a.last_vx > 0.0 {
                flip_at = t + 1;
                break;
            }
        }
        json!({"turn_at": turn_at, "flip_at": flip_at, "frames": frames, "x": b.aliens[i].x})
    });
    r.run(1805, || {
        let mut b = board(1, 7);
        let i = jaw(&mut b, 300, 150, -1.0);
        jmut(&mut b.aliens[i]).cd = 0;
        b.update_jaw(i);
        jsum(&b.aliens[i])
    });
    r.run(1806, || {
        let mut out = Vec::new();
        for slow in [0, 1000] {
            let mut b = board(1, 7);
            bub(&mut b, 20, 190, 0);
            let i = jaw(&mut b, 400, 150, -1.0);
            b.aliens[i].t6.slow_t = slow;
            upd(&mut b, i, 60);
            let a = &b.aliens[i];
            out.push(json!([a.x, j(a).slow, a.t6.slow_t]));
        }
        json!(out)
    });
    r.run(1807, || {
        let mut b = board(1, 7);
        bub(&mut b, 20, 190, 0);
        let i = jaw(&mut b, 400, 150, -1.0);
        b.aliens[i].t6.par_t = 5;
        upd(&mut b, i, 6);
        jsum(&b.aliens[i])
    });
    // The third case is the remaster's 800-px wide tank; the port has no
    // wide view, so its clamp stays at 490 and this test keeps failing.
    r.run(1808, || {
        let mut out = Vec::new();
        for (x, y) in [(-50.0, 10.0), (900.0, 400.0), (900.0, 400.0)] {
            let mut b = board(1, 1);
            let i = jaw(&mut b, 300, 150, -1.0);
            let a = &mut b.aliens[i];
            a.x = x;
            a.y = y;
            jw::jaw_clamp(a);
            out.push(json!([a.x, a.y, a.widget_x, a.widget_y]));
        }
        json!(out)
    });
    r.run(1809, || {
        let mut b = board(1, 7);
        let i = jaw(&mut b, 300, 150, -1.0);
        let a = &mut b.aliens[i];
        let mut out = Vec::new();
        for (vx, vy, cap, slow) in [
            (5.0, -5.0, 2.0, 1.0),
            (1.0, 0.5, 2.0, 1.0),
            (5.0, -5.0, 2.0, 0.8),
            (5.0, -5.0, 0.0, 1.0),
        ] {
            a.x = 300.0;
            a.y = 150.0;
            a.vx = vx;
            a.vy = vy;
            jmut(a).slow = slow;
            jw::jaw_integrate(a, cap);
            out.push(json!([a.x, a.y, a.vx, a.vy]));
        }
        json!(out)
    });
    r.run(1810, || {
        let mut b = board(1, 7);
        let i = jaw(&mut b, 300, 150, -1.0);
        bub(&mut b, 340, 190, 0);
        fish(&mut b, Kind::Coralback, 345, 200, -1.0);
        let mut at = Vec::new();
        for t in 0..30 {
            let n = n_creatures(&b);
            b.update_jaw(i);
            if n_creatures(&b) < n {
                at.push(t + 1);
            }
        }
        json!({"at": at, "ev": ev(&b)})
    });
    r.run(1811, || {
        let mut b = board(1, 7);
        let i = jaw(&mut b, 300, 150, -1.0);
        b.aliens[i].eat_delay = 10;
        bub(&mut b, 340, 190, 0);
        let mut eaten_at = -1;
        for t in 0..20 {
            b.update_jaw(i);
            if eaten_at < 0 && (n_creatures(&b) == 0) {
                eaten_at = t + 1;
            }
        }
        json!(eaten_at)
    });
    r.run(1812, || {
        let mut b = board(1, 7);
        stub_boss(&mut b);
        let i = jaw(&mut b, 300, 150, -1.0);
        pet(&mut b, IRIS, 340, 190, -1.0);
        b.update_jaw(i);
        json!({"lost": b.pets_lost, "ev": ev(&b)})
    });
}

fn bite(r: &mut Reg) {
    r.run(1813, || {
        let mut b = board(2, 7);
        bub(&mut b, 20, 300, 0);
        let i = jaw(&mut b, 400, 100, -1.0);
        b.jaw_start_skill(i);
        let s = j(&b.aliens[i]);
        let first = json!([s.st, s.last, s.n_skill]);
        jmut(&mut b.aliens[i]).st = "swim";
        b.jaw_start_skill(i);
        let s = j(&b.aliens[i]);
        json!([first, [s.st, s.last, s.n_skill]])
    });
    for (n, last) in [
        (1814, ""),
        (1815, "bite"),
        (1816, "suction"),
        (1817, "charge"),
    ] {
        r.run(n, move || {
            let picks: Vec<&str> = (1..=16)
                .map(|seed| {
                    let mut b = board(3, seed);
                    bub(&mut b, 20, 300, 0);
                    let i = jaw(&mut b, 400, 100, -1.0);
                    jmut(&mut b.aliens[i]).last = last;
                    b.jaw_start_skill(i);
                    j(&b.aliens[i]).last
                })
                .collect();
            json!(picks)
        });
    }
    r.run(1818, || {
        let mut b = board(3, 5);
        bub(&mut b, 80, 250, 0);
        let i = jaw(&mut b, 350, 120, -1.0);
        b.jaw_begin_bite(i);
        upd(&mut b, i, 19);
        let tl = jaw_timeline(&mut b, i, 80);
        let a = &b.aliens[i];
        json!({"timeline": tl, "kills": j(a).kills, "cd": j(a).cd, "pos": [a.x, a.y], "ev": ev(&b)})
    });
    r.run(1819, || {
        let mut b = board(3, 5);
        for k in 0..5 {
            bub(&mut b, 60 + k * 28, 240 + (k % 2) * 20, 0);
        }
        let i = jaw(&mut b, 350, 150, -1.0);
        b.jaw_begin_bite(i);
        let tl = jaw_timeline(&mut b, i, 70);
        json!({"timeline": tl, "kills": j(&b.aliens[i]).kills, "left": n_creatures(&b),
            "eaten_ev": ev_n(&b, "eaten")})
    });
    r.run(1820, || {
        let mut b = board(3, 5);
        bub(&mut b, 80, 250, 0);
        let i = jaw(&mut b, 350, 120, -1.0);
        b.jaw_begin_bite(i);
        b.update_jaw(i);
        b.guppies.retain(|f| f.t6.is_none());
        b.update_jaw(i);
        jsum(&b.aliens[i])
    });
    r.run(1821, || {
        let mut b = board(3, 5);
        bub(&mut b, 10, 330, 0);
        let i = jaw(&mut b, 490, 85, -1.0);
        b.aliens[i].t6.slow_t = 5000;
        b.jaw_begin_bite(i);
        let tl = jaw_timeline(&mut b, i, 80);
        let a = &b.aliens[i];
        json!({"timeline": tl, "pos": [a.x, a.y], "dash": v2(j(a).dash)})
    });
    r.run(1822, || {
        let mut out = Vec::new();
        for diff in [0, 3] {
            let mut b = board(3, 5);
            set_diff(&mut b, diff);
            bub(&mut b, 10, 250, 0);
            let i = jaw(&mut b, 490, 150, -1.0);
            b.jaw_begin_bite(i);
            upd(&mut b, i, 30);
            out.push(json!([b.aliens[i].x, j(&b.aliens[i]).st]));
        }
        json!(out)
    });
    r.run(1823, || {
        let mut b = board(3, 5);
        stub_boss(&mut b);
        pet(&mut b, MOMO, 60, 250, -1.0);
        let i = jaw(&mut b, 350, 120, -1.0);
        b.jaw_begin_bite(i);
        b.update_jaw(i);
        jsum(&b.aliens[i])
    });
    r.run(1824, || {
        let mut out = Vec::new();
        for diff in [0, 3] {
            let mut b = board(3, 5);
            set_diff(&mut b, diff);
            let i = jaw(&mut b, 300, 150, -1.0);
            b.aliens[i].vx = 4.0;
            b.jaw_to_recover(i);
            let tl = jaw_timeline(&mut b, i, 120);
            out.push(json!([tl, j(&b.aliens[i]).cd, b.aliens[i].x]));
        }
        json!(out)
    });
    r.run(1825, || {
        let mut b = board(1, 77);
        json!((0..12).map(|_| b.jaw_cooldown()).collect::<Vec<_>>())
    });
}

fn suction(r: &mut Reg) {
    for (n, diff) in [(1826, 0), (1827, 3)] {
        data(r, n, move || {
            let mut b = board(2, 5);
            set_diff(&mut b, diff);
            let i = raw_jaw(&mut b, 300, 150);
            {
                let a = &mut b.aliens[i];
                a.last_vx = -1.0;
                a.vx = 0.0;
                a.warp = 0;
                a.eat_delay = 0;
            }
            b.jaw_begin_suction(i);
            let hint1 = b.message.text.clone();
            let m = jw::mouth(&b.aliens[i]);
            let need = j(&b.aliens[i]).need;
            for k in 0..need {
                food(
                    &mut b,
                    m.xf() - 30.0 - 12.0 * f64::from(k),
                    m.yf() + f64::from((k % 3) - 1) * 8.0,
                );
            }
            let tl = jaw_timeline(&mut b, i, 400);
            json!({"timeline": tl, "hint_start": hint1, "hint_choke": b.message.text,
                "hp": b.aliens[i].health, "cd": j(&b.aliens[i]).cd,
                "ev_choke": ev_first(&b, "t6_jaw_choke"), "ev_stun": ev_first(&b, "t6_jaw_stun")})
        });
    }
    data(r, 1828, || {
        let mut b = board(3, 5);
        let i = jaw(&mut b, 300, 150, -1.0);
        b.jaw_begin_suction(i);
        let m = jw::mouth(&b.aliens[i]);
        let f = food(&mut b, m.xf() - 100.0, m.yf());
        b.foods[f].delay = 20;
        let fid = b.foods[f].seq;
        let mut track = Vec::new();
        let mut gone = -1;
        for t in 0..30 {
            b.update_jaw(i);
            if t < 4
                && let Some(fd) = b.foods.iter().find(|fd| fd.seq == fid)
            {
                track.push(json!([fd.x, fd.y, fd.delay]));
            }
            if gone < 0 && b.foods.is_empty() {
                gone = t + 1;
            }
        }
        json!({"track": track, "gone_at": gone, "ev": ev_first(&b, "t6_jaw_swallow")})
    });
    data(r, 1829, || {
        let mut b = board(3, 5);
        let i = jaw(&mut b, 490, 150, -1.0);
        b.jaw_begin_suction(i);
        let m = jw::mouth(&b.aliens[i]);
        let p = food(&mut b, m.xf() - 50.0, m.yf());
        b.foods[p].level = 3;
        food(&mut b, 60.0, 110.0);
        let s = food(&mut b, m.xf() - 60.0, m.yf() + 10.0);
        b.foods[s].kind = 2;
        upd(&mut b, i, 20);
        json!({"dist_far": V2::new(60.0, 110.0).distance_to(m),
            "swallowed": j(&b.aliens[i]).swallowed})
    });
    data(r, 1830, || {
        let mut b = board(3, 5);
        let i = jaw(&mut b, 300, 150, -1.0);
        b.jaw_begin_suction(i);
        let m = jw::mouth(&b.aliens[i]);
        let inside = bub(&mut b, 0, 0, 0);
        center_creature(&mut b, inside, m.add(V2::new(-120.0, 30.0)));
        let outside = bub(&mut b, 0, 0, 0);
        center_creature(&mut b, outside, m.add(V2::new(-120.0, 150.0)));
        let doomed = bub(&mut b, 0, 0, 0);
        center_creature(&mut b, doomed, m.add(V2::new(-60.0, 0.0)));
        let in_id = cid(&b, inside);
        b.update_jaw(i);
        let f = &b.guppies[ci(&b, in_id).expect("inside")];
        let one = json!([f.vx, f.vy]);
        let m = jw::mouth(&b.aliens[i]);
        center_creature(&mut b, doomed, m.add(V2::new(-10.0, 0.0)));
        upd(&mut b, i, 40);
        let capped = ci(&b, in_id).map_or(Value::Null, |k| {
            let f = &b.guppies[k];
            json!([f.vx, f.vy])
        });
        json!({"first_pull": one, "capped": capped, "left": n_creatures(&b)})
    });
    data(r, 1831, || {
        let mut b = board(1, 7);
        let i = jaw(&mut b, 300, 150, -1.0);
        jmut(&mut b.aliens[i]).clip = "suction";
        let a = &b.aliens[i];
        let m = jw::mouth(a);
        let cases = [
            (0, 0),
            (-6, 0),
            (-7, 0),
            (190, 0),
            (191, 0),
            (0, 24),
            (0, 25),
            (100, 99),
            (100, 100),
            (-6, 24),
            (-6, 25),
            (190, -166),
            (190, -167),
        ];
        json!(
            cases
                .iter()
                .map(|&(x, y)| json!([
                    x,
                    y,
                    jw::in_funnel(a, m.add(V2::new(-f64::from(x), f64::from(y))))
                ]))
                .collect::<Vec<_>>()
        )
    });
    for (n, diff) in [(1832, 0), (1833, 3)] {
        data(r, n, move || {
            let mut b = board(2, 5);
            set_diff(&mut b, diff);
            let i = raw_jaw(&mut b, 300, 150);
            {
                let a = &mut b.aliens[i];
                a.last_vx = -1.0;
                a.vx = 0.0;
                a.warp = 0;
                a.eat_delay = 0;
            }
            let hp0 = b.aliens[i].max_health;
            b.aliens[i].health = hp0 * 0.5;
            b.jaw_begin_suction(i);
            let m = jw::mouth(&b.aliens[i]);
            food(&mut b, m.xf() - 40.0, m.yf());
            food(&mut b, m.xf() - 60.0, m.yf());
            b.tick = 1;
            let mut n = 0;
            while j(&b.aliens[i]).st == "suction" && n < 300 {
                b.update_jaw(i);
                n += 1;
            }
            let a = &b.aliens[i];
            json!({"ticks": n, "hp": a.health, "hp0": hp0, "gorged": ev_first(&b, "t6_jaw_gorged"),
                "hint": b.message.text, "shots": j(a).shots_left, "charge_len": j(a).charge_len})
        });
    }
    r.run(1834, || {
        let mut b = board(3, 5);
        let i = jaw(&mut b, 300, 150, -1.0);
        b.aliens[i].health = b.aliens[i].max_health - 1.0;
        jmut(&mut b.aliens[i]).swallowed = 5;
        b.jaw_gorged(i);
        json!(b.aliens[i].health)
    });
    r.run(1835, || {
        let mut b = board(3, 5);
        let i = jaw(&mut b, 300, 150, -1.0);
        b.aliens[i].health = 200.0;
        b.jaw_begin_suction(i);
        b.money = 50;
        for (x, y) in [(200, 200), (380, 230), (10, 30)] {
            b.click_touch(x, y, 0);
        }
        let pos = b.foods.first().map_or(Value::Null, |f| json!([f.x, f.y]));
        json!({"food": b.foods.len(), "money": b.money, "pos": pos})
    });
}

fn charge(r: &mut Reg) {
    data(r, 1836, || {
        let mut b = board(3, 5);
        let f = bub(&mut b, 100, 240, 2);
        let fid = cid(&b, f);
        bub(&mut b, 40, 60, 2);
        let i = jaw(&mut b, 350, 150, -1.0);
        b.jaw_begin_charge(i);
        let (mut lock_at, mut kill_at) = (-1, -1);
        let mut tl = Vec::new();
        let mut last = "charge";
        for t in 0..250 {
            b.update_jaw(i);
            let s = j(&b.aliens[i]);
            if lock_at < 0 && s.locked {
                lock_at = t + 1;
            }
            if kill_at < 0 && !alive(&b, fid) {
                kill_at = t + 1;
            }
            if s.st != last {
                last = s.st;
                tl.push(json!([t + 1, last]));
            }
        }
        let s = j(&b.aliens[i]);
        json!({"lock_at": lock_at, "kill_at": kill_at, "timeline": tl, "aim": v2(s.aim),
            "cd": s.cd, "pulse": s.pulse, "ev": ev(&b), "hint": b.message.text})
    });
    data(r, 1837, || {
        let mut b = board(3, 5);
        set_diff(&mut b, 3);
        bub(&mut b, 60, 260, 2);
        let i = jaw(&mut b, 350, 150, -1.0);
        b.aliens[i].health = b.aliens[i].max_health;
        b.jaw_begin_charge(i);
        let tl = jaw_timeline(&mut b, i, 300);
        json!({"timeline": tl, "pulse": j(&b.aliens[i]).pulse, "fire_ev": ev_n(&b, "t6_jaw_fire"),
            "charge_ev": ev_n(&b, "t6_jaw_charge"), "fish": n_creatures(&b)})
    });
    data(r, 1838, || {
        let mut b = board(3, 5);
        bub(&mut b, 500, 200, 2);
        let i = jaw(&mut b, 100, 150, -1.0);
        b.jaw_begin_charge(i);
        json!({"face": b.aliens[i].last_vx, "aim": v2(j(&b.aliens[i]).aim)})
    });
    data(r, 1839, || {
        let mut b = board(3, 5);
        let i = jaw(&mut b, 300, 200, -1.0);
        jmut(&mut b.aliens[i]).clip = "charge";
        let core = jw::core_pos(&b.aliens[i]);
        let mut out = Vec::new();
        for (x, y) in [
            (-200.0, 0.0),
            (-200.0, 60.0),
            (-10.0, -200.0),
            (-10.0, 200.0),
            (0.5, 0.5),
        ] {
            b.guppies.retain(|f| f.t6.is_none());
            let f = bub(&mut b, 0, 0, 0);
            center_creature(&mut b, f, core.add(V2::new(x, y)));
            b.jaw_aim(i);
            let aim = j(&b.aliens[i]).aim;
            out.push(json!([
                [x, y],
                v2(aim),
                jw::wrapf(aim.angle() - PI, -PI, PI).abs()
            ]));
        }
        json!(out)
    });
    data(r, 1840, || {
        let mut b = board(3, 5);
        let f = bub(&mut b, 60, 200, 2);
        let fid = cid(&b, f);
        let i = jaw(&mut b, 350, 150, -1.0);
        b.jaw_begin_charge(i);
        upd(&mut b, i, 70);
        let locked = j(&b.aliens[i]).aim;
        if let Some(k) = ci(&b, fid) {
            b.guppies[k].y = 20.0;
            b.guppies[k].x = 300.0;
        }
        upd(&mut b, i, 60);
        json!({"aim": v2(locked), "st": j(&b.aliens[i]).st, "lock_ev": ev_first(&b, "t6_jaw_lock")})
    });
    data(r, 1841, || {
        let mut b = board(3, 5);
        bub(&mut b, 60, 260, 2);
        let i = jaw(&mut b, 350, 150, -1.0);
        let cp = jw::core_pos(&b.aliens[i]);
        b.jaw_core_click(i, cp.xf() as i32, cp.yf() as i32);
        b.jaw_begin_charge(i);
        let cp = jw::core_pos(&b.aliens[i]);
        let (cx, cy) = (cp.xf() as i32, cp.yf() as i32);
        b.jaw_core_click(i, cx + 60, cy + 60);
        b.jaw_core_click(i, cx, cy);
        let mut lens = vec![j(&b.aliens[i]).beam_len];
        b.jaw_core_click(i, cx, cy);
        for _ in 0..6 {
            upd(&mut b, i, 5);
            let m = jw::mouth(&b.aliens[i]);
            b.jaw_core_click(i, m.xf() as i32, m.yf() as i32);
            lens.push(j(&b.aliens[i]).beam_len);
        }
        json!({"lens": lens, "hits": j(&b.aliens[i]).core_hits,
            "ev": ev_first(&b, "t6_core_hit"), "n_ev": ev_n(&b, "t6_core_hit")})
    });
    data(r, 1842, || {
        let mut out = Vec::new();
        for clicks in [0, 5] {
            let mut b = board(3, 5);
            let f = bub(&mut b, 20, 215, 2);
            let fid = cid(&b, f);
            let i = jaw(&mut b, 400, 150, -1.0);
            b.jaw_begin_charge(i);
            for _ in 0..clicks {
                let m = jw::mouth(&b.aliens[i]);
                b.jaw_core_click(i, m.xf() as i32, m.yf() as i32);
                upd(&mut b, i, 5);
            }
            upd(&mut b, i, 130);
            out.push(json!([
                clicks,
                j(&b.aliens[i]).beam_len,
                !alive(&b, fid),
                j(&b.aliens[i]).st
            ]));
        }
        json!(out)
    });
    data(r, 1843, || {
        let mut b = board(3, 5);
        bub(&mut b, 60, 260, 2);
        let i = jaw(&mut b, 350, 150, -1.0);
        b.jaw_begin_charge(i);
        let m = jw::mouth(&b.aliens[i]);
        let hp = b.aliens[i].health;
        b.shoot(m.xf() as i32, m.yf() as i32);
        json!({"hp_before": hp, "hp": b.aliens[i].health, "inv": b.aliens[i].cooldown, "ev": ev(&b)})
    });
    data(r, 1844, || {
        let mut b = board(3, 5);
        bub(&mut b, 60, 260, 2);
        let i = jaw(&mut b, 350, 150, -1.0);
        b.jaw_begin_charge(i);
        jmut(&mut b.aliens[i]).core_need = 2;
        jmut(&mut b.aliens[i]).core_hits = 2;
        let tl = jaw_timeline(&mut b, i, 200);
        json!({"timeline": tl, "ev": ev(&b), "break": ev_first(&b, "t6_jaw_core_break"),
            "cd": j(&b.aliens[i]).cd})
    });
    data(r, 1845, || {
        let mut b = board(3, 5);
        let i = jaw(&mut b, 300, 200, -1.0);
        jmut(&mut b.aliens[i]).clip = "fire";
        let o = jw::beam_origin(&b.aliens[i]);
        let f = bub(&mut b, 0, 0, 2);
        let e0 = jw::creature_ellipse(&b.guppies[f]);
        let mut hits = Vec::new();
        for (x, y) in [
            (-100, 0),
            (-100, 50),
            (-100, 62),
            (-100, 70),
            (5, 0),
            (40, 0),
            (-1400, 0),
            (-1450, 0),
        ] {
            center_creature(&mut b, f, o.add(V2::new(f64::from(x), f64::from(y))));
            let e = jw::creature_ellipse(&b.guppies[f]);
            hits.push(json!([x, y, jw::beam_hits(&b.aliens[i], e)]));
        }
        jmut(&mut b.aliens[i]).beam_len = 140.0;
        let mut short = Vec::new();
        for dx in [-150.0, -170.0] {
            center_creature(&mut b, f, o.add(V2::new(dx, 0.0)));
            let e = jw::creature_ellipse(&b.guppies[f]);
            short.push(jw::beam_hits(&b.aliens[i], e));
        }
        json!({"ellipse_adult_bub": ellipse(e0), "hits": hits, "short": short})
    });
    data(r, 1846, || {
        let mut b = board(1, 7);
        let mut out = Map::new();
        for g in 0..3 {
            let f = bub(&mut b, 200, 200, g);
            out.insert(
                format!("bub{g}"),
                ellipse(jw::creature_ellipse(&b.guppies[f])),
            );
        }
        let f = fish(&mut b, Kind::Coralback, 200, 200, -1.0);
        out.insert("coral".into(), ellipse(jw::creature_ellipse(&b.guppies[f])));
        let f = fish(&mut b, Kind::BellConch, 200, 200, 1.0);
        out.insert("conch".into(), ellipse(jw::creature_ellipse(&b.guppies[f])));
        let p = pet(&mut b, TARO, 200, 200, -1.0);
        out.insert(
            "pet".into(),
            ellipse(jw::pet_ellipse(b.t6w.pets[p].center())),
        );
        Value::Object(out)
    });
    data(r, 1847, || {
        let mut b = board(3, 5);
        stub_boss(&mut b);
        let i = jaw(&mut b, 350, 150, -1.0);
        jmut(&mut b.aliens[i]).clip = "fire";
        let o = jw::beam_origin(&b.aliens[i]);
        let hit = pet(&mut b, MOMO, 0, 110, -1.0);
        center_pet(&mut b, hit, o.add(V2::new(-150.0, 5.0)));
        let safe = pet(&mut b, TARO, 0, 110, -1.0);
        center_pet(&mut b, safe, o.add(V2::new(-150.0, 120.0)));
        b.jaw_beam_damage(i);
        b.jaw_beam_damage(i);
        json!({"lost": b.pets_lost, "ev": ev(&b)})
    });
}

fn misc(r: &mut Reg) {
    r.run(1848, || {
        let mut b = board(3, 5);
        bub(&mut b, 20, 300, 0);
        let i = jaw(&mut b, 300, 150, -1.0);
        b.aliens[i].health = 0.0;
        b.update_jaw(i);
        let w = b.dead_aliens.first();
        let c = b.coins.first();
        json!({"ev": ev(&b), "dead_ev": ev_first(&b, "t6_jaw_dead"),
            "wreck": w.map_or(Value::Null, |w| json!([w.kind, w.life, w.facing_right])),
            "coin": c.map_or(Value::Null, |c| json!([c.x, c.y]))})
    });
    r.run(1849, || {
        let mut b = board(3, 5);
        let i = jaw(&mut b, 300, 150, -1.0);
        b.aliens[i].t6.par_t = 50;
        b.aliens[i].health = -5.0;
        let s = jmut(&mut b.aliens[i]);
        s.st = "fire";
        s.beam_t = 10;
        s.shots_left = 1;
        b.update_jaw(i);
        ev(&b)
    });
    r.run(1850, || {
        let mut b = board(3, 5);
        set_diff(&mut b, 3);
        let i = raw_jaw(&mut b, 300, 150);
        b.aliens[i].warp = 0;
        b.aliens[i].health = b.aliens[i].max_health - 10.0;
        jaw_timeline(&mut b, i, 84);
        b.aliens[i].health = b.aliens[i].max_health - 0.5;
        jaw_timeline(&mut b, i, 28);
        json!({"hp": b.aliens[i].health, "hp0": b.aliens[i].max_health})
    });
    data(r, 1851, || {
        let mut b = board(3, 5);
        let i = jaw(&mut b, 300, 150, -1.0);
        let a = &mut b.aliens[i];
        let mut out = Map::new();
        for clip in [
            "swim", "bite", "suction", "choke", "stun", "fire", "recover", "defeat",
        ] {
            jmut(a).set_clip(clip);
            let mut seq = Vec::new();
            for t in 0..40 {
                jw::jaw_animate(a);
                if t % 4 == 3 {
                    seq.push(j(a).fi);
                }
            }
            out.insert(clip.into(), json!(seq));
        }
        jmut(a).set_clip("charge");
        jmut(a).charge_len = 89;
        let mut cseq = Vec::new();
        for t in [0, 17, 18, 35, 36, 53, 54, 71, 72, 89, 200] {
            jmut(a).t = t;
            jw::jaw_animate(a);
            cseq.push(j(a).fi);
        }
        out.insert("charge".into(), json!(cseq));
        Value::Object(out)
    });
    for (n, dir) in [(1852, 1), (1853, -1)] {
        data(r, n, move || {
            let mut b = board(3, 5);
            let i = jaw(&mut b, 300, 150, -f64::from(dir));
            let a = &mut b.aliens[i];
            jmut(a).turn_dir = dir;
            jmut(a).set_clip("turn");
            let mut seq = Vec::new();
            let mut n = 0;
            while j(a).clip == "turn" && n < 100 {
                jw::jaw_animate(a);
                seq.push(j(a).fi);
                n += 1;
            }
            json!(seq)
        });
    }
    data(r, 1854, || {
        let mut b = board(3, 5);
        let i = jaw(&mut b, 300, 150, -1.0);
        let a = &mut b.aliens[i];
        jmut(a).t = 55;
        jmut(a).set_state("stun", "stun");
        jw::jaw_face_toward(a, 0.0);
        let left = a.vx;
        jw::jaw_face_toward(a, 600.0);
        jw::jaw_face_toward(a, 600.0);
        let right = a.vx;
        jw::jaw_face_toward(a, 383.0);
        jmut(a).set_clip("swim");
        let m = jw::mouth(a);
        let ahead = |dx: f64| {
            // `H.center_to(ahead, m + (dx, 0))`: a creature centred there.
            let c = m.add(V2::new(dx, 0.0));
            V2::new(c.xf() - 40.0 + 40.0, c.yf() - 40.0 + 40.0)
        };
        let a = &b.aliens[i];
        let r1 = jw::jaw_has_target_ahead(a, &[ahead(-41.0)]);
        let r2 = jw::jaw_has_target_ahead(a, &[ahead(-40.0)]);
        let r3 = jw::jaw_has_target_ahead(a, &[ahead(100.0)]);
        json!([left, right, r1, r2, r3])
    });
    data(r, 1855, || {
        let mut b = board(2, 5);
        bub(&mut b, 30, 320, 2);
        fish(&mut b, Kind::Coralback, 120, 130, -1.0);
        fish(&mut b, Kind::BellConch, 40, 200, -1.0);
        let i = jaw(&mut b, 480, 100, -1.0);
        jmut(&mut b.aliens[i]).cd = 0;
        let mut tl = Vec::new();
        let mut last = "swim";
        let mut fish_log = Vec::new();
        let mut nf = 3;
        for t in 0..900 {
            b.tick += 1;
            b.update_jaw(i);
            let st = j(&b.aliens[i]).st;
            if st != last {
                last = st;
                tl.push(json!([t + 1, last]));
            }
            if n_creatures(&b) != nf {
                nf = n_creatures(&b);
                fish_log.push(json!([t + 1, nf]));
            }
        }
        let a = &b.aliens[i];
        json!({"timeline": tl, "fish_log": fish_log, "n_skill": j(a).n_skill, "last": j(a).last,
            "hp": a.health, "pos": [a.x, a.y], "hints": b.t6.as_ref().map_or(vec![], |t| t.hints_shown.clone())})
    });
}
