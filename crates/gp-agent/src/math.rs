//! Turns the LaTeX that models write into plain characters, because the agent panel shows Markdown only.

const WORDS: &[(&str, &str)] = &[
    ("alpha", "α"),
    ("beta", "β"),
    ("gamma", "γ"),
    ("Gamma", "Γ"),
    ("delta", "δ"),
    ("Delta", "Δ"),
    ("epsilon", "ε"),
    ("varepsilon", "ε"),
    ("eta", "η"),
    ("theta", "θ"),
    ("Theta", "Θ"),
    ("kappa", "κ"),
    ("lambda", "λ"),
    ("Lambda", "Λ"),
    ("mu", "μ"),
    ("nu", "ν"),
    ("xi", "ξ"),
    ("pi", "π"),
    ("rho", "ρ"),
    ("sigma", "σ"),
    ("Sigma", "Σ"),
    ("tau", "τ"),
    ("phi", "φ"),
    ("varphi", "φ"),
    ("Phi", "Φ"),
    ("chi", "χ"),
    ("psi", "ψ"),
    ("Psi", "Ψ"),
    ("omega", "ω"),
    ("Omega", "Ω"),
    ("hbar", "ħ"),
    ("ell", "ℓ"),
    ("partial", "∂"),
    ("nabla", "∇"),
    ("infty", "∞"),
    ("times", "×"),
    ("cdot", "·"),
    ("div", "÷"),
    ("pm", "±"),
    ("approx", "≈"),
    ("sim", "~"),
    ("propto", "∝"),
    ("leq", "≤"),
    ("le", "≤"),
    ("geq", "≥"),
    ("ge", "≥"),
    ("neq", "≠"),
    ("ne", "≠"),
    ("equiv", "≡"),
    ("ll", "≪"),
    ("gg", "≫"),
    ("rightarrow", "→"),
    ("to", "→"),
    ("Rightarrow", "⇒"),
    ("implies", "⇒"),
    ("iff", "⇔"),
    ("int", "∫"),
    ("sum", "Σ"),
    ("prod", "Π"),
    ("circ", "°"),
    ("ldots", "…"),
    ("dots", "…"),
    ("cdots", "…"),
    ("langle", "⟨"),
    ("rangle", "⟩"),
    ("quad", "  "),
    ("qquad", "  "),
    ("left", ""),
    ("right", ""),
    ("big", ""),
    ("Big", ""),
    ("displaystyle", ""),
    ("limits", ""),
];

/// Whether a text needs the work of [`plain`].
fn has_latex(s: &str) -> bool {
    s.contains('\\') || s.matches('$').count() > 1
}

/// The braces after `at`, or one character without them.
fn group(s: &[char], at: &mut usize) -> String {
    while s.get(*at) == Some(&' ') {
        *at += 1;
    }
    match s.get(*at) {
        Some('{') => {
            let (start, mut depth) = (*at + 1, 0);
            while let Some(c) = s.get(*at) {
                *at += 1;
                match c {
                    '{' => depth += 1,
                    '}' => depth -= 1,
                    _ => {}
                }
                if depth == 0 {
                    return s[start..*at - 1].iter().collect();
                }
            }
            s[start.min(s.len())..].iter().collect()
        }
        // One command, such as `\circ`.
        Some('\\') => {
            let start = *at;
            *at += 1;
            while s.get(*at).is_some_and(char::is_ascii_alphabetic) {
                *at += 1;
            }
            s[start..*at].iter().collect()
        }
        Some(c) => {
            *at += 1;
            c.to_string()
        }
        None => String::new(),
    }
}

fn small(s: &str, raised: bool) -> Option<String> {
    let (from, to) = if raised {
        ("0123456789+-=()ni", "⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻⁼⁽⁾ⁿⁱ")
    } else {
        ("0123456789+-=()aeoxijnmt", "₀₁₂₃₄₅₆₇₈₉₊₋₌₍₎ₐₑₒₓᵢⱼₙₘₜ")
    };
    let to: Vec<char> = to.chars().collect();
    s.chars().filter(|c| *c != ' ').map(|c| from.find(c).map(|i| to[i])).collect()
}

fn joined(s: &str) -> String {
    if s.chars().all(|c| c.is_alphanumeric() || "²³₀₁₂√.".contains(c)) {
        s.to_owned()
    } else {
        format!("({s})")
    }
}

fn convert(text: &str) -> String {
    let s: Vec<char> = text.chars().collect();
    let (mut out, mut i) = (String::new(), 0);
    while i < s.len() {
        match s[i] {
            '\\' => {
                i += 1;
                let start = i;
                while s.get(i).is_some_and(char::is_ascii_alphabetic) {
                    i += 1;
                }
                if i == start {
                    // `\,` and `\;` are spaces. `\{` is a brace.
                    match s.get(i) {
                        Some('\\') => out.push('\n'),
                        Some(',' | ';' | ':' | ' ') => out.push(' '),
                        Some('!') => {}
                        Some(c) => out.push(*c),
                        None => {}
                    }
                    i += 1;
                    continue;
                }
                let word: String = s[start..i].iter().collect();
                match word.as_str() {
                    "frac" | "dfrac" | "tfrac" => {
                        let (a, b) = (group(&s, &mut i), group(&s, &mut i));
                        out += &format!("{}/{}", joined(&convert(&a)), joined(&convert(&b)));
                    }
                    "sqrt" => out += &format!("√({})", convert(&group(&s, &mut i))),
                    "text" | "mathrm" | "mathbf" | "mathit" | "boxed" | "vec" | "hat" | "bar" | "operatorname"
                    | "textbf" => {
                        out += &convert(&group(&s, &mut i));
                    }
                    "dot" => out += &format!("{}\u{307}", convert(&group(&s, &mut i))),
                    "ddot" => out += &format!("{}\u{308}", convert(&group(&s, &mut i))),
                    "begin" | "end" => {
                        group(&s, &mut i);
                    }
                    w => out += WORDS.iter().find(|(k, _)| *k == w).map_or(w, |(_, v)| v),
                }
            }
            c @ ('^' | '_') => {
                i += 1;
                let inner = convert(&group(&s, &mut i));
                if inner == "°" {
                    out.push('°');
                } else if let Some(t) = small(&inner, c == '^') {
                    out += &t;
                } else {
                    out.push(c);
                    out += &if inner.chars().count() == 1 { inner } else { format!("({inner})") };
                }
            }
            '{' | '}' | '$' => i += 1,
            '&' => i += 1,
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

/// A text in which every piece of LaTeX is plain. Code stays as it is.
pub fn plain(text: &str) -> String {
    if !has_latex(text) {
        return text.to_owned();
    }
    let mut out = String::new();
    // Every second piece lies between backticks.
    for (k, piece) in text.split('`').enumerate() {
        if k > 0 {
            out.push('`');
        }
        if k % 2 == 1 {
            out += piece;
            continue;
        }
        let mut rest = piece;
        while let Some((start, close, skip)) = opening(rest) {
            out += &bare(&rest[..start]);
            let body = &rest[start + skip..];
            match body.find(close) {
                Some(end) => {
                    out += convert(&body[..end]).trim();
                    rest = &body[end + close.len()..];
                }
                None => {
                    out += &rest[start..start + skip];
                    rest = body;
                }
            }
        }
        out += &bare(rest);
    }
    out
}

/// LaTeX words outside of any mark, such as `3 \times 4`.
fn bare(s: &str) -> String {
    let known = |w: &str| WORDS.iter().any(|(k, _)| *k == w) || matches!(w, "frac" | "sqrt" | "text" | "boxed");
    let word =
        s.split('\\').skip(1).any(|p| known(&p[..p.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(p.len())]));
    if word { convert(s) } else { s.to_owned() }
}

fn opening(s: &str) -> Option<(usize, &'static str, usize)> {
    let marks: [(&str, &'static str); 4] = [("$$", "$$"), ("\\[", "\\]"), ("\\(", "\\)"), ("$", "$")];
    let (at, close, len) = marks
        .iter()
        .filter_map(|(o, c)| s.find(o).map(|at| (at, *c, o.len())))
        .min_by_key(|(at, _, n)| (*at, 9 - n))?;
    Some((at, close, len))
}

/// Passes text on while it is written, and holds a formula back until it is complete.
#[derive(Default)]
pub struct Stream {
    held: String,
}

impl Stream {
    pub fn push(&mut self, t: &str) -> String {
        self.held += t;
        // A line is enough for everything but `$$` and `\[`, which are short blocks.
        let line = self.held.rfind('\n').map_or(0, |i| i + 1);
        let blocks = self.held.matches("$$").count() % 2 == 1
            || self.held.matches("\\[").count() > self.held.matches("\\]").count();
        if blocks && self.held.len() < 2000 {
            return String::new();
        }
        let tail = &self.held[line..];
        if tail.matches("$$").count() % 2 == 1 || tail.contains("\\]") {
            return plain(&std::mem::take(&mut self.held));
        }
        if tail.contains(['$', '\\', '`']) {
            let ready: String = self.held.drain(..line).collect();
            return plain(&ready);
        }
        plain(&std::mem::take(&mut self.held))
    }

    pub fn rest(&mut self) -> String {
        plain(&std::mem::take(&mut self.held))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formulas_become_plain_characters() {
        for (a, b) in [
            (r"The period is $T = 2\pi\sqrt{\frac{L}{g}}$.", "The period is T = 2π√(L/g)."),
            (r"\[ E = \frac{1}{2} m v^2 \]", "E = 1/2 m v²"),
            (r"$v_0 \approx 3 \times 10^{-4}\,\text{m/s}$", "v₀ ≈ 3 × 10⁻⁴ m/s"),
            (r"\(\theta_{max} = 30^\circ\)", "θₘₐₓ = 30°"),
            (r"$\frac{a+b}{2}$", "(a+b)/2"),
            ("It costs $5.", "It costs $5."),
            (r"`C:\new` and `$x$` stay", r"`C:\new` and `$x$` stay"),
            (r"so 3 \times 4 = 12", "so 3 × 4 = 12"),
        ] {
            assert_eq!(plain(a), b);
        }
    }

    #[test]
    fn a_stream_gives_the_same_text() {
        let text = "First $a^2$ and\n$$\nT = 2\\pi\n$$\nthen `code` and **bold**.\nEnd $x";
        for n in [1, 3, 7] {
            let (mut s, mut out) = (Stream::default(), String::new());
            let chars: Vec<char> = text.chars().collect();
            for c in chars.chunks(n) {
                out += &s.push(&c.iter().collect::<String>());
            }
            out += &s.rest();
            assert_eq!(out, plain(text), "pieces of {n}");
        }
    }
}
