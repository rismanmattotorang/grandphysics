# The knowledge graph

The assistant answers from what is on this machine: the Lean libraries, the scenes, and a list of physics concepts. This page says how that works, why it was built this way, what was measured, and where it does not help. The code is in `crates/gp-know`.

## What it holds

At the pinned PhysLib commit the graph has 36,479 things and 156,488 links.

| Thing | Count | Comes from |
|---|---|---|
| Declaration | 32,684 | The index of PhysLib, PhyslibAlpha and QuantumInfo |
| Section | 3,465 | Notes that authors wrote above parts of a file |
| Scene | 46 | The built-in scenes |
| Concept | 284 | Physics Subject Headings (PhySH) that some text in the library names, and the wider ones above them |

| Link | Count | Found by | Its evidence |
|---|---|---|---|
| uses | 119,016 | A name in the source of a declaration, looked up the way Lean resolves names | File and line of the mention |
| part of | 30,139 | The section above a declaration | File and line |
| is about | 6,896 | A name of a concept, in singular or plural, in a title or an explanation | File and line of the text |
| draws, checks itself against | 93, 98 | The references of a scene | The scene |
| is a kind of, is related to | 221, 25 | PhySH | The DOI of the concept |

No language model writes into the graph, so it contains no invented fact. Each kind of link may join only certain kinds of things (`Relation::joins`). `gp know check` tests this for every link, and looks up each `uses` link again in the line that it names.

The `uses` links are read from text, because that needs no Lean build. CI compares them with the library as Lean compiled it. 93 % of them are right, and they are 50 % of all compiled ones. A field such as `h.energy` counts only when the type that has it is named in the same file. Without that rule 85 % were right, and 52 % were found. Most of the rest never stand in the text: notation, instances and lemmas that tactics find. The others are names that the text could mean and Lean resolves differently.

Concepts were first matched by word stems. That made 513 declarations about *Crystallization* because they say "crystal", and 433 about *Betweenness* because they say "between". Now a name must appear with its own words, in singular or plural, and a short list leaves out names that mean something else in mathematics, such as *Stars* and *Domains*. Half of the concept links went, and the results below stayed the same.

`Knowledge::next` uses the links to say what to open after a scene. It follows only what the scene's theorems use or are used by, and what two scenes share, and gives that link as the reason. Scenes with a similar description were tried first and left out: they put an entangled pair beside an ideal gas.

## How a question is answered

1. **Words.** BM25F over name, explanation, statement and place. Identifiers are split, so `hasDerivAt_momentum` is found by "momentum".
2. **Meaning.** The average of one fixed vector a word, compared by cosine. The table is `potion-base-8M`, 7.4 MB, inside the program. There is no model to run or to download.
3. **Links.** Scenes speak the language of learners, and theorems do not. A question often finds the right scene first, and the links lead from it to the theorems that it stands on. A scene is also found by the words of those theorems.
4. **Packing.** The best passages go into a fixed number of characters, in whole sentences. Each carries an id, a file with a line, and one line on why it was found.

It runs on a CPU, without network, and answers in about 2 ms after a start of 1 to 2 s.

## Measurements

The test has 149 questions in five groups. All questions and expected answers were written down before the search existed. The settings were chosen on one half, `dev`, and the table shows the other half, `test`, 74 questions.

| | Right source first | In the first five | Mean reciprocal rank |
|---|---|---|---|
| Search before, question as typed | 16 % | 16 % | 0.16 |
| Search before, key words only | 18 % | 18 % | 0.18 |
| Words | 38 % | 55 % | 0.46 |
| Words and links | 43 % | 72 % | 0.53 |
| Words and meaning | 39 % | 64 % | 0.50 |
| **Words, meaning and links** | **47 %** | **77 %** | **0.58** |

Mean reciprocal rank by group, on the same half:

| Group | Before | Now | What is asked |
|---|---|---|---|
| Field terms (15) | 0.60 | 0.88 | "Debye length of a plasma" |
| Plain words (17) | 0.00 | 0.40 | "which twin is younger after the trip" |
| Drawn at random (22) | 0.14 | 0.42 | Plain words for declarations that a fixed random seed picked |
| Scenes (12) | 0.00 | 0.67 | "show refraction of a beam entering glass" |
| Links (8) | 0.00 | 0.75 | "what is proved about the tunnelling scene" |

On `dev` the first five hold a right source for 65 %, and on all questions for 71 %. With 2,000 characters, about 500 tokens, a right source is there for 106 of 149 questions.

| Cost on a 4-core cloud machine | Before | Now |
|---|---|---|
| One question, median | 6 ms | 2 ms |
| Start, with reading the library | 0.2 s | 1 to 2 s |
| Memory of `gp` | 23 MB | 171 MB |

Run it again with `cargo run --release -p gp-know --example eval -- all`.

### Read these numbers with care

- One author wrote the questions and the search. Another author would phrase them differently.
- The old search could not return scenes, so its zero for scenes says only that.
- The questions about links ask for links that the graph holds. They show that it uses them, not that it knows more.
- An expected answer is a list of names. A different declaration may answer as well, and counts as a miss.
- This measures whether the right source is found. It does not measure whether a model then answers well.

### What did not help

| Tried | Result on `dev` | Decision |
|---|---|---|
| A walk over all links (personalized PageRank, as in HippoRAG 2) | Same mean reciprocal rank, 0.52 without and 0.51 with, at three times the time | Left out. `uses` links serve for following, not for ranking. |
| Ranking by how many declarations use one | 0.49 to 0.52 against 0.52 | Left out |
| A word table four times as large, `potion-retrieval-32M` | 0.50 against 0.49 | Left out, for 31 MB more |
| A neural encoder, `bge-small-en-v1.5`, alone | Plain words 0.21, scenes 0.57 | Left out. It needs 150 s to read the library and gains little. |

Questions without any word in common with the library stay hard. "Orbitals of an electron" does not find the hydrogen scene. An assistant that sees a poor result should ask again in other words, and the tool tells it so.

## The map

`gp export` also draws the whole graph, and the page `#map` of the player shows it. Things that use each other lie close together, and what many others use is larger.

| Step | Method | Time on 4 cores |
|---|---|---|
| Groups | Louvain's method on flat arrays. 475 groups, modularity 0.925 | 24 ms, and 181 ms for the function of Nafs-Aql, with the same modularity |
| Weight | Personalized PageRank from everywhere | 36 ms |
| Depth | The longest chain of uses below a thing. The deepest has 60 steps | 2 ms |
| Places for everything | Springs and pushes, from coarse to fine | 2.6 s |
| Places for the 60 things around one | The same, in the browser or in `gp` | 2 ms |
| The way between two things | The cheapest path. A link counts more when it says more | 35 ms |

`crates/gp-graph` has the algorithms, which know nothing about physics, and `crates/gp-know/src/map.rs` applies them to the library. The map has 2.0 MB of places and links and 2.5 MB of names. Every result is the same on every run.

Nearness on the map comes from links that somebody wrote or that the text shows. It doesn't say that two things are alike in physics.

## What other work says

- [GraphRAG-Bench](https://arxiv.org/abs/2506.05690) starts from recent findings that graph retrieval often does worse than plain retrieval on real tasks, and asks when it pays. We therefore measured every signal alone.
- [LeanExplore Bench](https://arxiv.org/pdf/2612.00494) tests search engines for Mathlib. Its plain BM25 baseline reaches a mean reciprocal rank of 31 of 100, and the best systems above 80, with large encoders and rerankers. Our questions are different ones, so the numbers cannot be compared.
- [Lean Graph Search](https://arxiv.org/pdf/2610.22339) walks the dependency graph of Mathlib from the hits of an 8-billion-parameter encoder. It gives no run without the graph, so the share of the graph is unknown. In our test the walk added nothing.
- [LeanSearch v2](https://arxiv.org/pdf/2605.13137) gets about three quarters of its gain in ranking from a reranker with 8 billion parameters. That is too slow for a laptop.
- [SPRIG](https://arxiv.org/html/2602.23372) and [LinearRAG](https://arxiv.org/pdf/2510.10114) build their graphs without a language model, and SPRIG runs on a CPU. It finds that a graph helps most beside good word and meaning search, as here.
- [PhySH](https://physh.org) is the American Physical Society's list of physics concepts, in the public domain (CC0).

## What comes from Nafs-Aql

[Nafs-Aql](https://github.com/rismanmattotorang/nafsaql) is a local assistant by the owner of this project. Its knowledge base was studied at commit `30b3d65974439eda49e88f3911f84728dac3c8a5` (Apache-2.0). The search is rebuilt for Lean libraries and copies nothing. The algorithms of the map in `crates/gp-graph` start from its graph code at commit `64461a1ae80b03a48cebf0f693a8191d4a18c10c`, and each file says what it took and what changed.

| Idea in Nafs-Aql | Here |
|---|---|
| An index inside the process with weighted fields (`nafs-kb/src/index.rs`) | Taken, with fields for Lean |
| A graph built from text without a model (`FastGraph`) | Taken. Dependencies between declarations replace shared phrases. |
| An ontology that is data, with a domain and a range for each relation | Taken. The concepts come from PhySH. |
| Every relation carries its evidence, and a check refuses those without | Taken, as file and line, checked by `gp know check` |
| Each result says what led to it | Taken, as `why` |
| A budget filled with whole sentences | Taken |
| Exact comparison of all vectors instead of an approximate index | Taken. 36,000 vectors take about 2 ms. |
| Personalized PageRank | Tried and left out, see above. Nafs-Aql keeps it off by default for the same reason. |
| Extraction of facts by a language model | Left. Lean source already states its facts exactly. |
| A database server (SurrealDB) | Left. The library is rebuilt in two seconds. |
| Groups, layout, exports and the check against the ontology (`nafs-kb/src/graph.rs`, `nafs-web/assets/app.js`) | Taken into `crates/gp-graph` and made fast enough for the whole library |
| Document parsing | Left. There are no documents to read yet. |
| A trained memory module (Memorilla) | Left. It needs training for each library. |
