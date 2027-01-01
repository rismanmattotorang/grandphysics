# Handoff

For whoever continues the work, with nothing but this repository. Read `CLAUDE.md` first for the map, commands and rules, then `ROADMAP.md`. Update this note with every push that changes the state.

## State

- `main` is the default branch and holds Phases 0 to 11, done and tested. Each phase is merged when its checks are green, as the owner asked on 1 January 2027.
- **Hybrid AI** (Phases 7, 8, 9 and 12) comes from branch `claude/project-thread-h8pvju`. The plan and its sources are in `docs/research/hybrid-ai.md`, and the requirements in section 16 of `SPECS.md`.
  - Phase 7, local AI: `crates/smiley-core` (the engine from Nafs-Aql) and `crates/gp-local` (list of models, machine, downloads, prompts, engine thread), with `gp ask` and `gp ai models|download|verify|remove`.
  - To try it: `gp ai download`, then `gp ask "How long does a ball fall from 20 m?"`.
  - To check a new model: add it to `crates/gp-local/models.json` with its revision and checksum, then run `GP_TEST_MODEL=<file> cargo test --release -p gp-local --test model`.
  - Phase 8, cloud AI and settings: `crates/gp-ai` (`chat.rs` is the interface, `wire_tests.rs` tests every provider against a mock server) and `ide/gp_stage/src/ai_settings.rs`. No provider has been tested with a real key: run `gp ai key set claude`, then `gp ask --provider claude "..."`.
  - Phase 9, the assistant: `crates/gp-agent`, explained in `docs/agents.md`. The IDE starts itself with `--gp-agent` as the Physics Assistant of the agent panel, and Zed's own agent is called Code Agent. `gp agent` offers the assistant to other editors.
  - To measure it: `gp ai eval --split dev --model minicpm5-2b`, and `--bare` for the model alone. The 24 `test` questions are for reporting only. When someone has read their answers in order to change something, move them to `dev` and write new ones.
  - To compare with a cloud model: `gp ai key set claude`, then `gp ai eval --provider claude`. This was never run, because the project has no keys.
  - `.github/workflows/local-ai.yml` runs the engine and a real model on macOS, Windows and ARM Linux, and the real keychain on the first two.
  - Phase 12, engine: `crates/smiley-core/src/neon.rs` has the vector kernels for Apple silicon and other ARM processors. To test them on an Intel machine, run the library tests for `aarch64-unknown-linux-gnu` under `qemu-aarch64`.
- **Retrieval over a graph of the library** (Phases 10 and 11) is merged.
- Pull request 3 updates an old branch only. It is not needed, and the owner can close it.

When a scene is added, the counts change in `README.md`, `ROADMAP.md`, `site/index.html`, `site/check.mjs`, `site/film/film.ts`, `site/public/media/film.vtt`, `paper/main.tex` and the table in `paper/appendix.tex`. Take them from `gp check` and `gp coverage`. The paper has to stay at 10 pages.

## Knowledge graph (Phases 10 and 11)

Read [knowledge.md](knowledge.md) first.

- `crates/gp-know` is done: graph, search, `gp know`, two tools in `gp-mcp`, tests, and two steps in CI.
- The workflow `index.yml` compares links read from text with the compiled ones and prints the result as a notice. Copy the numbers into `docs/knowledge.md` when they change.
- On screen: `web/src/Library.tsx` shows what uses a declaration, and its topics, from `topics.json`. `ide/gp_stage/src/sources.rs` has the question field and *Go on from here*.
- To see the IDE without a screen: install `mesa-vulkan-drivers`, `libasound2-dev` and `xvfb`, set `ZED_ALLOW_EMULATED_GPU=1` and `ZED_ALLOW_ROOT=true`, and drive it with `xdotool`.
- There are now twelve agent tools. The README, the website and the paper still say ten. They are to be revised at the end, together with the numbers of the new phases.
- Do not tune search on the `test` half of `eval/questions.json`.

## In progress

- [ ] Phase 12: the looped architecture of Nanbeige4.3 3B, and local models on the graphics processor with the tested processor path as fallback.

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
