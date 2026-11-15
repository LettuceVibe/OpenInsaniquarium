//! The remaster's numbered function/action tests, run against our sim.
//!
//! The Godot "Insaniquarium Remaster" side (runner, catalogue, reference results) lives
//! outside this repo, next to the remaster: `Remastered/tools/functest/`. Its
//! `catalog/tests.json` lists every test (T0001..) with the remaster's observation
//! (`expected`). Each module here registers, per test number, either a Rust function that
//! builds the same scenario in our sim and returns the same observation shape, or a skip
//! with a reason. This binary runs them, compares, and writes `out/rust.jsonl` and
//! `catalog/RUST.md` next to the catalogue.
//!
//! ```text
//! cargo run -p harness --bin remaster_functest --release [-- --only 12,40 --mod t_10 --list]
//! REMASTER_FUNCTEST=<.../Remastered/tools/functest> overrides the catalogue location.
//! ```
//! Exits 0 with a note when the catalogue is missing.

mod reg;
/// The app's Virtual Tank texts from the install's exe (help lines, mood
/// labels), shared with `insaniquarium-app`.
#[cfg(any(feature = "ft70", feature = "ft82"))]
#[path = "../../../../insaniquarium-app/src/vt_text.rs"]
#[allow(dead_code)]
mod vt_text;
#[cfg(feature = "ft00")]
mod t00;
#[cfg(feature = "ft10")]
mod t10;
#[cfg(feature = "ft20")]
mod t20;
#[cfg(feature = "ft30")]
mod t30;
#[cfg(feature = "ft40")]
mod t40;
#[cfg(feature = "ft50")]
mod t50;
#[cfg(feature = "ft70")]
mod t70;
#[cfg(feature = "ft80")]
mod t80;
#[cfg(feature = "ft82")]
mod t82;
#[cfg(feature = "ft85")]
mod t85;
#[cfg(feature = "ft90")]
mod t90;

use reg::Reg;

fn register_all(r: &mut Reg) {
    #[cfg(feature = "ft00")]
    t00::register(r);
    #[cfg(feature = "ft10")]
    t10::register(r);
    #[cfg(feature = "ft20")]
    t20::register(r);
    #[cfg(feature = "ft30")]
    t30::register(r);
    #[cfg(feature = "ft40")]
    t40::register(r);
    #[cfg(feature = "ft50")]
    t50::register(r);
    #[cfg(feature = "ft70")]
    t70::register(r);
    #[cfg(feature = "ft80")]
    t80::register(r);
    #[cfg(feature = "ft82")]
    t82::register(r);
    #[cfg(feature = "ft85")]
    t85::register(r);
    #[cfg(feature = "ft90")]
    t90::register(r);
}

fn main() {
    let root = reg::functest_root();
    let Ok(text) = std::fs::read_to_string(root.join("catalog/tests.json")) else {
        println!(
            "remaster_functest: no catalogue at {}/catalog/tests.json (set REMASTER_FUNCTEST); skipped",
            root.display()
        );
        return;
    };
    let catalog: Vec<serde_json::Value> = serde_json::from_str(&text).expect("tests.json");
    let mut r = Reg::default();
    register_all(&mut r);
    let args: Vec<String> = std::env::args().skip(1).collect();
    let opt = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let only: Vec<u32> = opt("--only")
        .map(|s| {
            s.split(',')
                .filter_map(|x| x.trim().trim_start_matches('T').parse().ok())
                .collect()
        })
        .unwrap_or_default();
    let module = opt("--mod");
    let name = opt("--out").unwrap_or_else(|| "rust".into());
    let results = reg::run(&r, &catalog, &only, module.as_deref());
    let out = root.join("out").join(format!("{name}.jsonl"));
    std::fs::create_dir_all(out.parent().unwrap()).ok();
    reg::write_jsonl(&out, &results);
    let full = only.is_empty() && module.is_none();
    let report = reg::report(&catalog, &results);
    // Only the default run owns the report; `--out <name>` runs (parallel work) don't.
    let full = full && name == "rust";
    if full {
        std::fs::write(root.join("catalog/RUST.md"), &report).expect("write RUST.md");
    }
    print!(
        "{}",
        reg::summary(&catalog, &results, args.iter().any(|a| a == "--list"))
    );
    eprintln!(
        "wrote {}{}",
        out.display(),
        if full { " and catalog/RUST.md" } else { "" }
    );
}
