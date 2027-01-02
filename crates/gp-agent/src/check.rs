//! Reads an answer before the learner relies on it: recomputes its arithmetic,
//! looks up the Lean names that it cites, and says what the answer rests on.

use crate::tools::Fact;
use gp_know::Library;
use gp_sim::calc;
use std::fmt::Write;

/// The words that a formula of plain numbers may contain.
const MATH: &[&str] = &["pi", "sqrt", "sin", "cos", "tan", "exp", "ln", "log10", "deg"];

/// Lean names in an answer.
#[derive(Debug, Default, PartialEq)]
pub struct Names {
    pub known: Vec<String>,
    pub unknown: Vec<String>,
}

/// A piece of a line that stands between two signs of equality.
fn sides(line: &str) -> Vec<(&str, Option<char>)> {
    let mut out = vec![];
    let (mut start, mut sign) = (0, None);
    for (i, c) in line.char_indices() {
        let compound =
            line[..i].ends_with(['<', '>', '!', ':', '=']) || line[i + c.len_utf8()..].starts_with(['=', '>']);
        if matches!(c, '=' | '≈') && !compound {
            out.push((&line[start..i], sign));
            (start, sign) = (i + c.len_utf8(), Some(c));
        }
    }
    out.push((&line[start..], sign));
    out
}

/// The value of a side that holds numbers and signs only, with at least one operation.
fn work(side: &str) -> Option<f64> {
    // A sentence may lead to the formula: "so the energy is 3 * 4".
    let from = [": ", ", ", "; "].iter().filter_map(|m| side.rfind(m)).max().map_or(0, |i| i + 1);
    let side = side[from..].replace('°', "*deg").replace("**", "").replace(',', "");
    let mut rest = side.trim();
    loop {
        let value = pure(rest);
        if value.is_some() {
            return value;
        }
        // Words before the formula go, one at a time. A symbol there would change its meaning.
        let (first, after) = rest.split_once(' ')?;
        if first.chars().count() < 2 || !first.chars().all(char::is_alphabetic) || MATH.contains(&first) {
            return None;
        }
        rest = after.trim();
    }
}

fn pure(s: &str) -> Option<f64> {
    let words =
        s.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| w.starts_with(|c: char| c.is_ascii_alphabetic()));
    for w in words {
        // The e of 3e8 is not a word, since a digit starts that one.
        if !MATH.contains(&w) {
            return None;
        }
    }
    if s.chars().any(|c| c.is_alphabetic() && !c.is_ascii() && c != 'π') {
        return None;
    }
    let body = s.trim_start_matches(['-', '−', '+', '(']);
    let operations = ['+', '-', '−', '*', '/', '×', '·', '^', '√', '²', '³', '÷'];
    (body.contains(operations) || body.contains("sqrt")).then(|| calc::calculate(s).ok()).flatten()
}

/// The number at the start of a side, and how far its last digit reaches.
pub fn number(side: &str) -> Option<(f64, f64)> {
    let s = side.trim_start().trim_start_matches(['*', '~', '≈', ' ']);
    let s = s.replace('−', "-");
    let mut end = 0;
    let bytes = s.as_bytes();
    while end < bytes.len() {
        let c = bytes[end];
        let digit_next = bytes.get(end + 1).is_some_and(u8::is_ascii_digit);
        let fits = c.is_ascii_digit()
            || (c == b'-' && end == 0)
            || (c == b'.' && digit_next)
            || (c == b',' && digit_next && bytes.get(end + 4).is_none_or(|c| !c.is_ascii_digit()));
        if !fits {
            break;
        }
        end += 1;
    }
    let digits = s[..end].replace(',', "");
    let mut value: f64 = digits.parse().ok()?;
    let mut last = 10f64.powi(-(digits.split_once('.').map_or(0, |(_, f)| f.len()) as i32));
    let rest = s[end..].trim_start();
    let power = ["×", "x", "·", "*"].iter().find_map(|m| rest.strip_prefix(m)).map(str::trim_start);
    let power = match power.and_then(|p| p.strip_prefix("10")) {
        Some(p) => exponent(p),
        None => rest.strip_prefix(['e', 'E']).filter(|_| s[end..].starts_with(['e', 'E'])).and_then(exponent_ascii),
    };
    if let Some(p) = power {
        value *= 10f64.powi(p);
        last *= 10f64.powi(p);
    }
    Some((value, last))
}

fn exponent(s: &str) -> Option<i32> {
    if let Some(s) = s.strip_prefix('^') {
        return exponent_ascii(s.trim_start_matches(['(', '{']));
    }
    let digits = "⁰¹²³⁴⁵⁶⁷⁸⁹";
    let text: String = s
        .chars()
        .map_while(|c| {
            if c == '⁻' {
                Some('-')
            } else {
                digits.chars().position(|d| d == c).and_then(|d| char::from_digit(d as u32, 10))
            }
        })
        .collect();
    text.parse().ok()
}

fn exponent_ascii(s: &str) -> Option<i32> {
    let end = s
        .char_indices()
        .find(|(i, c)| !(c.is_ascii_digit() || (*i == 0 && matches!(c, '-' | '+'))))
        .map_or(s.len(), |(i, _)| i);
    s[..end].parse().ok()
}

/// What may follow a number without changing its meaning: a unit, a mark or the end.
fn stands_alone(side: &str) -> bool {
    let after = side.trim_start().trim_start_matches(|c: char| c.is_ascii_digit() || "-−.,*~≈ ".contains(c));
    // `= 2 (3 + 4)` and `= 3/4` go on with the calculation.
    !after.starts_with(['(', '/', '+', '^', '√', 'π', '²', '³'])
}

/// Equations of plain numbers that are wrong, each with the right value.
pub fn arithmetic(answer: &str) -> Vec<String> {
    equations(answer).0
}

/// What is wrong among the equations of plain numbers, and what is right: the formula and its value.
pub fn equations(answer: &str) -> (Vec<String>, Vec<(String, f64)>) {
    let (mut wrong, mut right_ones) = (vec![], vec![]);
    for line in answer.lines() {
        let sides = sides(line);
        for pair in sides.windows(2) {
            let ((left, _), (right, sign)) = (pair[0], pair[1]);
            let (Some(value), Some((said, last))) = (work(left), number(right)) else { continue };
            if !stands_alone(right) || pure(right.trim()).is_some_and(|v| close(v, value, 0.02)) {
                continue;
            }
            // Rounding is fine, and so is a scale that a unit changes, such as 0.05 m = 5 cm.
            let slack = (0.6 * last).max(value.abs() * if sign == Some('≈') { 0.03 } else { 0.012 });
            let scaled = said != 0.0 && value != 0.0 && {
                let d = (value / said).abs().log10();
                d.abs() > 0.5 && (d - d.round()).abs() < 0.006
            };
            let text = left.trim().rsplit([':', ',', ';']).next().unwrap_or(left).trim().to_owned();
            if (value - said).abs() <= slack {
                right_ones.push((text, value));
            } else if !scaled {
                wrong.push(format!("{text} is {}, not {}", calc::show(value), calc::show(said)));
            }
        }
    }
    wrong.dedup();
    (wrong, right_ones)
}

fn close(a: f64, b: f64, relative: f64) -> bool {
    (a - b).abs() <= relative * b.abs()
}

pub fn names(answer: &str, library: &Library) -> Names {
    let mut out = Names::default();
    let add = |list: &mut Vec<String>, n: &str| {
        if !list.iter().any(|k| k == n) {
            list.push(n.to_owned());
        }
    };
    for (k, piece) in answer.split('`').enumerate() {
        for word in piece.split(|c: char| !(c.is_alphanumeric() || "._'₀₁₂₃₄".contains(c))) {
            let word = word.trim_matches('.').trim_end_matches('\'').trim_matches('.');
            let parts: Vec<_> = word.split('.').collect();
            let name = parts.len() > 1 && parts.iter().all(|p| p.starts_with(|c: char| c.is_alphabetic() || c == '_'));
            if !name {
                continue;
            }
            if library.find(word).is_some() {
                add(&mut out.known, word);
            } else if k % 2 == 1
                && !library.is_empty()
                && word.starts_with(|c: char| c.is_uppercase())
                && parts.last().is_some_and(|p| !matches!(*p, "lean" | "json" | "md" | "toml"))
            {
                add(&mut out.unknown, word);
            }
        }
    }
    out
}

/// The start of a link that opens a scene on the stage.
pub const SCENE: &str = "grandphysics://scene/";

/// The address of a line in a file, as the editor opens it.
pub fn link(path: &std::path::Path, line: u32) -> String {
    let p = path.to_string_lossy().replace('\\', "/").replace(' ', "%20").replace('(', "%28").replace(')', "%29");
    format!("file://{}{p}#L{line}", if p.starts_with('/') { "" } else { "/" })
}

/// The grounds of an answer, as the program knows them. The model has no say in this.
pub fn grounds(answer: &str, facts: &[Fact], library: &Library, links: bool) -> String {
    let mut out = String::new();
    let (mut proved, mut defined) = (vec![], vec![]);
    for n in names(answer, library).known.iter().take(6) {
        let Some((dir, entry, d)) = library.find(n) else { continue };
        let place = if links {
            format!("[`{n}`]({})", link(&dir.join(&entry.path), d.line))
        } else {
            format!("`{n}` ({}:{})", entry.path, d.line)
        };
        if !d.kind.is_proposition() {
            defined.push(place);
        } else if !d.sorry {
            proved.push(place);
        }
    }
    let mut line = |label: &str, items: &[String]| {
        if !items.is_empty() {
            let _ = write!(out, "\n- **{label}:** {}", items.join(", "));
        }
    };
    line("Proved in the library", &proved);
    line("Defined in the library", &defined);
    let pick = |f: fn(&Fact) -> Option<String>| {
        let mut v: Vec<String> = facts.iter().filter_map(f).collect();
        v.dedup();
        v.truncate(5);
        v
    };
    line(
        "Accepted by the Lean kernel",
        &pick(|f| if let Fact::Checked(t) = f { Some(format!("`{t}`")) } else { None }),
    );
    let mut ran: Vec<String> = facts
        .iter()
        .filter_map(|f| match f {
            Fact::Ran { scene, title, settings, held } => {
                let note = if *held { "" } else { ", where a law check failed" };
                let title = if links { format!("[{title}]({SCENE}{scene})") } else { title.clone() };
                Some(format!("{title} ({settings}){note}"))
            }
            _ => None,
        })
        .collect();
    ran.dedup();
    ran.truncate(5);
    line("Simulated", &ran);
    line(
        "Calculated",
        &pick(|f| match f {
            Fact::Computed { formula, value } => Some(format!("`{formula}` = {}", calc::show(*value))),
            _ => None,
        }),
    );
    line("Saved", &pick(|f| if let Fact::Saved(p) = f { Some(format!("`{p}`")) } else { None }));
    if out.is_empty() {
        out = "\n- **Not checked:** this comes from the model's own knowledge.".into();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrong_arithmetic_is_found() {
        for (text, count) in [
            ("So 3 × 4 = 13 J.", 1),
            ("The force is 2 * 9.81 = 19.62 N.", 0),
            ("2 * 9.81 = 19.6", 0),
            ("2 * 9.81 ≈ 20", 0),
            ("E = m c² = 9 × 10¹⁶ J", 0),
            ("T = 2π√(2/9.81) = 2.84 s", 0),
            ("T = 2π√(2/9.81) = 3.84 s", 1),
            ("F = 3 × 10⁸ / 2 = 1.5 × 10⁸", 0),
            ("F = 3e8 / 2 = 2.5e8", 1),
            ("0.05 * 2 = 10 cm", 0),
            ("a + 3 * 2 = 10", 0),
            ("x = 3 * 4 = 24/2 = 12", 0),
            ("10 m / 2 s = 5 m/s", 0),
            ("sin(30°) * 2 = 1", 0),
            ("1/2 * 2 * 3^2 = 9", 0),
            ("1,000 * 2 = 2,000", 0),
            ("n = 3, 2 = 2", 0),
            ("2-3 = a few", 0),
            ("5 * 2 = **10**", 0),
            ("5 * 2 = **12**", 1),
        ] {
            assert_eq!(arithmetic(text).len(), count, "{text}: {:?}", arithmetic(text));
        }
    }

    #[test]
    fn numbers_in_the_ways_that_people_write_them() {
        for (s, v) in [
            ("3.00 × 10^8 m/s", 3e8),
            ("−4.5e-3", -4.5e-3),
            ("1,234.5 kg", 1234.5),
            ("6.6×10⁻³⁴", 6.6e-34),
            ("12.", 12.0),
        ] {
            let (n, _) = number(s).unwrap();
            assert!(close(n, v, 1e-12), "{s}: {n}");
        }
        assert!(number("about").is_none());
    }

    #[test]
    fn an_answer_without_grounds_says_so() {
        let none = Library::load(&[]);
        assert!(grounds("It falls.", &[], &none, false).contains("Not checked"));
        let facts = [Fact::Computed { formula: "2*3".into(), value: 6.0 }];
        assert!(grounds("It is 6.", &facts, &none, false).contains("`2*3` = 6"));
    }
}
