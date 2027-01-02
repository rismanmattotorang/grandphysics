//! What the explanation of a worked result may say: numbers that come from somewhere, and the result itself.
//!
//! The gate cannot tell whether a number answers the question. It can tell that the model made it up.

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
        // A thousand changes the unit, and a hundred makes centimetres or a percentage.
        let step = ratio.log10().round();
        let unit = step % 3.0 == 0.0 && step.abs() <= 12.0 || step.abs() == 2.0;
        unit && (ratio / 10f64.powf(step) - 1.0).abs() <= slack
    })
}

/// The numbers of an answer that come from nowhere. `known` has those that were given or worked out.
pub fn invented(answer: &str, known: &[f64]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for (written, v) in numbers(answer) {
        // Small whole numbers count things: two steps, three forces.
        let counts = v.fract() == 0.0 && v.abs() <= 12.0;
        if !counts && !near(&written, v, known) && !out.contains(&written) {
            out.push(written);
        }
    }
    out
}

/// Whether an answer has at least one of these results in it.
pub fn has_result(answer: &str, results: &[f64]) -> bool {
    numbers(answer).iter().any(|(w, v)| *v == 0.0 && results.contains(v) || *v != 0.0 && near(w, *v, results))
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
        let ok = |s: &str| invented(s, &known).is_empty();
        assert!(ok("From 20 m it falls for 2.02 s, about 2 s."));
        assert!(ok("That is 54.9 % or 2020 ms."));
        assert!(!ok("It takes 2.14 s."));
        assert!(!ok("It takes 20.9 s."));
        assert!(has_result("about 2.02 s", &known[1..]) && !has_result("about 20 m", &known[1..]));
    }
}
