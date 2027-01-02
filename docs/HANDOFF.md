# Handoff

For whoever continues the work, with nothing but this repository. Read `CLAUDE.md` first for the map, commands and rules, then `ROADMAP.md`. Update this note with every push that changes the state.

## State

- `main` is the default branch. A pull request is merged when its checks are green, as the owner asked on 1 and 2 January 2027.
- **Packages of the IDE**: `.github/workflows/ide.yml` builds, starts and tests all four. It takes one to two hours, longer when GitHub has few Macs free, and runs for a pull request only when the packaging changes. The package for Linux is built on Ubuntu 22.04 for an old glibc and started on 24.04, because the software graphics driver of 22.04 leaves the window black. Each `start` job prints a small picture of the window as base64 after the word `PICTURE`.
- **Local models**: `crates/smiley-core` (the engine from Nafs-Aql) and `crates/gp-local`. To try them: `gp ai download`, then `gp ask "How long does a ball fall from 20 m?"`. To check a new model, add it to `crates/gp-local/models.json` with its revision and checksum, then run `GP_TEST_MODEL=<file> cargo test --release -p gp-local --test model`.
- **Cloud models**: `crates/gp-ai`. `chat.rs` is the interface, and `wire_tests.rs` tests every provider against a mock server. No provider has been tested with a real key: run `gp ai key set claude`, then `gp ask --provider claude "..."`.
- **The assistant**: `crates/gp-agent`, explained in [agents.md](agents.md). The IDE starts itself with `--gp-agent` as the Physics Assistant of the agent panel, and Zed's own agent is called Code Agent. To measure it: `gp ai eval --split dev --model minicpm5-2b`, and `--bare` for the model alone. `--prepared` shows what the program works out before a model reads the question, and needs no model. The `test` questions are for reporting only.
- **The knowledge graph and the map**: [knowledge.md](knowledge.md). `cargo run --release -p gp-know --example graph` repeats the measurements. `index.yml` compares links read from text with compiled Lean and prints the result as a notice. Do not tune search on the `test` half of `eval/questions.json`.
- To see the IDE without a screen: install `mesa-vulkan-drivers`, `libasound2-dev` and `xvfb`, set `ZED_ALLOW_EMULATED_GPU=1` and `ZED_ALLOW_ROOT=true`, and drive it with `xdotool`.
- When two branches change `ide/grandphysics.patch`, do not edit its conflict markers. Apply one patch to a clean `zed/`, make the other changes again, run `cargo metadata` there to update the lock file, and then `./ide/export.sh`.
- **The film**: `site/film/record.sh` records the IDE, `render.mjs` draws the shots and the captions, and `join.sh` joins them with the sound. The README shows it as `docs/images/film.webp`, because GitHub removes `<video>` elements. Each file says how to run it.

When a scene is added, the counts change in `README.md`, `ROADMAP.md`, `site/index.html`, `site/check.mjs`, `site/film/film.ts`, `site/public/media/film.vtt`, `paper/main.tex` and the table in `paper/appendix.tex`. Take them from `gp check` and `gp coverage`. The paper has to stay at 10 pages.

## Open

- Nanbeige4.3 3B runs in the engine and wrote the same 26 tokens as llama.cpp on one prompt. Still to do: `GP_TEST_MODEL=<file> cargo test --release -p gp-local --test model`, `gp ai eval --model nanbeige43-3b`, its speed, and the ARM test of the Q5_K kernel.
- The graphics processor for local models (`crates/gp-local/src/gpu.rs`) has run on one AMD card through Metal and on a software driver. Other makers are untested, and the IDE does not use it: give `gp_stage` the feature `gpu` of `gp-local`, and build all packages again. To measure: `cargo run --release -p gp-local --features gpu --example gpu -- <model.gguf> 512`.
- The kernels for AVX-512 VNNI give the same bits, but no speed has been measured on a quiet machine: `cargo run --release -p smiley-core --example prefill_bench -- <model.gguf> 4 512 2 64,128`, with and without `SMILEY_CORE_NO_AVX512=1`.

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
