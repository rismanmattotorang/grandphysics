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
- **Packages of the IDE** (Phase 4): `.github/workflows/ide.yml` builds, starts and tests all four. It takes one to two hours, longer when GitHub has few Macs free, and runs for a pull request only when the packaging changes. The package for Linux is built on Ubuntu 22.04 for an old glibc and started on 24.04, because the software graphics driver of 22.04 leaves the window black.
- `gp check` fails when PhysLib changes the text of a cited declaration. Read the scene again, then run `gp check --accept`.
- Pull request 3 updates an old branch only. It is not needed, and the owner can close it.

When a scene is added, the counts change in `README.md`, `ROADMAP.md`, `site/index.html`, `site/check.mjs`, `site/film/film.ts`, `site/public/media/film.vtt`, `paper/main.tex` and the table in `paper/appendix.tex`. Take them from `gp check` and `gp coverage`. The paper has to stay at 10 pages.

## Packages of the IDE: pull request 9, not merged yet

Branch `claude/project-thread-0qnphv`. The owner approved merging it into `main` once its checks are green. State on 2 January 2027:

| Package | Built | IDE tests | Started, with a scene playing |
|---|---|---|---|
| Linux x86-64 | yes | pass | yes, on Ubuntu 24.04 |
| Windows x86-64 | yes | pass | yes |
| macOS, Apple silicon | an earlier commit of the branch built, the last run had not finished | pass | not yet for this branch |
| macOS, Intel | an earlier commit of the branch built, the last run had not finished | pass | not yet for this branch |

These results come from commits before `main` with Phase 8 was merged in. After that merge, the core tests, Clippy and the `gp_stage` tests pass on Linux, and the packages have to be built again.

Steps left:

1. Wait for the workflows *CI* and *IDE* on the last commit of the branch. A push to the branch cancels the run and starts again, so avoid small pushes. GitHub has few free Macs: a job with "was not acquired by Runner" needs only *Re-run failed jobs*.
2. Look at the pictures of the `start` jobs. Each is an artifact called `window-*`, and its log has a small copy as base64 after the word `PICTURE`. The Stage has to show the spring pendulum.
3. If `main` has moved, merge it. Only `ide/grandphysics.patch` tends to conflict. Do not edit its conflict markers. Apply the patch of `main` to a clean `zed/`, and make the changes of this branch again: remove `debugger_tools`, `dap_adapters`, `debug_adapter_extension` and `component_preview` from `crates/zed` (`Cargo.toml`, `main.rs`, `zed.rs`), and rename `Zed-Editor-*` to `GrandPhysics-*` in `app_identifier`. Then run `cargo metadata` there to update the lock file, `./ide/export.sh`, and `cargo test -p gp_stage`.
4. Merge pull request 9, and delete this section. `README.md`, `ROADMAP.md`, the guide, the site and the paper already describe the four packages.

## Knowledge graph (Phases 10 and 11)

Branch `claude/project-thread-g2zoar`. Read [knowledge.md](knowledge.md) first.

- `crates/gp-know` is done: graph, search, `gp know`, two tools in `gp-mcp`, tests, and two steps in CI.
- The workflow `index.yml` compares links read from text with the compiled ones and prints the result as a notice. Copy the numbers into `docs/knowledge.md` when they change.
- On screen: `web/src/Library.tsx` shows what uses a declaration, and its topics, from `topics.json`. `ide/gp_stage/src/sources.rs` has the question field and *Go on from here*.
- To see the IDE without a screen: install `mesa-vulkan-drivers`, `libasound2-dev` and `xvfb`, set `ZED_ALLOW_EMULATED_GPU=1` and `ZED_ALLOW_ROOT=true`, and drive it with `xdotool`.
- There are now twelve agent tools. The README, the website and the paper still say ten. They are to be revised at the end, together with the numbers of the new phases.
- Do not tune search on the `test` half of `eval/questions.json`.

### Graph features and the map

Done: `crates/gp-graph`, `crates/gp-know/src/map.rs`, `gp know way|open|export`, `map.bin` and `map.json` from `gp export`, and the page `#map` in `web/src/Map.tsx` with its browser test. [knowledge.md](knowledge.md#the-map) has the measurements. `cargo run --release -p gp-know --example graph` repeats them.

## In progress

- [ ] Phase 9: the assistant itself (`crates/gp-agent`), which speaks the Agent Client Protocol to the IDE's agent panel. Then the comparison of local and cloud setups.

## Next

- Areas without a scene: only the tools for Lean, which have nothing to draw.
- From an older plan, never done: a deeper trim of Zed than the one in `ide/grandphysics.patch`.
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
