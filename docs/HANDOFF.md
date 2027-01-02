# Handoff

For whoever continues the work, with nothing but this repository. Read `CLAUDE.md` first for the map, commands and rules, then `ROADMAP.md`. Update this note with every push that changes the state.

## State (2 January 2027, 06:05 UTC)

The owner stopped the work in this account at 01:38 UTC. Nothing runs here any more, and no check-in is scheduled. This is the last push from it.

| Pull request | What | State |
|---|---|---|
| 9 | IDE packages for Linux, Windows and macOS | Merged. All jobs of IDE run 53220130909 passed, the two Mac builds and the four start jobs too. Nobody has looked at the Mac pictures in this account (`PICTURE` in the logs). |
| 13 | The graph crate and a map of the library | Merged from another branch, `claude/project-thread-g2zoar`. |
| 12, `claude/project-thread-2yqjz8` | The assistant (`crates/gp-agent`), and this account's own map page | Open, and not ready to merge. |

**Before you continue on pull request 12:** pull request 13 and this branch both hold `crates/gp-graph`, a map export and a map page. This branch has not been combined with `main` since, and the two have not been compared. Choose one map first. Where nothing is better here, take the files of `main` and keep only the assistant.

Known faults of this branch:

- `cargo clippy` with `-D warnings` fails, so CI is red: `chunks_exact` with a constant size in `crates/gp-graph/src/atlas.rs`, lines 120 and 122 (use `as_chunks`). It stopped there, so there may be more behind it.
- `npm test` has not run since the map test was added to `web/tests/browser.mjs`. The preview server did not start, because Vite's command lock was held by another preview that was open. Stop any preview, then run it.
- The whole Rust test suite has not run on the last commit. Type check and build of `web` pass.

### What the owner asked for, in order

1. Merge pull requests 9 and 11. Finish and measure Phase 9 (the assistant) on unseen questions. Finish Phase 12 with Nanbeige4.3 3B and graphics cards, and every other open phase. Local AI stays the default, cloud AI is optional, and only models that are strong at maths are listed. Say what could not be tested.
2. Added on 2 January: reuse Nafs-Aql's Smiley Core for local AI, and make the engine and the harness faster and more accurate, "to be the new state of the art".
3. Added on 2 January: build graph visualization on Nafs-Aql's crates. Study its graph construction, semantics, ontology, analytics and visualization, and reuse the code for GrandPhysics. High quality and high performance.
4. Cite Nafs-Aql, which the owner made, in the paper and on the website.
5. Then launch: sweep test of every feature, new screenshots for README, website and paper, a revised film (teaching and research in physics with hybrid AI), a README landing page with the video playing in it, a website after weighing design directions, a practical user guide with screenshots and no development plans, and a paper without the roadmap, with further R&D, by "Gaussian AI R&D Team of Gaussian.id", ready for publication.
6. Last: sync the owner's iMac folder with `main` without discarding local changes, then `cargo clean` there.

Rules from the owner: merge into `main` when all checks pass. Claim only what is built and measured. Push often. Keep this note current. List apart what needs paid accounts, real keys, special hardware, a budget or study participants.

### Phase 9, the assistant

`crates/gp-agent`: `Assistant::answer` runs the loop, `toolbox.rs` looks up evidence, `quantities.rs` puts the numbers of a question into `formulas.json` and into scenes, and `gate.rs` refuses numbers and names without a source. A small model with a worked result gets no tools. When it fails the gate three times, the program shows the worked note instead. For a theorem it picks a number from a list.

Questions: `eval/questions.json`, 35 `dev` and 35 `test`, written before the harness. Run `cargo run --release -p gp-agent --example eval -- --model=minicpm5-1b --thinking=balanced --split=dev --help-level=full`.

| `dev` half, MiniCPM5 | Right of 35 | Seconds for each |
|---|---|---|
| 1B alone, quick | 8 | |
| 1B with the harness, quick, older version | 23 | 5 |
| 1B with the harness, balanced, now | 29 | 12 |
| 2B with the harness, balanced, before the last fixes | 31 | 10 |

The `test` half has not been run. Freeze the harness first, then run it once for both models with `none`, `tools` and `full`. One author wrote the questions, the formula sheet and the harness, which every report has to say.

Left: the `dev` misses a55, a59, a61 (ideas) and a63, a65, a67 (1B picks the wrong theorem or none), the long reasoning on questions for ideas (up to 80 s), memory and learner files, quiz, scenes by chat, compaction, the Agent Client Protocol server and its registration in the IDE, `gp ask` on the assistant, tests with scripted models, documents.

### Graph, from Nafs-Aql

`crates/gp-graph` takes code from `nafs-kb/src/{graph,graph_export,index,ontology}.rs` and `drawGraph` in `nafs-web/assets/app.js` (commit 64461a1). Each file says what it took and what changed. `crates/gp-know/src/map.rs` applies it. Measure with `cargo run --release -p gp-know --example graph`.

- Groups of 36,479 things: 35 ms, where Nafs-Aql's own function takes 247 ms on the same links, with modularity 0.891 and 0.889. Measured before the change of the links below, on a 4-core cloud machine that did other work too, so measure again before publishing.
- Places for everything: 3.6 s. Places for 60 things: 3 ms.
- `links.rs` now knows names that the text binds (arguments, `fun`, `variable`). That removed 6,160 links such as those to a declaration called `a`. Search stayed the same (71 % in the first five on all questions). The comparison with the compiled library runs in `index.yml`, and its new numbers belong in `docs/knowledge.md`.
- `docs/knowledge.md` gives wrong totals: 36,479 things is right, not 36,567.

Written on this branch: `gp export` writes `map.json` and `map.bin`, `gp know way|open|export`, and the map page (`web/src/MapPage.tsx`, `mapview.ts`, `atlas.ts`) with the whole library, what is around a thing, and the way between two things. Left: the faults above, new measurements, `NOTICE.md`, `docs/knowledge.md`, `CLAUDE.md`. Check first what `main` already has.

### Smiley Core

Our copy has everything that Nafs-Aql has at 64461a1. Left: make it faster (AVX-512 and VNNI kernels are the first candidates, benchmarks in `examples`), and report before and after.

When a scene is added, the counts change in `README.md`, `ROADMAP.md`, `site/index.html`, `site/check.mjs`, `site/film/film.ts`, `site/public/media/film.vtt`, `paper/main.tex` and the table in `paper/appendix.tex`. Take them from `gp check` and `gp coverage`. The paper has to stay at 10 pages.

## Knowledge graph (Phases 10 and 11)

Branch `claude/project-thread-g2zoar`. Read [knowledge.md](knowledge.md) first.

- `crates/gp-know` is done: graph, search, `gp know`, two tools in `gp-mcp`, tests, and two steps in CI.
- The workflow `index.yml` compares links read from text with the compiled ones and prints the result as a notice. Copy the numbers into `docs/knowledge.md` when they change.
- On screen: `web/src/Library.tsx` shows what uses a declaration, and its topics, from `topics.json`. `ide/gp_stage/src/sources.rs` has the question field and *Go on from here*.
- To see the IDE without a screen: install `mesa-vulkan-drivers`, `libasound2-dev` and `xvfb`, set `ZED_ALLOW_EMULATED_GPU=1` and `ZED_ALLOW_ROOT=true`, and drive it with `xdotool`.
- There are now twelve agent tools. The README, the website and the paper still say ten. They are to be revised at the end, together with the numbers of the new phases.
- Do not tune search on the `test` half of `eval/questions.json`.

## Next

- Areas without a scene: only the tools for Lean, which have nothing to draw.
- From an older plan, never done: a deeper trim of Zed, scenes checked against the types of their Lean definitions, and packages for Windows and Linux.
- The table under "Later" in `ROADMAP.md` needs accounts, hardware, a budget or people.
- In a cloud container without `release.lean-lang.org`, unzip Lean from its GitHub release and run `elan toolchain link leanprover/lean4:v4.37.1 <folder>`.

## Checks

```sh
cargo run --release -p gp-cli -- repo update physlib   # once, clones PhysLib
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
cargo run --release -p gp-cli -- check examples/*.gpscene.json
cargo run --release -p gp-cli -- coverage
(cd web && npm ci && npm run core && npm run data && npm run build && npm test)
scripts/sweep.sh                                       # everything that runs without the IDE
```

Stop any other `vite preview` of this project before `npm test`, or its server refuses to start.
