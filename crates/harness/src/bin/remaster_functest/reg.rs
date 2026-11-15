//! Registry, runner, comparison and report for `remaster_functest`.

use insaniquarium_sim::board::Rules;
use insaniquarium_sim::event::{Event, Val};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// The store specials' preset names (Deluxe's, from the install's exe at
/// runtime; empty without one).
pub fn deluxe_special_names() -> &'static [String; 5] {
    static NAMES: std::sync::OnceLock<[String; 5]> = std::sync::OnceLock::new();
    NAMES.get_or_init(|| {
        sexy_core::data_dir::DataDir::resolve(None)
            .map(|d| crate::vt_text::VtTexts::load(d.root()).special_names())
            .unwrap_or_default()
    })
}

/// Why a test has no Rust counterpart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[allow(dead_code)]
pub enum Skip {
    /// Content or behaviour only the remaster has (tank 6, its own UI/layout system,
    /// Vietnamese, its legacy TankCore sim, its cheats, ...).
    RemasterOnly,
    /// The remaster (and Deluxe) have it, our port does not implement it yet.
    NotInPort,
    /// Exercises a remaster-internal helper whose behaviour has no separate counterpart
    /// here; the behaviour itself is checked by the tests named in the note.
    NoEquivalent,
    /// Lives in our Bevy app (insaniquarium-app), not the sim this runner drives.
    AppLevel,
    /// Godot engine / widget plumbing with no gameplay meaning.
    GodotOnly,
    /// Our port deliberately differs (documented deviation or bug fix); note says where.
    Deviation,
}

impl Skip {
    fn name(self) -> &'static str {
        match self {
            Skip::RemasterOnly => "remaster-only",
            Skip::NotInPort => "not-in-port",
            Skip::NoEquivalent => "no-equivalent",
            Skip::AppLevel => "app-level",
            Skip::GodotOnly => "godot-only",
            Skip::Deviation => "deviation",
        }
    }
}

/// The remaster's functest folder (catalogue, results): `REMASTER_FUNCTEST`,
/// else next to this checkout.
pub fn functest_root() -> std::path::PathBuf {
    std::env::var_os("REMASTER_FUNCTEST")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| "../InsaniquariDeluv1.1/Remastered/tools/functest".into())
}

pub type TestFn = Box<dyn Fn() -> Value>;

pub enum Entry {
    /// Compare the whole observation.
    Run(TestFn),
    /// A test whose Rust observation is known to leave out some remaster fields. It is
    /// still compared in full, so the missing fields make it FAIL; the marker only
    /// records which tests still need those fields filled in.
    Partial(TestFn),
    Skip(Skip, String),
}

#[derive(Default)]
pub struct Reg {
    pub tests: BTreeMap<u32, Entry>,
    /// Tests that stopped matching because the Virtual Tank follows Deluxe now: their
    /// registration is replaced by a skip with this note ([`Reg::vt_deluxe_ahead`]).
    pub vt_deluxe: BTreeMap<u32, String>,
}

#[allow(dead_code)]
impl Reg {
    fn put(&mut self, n: u32, e: Entry) {
        let e = match self.vt_deluxe.get(&n) {
            Some(what) => Entry::Skip(
                Skip::Deviation,
                format!("VT follows Deluxe (user's choice 2026-11-15): {what}"),
            ),
            None => e,
        };
        assert!(
            self.tests.insert(n, e).is_none(),
            "T{n:04} registered twice"
        );
    }
    /// Test `n` (the catalogue number, T0001 = 1): `f` returns the observation.
    pub fn run(&mut self, n: u32, f: impl Fn() -> Value + 'static) {
        self.put(n, Entry::Run(Box::new(f)));
    }
    pub fn partial(&mut self, n: u32, f: impl Fn() -> Value + 'static) {
        self.put(n, Entry::Partial(Box::new(f)));
    }
    pub fn skip(&mut self, n: u32, why: Skip, note: &str) {
        self.put(n, Entry::Skip(why, note.to_string()));
    }
    /// Re-register VT test `n` (already registered) as a skip: it compares the remaster's
    /// Virtual Tank, which the port no longer follows (it follows Deluxe, `docs/re/**`).
    pub fn vt_deluxe(&mut self, n: u32, what: &str) {
        let note = format!("VT follows Deluxe (user's choice 2026-11-15): {what}");
        assert!(
            self.tests
                .insert(n, Entry::Skip(Skip::Deviation, note))
                .is_some(),
            "T{n:04} was not registered"
        );
    }
    /// Mark tests `a..=b` as differing because the Virtual Tank follows Deluxe; call
    /// before they are registered.
    pub fn vt_deluxe_ahead(&mut self, a: u32, b: u32, what: &str) {
        for n in a..=b {
            self.vt_deluxe.insert(n, what.to_string());
        }
    }
    /// Skip every test in `a..=b` with the same reason.
    pub fn skip_range(&mut self, a: u32, b: u32, why: Skip, note: &str) {
        for n in a..=b {
            self.skip(n, why, note);
        }
    }
}

/// Same rounding as the remaster harness (`snappedf(v, 0.0001)`).
/// The rules every remaster test board plays by: the remaster's, with the
/// original's gameplay bugs kept (`classic`), as the remaster keeps them.
pub const RULES: Rules = Rules {
    classic: true,
    remaster: true,
};

/// The board's remaster event log (`Board::events`) in the remaster's JSON shape:
/// one `{"type": ..., field: value, ...}` object per record, oldest first.
pub fn events_json(ev: &[Event]) -> Vec<Value> {
    ev.iter()
        .map(|e| {
            let mut o = Map::new();
            o.insert("type".into(), Value::from(e.kind));
            for &(k, v) in &e.fields {
                let v = match v {
                    Val::F(x) => Value::from(x),
                    Val::I(i) => Value::from(i),
                    Val::B(b) => Value::from(b),
                    Val::S(s) => Value::from(s),
                };
                o.insert(k.into(), v);
            }
            Value::Object(o)
        })
        .collect()
}

/// The remaster helpers `ev` (types only) and `evc` (count per type) over [`events_json`].
#[allow(dead_code)]
pub fn ev_types(ev: &[Event]) -> Value {
    Value::from(
        events_json(ev)
            .into_iter()
            .map(|e| e["type"].clone())
            .collect::<Vec<_>>(),
    )
}

#[allow(dead_code)]
pub fn ev_counts(ev: &[Event]) -> Value {
    let mut o = Map::new();
    for e in events_json(ev) {
        let k = e["type"].as_str().unwrap_or_default().to_string();
        let n = o.get(&k).and_then(Value::as_i64).unwrap_or(0) + 1;
        o.insert(k, Value::from(n));
    }
    Value::Object(o)
}

/// `[type, kind, x, y]` per event, -1 where the record has none (the
/// remaster's wave and summon tests).
#[allow(dead_code)]
pub fn ev_tuples(ev: &[Event]) -> Vec<Value> {
    events_json(ev)
        .into_iter()
        .map(|e| {
            let get = |k: &str, d: Value| e.get(k).cloned().unwrap_or(d);
            json!([e["type"], get("kind", json!(-1)), get("x", json!(-1.0)), get("y", json!(-1.0))])
        })
        .collect()
}

pub fn snap(v: f64) -> f64 {
    (v / 0.0001).round() * 0.0001
}

fn num_eq(a: &serde_json::Number, b: &serde_json::Number) -> bool {
    if let (Some(x), Some(y)) = (a.as_i64(), b.as_i64()) {
        return x == y;
    }
    let (x, y) = (
        a.as_f64().unwrap_or(f64::NAN),
        b.as_f64().unwrap_or(f64::NAN),
    );
    (x - y).abs() <= 1.5e-4 + 1e-6 * x.abs().max(y.abs())
}

/// Differences between `exp` (remaster) and `got` (rust): up to `max` "path: want X, got Y".
fn diff(exp: &Value, got: &Value, partial: bool, path: &str, out: &mut Vec<String>, max: usize) {
    if out.len() >= max {
        return;
    }
    let show = |v: &Value| {
        let s = v.to_string();
        if s.len() > 120 {
            format!(
                "{}…",
                &s[..s.char_indices().nth(117).map_or(s.len(), |c| c.0)]
            )
        } else {
            s
        }
    };
    match (exp, got) {
        (Value::Number(a), Value::Number(b)) => {
            if !num_eq(a, b) {
                out.push(format!("{path}: want {a}, got {b}"));
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            // A partial test still has to produce *something* for an object it reports:
            // an empty object against a filled one is a difference, not "no counterpart".
            if partial && b.is_empty() && !a.is_empty() {
                out.push(format!(
                    "{}: want {}, got {{}}",
                    if path.is_empty() { "value" } else { path },
                    show(exp)
                ));
                return;
            }
            let keys: Vec<&String> = if partial {
                b.keys().collect()
            } else {
                a.keys()
                    .chain(b.keys().filter(|k| !a.contains_key(*k)))
                    .collect()
            };
            for k in keys {
                let p = if path.is_empty() {
                    k.clone()
                } else {
                    format!("{path}.{k}")
                };
                match (a.get(k), b.get(k)) {
                    (Some(x), Some(y)) => diff(x, y, partial, &p, out, max),
                    (Some(x), None) => out.push(format!("{p}: want {}, missing", show(x))),
                    (None, Some(y)) => out.push(format!("{p}: not in remaster, got {}", show(y))),
                    (None, None) => {}
                }
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            if a.len() != b.len() {
                out.push(format!(
                    "{path}: want {} items, got {} ({} vs {})",
                    a.len(),
                    b.len(),
                    show(exp),
                    show(got)
                ));
                return;
            }
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                diff(x, y, partial, &format!("{path}[{i}]"), out, max);
            }
        }
        _ => {
            if exp != got {
                out.push(format!(
                    "{}: want {}, got {}",
                    if path.is_empty() { "value" } else { path },
                    show(exp),
                    show(got)
                ));
            }
        }
    }
}

/// Round floats like the remaster does, so recorded values are comparable.
fn norm(v: Value) -> Value {
    match v {
        Value::Number(n) if n.is_f64() => serde_json::Number::from_f64(snap(n.as_f64().unwrap()))
            .map_or(Value::Null, Value::Number),
        Value::Array(a) => Value::Array(a.into_iter().map(norm).collect()),
        Value::Object(o) => Value::Object(
            o.into_iter()
                .map(|(k, v)| (k, norm(v)))
                .collect::<Map<_, _>>(),
        ),
        x => x,
    }
}

pub struct Res {
    pub n: u32,
    pub status: &'static str,
    pub reason: String,
    pub diffs: Vec<String>,
    pub obs: Value,
}

pub fn run(r: &Reg, catalog: &[Value], only: &[u32], module: Option<&str>) -> Vec<Res> {
    std::panic::set_hook(Box::new(|_| {}));
    let mut out = Vec::new();
    for t in catalog {
        let n: u32 = t["id"].as_str().unwrap()[1..].parse().unwrap();
        if !only.is_empty() && !only.contains(&n) {
            continue;
        }
        if let Some(m) = module
            && !t["module"].as_str().unwrap_or("").starts_with(m)
        {
            continue;
        }
        let golden = t["golden"].as_bool().unwrap_or(true) && t["status"] == "PASS";
        let res = match r.tests.get(&n) {
            None => Res {
                n,
                status: "TODO",
                reason: String::new(),
                diffs: vec![],
                obs: Value::Null,
            },
            Some(Entry::Skip(why, note)) => Res {
                n,
                status: "SKIP",
                reason: format!("{}: {note}", why.name()),
                diffs: vec![],
                obs: Value::Null,
            },
            Some(Entry::Run(f)) | Some(Entry::Partial(f)) => {
                // Every test is compared in full: a field the remaster recorded
                // that our test leaves out is a failure, not a partial pass.
                let partial = false;
                match catch_unwind(AssertUnwindSafe(f)) {
                    Err(e) => {
                        let msg = e
                            .downcast_ref::<String>()
                            .cloned()
                            .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
                            .unwrap_or_default();
                        Res {
                            n,
                            status: "FAIL",
                            reason: format!("panicked: {msg}"),
                            diffs: vec![],
                            obs: Value::Null,
                        }
                    }
                    Ok(v) => {
                        let v = norm(v);
                        if !golden {
                            Res {
                                n,
                                status: "NO-REF",
                                reason: format!(
                                    "remaster result not a reference ({})",
                                    t["status"].as_str().unwrap_or("")
                                ),
                                diffs: vec![],
                                obs: v,
                            }
                        } else {
                            let mut d = Vec::new();
                            diff(&t["expected"], &v, partial, "", &mut d, 8);
                            let status = if d.is_empty() { "PASS" } else { "FAIL" };
                            Res {
                                n,
                                status,
                                reason: String::new(),
                                diffs: d,
                                obs: v,
                            }
                        }
                    }
                }
            }
        };
        out.push(res);
    }
    let _ = std::panic::take_hook();
    out
}

pub fn write_jsonl(path: &std::path::Path, res: &[Res]) {
    let mut s = String::new();
    for r in res {
        let v = serde_json::json!({"n": r.n, "status": r.status, "reason": r.reason, "diffs": r.diffs, "obs": r.obs});
        s.push_str(&v.to_string());
        s.push('\n');
    }
    std::fs::write(path, s).expect("write results");
}

const ORDER: [&str; 5] = [
    "PASS",
    "FAIL",
    "NO-REF",
    "SKIP",
    "TODO",
];

fn counts<'a>(res: impl Iterator<Item = &'a Res>) -> BTreeMap<&'static str, usize> {
    let mut c = BTreeMap::new();
    for r in res {
        *c.entry(r.status).or_insert(0) += 1;
    }
    c
}

fn fmt_counts(c: &BTreeMap<&str, usize>) -> String {
    ORDER
        .iter()
        .filter_map(|k| c.get(k).map(|v| format!("{v} {k}")))
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn summary(catalog: &[Value], res: &[Res], list: bool) -> String {
    let mut s = String::new();
    let by_n: BTreeMap<u32, &Value> = catalog
        .iter()
        .map(|t| (t["id"].as_str().unwrap()[1..].parse().unwrap(), t))
        .collect();
    let _ = writeln!(
        s,
        "{} tests: {}",
        res.len(),
        fmt_counts(&counts(res.iter()))
    );
    for r in res {
        let show = list || r.status == "FAIL";
        if show {
            let title = by_n[&r.n]["title"].as_str().unwrap_or("");
            let _ = writeln!(
                s,
                "  T{:04} {:9} {}",
                r.n,
                r.status,
                title.chars().take(100).collect::<String>()
            );
            for d in &r.diffs {
                let _ = writeln!(s, "        {d}");
            }
            if !r.reason.is_empty() && r.status != "SKIP" {
                let _ = writeln!(s, "        {}", r.reason);
            }
        }
    }
    s
}

pub fn report(catalog: &[Value], res: &[Res]) -> String {
    let by_n: BTreeMap<u32, &Value> = catalog
        .iter()
        .map(|t| (t["id"].as_str().unwrap()[1..].parse().unwrap(), t))
        .collect();
    let mut s = String::new();
    let _ = writeln!(s, "# Remaster tests run against OpenInsaniquarium (Rust)\n");
    let _ = writeln!(
        s,
        "Generated by `cargo run -p harness --bin remaster_functest --release`. Each numbered test (see TESTS.md) is either ported (its observation compared with the remaster's recorded result) or skipped with a reason.\n"
    );
    let _ = writeln!(
        s,
        "**{} tests: {}.**\n",
        res.len(),
        fmt_counts(&counts(res.iter()))
    );
    let _ = writeln!(
        s,
        "Status: `PASS` the same observation as the remaster, every field; `FAIL` anything else: a field differs or is missing (first differences listed), or the Rust test panicked; `NO-REF` ran, but the remaster result is not a reference value; `SKIP` no Rust counterpart (reason given); `TODO` not ported yet.\n"
    );
    let mut reasons: BTreeMap<String, usize> = BTreeMap::new();
    for r in res.iter().filter(|r| r.status == "SKIP") {
        *reasons
            .entry(r.reason.split(':').next().unwrap_or("").to_string())
            .or_insert(0) += 1;
    }
    let _ = writeln!(
        s,
        "Skip reasons: {}.\n",
        reasons
            .iter()
            .map(|(k, v)| format!("{v} {k}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    let _ = writeln!(
        s,
        "## By area\n\n| Module | Tests | Result |\n|---|---|---|"
    );
    let mut mods: BTreeMap<&str, Vec<&Res>> = BTreeMap::new();
    for r in res {
        mods.entry(by_n[&r.n]["module"].as_str().unwrap_or(""))
            .or_default()
            .push(r);
    }
    for (m, rs) in &mods {
        let _ = writeln!(
            s,
            "| {m} | {} | {} |",
            rs.len(),
            fmt_counts(&counts(rs.iter().copied()))
        );
    }
    let _ = writeln!(s, "\n## Every test\n");
    let mut area = String::new();
    for r in res {
        let t = by_n[&r.n];
        let a = t["area"].as_str().unwrap_or("").to_string();
        if a != area {
            let _ = writeln!(s, "\n### {a}\n");
            area = a;
        }
        let extra = match r.status {
            "FAIL" if !r.diffs.is_empty() => format!(" — {}", r.diffs.join("; ")),
            "SKIP" | "NO-REF" => format!(" — {}", r.reason),
            "FAIL" => format!(" — {}", r.reason),
            _ => String::new(),
        };
        let _ = writeln!(
            s,
            "- **T{:04}** {} — {}{}",
            r.n,
            r.status,
            t["title"].as_str().unwrap_or(""),
            extra.replace('\n', " ")
        );
    }
    s
}
