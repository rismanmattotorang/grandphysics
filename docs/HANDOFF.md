# Handoff

For whoever continues the work, with nothing but this repository. Read `CLAUDE.md` first for the map, commands and rules, then `ROADMAP.md`. Update this note with every push that changes the state.

## State

- `main` is the default branch and holds Phases 0 to 8, done and tested. Each phase is merged when its checks are green, as the owner asked on 1 January 2027.
- **Hybrid AI** (Phases 7, 8, 9 and 12) is built on branch `claude/project-thread-h8pvju`. The plan and its sources are in `docs/research/hybrid-ai.md`, and the requirements in section 16 of `SPECS.md`.
  - Phase 7, local AI: `crates/smiley-core` (the engine from Nafs-Aql) and `crates/gp-local` (list of models, machine, downloads, prompts, engine thread), with `gp ask` and `gp ai models|download|verify|remove`.
  - To try it: `gp ai download`, then `gp ask "How long does a ball fall from 20 m?"`.
  - To check a new model: add it to `crates/gp-local/models.json` with its revision and checksum, then run `GP_TEST_MODEL=<file> cargo test --release -p gp-local --test model`.
  - Phase 8, cloud AI and settings: `crates/gp-ai` (`chat.rs` is the interface, `wire_tests.rs` tests every provider against a mock server) and `ide/gp_stage/src/ai_settings.rs`. No provider has been tested with a real key: run `gp ai key set claude`, then `gp ask --provider claude "..."`.
  - `.github/workflows/local-ai.yml` runs the engine, a real model and the real keychain on macOS and Windows.
- **Retrieval over a graph of the library** (Phases 10 and 11) is separate work on branch `claude/project-thread-g2zoar`.
- Pull request 3 updates an old branch only. It is not needed, and the owner can close it.

When a scene is added, the counts change in `README.md`, `ROADMAP.md`, `site/index.html`, `site/check.mjs`, `site/film/film.ts`, `site/public/media/film.vtt`, `paper/main.tex` and the table in `paper/appendix.tex`. Take them from `gp check` and `gp coverage`. The paper has to stay at 10 pages.

## Knowledge graph (Phases 10 and 11)

Branch `claude/project-thread-g2zoar`. Read [knowledge.md](knowledge.md) first.

- `crates/gp-know` is done: graph, search, `gp know`, two tools in `gp-mcp`, tests, and two steps in CI.
- The workflow `index.yml` compares links read from text with the compiled ones and prints the result as a notice. Copy the numbers into `docs/knowledge.md` when they change.
- On screen: `web/src/Library.tsx` shows what uses a declaration, and its topics, from `topics.json`. `ide/gp_stage/src/sources.rs` has the question field and *Go on from here*.
- To see the IDE without a screen: install `mesa-vulkan-drivers`, `libasound2-dev` and `xvfb`, set `ZED_ALLOW_EMULATED_GPU=1` and `ZED_ALLOW_ROOT=true`, and drive it with `xdotool`.
- There are now twelve agent tools. The README, the website and the paper still say ten. They are to be revised at the end, together with the numbers of the new phases.
- Do not tune search on the `test` half of `eval/questions.json`.

### Graph features and the map, in progress

`crates/gp-graph`, `gp-know/src/map.rs`, the better `links.rs` and the map calls of `gp-wasm` are on `claude/project-thread-g2zoar`, taken from `claude/project-thread-2yqjz8` and put on `main`. Their tests and Clippy pass. Nothing uses the map yet.

Measured on 4 cores with `cargo run --release -p gp-know --example graph`: 36,479 things and 165,886 links. Groups 29 ms (Nafs-Aql's function 221 ms, same modularity of 0.90), places for everything 2.1 s, places for 60 things 3 ms, map file 2.1 MB. Search is unchanged at 71 % in the first five.

Left, in this order:

1. False `uses` links to declarations with one-letter names. `a` has 558 links and `ε` has 69, which gives them too much weight in the map. Many come from names that `links.rs` does not yet see as bound. Compare precision and recall in `index.yml` before and after, and put them in `docs/knowledge.md`.
2. Some groups have poor names, such as `alpha` or `Probabilistic theory, Probabilistic theory`.
3. `gp export` writes `map.json` (ids, titles, sources, groups) and `map.bin` (`Atlas::to_bytes`).
4. The page `#map` in `web`: the whole library in WebGL2, what is around a thing and the way between two things from `gp-wasm`. Plan: one of the four data inks for each of the four kinds, groups told apart by place and label, SVG with real text for the small views, and a second color mode for depth.
5. `gp know way`, `open` and `export`.
6. `NOTICE.md`, `CLAUDE.md`, `SPECS.md`, `docs/knowledge.md` and the browser test.

## In progress

- [ ] Phase 9: the assistant itself (`crates/gp-agent`), which speaks the Agent Client Protocol to the IDE's agent panel. Then the comparison of local and cloud setups.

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
