# Working on GrandPhysics

GrandPhysics is an IDE for relearning physics: Zed with a *Stage* that animates Lean definitions. `SPECS.md` is the contract. `paper/main.pdf` has the reasoning. `docs/PROMPT.md` has the requirements.

## Map

| Path | What it is |
|---|---|
| `crates/gp-scene` | Types shared by everything: parameters, frames, charts, law checks. No I/O. |
| `crates/gp-sim` | Solvers, the built-in scenes (`src/scenes/`), the scene language (`src/dsl.rs`) |
| `crates/gp-lean` | Index of Lean source text |
| `crates/gp-repos` | Clone and update Lean repositories |
| `crates/gp-know` | The knowledge graph and the search over it. `docs/knowledge.md` explains it, `eval/questions.json` tests it. |
| `crates/gp-graph` | Groups, weights, layout, ways and exports of any graph, from Nafs-Aql. `gp-know/src/map.rs` applies it to the library, and `web/src/Map.tsx` draws it. |
| `crates/gp-compute` | `Backend` trait, CPU and GPU kernels, planner |
| `crates/smiley-core` | The engine that runs local models, copied from Nafs-Aql. Mark each change with `// grandphysics:`. |
| `crates/gp-local` | Local models: the list (`models.json`), the machine, downloads, prompts, and the engine's thread |
| `crates/gp-ai` | One interface to local and cloud models, settings (`ai.json`), keys in the keychain, the list of cloud models (`cloud.json`), screen, kernel gate, repair loop |
| `crates/gp-agent` | The assistant: one harness for local and cloud models, answer checks, memory, the Agent Client Protocol server. `docs/agents.md` explains it, `eval/questions.json` measures it (`gp ai eval`). |
| `crates/gp-mcp` | The tool server for agents (`gp mcp`), its five roles, and the store of Lean files and scenes |
| `crates/gp-wasm` | The simulator for the browser |
| `crates/gp-cli` | The `gp` command, and the data of the Library page (`src/library.rs`) |
| `ide/gp_stage` | The only crate that knows Zed. Stage, Lean goals, Lean language, AI settings. |
| `ide/grandphysics.patch`, `ide/overlay` | Our changes to Zed and the brand files that replace Zed's |
| `ide/bundle-*.sh` | Pack the IDE for macOS, Linux and Windows. `.github/workflows/ide.yml` builds, starts and tests all of them. |
| `web`, `desktop` | React player and its Tauri window |
| `site` | The website: landing page, film (`site/film`), and `docs.mjs`, which renders `docs/guide`, `SPECS.md` and `ROADMAP.md`. `npm run site` in `web` builds it, and `site/check.mjs` tests the published copy. |
| `lean` | Design propositions P1 to P8, and the exporter `GPExport.lean`. `.github/workflows/index.yml` runs it on all of PhysLib. |
| `verified` | Rust translated to Lean by Charon and Aeneas, with proofs in `lean/Specs.lean` |
| `zed` | Patched Zed checkout. Ignored by git. Never commit it. |

## Commands

```sh
cargo test                                  # core crates
cargo clippy --all-targets -- -D warnings
cargo fmt
cargo run --release -p gp-cli -- check      # laws hold, cited Lean names exist
cargo run --release -p gp-cli -- know check # every link of the knowledge graph has its source
cargo run --release -p gp-know --example eval -- all --floor=0.65
(cd lean && lake build && lake env lean Audit.lean)
(cd web && npm run core && npm run data && npm run build && npm test)
(cd verified && cargo test && ./translate.sh)
scripts/sweep.sh                            # all of the above, with one summary
./ide/apply.sh                              # once, creates zed/
(cd zed && cargo build -p zed)              # always pass -p zed, or features change and everything rebuilds
(cd zed && cargo test -p gp_stage)
./ide/export.sh                             # after any edit inside zed/, writes the patch
```

The agreement test covers the GPU only when a Vulkan, Metal or Direct3D 12 driver is present. Set `GP_TEST_MODEL` to a model file to run a real language model (`cargo test --release -p gp-local --test model`). Set `GP_LEAN` to the path of a `lean` binary to include the kernel gate test.

## Rules

1. **Cite real theorems.** Every `LeanRef` names a declaration that exists at the pinned PhysLib commit. Run `gp check --accept` after you add one and have read it. It stores the text that the scene was written from, and `gp check` fails when PhysLib changes that text.
2. **Say what is proved.** Use `checks` only for a theorem and `defines` only for a definition. If PhysLib leaves a statement open, the law says so in its text, as in the simple pendulum.
3. **Never widen a tolerance to make a check pass.** Find the numerical reason first.
4. **Scenes are pure.** `frame(t)` depends on parameters and `t` only. Do the heavy work in `open`.
5. **No `sorry`, no new axioms** in `lean/` or `verified/`. `Audit.lean` may show only `propext`, `Classical.choice` and `Quot.sound`.
6. **Keep the patch small.** New behavior goes in `ide/gp_stage`. Edit a Zed file only to register something or to cut something.
7. **Colors are roles.** Use `Ink`, never a color value, in scenes. Check a new color for contrast and color-vision safety in light and dark before you add it to a theme.
8. **No keys in files.** Model credentials come from the system keychain or the environment.
9. **Model output goes through the gate.** Do not add a path that saves an unchecked draft.
10. **Keep the question set honest.** Tune search on the `dev` half only. Never drop or reword a question because it fails.
11. **Report honestly.** Do not write a benchmark number, a platform or a feature into the README that you did not run.

## Add a built-in scene

1. Find the definition: `cargo run -p gp-cli -- search <words>`.
2. Copy `crates/gp-sim/src/scenes/wave.rs`, the shortest one. Fill in the idea in one sentence, two or three things to try, the parameters with units, and the Lean references.
3. Return at least one `LawCheck` whose tolerance you can explain from the method's order and step.
4. Register it in `crates/gp-sim/src/lib.rs`. The tests then run it over its whole parameter range.
5. Run `cargo test -p gp-sim`, `gp check`, and look at it in the player in light and dark themes.

For an experiment, write a `.gpscene.json` file instead. `examples/` has one.

## Upgrade Zed

1. Put the new commit in `ide/zed.commit`. Move `zed/` away and run `./ide/apply.sh`.
2. Files that fail to apply are exactly those that both sides changed (proposition P3). Fix them by hand.
3. Match `rust-toolchain.toml` to Zed's. Build, run `cargo test -p gp_stage`, open a scene, then run `./ide/export.sh`.

## Upgrade PhysLib

`gp repo update physlib` moves the clone, names each scene whose cited theorem was restated or removed, and updates the commit in `grandphysics.repos.json`. Run `gp check`, which shows the old and the new text of every cited declaration that changed. Reread those scenes, correct them, and then run `gp check --accept`.

## Known traps

- `lake serve` must start in a Lean project's root. Open the Lean project as its own folder in the IDE.
- The name in `release_channel` has to match the binary name `grandphysics`. Change both together.
- Aeneas and PhysLib use different Lean versions. Keep `lean/` and `verified/lean/` as separate projects.
- Aeneas has no build for Intel Macs. Use the `verified` CI job there.
- `npm run data` needs PhysLib cloned, or the player shows scenes without Lean source.
- Opening a file of a Lean project whose dependencies are not built starts that build, which takes hours for Mathlib. Run `lake exe cache get` in the project first.
