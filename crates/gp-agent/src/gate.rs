//! What an answer may say: numbers that come from somewhere, and names that exist.
//!
//! The gate cannot tell whether a number answers the question. It can tell that
//! the model made it up.

use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fault {
    /// A number that is in no tool result, no passage and not in the question.
    Number(String),
    /// A Lean name that the library does not have.
    Name(String),
    Empty,
    /// The question wants a number, and the answer has none that was measured or worked out.
    NoResult,
    /// The question wants the name of a declaration, and the answer has none.
    NoName,
}

/// Every number in a text, as written and as a value. Reads `1,200`, `3.0e8`, `3 × 10^8`, `3 \times 10^{8}` and `10⁻³`.
pub fn numbers(text: &str) -> Vec<(String, f64)> {
    let b: Vec<char> = text.chars().collect();
    let digit = |i: usize| b.get(i).is_some_and(char::is_ascii_digit);
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        if !digit(i) {
            i += 1;
            continue;
        }
        let begin = i;
        // `x2`, `H2O`, `Lemma_3` and the digits of a name are not quantities.
        let in_word = begin > 0 && (b[begin - 1].is_alphabetic() || b[begin - 1] == '_');
        let mut s = String::new();
        loop {
            if digit(i) || (b.get(i) == Some(&'.') && digit(i + 1) && !s.contains('.')) {
                s.push(b[i]);
                i += 1;
            } else if matches!(b.get(i), Some(',' | '\u{202f}' | '\u{2009}'))
                && (1..4).all(|k| digit(i + k))
                && !digit(i + 4)
                && !s.contains('.')
            {
                i += 1;
            } else {
                break;
            }
        }
        if in_word {
            continue;
        }
        let mut v: f64 = s.parse().unwrap_or(f64::NAN);
        if matches!(b.get(i), Some('e' | 'E')) {
            let sign = matches!(b.get(i + 1), Some('-' | '+')) as usize;
            if digit(i + 1 + sign) {
                let end = (i + 1 + sign..b.len()).find(|&k| !digit(k)).unwrap_or(b.len());
                let exp: String = b[i + 1..end].iter().collect();
                // Parsed in one piece, a number is as exact as it can be.
                v = format!("{s}e{exp}").parse().unwrap_or(v);
                i = end;
            }
        }
        if let Some((exp, end)) = power_of_ten(&b, i) {
            v = format!("{s}e{exp}").parse().unwrap_or(v);
            i = end;
        } else if s == "10"
            && let Some((exp, end)) = exponent(&b, i)
        {
            v = 10f64.powi(exp);
            i = end;
        }
        if begin > 0 && matches!(b[begin - 1], '-' | '−') && (begin < 2 || !b[begin - 2].is_alphanumeric()) {
            v = -v;
        }
        if v.is_finite() {
            out.push((b[begin..i].iter().collect(), v));
        }
    }
    out
}

/// `× 10^8` after a number.
fn power_of_ten(b: &[char], mut i: usize) -> Option<(i32, usize)> {
    while b.get(i) == Some(&' ') {
        i += 1;
    }
    if b.get(i) == Some(&'\\') {
        let word: String = b[i..].iter().take(6).collect();
        i += if word == "\\times" {
            6
        } else if word.starts_with("\\cdot") {
            5
        } else {
            return None;
        };
    } else if matches!(b.get(i), Some('×' | '·' | '*' | 'x')) {
        i += 1;
    } else {
        return None;
    }
    while b.get(i) == Some(&' ') {
        i += 1;
    }
    (b.get(i) == Some(&'1') && b.get(i + 1) == Some(&'0')).then(|| exponent(b, i + 2)).flatten()
}

/// `^8`, `^{-8}` or `⁻⁸`.
fn exponent(b: &[char], mut i: usize) -> Option<(i32, usize)> {
    const UP: &str = "⁰¹²³⁴⁵⁶⁷⁸⁹";
    let mut s = String::new();
    let caret = b.get(i) == Some(&'^');
    i += caret as usize;
    while let Some(&c) = b.get(i) {
        match c {
            '{' | '}' | '(' | ')' if caret => {}
            '-' | '−' if caret && s.is_empty() => s.push('-'),
            '⁻' if s.is_empty() => s.push('-'),
            _ if caret && c.is_ascii_digit() => s.push(c),
            _ => match UP.chars().position(|u| u == c) {
                Some(d) => s.push_str(&d.to_string()),
                None => break,
            },
        }
        i += 1;
        if matches!(c, '}' | ')') {
            break;
        }
    }
    s.parse().ok().filter(|e: &i32| e.abs() < 100).map(|e| (e, i))
}

/// Whether `v` is one of the known numbers, rounded, or written in another unit of the metric system.
fn comes_from(written: &str, v: f64, known: &[f64]) -> bool {
    // Small whole numbers count things: two steps, three forces.
    v.fract() == 0.0 && v.abs() <= 12.0 || near(written, v, known)
}

fn near(written: &str, v: f64, known: &[f64]) -> bool {
    // A number may be rounded as far as it is written, but not by more than 5 %.
    let digits = written.chars().take_while(|c| c.is_ascii_digit() || matches!(c, '.' | ','));
    let digits: String = digits.filter(char::is_ascii_digit).collect();
    let digits = digits.trim_start_matches('0').len().max(1) as i32;
    let slack = (0.5 * 10f64.powi(1 - digits)).clamp(0.002, 0.05) * 1.01;
    known.iter().any(|k| {
        if *k == 0.0 || v == 0.0 {
            return *k == v;
        }
        let ratio = (v / k).abs();
        // Powers of ten change the unit, 100 makes a percentage.
        let scaled = ratio / 10f64.powf(ratio.log10().round());
        (scaled - 1.0).abs() <= slack && ratio.log10().round().abs() <= 12.0
    })
}

/// Words that look like Lean names: `BlackBody.emissivePower_eq`.
pub fn names(text: &str) -> BTreeSet<String> {
    text.split(|c: char| !(c.is_alphanumeric() || matches!(c, '.' | '_' | '\'')))
        .map(|w| w.trim_matches(['.', '\'']))
        .filter(|w| {
            let parts: Vec<&str> = w.split('.').collect();
            parts.len() > 1
                && parts.iter().all(|p| p.chars().count() > 1 && p.starts_with(|c: char| c.is_alphabetic()))
                && parts[0].starts_with(char::is_uppercase)
        })
        .map(str::to_owned)
        .collect()
}

/// What is wrong with an answer. `known` has the numbers that were given or measured.
pub fn check(answer: &str, known: &[f64], exists: impl Fn(&str) -> bool) -> Vec<Fault> {
    if answer.trim().is_empty() {
        return vec![Fault::Empty];
    }
    let names = names(answer);
    // The digits inside a name are no claim.
    let bare = names.iter().fold(answer.to_owned(), |t, n| t.replace(n.as_str(), " "));
    let mut out: Vec<Fault> = names.into_iter().filter(|n| !exists(n)).map(Fault::Name).collect();
    for (written, v) in numbers(&bare) {
        let fault = Fault::Number(written.clone());
        if !comes_from(&written, v, known) && !out.contains(&fault) {
            out.push(fault);
        }
    }
    out
}

/// Whether an answer has at least one of these results in it.
pub fn has_result(answer: &str, results: &[f64]) -> bool {
    numbers(answer).iter().any(|(w, v)| *v == 0.0 && results.contains(v) || *v != 0.0 && near(w, *v, results))
}

/// The message that goes back to the model. `tools` says whether it has any.
pub fn feedback(faults: &[Fault], tools: bool) -> String {
    let list = |f: fn(&Fault) -> Option<&str>| faults.iter().filter_map(f).collect::<Vec<_>>().join(", ");
    let numbers = list(|f| if let Fault::Number(n) = f { Some(n) } else { None });
    let names = list(|f| if let Fault::Name(n) = f { Some(n) } else { None });
    let mut s = String::new();
    if faults.contains(&Fault::Empty) {
        s += " Write an answer.";
    }
    if faults.contains(&Fault::NoResult) || !numbers.is_empty() && !tools {
        s += " Do not work anything out again. Repeat the result from the note that fits the question, with its unit.";
    } else if !numbers.is_empty() {
        s += &format!(
            " No tool returned these numbers: {numbers}. Get them with calculate or run_scene, and then answer."
        );
    }
    if faults.contains(&Fault::NoName) {
        s += " Write one of the names from the notes, in full and with its dots.";
    }
    if !names.is_empty() {
        s += &format!(" These names do not exist: {names}. Use a name from the notes.");
    }
    s.trim_start().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(s: &str) -> Vec<f64> {
        numbers(s).into_iter().map(|n| n.1).collect()
    }

    #[test]
    fn numbers_are_read_as_people_write_them() {
        assert_eq!(values("It takes 2.02 s, not 1,200 or -3.5."), [2.02, 1200.0, -3.5]);
        assert_eq!(
            values("3.0e8 m/s, 3 × 10^8, 6.6 \\times 10^{-34}, 10⁻³, 1.5·10⁸"),
            [3.0e8, 3e8, 6.6e-34, 1e-3, 1.5e8]
        );
        assert_eq!(values("H2O, x1 and v_2"), [] as [f64; 0]);
        assert_eq!(values("from 5-7 kg in 2026."), [5.0, 7.0, 2026.0]);
    }

    #[test]
    fn an_invented_number_is_found_and_a_rounded_one_is_not() {
        let known = [20.0, 2.0203050891, 0.5488];
        let ok = |s: &str| check(s, &known, |_| true).is_empty();
        assert!(ok("From 20 m it falls for 2.02 s, about 2 s."));
        assert!(ok("That is 54.9 % or 2020 ms."));
        assert!(!ok("It takes 2.14 s."));
        assert!(!ok("It takes 20.9 s."));
        assert_eq!(check(" ", &known, |_| true), [Fault::Empty]);
    }

    #[test]
    fn invented_names_are_found() {
        let found = check("See `Optics.Snell.law2` and e.g. Newton. BlackBody.emissivePower_eq holds.", &[], |n| {
            n == "BlackBody.emissivePower_eq"
        });
        assert_eq!(found, [Fault::Name("Optics.Snell.law2".into())]);
        assert!(feedback(&found, true).contains("Optics.Snell.law2"));
    }
}
