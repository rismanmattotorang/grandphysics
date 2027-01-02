//! A graph with its ontology, checked and written in the formats that other tools read.
//!
//! From `nafs-kb/src/graph_export.rs` and `ontology.rs` of Nafs-Aql: the formats and their shapes, links as
//! `rdf:Statement` with their evidence, the headers for Neo4j, and the checks of the validation report. Its set of
//! formats follows Ontology Anything (github.com/gogoymh/ontology-anything, Apache-2.0). Changed: evidence is a file
//! and a line in place of a quote, a relation may start and end at several types, everything is written straight into
//! one text without a tree of values in between, and identifiers that lose letters get a number so that they stay apart.

use serde::Serialize;
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;

/// A kind of thing.
#[derive(Clone, Debug, Serialize)]
pub struct Type {
    pub name: String,
    pub definition: String,
    /// A class of schema.org or SKOS that readers of the format know.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wider: Option<&'static str>,
}

/// A kind of link, and what it may join.
#[derive(Clone, Debug, Serialize)]
pub struct Relation {
    pub name: String,
    pub definition: String,
    pub from: Vec<String>,
    pub to: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Ontology {
    pub types: Vec<Type>,
    pub relations: Vec<Relation>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Thing {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub about: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub source: String,
}

/// A link between two things, by their place in the list.
#[derive(Clone, Debug, Serialize)]
pub struct Link {
    pub from: u32,
    pub to: u32,
    pub relation: u32,
    /// Where it can be seen: a file with a line, or an address.
    pub evidence: String,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Graph {
    pub name: String,
    pub ontology: Ontology,
    pub things: Vec<Thing>,
    pub links: Vec<Link>,
}

/// One finding of [`Graph::validate`].
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Violation {
    /// `undeclared_type`, `undeclared_relation`, `dangling`, `domain` or `range`.
    pub constraint: &'static str,
    pub message: String,
}

/// The formats: name, and the ending of a file.
pub const FORMATS: [(&str, &str); 7] = [
    ("json", "json"),
    ("turtle", "ttl"),
    ("jsonld", "jsonld"),
    ("graphml", "graphml"),
    ("mermaid", "mmd"),
    ("nodes_csv", "nodes.csv"),
    ("relations_csv", "relations.csv"),
];

const PREFIXES: [(&str, &str); 6] = [
    ("rdf", "http://www.w3.org/1999/02/22-rdf-syntax-ns#"),
    ("rdfs", "http://www.w3.org/2000/01/rdf-schema#"),
    ("owl", "http://www.w3.org/2002/07/owl#"),
    ("skos", "http://www.w3.org/2004/02/skos/core#"),
    ("prov", "http://www.w3.org/ns/prov#"),
    ("schema", "https://schema.org/"),
];

/// A name that is safe in an address and as a label of Neo4j.
fn local(s: &str) -> String {
    let t: String = s.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    if t.is_empty() || t.starts_with(|c: char| c.is_ascii_digit()) { format!("_{t}") } else { t }
}

/// A text as Turtle and JSON both write it.
fn quoted(s: &str) -> String {
    serde_json::to_string(s).expect("a text is always valid")
}

fn xml(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            // XML 1.0 has no way to write other control characters.
            c if c.is_control() && !matches!(c, '\n' | '\t') => o.push(' '),
            c => o.push(c),
        }
    }
    o
}

fn csv(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_owned() }
}

impl Graph {
    /// Writes the graph in one of [`FORMATS`].
    pub fn write(&self, format: &str) -> Option<String> {
        Some(match format {
            "json" => serde_json::to_string(self).expect("plain data"),
            "turtle" => self.turtle(),
            "jsonld" => self.json_ld(),
            "graphml" => self.graphml(),
            "mermaid" => self.mermaid(300),
            "nodes_csv" => self.nodes_csv(),
            "relations_csv" => self.relations_csv(),
            _ => return None,
        })
    }

    /// Compares the graph with its ontology. An empty list means that it conforms.
    pub fn validate(&self) -> Vec<Violation> {
        let mut out = vec![];
        let mut add = |constraint, message| out.push(Violation { constraint, message });
        let types: Vec<&str> = self.ontology.types.iter().map(|t| t.name.as_str()).collect();
        for t in self.things.iter().filter(|t| !types.contains(&t.kind.as_str())) {
            add("undeclared_type", format!("{} is a {}, which is not declared", t.id, t.kind));
        }
        for l in &self.links {
            let (Some(a), Some(b)) = (self.things.get(l.from as usize), self.things.get(l.to as usize)) else {
                add(
                    "dangling",
                    format!("a link joins {} and {}, and the graph has {}", l.from, l.to, self.things.len()),
                );
                continue;
            };
            let Some(r) = self.ontology.relations.get(l.relation as usize) else {
                add("undeclared_relation", format!("{} and {} are joined by an unknown relation", a.id, b.id));
                continue;
            };
            if !r.from.contains(&a.kind) {
                add("domain", format!("{:?} starts at {}, which is a {}", r.name, a.id, a.kind));
            }
            if !r.to.contains(&b.kind) {
                add("range", format!("{:?} ends at {}, which is a {}", r.name, b.id, b.kind));
            }
        }
        out
    }

    /// One safe name for each thing. Two ids can become the same when letters are replaced, and then a number follows.
    fn locals(&self) -> Vec<String> {
        let mut seen: HashMap<String, u32> = HashMap::with_capacity(self.things.len());
        let all = self.things.iter().map(|t| {
            let name = local(&t.id);
            let k = seen.entry(name.clone()).or_default();
            *k += 1;
            // Two underscores and a number: a plain name can look the same only if it was written that way.
            if *k == 1 { name } else { format!("{name}__{k}") }
        });
        all.collect()
    }

    fn base(&self) -> String {
        format!("urn:grandphysics:{}/", local(&self.name))
    }

    /// The name of the relation of a link, or a word that says that it has none.
    fn relation(&self, l: &Link) -> &str {
        self.ontology.relations.get(l.relation as usize).map_or("linked", |r| r.name.as_str())
    }

    /// The links whose two ends exist.
    fn whole(&self) -> impl Iterator<Item = &Link> {
        self.links.iter().filter(|l| (l.from.max(l.to) as usize) < self.things.len())
    }

    fn turtle(&self) -> String {
        let mut t = String::with_capacity(400 * self.things.len());
        let _ = writeln!(t, "@prefix gp: <{}> .", self.base());
        for (p, a) in PREFIXES {
            let _ = writeln!(t, "@prefix {p}: <{a}> .");
        }
        let class = |names: &[String]| match names {
            [one] => format!("gp:{}", local(one)),
            all => {
                let all: Vec<_> = all.iter().map(|n| format!("gp:{}", local(n))).collect();
                format!("[ a owl:Class ; owl:unionOf ( {} ) ]", all.join(" "))
            }
        };
        for k in &self.ontology.types {
            let _ = write!(
                t,
                "gp:{} a owl:Class ; rdfs:label {} ; rdfs:comment {}",
                local(&k.name),
                quoted(&k.name),
                quoted(&k.definition)
            );
            if let Some(w) = k.wider {
                let _ = write!(t, " ; rdfs:subClassOf {w}");
            }
            t += " .\n";
        }
        for r in &self.ontology.relations {
            let _ = writeln!(
                t,
                "gp:{} a owl:ObjectProperty ; rdfs:label {} ; rdfs:comment {} ; rdfs:domain {} ; rdfs:range {} .",
                local(&r.name),
                quoted(&r.name),
                quoted(&r.definition),
                class(&r.from),
                class(&r.to)
            );
        }
        let names = self.locals();
        for (e, name) in self.things.iter().zip(&names) {
            let _ = write!(t, "gp:{name} a gp:{} ; skos:prefLabel {}", local(&e.kind), quoted(&e.name));
            if !e.about.is_empty() {
                let _ = write!(t, " ; rdfs:comment {}", quoted(&e.about));
            }
            if !e.source.is_empty() {
                let _ = write!(t, " ; prov:hadPrimarySource {}", quoted(&e.source));
            }
            t += " .\n";
        }
        for l in self.whole() {
            let (s, p, o) = (&names[l.from as usize], local(self.relation(l)), &names[l.to as usize]);
            let _ = writeln!(t, "gp:{s} gp:{p} gp:{o} .");
            if !l.evidence.is_empty() {
                let _ = writeln!(
                    t,
                    "[] a rdf:Statement ; rdf:subject gp:{s} ; rdf:predicate gp:{p} ; rdf:object gp:{o} ; prov:hadPrimarySource {} .",
                    quoted(&l.evidence)
                );
            }
        }
        t
    }

    fn json_ld(&self) -> String {
        let mut j = format!("{{\"@context\":{{\"gp\":{}", quoted(&self.base()));
        for (p, a) in PREFIXES {
            let _ = write!(j, ",\"{p}\":\"{a}\"");
        }
        j += "},\"@graph\":[";
        let mut rows = vec![];
        for k in &self.ontology.types {
            let wider = k.wider.map_or(String::new(), |w| format!(",\"rdfs:subClassOf\":{{\"@id\":\"{w}\"}}"));
            rows.push(format!(
                "{{\"@id\":\"gp:{}\",\"@type\":\"owl:Class\",\"rdfs:label\":{},\"rdfs:comment\":{}{wider}}}",
                local(&k.name),
                quoted(&k.name),
                quoted(&k.definition)
            ));
        }
        for r in &self.ontology.relations {
            rows.push(format!(
                "{{\"@id\":\"gp:{}\",\"@type\":\"owl:ObjectProperty\",\"rdfs:label\":{},\"rdfs:comment\":{}}}",
                local(&r.name),
                quoted(&r.name),
                quoted(&r.definition)
            ));
        }
        let names = self.locals();
        let mut out: Vec<BTreeMap<u32, Vec<u32>>> = vec![BTreeMap::new(); self.things.len()];
        for l in self.whole() {
            out[l.from as usize].entry(l.relation).or_default().push(l.to);
        }
        for ((e, name), links) in self.things.iter().zip(&names).zip(out) {
            let mut row = format!(
                "{{\"@id\":\"gp:{name}\",\"@type\":\"gp:{}\",\"skos:prefLabel\":{}",
                local(&e.kind),
                quoted(&e.name)
            );
            if !e.about.is_empty() {
                let _ = write!(row, ",\"rdfs:comment\":{}", quoted(&e.about));
            }
            if !e.source.is_empty() {
                let _ = write!(row, ",\"prov:hadPrimarySource\":{}", quoted(&e.source));
            }
            for (r, to) in links {
                let p = self.ontology.relations.get(r as usize).map_or("linked", |r| r.name.as_str());
                let to: Vec<_> = to.iter().map(|&t| format!("{{\"@id\":\"gp:{}\"}}", names[t as usize])).collect();
                let _ = write!(row, ",\"gp:{}\":[{}]", local(p), to.join(","));
            }
            rows.push(row + "}");
        }
        j += &rows.join(",\n");
        j + "]}"
    }

    fn graphml(&self) -> String {
        let mut g = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<graphml xmlns=\"http://graphml.graphdrawing.org/xmlns\">\n",
        );
        for (id, of) in
            [("name", "node"), ("type", "node"), ("source", "node"), ("relation", "edge"), ("evidence", "edge")]
        {
            let _ = writeln!(g, "<key id=\"{id}\" for=\"{of}\" attr.name=\"{id}\" attr.type=\"string\"/>");
        }
        g += "<graph id=\"G\" edgedefault=\"directed\">\n";
        for (e, i) in self.things.iter().zip(0..) {
            let _ = writeln!(
                g,
                "<node id=\"n{i}\"><data key=\"name\">{}</data><data key=\"type\">{}</data><data key=\"source\">{}</data></node>",
                xml(&e.name),
                xml(&e.kind),
                xml(&e.source)
            );
        }
        for l in self.whole() {
            let _ = writeln!(
                g,
                "<edge source=\"n{}\" target=\"n{}\"><data key=\"relation\">{}</data><data key=\"evidence\">{}</data></edge>",
                l.from,
                l.to,
                xml(self.relation(l)),
                xml(&l.evidence)
            );
        }
        g + "</graph>\n</graphml>\n"
    }

    /// The first links as a diagram. Mermaid cannot draw more than a few hundred.
    fn mermaid(&self, most: usize) -> String {
        let label = |s: &str| s.replace(['"', '[', ']', '|', '\n'], " ");
        let links: Vec<&Link> = self.whole().take(most).collect();
        let mut used: Vec<u32> = links.iter().flat_map(|l| [l.from, l.to]).collect();
        used.sort_unstable();
        used.dedup();
        let mut m = String::from("graph LR\n");
        for i in used {
            let _ = writeln!(m, "  n{i}[\"{}\"]", label(&self.things[i as usize].name));
        }
        for l in links {
            let _ = writeln!(m, "  n{} -->|{}| n{}", l.from, label(self.relation(l)), l.to);
        }
        m
    }

    fn nodes_csv(&self) -> String {
        let mut c = String::from("id:ID,name,:LABEL,source\n");
        for e in &self.things {
            let _ = writeln!(c, "{},{},{},{}", csv(&e.id), csv(&e.name), csv(&local(&e.kind)), csv(&e.source));
        }
        c
    }

    fn relations_csv(&self) -> String {
        let mut c = String::from(":START_ID,:END_ID,:TYPE,evidence\n");
        for l in self.whole() {
            let (a, b) = (&self.things[l.from as usize].id, &self.things[l.to as usize].id);
            let _ =
                writeln!(c, "{},{},{},{}", csv(a), csv(b), local(self.relation(l)).to_uppercase(), csv(&l.evidence));
        }
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn graph() -> Graph {
        let thing = |id: &str, kind: &str| Thing {
            id: id.into(),
            name: format!("{id} \"x\" <&>"),
            kind: kind.into(),
            about: "a\nb".into(),
            source: "F.lean:3".into(),
        };
        Graph {
            name: "test".into(),
            ontology: Ontology {
                types: ["declaration", "scene"]
                    .map(|n| Type { name: n.into(), definition: n.into(), wider: None })
                    .into(),
                relations: vec![
                    Relation {
                        name: "uses".into(),
                        definition: "names".into(),
                        from: vec!["declaration".into()],
                        to: vec!["declaration".into()],
                    },
                    Relation {
                        name: "draws".into(),
                        definition: "shows".into(),
                        from: vec!["scene".into(), "declaration".into()],
                        to: vec!["declaration".into()],
                    },
                ],
            },
            things: vec![thing("decl:A.b", "declaration"), thing("decl:A_b", "declaration"), thing("scene:s", "scene")],
            links: vec![
                Link { from: 0, to: 1, relation: 0, evidence: "F.lean:3".into() },
                Link { from: 2, to: 0, relation: 1, evidence: String::new() },
            ],
        }
    }

    #[test]
    fn every_format_is_written_and_json_can_be_read() {
        let g = graph();
        for (f, _) in FORMATS {
            assert!(!g.write(f).unwrap().is_empty(), "{f}");
        }
        assert!(g.write("pdf").is_none());
        let j: serde_json::Value = serde_json::from_str(&g.write("jsonld").unwrap()).unwrap();
        let rows = j["@graph"].as_array().unwrap();
        assert_eq!(rows[4]["gp:uses"][0]["@id"], "gp:decl_A_b__2", "ids that look alike stay apart");
        let t = g.write("turtle").unwrap();
        assert!(t.contains("gp:decl_A_b gp:uses gp:decl_A_b__2 ."), "{t}");
        assert!(g.write("graphml").unwrap().contains("&quot;x&quot; &lt;&amp;&gt;"));
        assert_eq!(g.write("relations_csv").unwrap().lines().count(), 3);
    }

    #[test]
    fn what_breaks_the_ontology_is_found() {
        let mut g = graph();
        assert_eq!(g.validate(), []);
        g.links.push(Link { from: 0, to: 2, relation: 0, evidence: String::new() });
        g.links.push(Link { from: 0, to: 9, relation: 0, evidence: String::new() });
        g.things[1].kind = "poem".into();
        let found: Vec<_> = g.validate().iter().map(|v| v.constraint).collect();
        assert_eq!(found, ["undeclared_type", "range", "range", "dangling"]);
        assert!(g.write("turtle").is_some(), "a broken link is left out");
    }
}
