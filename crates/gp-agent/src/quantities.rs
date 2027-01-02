//! The quantities in a question, and the work that needs no model: matching
//! them to a formula or to the sliders of a simulation, and working it out.

use gp_scene::{Params, SceneSpec};
use gp_sim::calc::{self, show as short};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

/// Units by name: size in SI units, and the kind of quantity. Longer names come first where one begins another.
const UNITS: &[(&str, f64, &str)] = &[
    ("m/s²", 1.0, "m/s²"),
    ("m/s^2", 1.0, "m/s²"),
    ("metres per second squared", 1.0, "m/s²"),
    ("m/s", 1.0, "m/s"),
    ("metres per second", 1.0, "m/s"),
    ("meters per second", 1.0, "m/s"),
    ("km/h", 1.0 / 3.6, "m/s"),
    ("km/s", 1e3, "m/s"),
    ("kg/m³", 1.0, "kg/m³"),
    ("kg m²/s", 1.0, "kg m²/s"),
    ("kg m/s", 1.0, "kg m/s"),
    ("kg m²", 1.0, "kg m²"),
    ("kg/mol", 1.0, "kg/mol"),
    ("g/mol", 1e-3, "kg/mol"),
    ("kg/s", 1.0, "kg/s"),
    ("kg", 1.0, "kg"),
    ("kilograms", 1.0, "kg"),
    ("kilogram", 1.0, "kg"),
    ("milligrams", 1e-6, "kg"),
    ("mg", 1e-6, "kg"),
    ("grams", 1e-3, "kg"),
    ("gram", 1e-3, "kg"),
    ("g", 1e-3, "kg"),
    ("N/m", 1.0, "N/m"),
    ("newtons", 1.0, "N"),
    ("N", 1.0, "N"),
    ("J/(kg K)", 1.0, "J/(kg K)"),
    ("megajoules", 1e6, "J"),
    ("kilojoules", 1e3, "J"),
    ("millijoules", 1e-3, "J"),
    ("microjoules", 1e-6, "J"),
    ("joules", 1.0, "J"),
    ("MJ", 1e6, "J"),
    ("kJ", 1e3, "J"),
    ("mJ", 1e-3, "J"),
    ("J", 1.0, "J"),
    ("electronvolts", 1.602_176_634e-19, "J"),
    ("MeV", 1.602_176_634e-13, "J"),
    ("keV", 1.602_176_634e-16, "J"),
    ("eV", 1.602_176_634e-19, "J"),
    ("megawatts", 1e6, "W"),
    ("kilowatts", 1e3, "W"),
    ("MW", 1e6, "W"),
    ("kW", 1e3, "W"),
    ("watts", 1.0, "W"),
    ("W/m²", 1.0, "W/m²"),
    ("W", 1.0, "W"),
    ("kPa", 1e3, "Pa"),
    ("pascals", 1.0, "Pa"),
    ("Pa", 1.0, "Pa"),
    ("bar", 1e5, "Pa"),
    ("years", 1.0, "yr"),
    ("year", 1.0, "yr"),
    ("yr", 1.0, "yr"),
    ("Gyr", 1e9, "yr"),
    ("days", 1.0 / 365.25, "yr"),
    ("hours", 3600.0, "s"),
    ("hour", 3600.0, "s"),
    ("minutes", 60.0, "s"),
    ("seconds", 1.0, "s"),
    ("second", 1.0, "s"),
    ("ms", 1e-3, "s"),
    ("ns", 1e-9, "s"),
    ("s", 1.0, "s"),
    ("AU", 1.0, "AU"),
    ("kilometres", 1e3, "m"),
    ("kilometers", 1e3, "m"),
    ("centimetres", 1e-2, "m"),
    ("centimeters", 1e-2, "m"),
    ("millimetres", 1e-3, "m"),
    ("millimeters", 1e-3, "m"),
    ("microseconds", 1e-6, "s"),
    ("µs", 1e-6, "s"),
    ("μs", 1e-6, "s"),
    ("nanometres", 1e-9, "m"),
    ("nanometers", 1e-9, "m"),
    ("metres", 1.0, "m"),
    ("meters", 1.0, "m"),
    ("metre", 1.0, "m"),
    ("meter", 1.0, "m"),
    ("km", 1e3, "m"),
    ("cm", 1e-2, "m"),
    ("mm", 1e-3, "m"),
    ("µm", 1e-6, "m"),
    ("μm", 1e-6, "m"),
    ("nm", 1e-9, "m"),
    ("m³", 1.0, "m³"),
    ("litres", 1e-3, "m³"),
    ("liters", 1e-3, "m³"),
    ("m", 1.0, "m"),
    ("degrees", 1.0, "°"),
    ("degree", 1.0, "°"),
    ("°C", 1.0, "°C"),
    ("°", 1.0, "°"),
    ("kelvin", 1.0, "K"),
    ("K", 1.0, "K"),
    ("rad/s", 1.0, "rad/s"),
    ("kilohertz", 1e3, "Hz"),
    ("hertz", 1.0, "Hz"),
    ("MHz", 1e6, "Hz"),
    ("kHz", 1e3, "Hz"),
    ("Hz", 1.0, "Hz"),
    ("volts", 1.0, "V"),
    ("volt", 1.0, "V"),
    ("kV", 1e3, "V"),
    ("V", 1.0, "V"),
    ("mA", 1e-3, "A"),
    ("amperes", 1.0, "A"),
    ("A", 1.0, "A"),
    ("kiloohm", 1e3, "ohm"),
    ("ohms", 1.0, "ohm"),
    ("ohm", 1.0, "ohm"),
    ("kΩ", 1e3, "ohm"),
    ("Ω", 1.0, "ohm"),
    ("µF", 1e-6, "F"),
    ("μF", 1e-6, "F"),
    ("nF", 1e-9, "F"),
    ("pF", 1e-12, "F"),
    ("F", 1.0, "F"),
    ("mH", 1e-3, "H"),
    ("H", 1.0, "H"),
    ("µC", 1e-6, "C"),
    ("μC", 1e-6, "C"),
    ("nC", 1e-9, "C"),
    ("C", 1.0, "C"),
    ("tesla", 1.0, "T"),
    ("T", 1.0, "T"),
    ("moles", 1.0, "mol"),
    ("mole", 1.0, "mol"),
    ("mol", 1.0, "mol"),
    ("times the speed of light", 1.0, "c"),
    ("of the speed of light", 1.0, "c"),
    ("c", 1.0, "c"),
    ("%", 1e-2, ""),
    ("percent", 1e-2, ""),
    ("bits", 1.0, "bits"),
    ("Bohr radii", 1.0, "Bohr radii"),
];

/// A number in a question, in SI units.
#[derive(Clone, Debug)]
struct Quantity {
    value: f64,
    kind: &'static str,
    /// The words around it, in lower case, and the letter in `n = 3`.
    near: Vec<String>,
    symbol: Option<String>,
}

fn unit_at(s: &str) -> Option<(f64, &'static str, usize)> {
    let t = s.trim_start_matches([' ', '\u{202f}', '\u{a0}']);
    let gap = s.len() - t.len();
    let fits = |u: &str| {
        t.starts_with(u)
            && !t[u.len()..].starts_with(|c: char| c.is_alphanumeric() || matches!(c, '/' | '^' | '²' | '³'))
    };
    // The longest name that fits.
    UNITS.iter().filter(|u| fits(u.0)).max_by_key(|u| u.0.len()).map(|u| (u.1, u.2, gap + u.0.len()))
}

fn words(s: &str) -> Vec<String> {
    s.split(|c: char| !(c.is_alphanumeric() || c == '-')).filter(|w| !w.is_empty()).map(str::to_lowercase).collect()
}

/// Fractions and multiples that people write as words.
const SPOKEN: &[(&str, f64)] = &[
    ("one tenth", 0.1),
    ("one fifth", 0.2),
    ("one eighth", 0.125),
    ("one quarter", 0.25),
    ("a quarter", 0.25),
    ("one third", 1.0 / 3.0),
    ("a third", 1.0 / 3.0),
    ("half", 0.5),
];

fn quantities(question: &str) -> Vec<Quantity> {
    let question = &with_air(question);
    let mut out = vec![];
    let mut add = |begin: usize, end: usize, value: f64, kind: &'static str| {
        let (before, after) = (&question[..begin], &question[end..]);
        // The words that belong to this number: back to the number before it, and on to the next comma.
        let b = words(before.rsplit(|c: char| c.is_ascii_digit()).next().unwrap_or(""));
        let mut near: Vec<String> = b[b.len().saturating_sub(7)..].to_vec();
        near.extend(words(after.split(['.', ',', '(', ')', ';', '?']).next().unwrap_or("")).into_iter().take(2));
        let symbol = before.trim_end().strip_suffix('=').and_then(|s| words(s).pop());
        out.push(Quantity { value, kind, near, symbol });
    };
    let mut from = 0;
    for (written, v) in crate::gate::numbers(question) {
        let Some(at) = question[from..].find(&written).map(|i| i + from) else { continue };
        let mut end = at + written.len();
        from = end;
        let mut v = v;
        // `1/15` is one number.
        if question[end..].starts_with('/')
            && let Some((below, b)) = crate::gate::numbers(&question[end + 1..]).into_iter().next()
            && question[end + 1..].starts_with(&below)
        {
            v /= b;
            end += 1 + below.len();
            from = end;
        } else if at > 0 && question[..at].ends_with('/') {
            continue;
        }
        let (size, kind, used) = unit_at(&question[end..]).unwrap_or((1.0, "", 0));
        add(at, end + used, v * size, kind);
        // "a radius of 20 or 30 cm": a bare number takes the unit of the next one only when "to" or "and" joins them.
    }
    let low = question.to_lowercase();
    if low.len() == question.len() {
        for (w, v) in SPOKEN {
            if let Some(i) = low.find(w).filter(|i| !low[*i..].starts_with("half-life")) {
                add(i, i + w.len(), *v, "");
            }
        }
    }
    for (w, v) in [("two", 2.0), ("three", 3.0), ("four", 4.0), ("five", 5.0)] {
        // "Two moles" is an amount. "Two charges" counts things.
        if let Some(i) = low.find(&format!("{w} mole")) {
            add(i, i + w.len() + 5, v, "mol");
        }
    }
    // "Squeezed to one tenth of its volume" is a factor of ten.
    if ["squeez", "compress"].iter().any(|w| low.contains(w)) {
        for q in out.iter().filter(|q| q.kind.is_empty() && q.value > 0.0 && q.value < 1.0).cloned().collect::<Vec<_>>()
        {
            let near = ["squeeze", "factor", "volume", "before", "after"].map(str::to_owned).to_vec();
            out.push(Quantity { value: 1.0 / q.value, near, ..q });
        }
    }
    let warm: Vec<f64> = out.iter().filter(|q| q.kind == "°C").map(|q| q.value).collect();
    for q in &mut out {
        if q.kind == "°C" {
            (q.kind, q.value) = ("K", q.value + 273.15);
        }
    }
    if let [a, b] = warm[..] {
        out.push(Quantity { value: (b - a).abs(), kind: "K", near: vec!["change".into()], symbol: None });
    }
    out
}

/// Something that a formula or a simulation needs.
struct Slot<'a> {
    id: &'a str,
    label: &'a str,
    unit: &'a str,
}

fn stem(w: &str) -> String {
    w.chars().take(5).collect()
}

/// Gives each slot a quantity of its kind. A slot stays empty when nothing fits, or when two fit equally well.
fn fill(slots: &[Slot], found: &[Quantity]) -> HashMap<String, f64> {
    let kind = |unit: &str| {
        unit_at(unit)
            .filter(|u| u.2 == unit.len())
            .map_or((1.0, if unit.is_empty() { "" } else { "?" }), |u| (u.0, u.1))
    };
    let mut pairs: Vec<(i32, usize, usize)> = vec![];
    for (i, s) in slots.iter().enumerate() {
        let k = kind(s.unit).1;
        let label: HashSet<String> = words(s.label).iter().map(|w| stem(w)).collect();
        let rivals = slots.iter().filter(|o| kind(o.unit).1 == k).count();
        let all = found.iter().filter(|q| q.kind == k).count();
        for (j, q) in found.iter().enumerate().filter(|(_, q)| q.kind == k) {
            let named = q.symbol.as_deref().is_some_and(|x| x == s.id.to_lowercase());
            let shared = q
                .near
                .iter()
                .filter(|w| {
                    !matches!(w.as_str(), "a" | "an" | "the" | "of" | "at" | "in" | "is" | "it" | "and")
                        && label.contains(&stem(w))
                })
                .count() as i32;
            let order =
                (label.contains("first") && first(found, j) || label.contains("secon") && !first(found, j)) as i32;
            let same = || found.iter().filter(|o| o.kind == k).map(|o| o.value);
            let order = order
                + (rivals == 2
                    && all == 2
                    && (label.contains("cold") && same().all(|v| q.value <= v)
                        || label.contains("hot") && same().all(|v| q.value >= v))) as i32;
            let alone = (!k.is_empty() && rivals == 1 && all == 1) as i32;
            // A bare number fits only what it is named after.
            let score = 8 * named as i32 + 2 * shared + 2 * order + alone;
            if score > 0 {
                pairs.push((score, i, j));
            }
        }
    }
    pairs.sort_by_key(|p| (-p.0, p.1, p.2));
    let (mut taken, mut used, mut out) = (HashSet::new(), HashSet::new(), HashMap::new());
    for &(score, i, j) in &pairs {
        if taken.contains(&i) || used.contains(&j) {
            continue;
        }
        let tie = pairs.iter().any(|p| p.0 == score && p.1 == i && p.2 != j && !used.contains(&p.2));
        if tie {
            continue;
        }
        taken.insert(i);
        used.insert(j);
        out.insert(slots[i].id.to_owned(), found[j].value / kind(slots[i].unit).0);
    }
    // When one slot and one quantity of a kind are left over, they belong together.
    for (i, s) in slots.iter().enumerate().filter(|(i, s)| !taken.contains(i) && !s.unit.is_empty()).collect::<Vec<_>>()
    {
        let k = kind(s.unit).1;
        let free: Vec<usize> = (0..found.len()).filter(|j| found[*j].kind == k && !used.contains(j)).collect();
        let others = slots.iter().enumerate().filter(|(n, o)| !taken.contains(n) && kind(o.unit).1 == k).count();
        if let ([j], 1) = (&free[..], others) {
            taken.insert(i);
            used.insert(*j);
            out.insert(s.id.to_owned(), found[*j].value / kind(s.unit).0);
        }
    }
    out
}

/// Whether a quantity is the first of its kind in the question.
fn first(found: &[Quantity], j: usize) -> bool {
    !found[..j].iter().any(|q| q.kind == found[j].kind)
}

#[derive(Deserialize)]
pub struct Formula {
    pub name: String,
    words: String,
    pub formula: String,
    pub unit: String,
    pub vars: HashMap<String, Var>,
    /// Values that a word in the question decides, such as 5 for air.
    #[serde(default)]
    choices: HashMap<String, HashMap<String, String>>,
}

#[derive(Deserialize)]
pub struct Var {
    pub label: String,
    pub unit: String,
}

pub fn formulas() -> &'static [Formula] {
    static ALL: OnceLock<Vec<Formula>> = OnceLock::new();
    ALL.get_or_init(|| serde_json::from_str(include_str!("formulas.json")).expect("the list is tested"))
}

impl Formula {
    fn value(&self, values: &HashMap<String, f64>) -> Option<f64> {
        // `GM` is a name of its own, and `G` a constant, so the names go in as steps.
        let steps: String = values.iter().map(|(k, v)| format!("{k} = {v:e}; ")).collect();
        calc::calculate(&format!("{steps}{}", self.formula)).ok()
    }

    fn sorted(&self) -> Vec<(&String, &Var)> {
        let mut v: Vec<_> = self.vars.iter().collect();
        v.sort_by_key(|(k, _)| self.formula.find(k.as_str()));
        v
    }

    /// The power with which the result goes, when it goes with a power.
    fn power(&self, var: &str) -> Option<f64> {
        let at = |x: f64| {
            let v = self.vars.keys().map(|k| (k.clone(), if k == var { x } else { 0.31 })).collect();
            self.value(&v).filter(|y| *y > 0.0).map(f64::ln)
        };
        let (a, b, c) = (at(0.2)?, at(0.4)?, at(0.8)?);
        let (p, q) = ((b - a) / 2f64.ln(), (c - b) / 2f64.ln());
        ((p - q).abs() < 1e-6 && p.abs() > 1e-6).then(|| (p * 1e6).round() / 1e6)
    }
}

/// How often each word appears in the list, so that rare words decide.
fn rank(question: &str, least: f64, fits: impl Fn(&Formula) -> bool) -> Vec<&'static Formula> {
    static SHARE: OnceLock<HashMap<String, f64>> = OnceLock::new();
    let of = |f: &Formula| -> HashSet<String> {
        words(&format!("{} {}", f.name, f.words)).iter().map(|w| stem(w)).collect()
    };
    let weight = SHARE.get_or_init(|| {
        let mut n: HashMap<String, f64> = HashMap::new();
        for f in formulas() {
            for w in of(f) {
                *n.entry(w).or_default() += 1.0;
            }
        }
        let all = formulas().len() as f64;
        n.into_iter().map(|(w, k)| (w, (all / k).ln())).collect()
    });
    let asked: HashSet<String> = words(question).iter().filter(|w| w.len() > 2).map(|w| stem(w)).collect();
    let mut found: Vec<(f64, &Formula)> = formulas()
        .iter()
        .filter(|f| fits(f))
        .map(|f| (of(f).intersection(&asked).map(|w| weight[w]).sum::<f64>(), f))
        .filter(|(s, _)| *s > least)
        .collect();
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    let best = found.first().map_or(0.0, |f| f.0);
    found.into_iter().take_while(|f| f.0 > 0.6 * best).map(|f| f.1).collect()
}

/// The unit that the question wants, such as "in kilojoules".
fn wanted(question: &str) -> Vec<(&str, f64, &'static str)> {
    let mut out = vec![];
    for (i, _) in question.match_indices("in ").chain(question.match_indices("In ")) {
        let rest = &question[i + 3..];
        if let Some((size, kind, used)) = unit_at(rest).filter(|u| !u.1.is_empty()) {
            out.push((rest[..used].trim(), size, kind));
        }
    }
    out
}

/// What people say for a quantity when they compare two things.
const SAME: &[(&str, &str)] = &[
    ("length", "long"),
    ("speed", "fast"),
    ("distance", "far"),
    ("mass", "heavy"),
    ("temperature", "hot"),
    ("height", "high"),
];

/// Light that comes from air comes from an index of 1, which few questions say.
fn with_air(question: &str) -> String {
    if question.contains("index") && !question.contains("air (") {
        question.replacen("from air ", "from air (index 1.0) ", 1)
    } else {
        question.to_owned()
    }
}

/// The factor in "four times as long", "doubles" or "from 300 K to 1200 K".
///
/// The kind is empty when the words give the factor, and otherwise the kind of the two numbers.
fn multiple(question: &str, found: &[Quantity]) -> Option<(f64, &'static str)> {
    // The options of a choice have factors too.
    let low = question.split("(A)").next().unwrap_or(question).to_lowercase();
    if !["factor", "fraction", "share", "how many times", "times as", "what happens"].iter().any(|w| low.contains(w)) {
        return None;
    }
    let spoken = [
        ("double", 2.0),
        ("twice", 2.0),
        ("triple", 3.0),
        ("three times", 3.0),
        ("four times", 4.0),
        ("five times", 5.0),
    ];
    let more = [
        ("nine times", 9.0),
        ("ten times", 10.0),
        ("halve", 0.5),
        ("half", 0.5),
        ("quadruple", 4.0),
        ("six times", 6.0),
        ("eight times", 8.0),
    ];
    if let Some(x) = spoken.iter().chain(&more).find(|(w, _)| low.contains(w)) {
        return Some((x.1, ""));
    }
    if let Some(q) = found
        .iter()
        .find(|q| q.kind.is_empty() && q.near.iter().any(|w| matches!(w.as_str(), "times" | "multiplied" | "factor")))
    {
        return Some((q.value, ""));
    }
    match found {
        [a, b] if a.kind == b.kind && a.value != 0.0 => Some((b.value / a.value, a.kind)),
        _ => None,
    }
}

/// What kind of answer a question wants. Decided by its words, so it costs nothing and is the same every time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wants {
    /// The name of a theorem or a definition.
    Name,
    /// How many times more or less.
    Factor,
    Number,
    Words,
}

pub fn wants(question: &str) -> Wants {
    let low = question.to_lowercase();
    let has = |all: &[&str]| all.iter().any(|w| low.contains(w));
    let found = quantities(question);
    if has(&["theorem", "declaration", "lemma", "definition of", "lean library", "the library", "physlib"]) {
        Wants::Name
    } else if multiple(question, &found).is_some() {
        Wants::Factor
    } else if (!found.is_empty() && !wanted(question).is_empty())
        || (!found.is_empty() || !wanted(question).is_empty())
            && has(&[
                "how long",
                "how much",
                "how many",
                "how far",
                "how fast",
                "how old",
                "how wide",
                "how high",
                "how large",
                "how big",
                "how hot",
                "what is the",
                "what is its",
                "what are the",
                "at which",
                "which angle",
                "what temperature",
                "calculate",
                "compute",
                "find the",
                "what speed",
                "what force",
                "percentage",
            ])
    {
        Wants::Number
    } else {
        Wants::Words
    }
}

/// A formula that fits a question.
pub struct Note {
    pub text: String,
    /// What was calculated: each formula as the calculator takes it, and its value.
    pub worked: Vec<(String, f64)>,
    /// The result in SI units, and what kind of quantity it is.
    pub value: Option<(f64, &'static str)>,
    /// How many numbers of the question went into it.
    pub used: usize,
    /// The result with its unit, as the question wants it.
    pub shown: Option<String>,
}

/// Formulas that fit the question, with its numbers put in where they fit.
///
/// In a question that wants words, only a close match is worth the room.
pub fn worked(question: &str, most: usize) -> Vec<Note> {
    let least = if wants(question) == Wants::Words { 8.0 } else { 4.0 };
    let found = quantities(question);
    let factor = multiple(question, &found);
    let asked = wanted(question);
    let low = words(question);
    // What the question changes, by the kind of its two numbers or by a word.
    let changed = |v: &Var, kind: &str| {
        if kind.is_empty() {
            words(&v.label).iter().any(|w| {
                // "Four times as long" changes the length.
                let other = SAME.iter().find(|s| s.0 == w).map_or("", |s| s.1);
                w.len() > 3 && low.iter().any(|l| l == w || l == other)
            })
        } else {
            unit_at(&v.unit).is_some_and(|u| u.1 == kind)
        }
    };
    // A formula for a speed does not answer a question for a time.
    let fits = |f: &Formula| {
        let kind = unit_at(&f.unit).filter(|u| u.2 == f.unit.len()).map(|u| u.1);
        factor.is_some()
            || asked.is_empty()
            || kind.map_or(!f.unit.is_empty(), |k| asked.iter().any(|a| a.2 == k))
            // Megawatts for each square metre.
            || f.unit.strip_suffix("/m²").and_then(unit_at).is_some_and(|u| asked.iter().any(|a| a.2 == u.1))
    };
    let mut out: Vec<(bool, Note)> = vec![];
    for f in rank(question, least, fits).into_iter().take(most + 2) {
        let vars = f.sorted();
        let meaning: Vec<_> = vars
            .iter()
            .map(|(k, v)| {
                if v.unit.is_empty() {
                    format!("{k} = {}", v.label)
                } else {
                    format!("{k} = {} in {}", v.label, v.unit)
                }
            })
            .collect();
        let mut text = format!("Formula. {}: {}, where {}.", f.name, f.formula, meaning.join(", "));
        let mut result = vec![];
        let (mut value, mut used, mut answer) = (None, 0, None);
        if let Some((x, kind)) = factor {
            // The same place has the same gravity, unless the question says otherwise.
            let still = |k: &str| k == "gravity" && !low.iter().any(|w| w == "gravity" || w == "planet" || w == "moon");
            let goes: Vec<_> = vars
                .iter()
                .filter(|(k, v)| changed(v, kind) && !still(k))
                .filter_map(|(k, v)| {
                    let p = f.power(k)?;
                    let name = v.label.split(',').next().unwrap_or(k);
                    result.push((
                        format!("{}^{}", short(x), if p < 0.0 { format!("({})", short(p)) } else { short(p) }),
                        x.powf(p),
                    ));
                    Some(format!("{} times the {name} gives {} times the result", short(x), short(x.powf(p))))
                })
                .collect();
            if let ([_], [(_, y)]) = (&goes[..], &result[..]) {
                answer = Some(format!("{} times", short(*y)));
            }
            if !goes.is_empty() {
                text += &format!(" So {}.", goes.join(", and "));
            }
        } else {
            let slots: Vec<_> = vars.iter().map(|(k, v)| Slot { id: k, label: &v.label, unit: &v.unit }).collect();
            let mut values = fill(&slots, &found);
            used = values.len();
            for (var, by_word) in &f.choices {
                let fits = by_word.iter().filter(|(_, w)| w.split(' ').any(|w| low.iter().any(|l| l == w)));
                if let [(value, _)] = fits.collect::<Vec<_>>()[..] {
                    values.insert(var.clone(), value.parse().unwrap_or(f64::NAN));
                }
            }
            if f.vars.contains_key("gravity") {
                values.entry("gravity".into()).or_insert(9.80665);
            }
            if values.len() == vars.len()
                && let Some(y) = {
                    // A question may give its own gravity.
                    let own =
                        found.iter().find(|q| q.kind == "m/s²" && q.symbol.as_deref() == Some("g")).map(|q| q.value);
                    let mut all = values.clone();
                    all.extend(own.map(|g| ("g".to_owned(), g)));
                    f.value(&all)
                }
            {
                let put: Vec<_> = vars.iter().map(|(k, _)| format!("{k} = {}", short(values[*k]))).collect();
                value = Some(unit_at(&f.unit).filter(|u| u.2 == f.unit.len()).map_or((y, ""), |u| (y * u.0, u.1)));
                let mut shown = format!("{} {}", short(y), f.unit).trim().to_owned();
                if f.unit.is_empty() && question.to_lowercase().contains("percent") {
                    shown = format!("{} %", short(100.0 * y));
                }
                // One number only. Given two, a small model takes the wrong one.
                if let Some(whole) = f.unit.strip_suffix("/m²")
                    && let Some((size, kind, _)) = unit_at(whole)
                    && let Some((name, other, _)) = asked.iter().find(|a| a.2 == kind && a.1 != size)
                {
                    shown = format!("{} {name} for each square metre", short(y * size / other));
                } else if let Some((size, kind, used)) = unit_at(&f.unit)
                    && used == f.unit.len()
                    && let Some((name, other, _)) = asked.iter().find(|a| a.2 == kind && a.1 != size)
                {
                    shown = format!("{} {name}", short(y * size / other));
                }
                text += &format!(" With {} the result is {shown}.", put.join(", "));
                answer = Some(shown);
                result.push((format!("{}; {}", put.join("; "), f.formula), y));
            }
        }
        out.push((result.is_empty(), Note { text, worked: result, value, used, shown: answer }));
    }
    // What could be worked out fits the question better.
    out.sort_by_key(|n| n.0);
    out.into_iter().take(most).map(|n| n.1).collect()
}

/// A simulation that ran with the numbers of a question.
pub struct Measured {
    pub params: Params,
    pub text: String,
    /// The question asks for a reading by its name, and no slider had to be guessed.
    pub exact: bool,
    pub used: usize,
    /// The one reading that the question asks for by its name.
    pub shown: Option<String>,
    set: String,
    /// Each reading in words, in SI units, and its kind.
    readings: Vec<(String, f64, &'static str)>,
}

impl Measured {
    /// Only the reading that says the same as a formula, if there is one.
    pub fn agrees(&self, value: f64, kind: &str) -> Option<String> {
        let same = |r: &&(String, f64, &str)| r.2 == kind && (r.1 - value).abs() <= 5e-3 * value.abs();
        self.readings.iter().find(same).map(|r| format!("{} it shows the same: {}.", self.set, r.0))
    }
}

/// A simulation with the numbers of the question, if they name at least one slider.
pub fn measured(question: &str, spec: &SceneSpec) -> Option<Measured> {
    let found = quantities(question);
    let low = words(question);
    let slots: Vec<_> = spec
        .params
        .iter()
        .filter(|p| p.options.is_empty())
        .map(|p| Slot { id: &p.id, label: &p.label, unit: &p.unit })
        .collect();
    let mut params: Params = fill(&slots, &found).into_iter().collect();
    let used = params.len();
    if params.iter().any(|(k, v)| spec.params.iter().any(|p| &p.id == k && !(p.min..=p.max).contains(v))) {
        return None;
    }
    for p in spec.params.iter().filter(|p| !p.options.is_empty()) {
        let fits = |o: &String| words(o).iter().any(|w| w.len() > 2 && low.contains(w));
        let hits: Vec<usize> = (0..p.options.len()).filter(|i| fits(&p.options[*i])).collect();
        if let [i] = hits[..] {
            params.insert(p.id.clone(), i as f64);
        }
    }
    if params.is_empty() {
        return None;
    }
    let (_, scene) = gp_sim::open(&spec.id, &params)?;
    // A number of the question that fits no slider means that the simulation shows something else.
    let kinds: HashSet<&str> = slots.iter().filter_map(|s| unit_at(s.unit).map(|u| u.1)).collect();
    if found.iter().any(|q| {
        kinds.contains(q.kind)
            && !params.iter().any(|(k, v)| {
                let unit = spec.params.iter().find(|p| &p.id == k).and_then(|p| unit_at(&p.unit)).map_or(1.0, |u| u.0);
                (v * unit - q.value).abs() <= 1e-9 * q.value.abs()
            })
    }) {
        return None;
    }
    let asked = wanted(question);
    let same = |a: f64, b: f64| (a - b).abs() <= 1e-9 * a.abs().max(1e-300);
    let show = |r: &gp_scene::Readout| format!("{} {} {}", r.label, short(r.value), r.unit).trim().to_owned();
    let mut shown: Vec<(gp_scene::Readout, String)> = vec![];
    for (a, b) in scene.frame(0.0).readouts.into_iter().zip(scene.frame(spec.duration).readouts) {
        // A reading that repeats a number of the question answers nothing.
        let (size, kind) = unit_at(&b.unit).map_or((1.0, ""), |u| (u.0, u.1));
        if !kind.is_empty() && found.iter().any(|q| q.kind == kind && same(b.value * size, q.value)) {
            continue;
        }
        let text = if same(a.value, b.value) { show(&b) } else { format!("{} at the end", show(&b)) };
        // What holds all the time comes first.
        let place = if same(a.value, b.value) {
            shown.iter().filter(|s| !s.1.ends_with("at the end")).count()
        } else {
            shown.len()
        };
        shown.insert(place, (b, text));
    }
    if !asked.is_empty()
        && !shown.iter().any(|(r, _)| unit_at(&r.unit).is_some_and(|u| asked.iter().any(|a| a.2 == u.1)))
    {
        return None;
    }
    let question = question.to_lowercase();
    let named: Vec<_> = shown
        .iter()
        .filter(|(r, _)| {
            // One word such as "period" names a reading only when the unit fits too.
            let fits = || unit_at(&r.unit).is_some_and(|u| asked.iter().any(|a| a.2 == u.1));
            question.contains(&r.label.to_lowercase()) && (r.label.contains(' ') || fits())
        })
        .cloned()
        .collect();
    let by_name = !named.is_empty();
    if by_name {
        shown = named;
    }
    let readings = shown.iter().map(|(r, text)| {
        let (size, kind) = unit_at(&r.unit).filter(|u| u.2 == r.unit.len()).map_or((1.0, ""), |u| (u.0, u.1));
        (text.clone(), r.value * size, kind)
    });
    let readings: Vec<_> = readings.collect();
    let shown: Vec<_> = shown.into_iter().map(|s| s.1).collect();
    let answer = shown.first().filter(|_| by_name && shown.len() == 1).cloned();
    if shown.is_empty() {
        return None;
    }
    let put: Vec<_> = params.iter().map(|(k, v)| format!("{k} = {}", short(*v))).collect();
    let left: Vec<_> = spec
        .params
        .iter()
        .filter(|p| !params.contains_key(&p.id))
        .map(|p| format!("{} = {}", p.id, short(p.default)))
        .collect();
    let kept = if left.is_empty() { String::new() } else { format!(" ({} by default)", left.join(", ")) };
    let set = format!("With {}{kept}", put.join(", "));
    let text = format!("{set} it shows: {}.", shown.join("; "));
    Some(Measured { exact: by_name && left.is_empty(), params, text, used, shown: answer, set, readings })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_formula_can_be_worked_out() {
        for f in formulas() {
            let v: HashMap<String, f64> =
                f.sorted().iter().enumerate().map(|(i, (k, _))| ((*k).clone(), 0.31 + 0.1 * i as f64)).collect();
            assert!(f.value(&v).is_some(), "{}", f.name);
            for (k, x) in &f.vars {
                assert!(
                    x.unit.is_empty() || unit_at(&x.unit).is_some_and(|u| u.2 == x.unit.len()),
                    "{} {k} {}",
                    f.name,
                    x.unit
                );
            }
        }
    }

    #[test]
    fn numbers_find_their_place_by_unit_and_by_word() {
        let note = |q: &str| worked(q, 1).remove(0).text;
        let t = note("What is the kinetic energy of a 900 kg car at 36 km/h, in kilojoules?");
        assert!(t.contains("m = 900, v = 10") && t.contains("is 45 kilojoules"), "{t}");
        let t = note(
            "A lens has a focal length of 20 cm and the object is 60 cm away. Where is the image, in centimetres?",
        );
        assert!(t.contains("is 30 centimetres"), "{t}");
        let u = note(
            "Light goes into diamond (index 2.4) from air (index 1.0) at 30 degrees from the normal. What is the angle of refraction?",
        );
        assert!(u.contains("n1 = 1, w = 30, n2 = 2.4"), "{u}");
        assert!(u.contains("result is 12.0247 °"), "{u}");
        let t =
            note("Argon at 200 K is compressed to one eighth of its volume, adiabatically. What is its temperature?");
        assert!(t.contains("is 800 K"), "{t}");
        let t = note("The radius of a circular orbit doubles. By what factor does the speed of the satellite change?");
        assert!(t.contains("2 times the radius of the orbit gives 0.707107 times"), "{t}");
    }

    #[test]
    fn what_is_ambiguous_stays_open() {
        // Two lengths and no word that tells them apart.
        let slots = [Slot { id: "a", label: "x", unit: "m" }, Slot { id: "b", label: "y", unit: "m" }];
        assert!(fill(&slots, &quantities("3 m and 4 m")).is_empty());
    }

    #[test]
    fn a_simulation_takes_the_numbers_of_the_question() {
        let spec = gp_sim::catalog().into_iter().find(|s| s.id == "harmonic-oscillator").unwrap();
        let Measured { params, text, .. } =
            measured("A mass of 1 kg on a spring with 16 N/m: what is the period?", &spec).unwrap();
        assert_eq!((params["m"], params["k"]), (1.0, 16.0));
        assert!(text.contains("Period 1.5708 s"), "{text}");
        assert!(measured("A mass of 100 kg hangs on a spring.", &spec).is_none(), "outside the range");
        let spec = gp_sim::catalog().into_iter().find(|s| s.id == "simple-pendulum").unwrap();
        let m = measured("A pendulum of 2 m is let go at 120 degrees at 9.8 m/s². What is its true period?", &spec)
            .unwrap();
        assert!(m.exact && !m.text.contains("Small-angle"), "{}", m.text);
    }
}
