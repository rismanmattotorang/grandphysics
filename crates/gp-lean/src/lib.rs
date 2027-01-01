//! Static extraction of Lean 4 declarations.
//!
//! This tier needs neither a toolchain nor compiled `.olean` files, so a fresh
//! clone is browsable in seconds. It reads surface syntax only: types are the
//! source text of the signature, not elaborated terms. The elaborated tier is
//! the Lean program in `lean/GPExport.lean`, which emits the same JSON shape.

mod index;
mod scan;

pub use index::{Index, IndexDelta, IndexStats, ModuleEntry, diff, index_tree};
pub use scan::{Note, code_only, extract, notes};

use serde::{Deserialize, Serialize};

pub const INDEX_SCHEMA: &str = "grandphysics.index/1";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DeclKind {
    Def,
    Abbrev,
    Structure,
    Class,
    Inductive,
    Lemma,
    Theorem,
    Instance,
    Axiom,
    Opaque,
}

impl DeclKind {
    pub fn is_proposition(self) -> bool {
        matches!(self, DeclKind::Lemma | DeclKind::Theorem)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Decl {
    /// Fully qualified name, e.g. `ClassicalMechanics.HarmonicOscillator.ω`.
    pub name: String,
    pub kind: DeclKind,
    /// Source text between the name and the body.
    pub signature: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doc: Option<String>,
    /// One-based line of the declaration keyword.
    pub line: u32,
    /// Last line of the declaration, with its proof. Absent in an index that does not know it.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub end: u32,
    /// The body mentions `sorry`, so nothing downstream may call it proved.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sorry: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub private: bool,
    /// The project declarations that it uses. Only the exporter knows them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub uses: Vec<String>,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}
