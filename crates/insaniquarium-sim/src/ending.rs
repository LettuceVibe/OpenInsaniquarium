//! The ending after the final battle: a crawl of text over a blue screen
//! (remaster `ui/ending_screen.gd`, `docs/remaster-port/tank5-and-bonus.md`
//! §2.10). The original shows its InterludeScreen here; the remaster's
//! text looks like the original's, so it's taken as is (not verified).
//! Presentation only: no RNG.

/// One game tick in seconds (`TICK_MS` = 28).
const TICK_S: f32 = 0.028;
/// Scroll speed, px/s, and the first line's start y.
pub const SPEED: f32 = 42.0;
pub const START_Y: f32 = 540.0;
/// Background colour.
pub const BACKGROUND: [u8; 3] = [25, 105, 195];

/// How a line is drawn (the remaster's line kinds 0–5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LineKind {
    /// 0: JungleFever17outline, gold.
    Heading,
    /// 1: ContinuumBold14, light cyan over a dark shadow.
    Body,
    /// 2: JungleFever12outline, gold.
    Accent,
    /// 3: a cast member (the remaster draws the creature above its name;
    /// here only the name).
    Cast,
    /// 4: a credits role, JungleFever12outline, gold.
    Role,
    /// 5: a credits name, like `Body`.
    Name,
}

impl LineKind {
    /// Line height in px (`_line_h`; a cast line without its sprite is 60).
    pub fn height(self) -> f32 {
        match self {
            LineKind::Heading => 38.0,
            LineKind::Cast => 60.0,
            LineKind::Role => 40.0,
            LineKind::Name => 24.0,
            LineKind::Body | LineKind::Accent => 26.0,
        }
    }
}

const CAST: [&str; 34] = [
    "Guppy",
    "Carnivore",
    "Starcatcher",
    "Guppycruncher",
    "Beetlemuncher",
    "Breeder",
    "Ultravore",
    "Sylvester",
    "Balrog",
    "Gus",
    "Destructor",
    "Ulysses",
    "Psychosquid",
    "Bilaterus",
    "Cyrax",
    "Stinky",
    "Niko",
    "Itchy",
    "Prego",
    "Zorf",
    "Clyde",
    "Vert",
    "Rufus",
    "Meryl",
    "Wadsworth",
    "SEYMOUR",
    "SHRAPNEL",
    "GUMBO",
    "BLIP",
    "RHUBARB",
    "NIMBUS",
    "AMP",
    "GASH",
    "ANGIE",
];

const STORE_PETS: [&str; 4] = ["BRINKLEY", "NOSTRADAMUS", "STANLEY", "WALTER"];

const CREDITS: [&[&str]; 12] = [
    &["Game Design", "George Fan"],
    &["Producer", "Jason Kapalka", "Sukhbir Sidhu"],
    &["Programming", "George Fan", "Thien Tran", "Brian Rothstein"],
    &["Art", "Josh Langley", "Walter Wilson"],
    &["Character Design", "George Fan"],
    &["Music", "Jonne Valtonen", "George Fan"],
    &["PopCap Framework", "Brian Fiete"],
    &["Biz Dev", "Don Walters"],
    &["QA", "Eric Harman", "Shawn Conard", "Brenna Flood", "Chad Zoellner"],
    &["Marmot Salesman", "David P. Wycliff"],
    &[
        "Special Thanks",
        "PopCap Beta Testers",
        "Tysen Henderson",
        "Hai-Pao Fan",
        "Jan Campbell",
    ],
    &[
        "brought to you by:",
        "Flying Bear Entertainment",
        "and",
        "PopCap Games",
    ],
];

/// The crawl's state.
#[derive(Debug, Clone, PartialEq)]
pub struct Ending {
    /// Pets lost in the final battle (of 18).
    pub pets_lost: i32,
    /// Ticks since it opened.
    pub ticks: u32,
    pub lines: Vec<(String, LineKind)>,
}

impl Ending {
    /// `store`: which store pets (Brinkley, Nostradamus, Stanley, Walter)
    /// are owned; the others show as "?".
    pub fn new(pets_lost: i32, store: [bool; 4]) -> Self {
        Ending {
            pets_lost,
            ticks: 0,
            lines: lines(pets_lost, store),
        }
    }

    /// The first line's top y now.
    pub fn top(&self) -> f32 {
        START_Y - self.ticks as f32 * TICK_S * SPEED
    }

    pub fn total_height(&self) -> f32 {
        self.lines.iter().map(|(_, k)| k.height()).sum()
    }

    /// One tick; true once it's over (the last line passed y −20, or a
    /// click skipped it).
    pub fn step(&mut self, click: bool) -> bool {
        self.ticks += 1;
        click || self.top() + self.total_height() < -20.0
    }

    /// The lines on screen: (text, kind, top y).
    pub fn visible(&self) -> Vec<(&str, LineKind, f32)> {
        let mut y = self.top();
        let mut out = Vec::new();
        for (t, k) in &self.lines {
            let h = k.height();
            if y <= 490.0 && y + h >= -10.0 && !t.is_empty() {
                out.push((t.as_str(), *k, y));
            }
            y += h;
        }
        out
    }
}

/// The crawl's text (`ending_screen.gd` `_ready`, `_add_credits`).
pub fn lines(pets_lost: i32, store: [bool; 4]) -> Vec<(String, LineKind)> {
    use LineKind::*;
    let mut v: Vec<(String, LineKind)> = Vec::new();
    let mut add = |t: &str, k: LineKind| v.push((t.to_string(), k));
    add("Congratulations!", Heading);
    add("", Body);
    for t in [
        "You've successfully vanquished the alien hordes!",
        "The epic conflict between fish and evil has",
        "finally come to a close.",
        "Thanks to you, aquarium owners can",
        "sleep easy tonight!",
        "",
        "Many a pet gave their lives in the final battle,",
        "but do not grieve, little one!",
        "Angie purposefully sat out of the fight, and",
        "word is she's got a few tricks up her sleeves...",
        "",
    ] {
        add(t, Body);
    }
    let n = pets_lost;
    let only = format!("only {n} pets died?!");
    let (comment, last): (Vec<&str>, Option<&str>) = match n {
        0 => (
            vec![
                "Wait a minute!",
                "You didn't lose any pets!!",
                "How did you do that?",
                "That's really amazing!",
                "Seriously, though...",
                "How did you do that??",
            ],
            Some("Fine, keep it to yourself."),
        ),
        1 => (
            vec![
                "My goodness!  That's it?",
                "You only lost one pet?!",
                "That's unbelievable!!",
                "How the heck did that happen?!",
            ],
            Some("You rule this game!!"),
        ),
        2..=3 => (
            vec!["Woah, hold on...", only.as_str(), "That's incredible!!"],
            Some("Good shooting, there!"),
        ),
        4..=5 => (
            vec!["Hmmm... actually it looks like", "not that many pets died."],
            Some("Great work!!"),
        ),
        6..=10 => (
            vec!["Also, you saved a fair number of pets yourself."],
            Some("Good job!"),
        ),
        _ => (Vec::new(), None),
    };
    for t in comment {
        add(t, Body);
    }
    if let Some(t) = last {
        add(t, Accent);
    }
    add("", Body);
    add("Thanks for playing!", Accent);
    add("We'll see you next game!", Body);
    add("", Body);
    add("I N S A N I Q U A R I U M", Heading);
    add("Cast", Accent);
    for c in CAST {
        add(c, Cast);
    }
    add("PRESTO", Cast);
    for (i, p) in STORE_PETS.iter().enumerate() {
        add(if store[i] { p } else { "?" }, Cast);
    }
    add("", Body);
    add("Credits", Heading);
    for block in CREDITS {
        add(block[0], Role);
        for name in &block[1..] {
            add(name, Name);
        }
    }
    add("", Body);
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comment_depends_on_pets_lost() {
        let has = |n, t: &str| lines(n, [false; 4]).iter().any(|(l, _)| l == t);
        assert!(has(0, "You didn't lose any pets!!"));
        assert!(has(1, "You only lost one pet?!"));
        assert!(has(3, "only 3 pets died?!"));
        assert!(has(5, "Great work!!"));
        assert!(has(8, "Good job!"));
        assert!(!has(11, "Good job!"));
        assert!(has(11, "Thanks for playing!"));
    }

    #[test]
    fn crawl_ends_on_its_own_or_on_a_click() {
        let mut e = Ending::new(2, [true, false, false, false]);
        assert!(!e.step(false));
        assert!(e.step(true));
        let mut e = Ending::new(2, [false; 4]);
        let mut n = 0;
        while !e.step(false) {
            n += 1;
            assert!(n < 100_000);
        }
        // ~42 px/s over the whole text.
        let secs = n as f32 * TICK_S;
        assert!(secs > (e.total_height() + 540.0) / SPEED - 1.0);
    }
}
