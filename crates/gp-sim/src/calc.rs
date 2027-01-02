//! A calculator on the formula language of scene files, for models that are bad at arithmetic.

use crate::dsl;

/// Names that a formula may use without giving them a value, in SI units.
pub const CONSTANTS: &[(&str, f64)] = &[
    ("c", 299_792_458.0),
    ("G", 6.674_30e-11),
    ("h", 6.626_070_15e-34),
    ("hbar", 1.054_571_817e-34),
    ("k_B", 1.380_649e-23),
    ("q_e", 1.602_176_634e-19),
    ("m_e", 9.109_383_713_9e-31),
    ("m_p", 1.672_621_925_95e-27),
    ("m_n", 1.674_927_500_56e-27),
    ("N_A", 6.022_140_76e23),
    ("R", 8.314_462_618),
    ("eps0", 8.854_187_818_8e-12),
    ("mu0", 1.256_637_061_27e-6),
    ("sigma_SB", 5.670_374_419e-8),
    ("g", 9.80665),
    ("b_Wien", 2.897_771_955e-3),
    ("eV", 1.602_176_634e-19),
    ("u", 1.660_539_068_92e-27),
    ("AU", 1.495_978_707e11),
    ("deg", std::f64::consts::PI / 180.0),
];

/// Other names that people and models write for the same constants, and the bodies that questions name.
const ALIASES: &[(&str, f64)] = &[
    ("kB", 1.380_649e-23),
    ("qe", 1.602_176_634e-19),
    ("me", 9.109_383_713_9e-31),
    ("mp", 1.672_621_925_95e-27),
    ("NA", 6.022_140_76e23),
    ("ke", 8.987_551_786_2e9),
    ("sigma", 5.670_374_419e-8),
    ("Msun", 1.988_4e30),
    ("Mearth", 5.972_2e24),
    ("Rearth", 6.371e6),
];

/// Works out `m = 2; v = 3; m*v^2/2`. Every step may name a value for the next ones.
pub fn calculate(text: &str) -> Result<f64, String> {
    let text = plain(text);
    let mut names: Vec<String> = CONSTANTS.iter().chain(ALIASES).map(|(n, _)| (*n).to_owned()).collect();
    let mut values: Vec<f64> = CONSTANTS.iter().chain(ALIASES).map(|(_, v)| *v).collect();
    let mut last = None;
    for step in text.split([';', '\n']).map(str::trim).filter(|s| !s.is_empty()) {
        let (name, formula) = match step.split_once('=') {
            Some((n, f)) => (Some(n.trim()), f.trim()),
            None => (None, step),
        };
        let v = dsl::value(formula, &names, &values).map_err(|e| {
            if e.starts_with("unknown name") {
                let known: Vec<_> = CONSTANTS.iter().map(|(n, _)| *n).collect();
                format!("{e}. Give it a value first, as in \"m = 2; 3*m\". Known constants: {}", known.join(", "))
            } else {
                format!("{e}. Write products with * and powers with ^")
            }
        })?;
        if !v.is_finite() {
            return Err(format!("{formula:?} has no finite value"));
        }
        if let Some(n) = name {
            let fits = n.starts_with(|c: char| c.is_ascii_alphabetic());
            if !fits || !n.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') {
                return Err(format!("{n:?} is not a name. Use letters, digits and _"));
            }
            match names.iter().position(|k| k == n) {
                Some(i) => values[i] = v,
                None => {
                    names.push(n.to_owned());
                    values.push(v);
                }
            }
        }
        last = Some(v);
    }
    last.ok_or_else(|| "there is nothing to calculate".into())
}

/// Formulas as people and models write them, in the characters that the parser reads.
fn plain(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut raised = false;
    let mut s = s.trim_matches(['`', '$', ' ', '\n']).to_owned();
    // `Real.pi` is how the library writes it, and `math.pi` how Python does.
    for (from, to) in [
        ("**", "^"),
        ("Real.", ""),
        ("math.", ""),
        ("np.", ""),
        ("arcsin", "asin"),
        ("arccos", "acos"),
        ("arctan", "atan"),
    ] {
        s = s.replace(from, to);
    }
    for c in s.chars() {
        let digit = "⁰¹²³⁴⁵⁶⁷⁸⁹".chars().position(|d| d == c);
        if let Some(d) = digit.map(|d| d.to_string()).or_else(|| (c == '⁻').then(|| "-".into())) {
            if !raised {
                out.push('^');
            }
            raised = true;
            out += &d;
            continue;
        }
        raised = false;
        // 2π and 3√2 are products.
        if matches!(c, '√' | 'π') && out.trim_end().ends_with(|c: char| c.is_ascii_alphanumeric() || c == ')') {
            out.push('*');
        }
        match c {
            '×' | '·' | '⋅' | '∗' => out.push('*'),
            '÷' => out.push('/'),
            '−' | '–' => out.push('-'),
            '√' => out += "sqrt",
            'π' => out += "pi",
            'ħ' | 'ℏ' => out += "hbar",
            '[' | '{' => out.push('('),
            ']' | '}' => out.push(')'),
            '₀'..='₉' => out.push(char::from(b'0' + (c as u32 - '₀' as u32) as u8)),
            _ => out.push(c),
        }
    }
    out
}

/// A number with as many digits as a learner needs.
pub fn show(v: f64) -> String {
    if v == 0.0 {
        return "0".into();
    }
    let size = v.abs().log10().floor();
    if (-4.0..7.0).contains(&size) {
        let digits = (5.0 - size).max(0.0) as usize;
        let s = format!("{v:.digits$}");
        if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_owned() } else { s }
    } else {
        let s = format!("{v:.5e}");
        let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
        let m = if m.contains('.') { m.trim_end_matches('0').trim_end_matches('.') } else { m };
        format!("{m}e{e}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is(text: &str, want: f64) {
        let got = calculate(text).unwrap();
        assert!((got - want).abs() <= 1e-9 * want.abs().max(1e-300), "{text}: {got} is not {want}");
    }

    #[test]
    fn steps_constants_and_the_signs_that_people_write() {
        is("m = 2; v = 3; m*v^2/2", 9.0);
        is("2π√(0.25/1)", std::f64::consts::PI);
        is("3 × 10⁻² · 2", 0.06);
        is("sin(30*deg)", 0.5);
        is("2 * Real.pi * Real.sqrt(1 / 4)", std::f64::consts::PI);
        is("g = 10; g*2", 20.0);
        is("h*c/(500e-9*eV)", 6.626_070_15e-34 * 299_792_458.0 / (500e-9 * 1.602_176_634e-19));
    }

    #[test]
    fn a_mistake_gets_a_message_that_helps() {
        assert!(calculate("2*q").unwrap_err().contains("Known constants"));
        assert!(calculate("2 pi").unwrap_err().contains('*'));
        assert!(calculate("1/0").unwrap_err().contains("finite"));
        assert!(calculate("2x = 3").is_err());
        assert!(calculate(" ").is_err());
    }

    #[test]
    fn numbers_are_short() {
        for (v, s) in [(0.0, "0"), (2.0, "2"), (123_456.0, "123456"), (2.838_453_79, "2.83845"), (-1.5e-9, "-1.5e-9")] {
            assert_eq!(show(v), s);
        }
    }
}
