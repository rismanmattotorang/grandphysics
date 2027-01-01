use crate::{Decl, DeclKind};

/// A view of the source with comments and string contents blanked out.
/// Byte offsets match the original, so slices can be taken from either.
struct Masked {
    code: Vec<u8>,
    /// `(start, end)` byte ranges of `/-- … -/` comments.
    docs: Vec<(usize, usize)>,
    /// The same for `/-! … -/`, which explain a whole file or section.
    notes: Vec<(usize, usize)>,
}

fn mask(src: &str) -> Masked {
    let b = src.as_bytes();
    let mut code = b.to_vec();
    let (mut docs, mut notes) = (Vec::new(), Vec::new());
    let blank = |code: &mut [u8], from: usize, to: usize| {
        for c in &mut code[from..to] {
            if *c != b'\n' {
                *c = b' ';
            }
        }
    };
    let mut i = 0;
    while i < b.len() {
        if b[i..].starts_with(b"--") {
            let end = b[i..].iter().position(|&c| c == b'\n').map_or(b.len(), |n| i + n);
            blank(&mut code, i, end);
            i = end;
        } else if b[i..].starts_with(b"/-") {
            let start = i;
            let is_doc = b[i..].starts_with(b"/--") && !b[i..].starts_with(b"/--/");
            let mut depth = 1usize;
            i += 2;
            while i < b.len() && depth > 0 {
                if b[i..].starts_with(b"/-") {
                    depth += 1;
                    i += 2;
                } else if b[i..].starts_with(b"-/") {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            blank(&mut code, start, i);
            if is_doc {
                docs.push((start, i));
            } else if b[start..].starts_with(b"/-!") && i >= start + 5 {
                notes.push((start, i));
            }
        } else if b[i] == b'"' {
            let start = i + 1;
            i += 1;
            while i < b.len() && b[i] != b'"' {
                i += if b[i] == b'\\' { 2 } else { 1 };
            }
            let end = i.min(b.len());
            blank(&mut code, start, end);
            i = end + 1;
        } else if b[i] == b'\'' && is_char_literal(src, i) {
            let end = i + 1 + b[i + 1..].iter().skip(1).position(|&c| c == b'\'').unwrap_or(0) + 2;
            let end = end.min(b.len());
            blank(&mut code, i, end);
            i = end;
        } else {
            i += 1;
        }
    }
    Masked { code, docs, notes }
}

/// Distinguishes `'a'` from the prime in an identifier such as `x'`.
fn is_char_literal(src: &str, at: usize) -> bool {
    let prev = src[..at].chars().next_back();
    if prev.is_some_and(is_ident_char) {
        return false;
    }
    let mut rest = src[at + 1..].chars();
    match rest.next() {
        Some('\\') => true,
        Some(_) => rest.next() == Some('\''),
        None => false,
    }
}

fn is_ident_char(c: char) -> bool {
    c.is_alphanumeric()
        || matches!(c, '_' | '\'' | '!' | '?' | '.' | '«' | '»')
        || ('\u{2080}'..='\u{209c}').contains(&c)
}

const MODIFIERS: &[&str] =
    &["noncomputable", "private", "protected", "public", "partial", "unsafe", "nonrec", "scoped", "local", "meta"];

fn kind_of(word: &str) -> Option<DeclKind> {
    Some(match word {
        "def" => DeclKind::Def,
        "abbrev" => DeclKind::Abbrev,
        "structure" => DeclKind::Structure,
        "class" => DeclKind::Class,
        "inductive" | "coinductive" => DeclKind::Inductive,
        "lemma" => DeclKind::Lemma,
        "theorem" => DeclKind::Theorem,
        "instance" => DeclKind::Instance,
        "axiom" => DeclKind::Axiom,
        "opaque" => DeclKind::Opaque,
        _ => return None,
    })
}

/// Words that begin a new top-level command and therefore end a declaration.
fn starts_command(line: &str) -> bool {
    let word: String = line.chars().take_while(|c| c.is_alphanumeric() || matches!(c, '_' | '#' | '@')).collect();
    word.starts_with('@')
        || word.starts_with('#')
        || kind_of(&word).is_some()
        || MODIFIERS.contains(&word.as_str())
        || matches!(
            word.as_str(),
            "namespace"
                | "section"
                | "end"
                | "open"
                | "variable"
                | "variables"
                | "universe"
                | "set_option"
                | "example"
                | "attribute"
                | "notation"
                | "infixl"
                | "infixr"
                | "infix"
                | "prefix"
                | "postfix"
                | "macro"
                | "macro_rules"
                | "syntax"
                | "elab"
                | "elab_rules"
                | "initialize"
                | "export"
                | "deriving"
                | "omit"
                | "include"
                | "mutual"
                | "module"
                | "import"
                | "alias"
                | "irreducible_def"
                | "suppress_compilation"
                | "run_cmd"
                | "run_meta"
                | "add_decl_doc"
                | "declare_syntax_cat"
                | "simproc"
                | "register_simp_attr"
        )
}

enum Scope {
    Namespace(usize),
    Section,
}

/// The source with comments and string contents replaced by spaces.
pub fn code_only(src: &str) -> String {
    String::from_utf8_lossy(&mask(src).code).into_owned()
}

/// Text that explains a file or a section of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    /// One-based line after the comment. It speaks for what follows.
    pub line: u32,
    pub text: String,
}

/// The `/-! … -/` comments of a file, in order.
pub fn notes(src: &str) -> Vec<Note> {
    let line = |at: usize| src.as_bytes()[..at].iter().filter(|c| **c == b'\n').count() as u32 + 1;
    mask(src).notes.iter().map(|&(s, e)| Note { line: line(e), text: clean_doc(&src[s + 3..e - 2]) }).collect()
}

/// Extracts every named top-level declaration in one file, in source order.
pub fn extract(src: &str) -> Vec<Decl> {
    let masked = mask(src);
    // Masking only ever writes ASCII spaces over whole comments and strings.
    let code = String::from_utf8_lossy(&masked.code).into_owned();
    if code.len() != src.len() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut path: Vec<String> = Vec::new();
    let mut scopes: Vec<Scope> = Vec::new();
    let mut line_starts = vec![0usize];
    line_starts.extend(code.bytes().enumerate().filter(|&(_, c)| c == b'\n').map(|(i, _)| i + 1));

    let mut n = 0;
    while n < line_starts.len() {
        let start = line_starts[n];
        let line = code[start..].split('\n').next().unwrap_or("");
        n += 1;
        if line.is_empty() {
            continue;
        }
        // Declarations inside `mutual`/`section` may be indented, but tactic
        // blocks never contain declaration keywords at the start of a line.
        let trimmed = line.trim_start();
        let indent = line.len() - trimmed.len();
        let mut words = trimmed.split_whitespace();
        match words.next() {
            Some("namespace") if indent == 0 => {
                let parts: Vec<String> = words.next().unwrap_or("").split('.').map(str::to_owned).collect();
                scopes.push(Scope::Namespace(parts.len()));
                path.extend(parts);
                continue;
            }
            Some("section") | Some("mutual") if indent == 0 => {
                scopes.push(Scope::Section);
                continue;
            }
            Some("noncomputable" | "public" | "meta" | "@[expose]")
                if indent == 0 && trimmed.split_whitespace().take(4).any(|w| w == "section") =>
            {
                scopes.push(Scope::Section);
                continue;
            }
            Some("end") if indent == 0 => {
                if let Some(Scope::Namespace(k)) = scopes.pop() {
                    path.truncate(path.len().saturating_sub(k));
                }
                continue;
            }
            _ => {}
        }
        let Some(head) = parse_head(&code, start + indent) else { continue };
        let first_body_line = line_starts.partition_point(|&s| s <= head.name_end);
        let mut end = code.len();
        let mut m = first_body_line;
        while m < line_starts.len() {
            let s = line_starts[m];
            let l = code[s..].split('\n').next().unwrap_or("");
            let li = l.len() - l.trim_start().len();
            if li <= indent && !l.trim().is_empty() && starts_command(l.trim_start()) {
                end = s;
                break;
            }
            m += 1;
        }
        // A doc comment for the next declaration is blank in `code`, so the
        // slice may trail into it; trimming removes the blanks.
        let text = &code[head.name_end..end];
        let sig_len = signature_len(text);
        let sig = collapse(&code[head.name_end..head.name_end + sig_len]);
        let body = &text[sig_len..];
        let name = match &head.name {
            Some(name) => qualify(&path, name),
            None => {
                n = m;
                continue;
            }
        };
        let doc = masked
            .docs
            .iter()
            .rev()
            .find(|&&(_, e)| e <= head.keyword_at)
            .filter(|&&(_, e)| only_prefix(&code[e..head.keyword_at]))
            .map(|&(s, e)| clean_doc(&src[s + 3..e - 2]));
        out.push(Decl {
            name,
            kind: head.kind,
            signature: sig,
            doc,
            line: line_starts.partition_point(|&s| s <= head.keyword_at) as u32,
            end: line_starts.partition_point(|&s| s < head.name_end + text.trim_end().len()) as u32,
            sorry: has_word(body, "sorry"),
            private: head.private,
            uses: vec![],
        });
        n = m.max(n);
    }
    out
}

struct Head {
    kind: DeclKind,
    keyword_at: usize,
    name: Option<String>,
    name_end: usize,
    private: bool,
}

fn parse_head(code: &str, mut at: usize) -> Option<Head> {
    let mut private = false;
    loop {
        at += code[at..].len() - code[at..].trim_start().len();
        let rest = &code[at..];
        if rest.starts_with("@[") {
            at += matching_bracket(rest)?;
            continue;
        }
        let word: &str = &rest[..rest.find(|c: char| c.is_whitespace()).unwrap_or(rest.len())];
        if MODIFIERS.contains(&word) {
            private |= word == "private";
            at += word.len();
            continue;
        }
        let mut kind = kind_of(word)?;
        let keyword_at = at;
        at += word.len();
        let mut rest = code[at..].trim_start();
        if word == "class" && (rest.starts_with("inductive ") || rest.starts_with("abbrev ")) {
            let w = rest.split_whitespace().next().unwrap_or("").len();
            at = code.len() - rest.len() + w;
            kind = DeclKind::Class;
            rest = code[at..].trim_start();
        }
        let name_at = code.len() - rest.len();
        let mut len = 0;
        let mut quoted = false;
        for c in rest.chars() {
            match c {
                '«' => quoted = true,
                '»' => quoted = false,
                _ if quoted || is_ident_char(c) => {}
                _ => break,
            }
            len += c.len_utf8();
        }
        let name = rest[..len].trim_end_matches('.');
        // Explicit universes: `foo.{u}`.
        let end = name_at + name.len();
        let ok = !name.is_empty() && !name.starts_with(|c: char| c.is_ascii_digit());
        return Some(Head { kind, keyword_at, name: ok.then(|| name.to_owned()), name_end: end, private });
    }
}

fn matching_bracket(s: &str) -> Option<usize> {
    let mut depth = 0;
    for (i, c) in s.char_indices() {
        match c {
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i + 1);
                }
            }
            _ => {}
        }
    }
    None
}

/// Length of the signature: up to `:=`, `where` or a leading `|` at depth 0.
fn signature_len(text: &str) -> usize {
    let mut depth = 0i32;
    let mut line_start = true;
    for (i, c) in text.char_indices() {
        match c {
            '(' | '[' | '{' | '⦃' | '⟨' => depth += 1,
            ')' | ']' | '}' | '⦄' | '⟩' => depth -= 1,
            ':' if depth <= 0 && text[i..].starts_with(":=") && !is_let_binding(&text[..i]) => return i,
            '|' if depth <= 0 && line_start => return i,
            'w' if depth <= 0
                && text[i..].starts_with("where")
                && text[..i].ends_with(char::is_whitespace)
                && !text[i + 5..].starts_with(is_ident_char) =>
            {
                return i;
            }
            _ => {}
        }
        line_start = c == '\n' || (line_start && c.is_whitespace());
    }
    text.len()
}

/// `let P := e` inside a statement does not start the declaration body.
fn is_let_binding(before: &str) -> bool {
    let segment = before.rsplit(['\n', ';']).next().unwrap_or("");
    segment.split_whitespace().any(|w| w == "let")
}

fn qualify(path: &[String], name: &str) -> String {
    if let Some(root) = name.strip_prefix("_root_.") {
        return root.to_owned();
    }
    if path.is_empty() { name.to_owned() } else { format!("{}.{name}", path.join(".")) }
}

/// Only attributes and modifiers may sit between a doc comment and its keyword.
fn only_prefix(s: &str) -> bool {
    let mut rest = s.trim_start();
    while !rest.is_empty() {
        if rest.starts_with("@[") {
            let Some(n) = matching_bracket(rest) else { return false };
            rest = rest[n..].trim_start();
            continue;
        }
        let word = rest.split_whitespace().next().unwrap_or("");
        if !MODIFIERS.contains(&word) {
            return false;
        }
        rest = rest[word.len()..].trim_start();
    }
    true
}

fn collapse(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn clean_doc(s: &str) -> String {
    s.trim().lines().map(str::trim).collect::<Vec<_>>().join("\n")
}

fn has_word(text: &str, word: &str) -> bool {
    text.match_indices(word)
        .any(|(i, _)| !text[..i].ends_with(is_ident_char) && !text[i + word.len()..].starts_with(is_ident_char))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRC: &str = r#"
namespace A.B

/-- The angular frequency. /- nested -/ -/
@[simp, foo (bar := [1])]
noncomputable def ω (S : Osc) : ℝ := √(S.k / S.m)

-- lemma commented : False := sorry
section
lemma ω_sq {n : ℕ := 3}
    (h : 0 < 1) : S.ω^2 = S.k / S.m := by
  have := "def notADecl : Nat := 1"
  exact foo
end

structure Osc where
  m : ℝ

def x' : Char := '"'
theorem _root_.C.t : 1 = 1 := by sorry
instance : Inhabited Osc := ⟨⟨1⟩⟩
theorem law (h : 0 < 1) :
    let P := f 1
    P = 2 := by rfl
def match1 : Nat → Nat
  | 0 => 1
  | n + 1 => n
end A.B
private def tail := 1
"#;

    #[test]
    fn finds_declarations_with_scopes_and_docs() {
        let decls = extract(SRC);
        let names: Vec<_> = decls.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["A.B.ω", "A.B.ω_sq", "A.B.Osc", "A.B.x'", "C.t", "A.B.law", "A.B.match1", "tail"]);
        assert_eq!(decls[0].doc.as_deref(), Some("The angular frequency. /- nested -/"));
        assert_eq!(decls[0].signature, "(S : Osc) : ℝ");
        assert_eq!(decls[0].line, 6);
        // The proof is part of it, and the blank line and the next declaration are not.
        assert_eq!(decls.iter().map(|d| d.end - d.line).collect::<Vec<_>>(), [0, 3, 1, 0, 0, 2, 2, 0]);
        assert_eq!(decls[1].signature, "{n : ℕ := 3} (h : 0 < 1) : S.ω^2 = S.k / S.m");
        assert_eq!(decls[1].doc, None);
        assert!(decls[4].sorry && !decls[1].sorry);
        assert_eq!(decls[5].signature, "(h : 0 < 1) : let P := f 1 P = 2");
        assert_eq!(decls[6].signature, ": Nat → Nat");
        assert!(decls[7].private);
    }

    #[test]
    fn notes_speak_for_the_lines_after_them() {
        let src = "/-!\n# Title\n\nAbout.\n-/\n/-- doc -/\ndef a := 1\n/-! ## B -/\ndef b := \"/-! no -/\"\n/-!";
        let found: Vec<_> = notes(src).into_iter().map(|n| (n.line, n.text)).collect();
        assert_eq!(found, [(5, "# Title\n\nAbout.".to_string()), (8, "## B".to_string())]);
    }

    #[test]
    fn never_panics_on_truncated_input() {
        for (i, _) in SRC.char_indices() {
            extract(&SRC[..i]);
            notes(&SRC[..i]);
        }
    }
}
