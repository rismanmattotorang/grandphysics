# Handoff

For whoever continues the work, with nothing but this repository. Read `CLAUDE.md` first for the map, commands and rules, then `ROADMAP.md`. Update this note with every push that changes the state.

## Joining the two assistants: half done (2 January, 01:45 UTC)

The last complete commit of this branch is `9aabeb8`. The commit after it is work in progress. It was not compiled or tested.

Plan: keep this branch's shell (loop, panel, ACP, memory, quizzes, `gp ai eval`) and add the worked results of `claude/project-thread-2yqjz8`.

In the unfinished commit:

- `quantities.rs` and `formulas.json` are ported to `gp_sim::calc`. `gate.rs` is cut down to numbers. `notes.rs` is new and returns results with their `Fact`s. None of them is registered in `lib.rs` yet.
- `calc.rs` knows the names that the formulas use (`kB`, `ke`, `sigma`).
- `eval/questions.json` holds both sets: 105 `dev` and 35 `test`. All 70 questions of this branch are now `dev`, because their transcripts were read. The 35 `test` questions come from the other branch and were never run. Do not read them while you tune.

Still to do:

1. Register the modules. Give `eval::Question` the fields `right`, `wrong` and `run.percent`, and grade by word where there is no `choice`.
2. In `Agent::converse`, for a small model: when `notes::named` finds something, let the model pick a number from the list. When `notes::results` finds something, send only the notes and the question, without tools and with quick thinking. Hold the text until `gate` has seen it, try twice more, and then show the note itself.
3. Limit `Wants::Name` to questions that ask which declaration it is. "Explain this theorem" has to reach the model.
4. Run the formulas on the 70 older questions without a model first. The formulas were not written for them, so this shows wrong matches quickly.
5. Measure idea questions with and without tools, on `dev` only. Then freeze, and run `test` once.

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

### Graph features and the map

Done: `crates/gp-graph`, `crates/gp-know/src/map.rs`, `gp know way|open|export`, `map.bin` and `map.json` from `gp export`, and the page `#map` in `web/src/Map.tsx` with its browser test. [knowledge.md](knowledge.md#the-map) has the measurements. `cargo run --release -p gp-know --example graph` repeats them.

## In progress

Written on 2 January 2027, when the work moved to another account. **All unfinished work of the first account is on `claude/project-thread-h8pvju`.** It has no pull request. Pull request 11 is merged and brought only the NEON kernels to `main`.

**Two versions of `crates/gp-agent` exist.** Pull request 12 (`claude/project-thread-2yqjz8`) started the assistant again, because this branch was pushed too late. Choose before you build further, and do not merge the two blindly: both add `crates/gp-agent` and a `calculate` tool.

- This branch has the whole path: the harness, answer checks, memory, quizzes, the Agent Client Protocol server, the panel in the IDE (`ide/gp_stage`, `ide/grandphysics.patch`), `gp agent`, `gp ai eval`, the documents and measurements.
- Pull request 12 finds quantities in the question and fits them into a list of formulas before the model runs. The 1B model fails at exactly this step here, so that part may be worth moving over.

| Work | State |
|---|---|
| NEON kernels for ARM (Phase 12) | Done and on `main`. All jobs passed at GitHub, with Apple silicon, Intel Mac, ARM Linux and Windows. |
| Nanbeige4.3 3B (Phase 12) | The engine runs it: looped layers, SentencePiece vocabulary, the Q5_K format with AVX2 and NEON kernels. On one prompt it wrote the same 26 tokens as llama.cpp, up to a tie. The model is in `models.json`. **Not done:** `GP_TEST_MODEL=<file> cargo test --release -p gp-local --test model`, a run of `gp ai eval --model nanbeige43-3b`, its speed, and the ARM test of the Q5_K kernel. |
| The assistant (Phase 9) | Built, and seen working in the IDE. The core tests, clippy and the tests of `gp_stage` passed before the last edit to `gp-agent/src/agent.rs` (the prompt for models without tools). |
| Measurements (Phase 9) | In [agents.md](agents.md#measurements). Done: the 2B model with and without the harness, the 1B model without. |
| **The 1B model** | Open. With tools it answers worse than alone. Without tools but with notes it had 4 of the first 10 `dev` number questions right, and the run was stopped there. The same questions were not yet run with `--bare`. |
| GPU for local models (Phase 12) | Not started. Anything not run on real hardware has to be marked as untested. |

Next steps, in this order:

1. Choose between the two versions of the assistant, see above. Then decide about the 1B model. Run `gp ai eval --split dev --model minicpm5-1b` with `--no-tools` and with `--bare`. If tools are to go, set `"tools": false` for it in `models.json`. Then `default_for` in `catalog.rs` has to drop its filter on `tools`, or small machines get no default. The prompt `NO_TOOLS` in `agent.rs` is ready for this.
2. Do the open checks of Nanbeige. Its description says that it is more than three times slower than the 2B model. This is computed from its size, so measure it.
3. Run `scripts/sweep.sh`, `gp check`, `gp know check`, and the site build, because the guide changed.
4. Open a pull request for this branch, wait for its checks, and merge it. Add the speeds of the Apple silicon and ARM Linux jobs to `docs/research/hybrid-ai.md`. ARM Linux read 122 and wrote 37 tokens a second with the 1B model.
5. GPU kernels, then a last sweep.

The transcripts of the 24 `test` questions have been read. Do not tune on them. If a change is made because of one, move the questions to `dev` and write new ones.

Pull request 9 (`claude/project-thread-0qnphv`, the IDE for Linux and Windows) belongs to another thread.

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
