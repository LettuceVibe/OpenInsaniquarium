//! Saving and resuming an Adventure level in progress (remaster port,
//! `docs/remaster-port/players.md` §2).
//!
//! The sim is deterministic, so a level is saved as what it started from
//! (the profile, both RNG streams) plus every input the board stepped on;
//! loading rebuilds the board and replays the inputs, which restores it
//! exactly: money, fish, pets, aliens, coins, food, timers, RNG state and
//! shop state, with no per-field serialisation to keep in step with the
//! board. A digest of the board taken at save time checks the result.

use sexy_core::rand::MtRand;

use crate::board::{Board, Input, Rules};
use crate::difficulty::Difficulty;
use crate::profile::Profile;
use crate::shop::Slot;

/// About 30 s of unpaused play at the 28 ms tick (remaster autosave).
pub const AUTOSAVE_TICKS: u32 = 1071;

/// The running level's record (kept by `Game` while a tank is up).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LevelLog {
    /// The profile as `start_level` built the board from it.
    pub profile: Profile,
    pub rng: MtRand,
    pub global_rng: MtRand,
    /// Board steps so far.
    pub steps: u32,
    /// (step index, inputs) for the steps that had any.
    pub inputs: Vec<(u32, Vec<Input>)>,
    /// The rules the board played by (a replay must use the same).
    pub rules: Rules,
    /// remaster: C06, the difficulty it played at.
    pub difficulty: Difficulty,
}

impl LevelLog {
    pub fn new(profile: &Profile, rng: &MtRand, global_rng: &MtRand) -> Self {
        LevelLog {
            profile: profile.clone(),
            rng: rng.clone(),
            global_rng: global_rng.clone(),
            steps: 0,
            inputs: Vec::new(),
            rules: Rules::default(),
            difficulty: Difficulty::default(),
        }
    }

    /// Call once per `Board::step`, with its inputs.
    pub fn record(&mut self, inputs: &[Input]) {
        if !inputs.is_empty() {
            self.inputs.push((self.steps, inputs.to_vec()));
        }
        self.steps += 1;
    }

    /// The inputs of every step in order (empty for most).
    pub fn steps_inputs(&self) -> impl Iterator<Item = &[Input]> {
        let mut it = self.inputs.iter().peekable();
        (0..self.steps).map(move |s| match it.peek() {
            Some((at, v)) if *at == s => {
                it.next();
                v.as_slice()
            }
            _ => &[][..],
        })
    }
}

/// A saved level: the log, which level it is and the board's digest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LevelSave {
    pub tank: i32,
    pub level: i32,
    pub log: LevelLog,
    pub digest: u64,
}

/// FNV-1a over the board's debug text and both RNG states: equal boards
/// give equal digests (Debug of `MtRand` shows only its index, hence the
/// states).
pub fn digest(board: &Board) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |b: &[u8]| {
        for &x in b {
            h ^= x as u64;
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    };
    eat(format!("{board:?}").as_bytes());
    for r in [&board.rng, &board.global_rng] {
        let (mt, i) = r.state();
        for w in mt {
            eat(&w.to_le_bytes());
        }
        eat(&(i as u32).to_le_bytes());
    }
    h
}

fn rng_text(r: &MtRand) -> String {
    let (mt, i) = r.state();
    let mut s = i.to_string();
    for w in mt {
        s += &format!(" {w:x}");
    }
    s
}

fn parse_rng(v: &str) -> Option<MtRand> {
    let mut it = v.split_whitespace();
    let i: usize = it.next()?.parse().ok()?;
    let mut mt = [0u32; 624];
    for w in mt.iter_mut() {
        *w = u32::from_str_radix(it.next()?, 16).ok()?;
    }
    (i <= 624 && it.next().is_none()).then(|| MtRand::from_state(mt, i))
}

fn input_text(i: &Input) -> String {
    match *i {
        Input::Click { x, y } => format!("c {x} {y}"),
        Input::RightClick { x, y } => format!("C {x} {y}"),
        Input::Release { x, y } => format!("u {x} {y}"),
        Input::RightRelease { x, y } => format!("U {x} {y}"),
        Input::DismissDialog => "d".into(),
        Input::Buy(s) => format!("b {}", s as i32),
        Input::SetPaused(p) => format!("p {}", p as u8),
        Input::DropFood { x, y } => format!("f {x} {y}"),
        Input::Hold { x, y } => format!("h {x} {y}"),
        Input::HoldEnd => "H".into(),
    }
}

fn parse_input(s: &str) -> Option<Input> {
    let mut it = s.split_whitespace();
    let k = it.next()?;
    let mut n = || it.next().and_then(|v| v.parse::<i32>().ok());
    Some(match k {
        "c" => Input::Click { x: n()?, y: n()? },
        "C" => Input::RightClick { x: n()?, y: n()? },
        "u" => Input::Release { x: n()?, y: n()? },
        "U" => Input::RightRelease { x: n()?, y: n()? },
        "d" => Input::DismissDialog,
        "b" => Input::Buy(*Slot::ALL.get(usize::try_from(n()?).ok()?)?),
        "p" => Input::SetPaused(n()? != 0),
        "f" => Input::DropFood { x: n()?, y: n()? },
        "h" => Input::Hold { x: n()?, y: n()? },
        "H" => Input::HoldEnd,
        _ => return None,
    })
}

/// File format version; another version is ignored (T2803).
pub const VERSION: u32 = 1;

impl LevelSave {
    /// `key=value` lines; the start profile's own lines are prefixed `p.`;
    /// `in=<step> <input>;<input>…` per step with inputs.
    pub fn to_text(&self) -> String {
        let l = &self.log;
        let mut s = format!(
            "# OpenInsaniquarium level in progress.\nversion={VERSION}\ntank={}\nlevel={}\n\
             digest={:016x}\nsteps={}\nrng={}\nglobal={}\n",
            self.tank,
            self.level,
            self.digest,
            l.steps,
            rng_text(&l.rng),
            rng_text(&l.global_rng),
        );
        s += &format!(
            "rules={} {}\n",
            l.rules.classic as u8, l.rules.remaster as u8
        );
        s += &format!("difficulty={}\n", l.difficulty.code());
        for line in l.profile.to_text().lines() {
            if !line.starts_with('#') {
                s += &format!("p.{line}\n");
            }
        }
        for (at, v) in &l.inputs {
            let list: Vec<String> = v.iter().map(input_text).collect();
            s += &format!("in={at} {}\n", list.join(";"));
        }
        s
    }

    /// Read [`LevelSave::to_text`]; `None` for another version or anything
    /// malformed.
    pub fn parse(text: &str) -> Option<Self> {
        let mut version = None;
        let (mut tank, mut level, mut digest, mut steps) = (None, None, None, None);
        let (mut rng, mut global) = (None, None);
        // Saves written before the rules line played Deluxe rules.
        let mut rules = Rules::default();
        // Saves written before the difficulty line played the original's.
        let mut difficulty = Difficulty::default();
        let mut profile = String::new();
        let mut inputs: Vec<(u32, Vec<Input>)> = Vec::new();
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            match k {
                "version" => version = v.trim().parse::<u32>().ok(),
                "tank" => tank = v.trim().parse::<i32>().ok(),
                "level" => level = v.trim().parse::<i32>().ok(),
                "digest" => digest = u64::from_str_radix(v.trim(), 16).ok(),
                "steps" => steps = v.trim().parse::<u32>().ok(),
                "rng" => rng = parse_rng(v),
                "global" => global = parse_rng(v),
                "rules" => {
                    let mut it = v.split_whitespace().map(|x| x == "1");
                    rules = Rules {
                        classic: it.next()?,
                        remaster: it.next()?,
                    };
                }
                "difficulty" => difficulty = Difficulty::from_code(v.trim().parse().ok()?)?,
                "in" => {
                    let (at, list) = v.split_once(' ')?;
                    let at: u32 = at.parse().ok()?;
                    let list = list
                        .split(';')
                        .map(parse_input)
                        .collect::<Option<Vec<_>>>()?;
                    if inputs.last().is_some_and(|l| l.0 >= at) || list.is_empty() {
                        return None;
                    }
                    inputs.push((at, list));
                }
                _ => {
                    if let Some(pk) = k.strip_prefix("p.") {
                        profile += &format!("{pk}={v}\n");
                    }
                }
            }
        }
        if version? != VERSION {
            return None;
        }
        let steps = steps?;
        if inputs.last().is_some_and(|l| l.0 >= steps) {
            return None;
        }
        Some(LevelSave {
            tank: tank?,
            level: level?,
            digest: digest?,
            log: LevelLog {
                profile: Profile::parse(&profile)?,
                rng: rng?,
                global_rng: global?,
                steps,
                inputs,
                rules,
                difficulty,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_round_trips_and_rejects_other_versions() {
        let mut p = Profile::default();
        p.finish_level(1, 1);
        let mut rng = MtRand::new(7);
        rng.next_u31();
        let mut log = LevelLog::new(&p, &rng, &MtRand::new(9));
        log.rules = Rules::REMASTER;
        log.difficulty = Difficulty::Normal;
        log.record(&[]);
        log.record(&[Input::Click { x: 3, y: -4 }, Input::Buy(Slot::Weapon)]);
        log.record(&[]);
        log.record(&[
            Input::SetPaused(true),
            Input::DismissDialog,
            Input::RightClick { x: 1, y: 2 },
            Input::Release { x: 5, y: 6 },
            Input::RightRelease { x: 7, y: 8 },
            Input::DropFood { x: 9, y: 10 },
        ]);
        let s = LevelSave {
            tank: 1,
            level: 2,
            log,
            digest: 0xdead_beef,
        };
        let back = LevelSave::parse(&s.to_text()).expect("parses");
        assert_eq!(back, s);
        let steps: Vec<usize> = back.log.steps_inputs().map(|v| v.len()).collect();
        assert_eq!(steps, [0, 2, 0, 6]);
        let v2 = s.to_text().replace("version=1", "version=2");
        assert_eq!(LevelSave::parse(&v2), None);
        assert_eq!(LevelSave::parse("junk"), None);
        assert_eq!(LevelSave::parse(""), None);
    }
}
