# GrandPhysics specification

Version 0.1. This file says what the software must do. The reasons are in the [paper](paper/main.pdf), and the proofs are in [`lean/`](lean/GrandPhysics). "Must" marks a requirement. Requirement numbers R1 to R10 come from [`docs/PROMPT.md`](docs/PROMPT.md).

## 1. Scope

GrandPhysics shows Lean definitions of physics as adjustable animations, beside their source, in an IDE and in a browser.

It is not a proof automation tool, a general physics engine or a video maker. Results are 64-bit floating point and are for learning, not for engineering decisions.

## 2. Pinned versions

| Component | Version | Where it is pinned |
|---|---|---|
| Zed | 1.36.0, commit `a83ce67129ca2ba66addf5f5707cd2aa775f9f5b` | `ide/zed.commit` |
| Rust | 1.100.0 | `rust-toolchain.toml` |
| PhysLib | commit `538ceb73d8cf65c5057f1028c3303b3f25de66a3` | `grandphysics.repos.json` |
| Lean for PhysLib and `lean/` | 4.37.1 | `lean/lean-toolchain` |
| Aeneas and Charon | `nightly-2027.01.01-f06cd91` | `verified/translate.sh` |
| Lean for `verified/` | 4.38.0-rc2 | `verified/lean/lean-toolchain` |
| Web | React 19.3, Nivo 0.99, Three.js 0.188, Vite 8 | `web/package-lock.json` |
| Desktop player | Tauri 2 | `desktop/Cargo.lock` |

## 3. Components and dependencies

An entry may use only what its row lists.

| Component | Uses | Must not |
|---|---|---|
| `gp-scene` | nothing in this repository | do I/O |
| `gp-sim` | `gp-scene` | do I/O, read a clock, use unseeded randomness |
| `gp-lean` | nothing in this repository | need a Lean toolchain |
| `gp-repos` | nothing in this repository | change a checkout that has local edits |
| `gp-compute` | nothing in this repository | claim a device that it could not calibrate |
| `gp-ai` | `gp-scene`, `gp-lean`, `gp-sim` | return a draft that failed its check |
| `gp-wasm` | `gp-scene`, `gp-sim` | |
| `gp-cli` | all of the above | |
| `ide/gp_stage` | `gp-scene`, `gp-sim`, `gp-lean`, `gp-repos`, Zed crates | |
| `web` | `gp.wasm`, the data files of `gp export` | |

## 4. Scene contract

```rust
pub trait Scene: Send {
    fn frame(&self, t: f64) -> Frame;
    fn charts(&self) -> Vec<Chart>;
    fn checks(&self) -> Vec<LawCheck>;
}
```

- **Cleaning.** Opening a scene must replace missing and non-finite parameters by their defaults and clamp the others to their range. (P2, `clamp_legal`)
- **Purity.** Equal parameters and equal `t` must give equal frames.
- **Budget.** `frame` must take less than 2 ms at the 99th percentile on one core at 2.1 GHz. `open` must take less than 50 ms.
- **Law checks.** A check holds a law in words, a residual, a tolerance and optionally the Lean theorem. It passes when `residual <= tolerance`. A scene must have at least one.
- **References.** Every Lean name must exist in an indexed repository. `gp check` fails otherwise, and also when the cited declaration contains `sorry`.
- **Integrators.** A system that conserves energy must use a closed form, a symplectic method, or a higher-order method whose measured drift stays within the tolerance. Explicit Euler is allowed only as a choice that is labeled as such. (P1)

### Parameters

`id`, `symbol`, `label`, `unit`, `min`, `max`, `step`, `default`, and `options` for a choice, whose value is then an index. All numbers must be finite, `min <= default <= max` and `step > 0`. Identifiers use letters, digits, `-` and `_`, and are unique in a scene.

## 5. Frame format

```json
{ "t": 1.5,
  "panels": [{ "title": "Phase space", "view": [-2, -2, 2, 2], "equal": true,
               "axes": ["position (m)", "velocity (m/s)"],
               "prims": [{ "k": "disc", "c": [0.5, 1.2], "r": 7, "ink": "primary" }] }],
  "readouts": [{ "label": "Total energy", "value": 2.0, "unit": "J" }] }
```

| Mark `k` | Fields |
|---|---|
| `line` | `pts`, `ink`, `w`, `dash` |
| `area` | `pts`, `ink`, `alpha` |
| `disc` | `c`, `r`, `ink` |
| `dots` | `pts`, `r`, `ink` |
| `arrow` | `from`, `to`, `ink`, `w` |
| `label` | `at`, `text`, `ink` |

Positions are in world units with `y` upward. Widths and radii are in logical pixels. Inks are `primary`, `secondary`, `tertiary`, `warm`, `muted`, `faint` and `text`. Encoding must be lossless and injective. (P2)

## 6. Scene files

Files end in `.gpscene.json` and have the schema `grandphysics.scene/1`. The [example](examples/spring-pendulum.gpscene.json) uses every part.

| Field | Meaning |
|---|---|
| `id`, `title`, `domain`, `idea`, `explore`, `equation`, `duration`, `params`, `lean` | As for built-in scenes. `equation` is TeX. |
| `state` | Variables with `init` and `rate`. They are integrated by fourth-order Runge-Kutta. |
| `define` | Named formulas. A formula may use earlier names. |
| `view`, `shapes` | The window, and the shapes `line`, `arrow`, `spring`, `disc`, `circle`, `label`, `curve` and `trail` |
| `readouts` | Formulas shown as numbers |
| `conserved` | Formulas that must stay constant, each with a tolerance |

Formulas have `+ - * / ^`, parentheses, the constant `pi`, and `sin cos tan asin acos atan sinh cosh tanh exp ln sqrt abs sign floor step min max atan2 hypot mod`.

Limits: 64 KB per file, 12 state variables, 200 shapes, 8 trails, 2,000 characters per formula, depth 48, 600 seconds. Unknown fields and names must be errors. Opening a file must terminate, and must not read, write or connect to anything.

## 7. Index files

Schema `grandphysics.index/1`:

```json
{ "schema": "grandphysics.index/1", "repo": "physlib", "commit": "538ceb7...",
  "modules": { "Physlib.X": { "hash": "<sha256>", "path": "Physlib/X.lean",
    "decls": [{ "name": "X.a", "kind": "theorem", "signature": "...", "line": 12, "doc": "..." }] } } }
```

- `kind` is one of `def`, `abbrev`, `structure`, `class`, `inductive`, `lemma`, `theorem`, `instance`, `axiom` or `opaque`.
- `sorry` and `private` appear only when true.
- A refresh must reuse an entry when its hash is equal, and the result must equal a fresh index. (P8)
- `lean/GPExport.lean` writes the same schema from compiled modules, with elaborated types and a `uses` list. `gp index --against` compares the two.

## 8. Repositories

`grandphysics.repos.json` lists `name`, `url`, `branch` and `commit`. A checkout is looked up in `repos/<name>`, then beside the project folder.

- Addresses must use HTTPS. Names must be plain identifiers.
- An update must be a fast-forward. It must stop if the checkout has local changes.
- A first clone must start at the recorded commit. An update moves the clone and the record.
- After an update, `gp` must count added, removed and restated declarations, and name each scene that cites a removed or restated one.

## 9. Compute

```rust
pub trait Backend: Send + Sync {
    fn name(&self) -> String;
    fn kind(&self) -> DeviceKind;
    fn accelerations(&self, pos: &[[f32; 4]], law: &Gravity) -> Result<Vec<[f32; 4]>>;
}
```

The planner times each backend at 128 and 1,536 bodies, fits setup time and time per pair, and chooses the lowest prediction. (P6) All backends must agree with the single-core result within 2e-4.

| Device | State |
|---|---|
| CPU, one core and many | Done |
| GPU through wgpu: Vulkan, Metal, Direct3D 12 | Done. Tested with a software driver only. |
| CUDA, ROCm, native Metal | Milestone M6 |
| TPU and other accelerators through PJRT | Milestone M9 |

The kernel serves the library and `gp bench`. No built-in scene uses it yet.

## 10. AI authoring

1. Ask the model for a complete file.
2. Screen it. Lean drafts with `sorry`, new axioms, code execution or syntax extensions are refused.
3. Check it. Scenes go through the parser and the law monitor, Lean files through the kernel, where only `propext`, `Classical.choice` and `Quot.sound` may appear.
4. On failure, send the draft and the message back. Stop after `--rounds` drafts, 4 by default.

Only step 3 may accept. (P7) The screen is not a sandbox: a Lean draft runs in the elaborator with the rights of the user.

| Provider | Credential | Default model |
|---|---|---|
| Claude | `ant auth login` or `ANTHROPIC_API_KEY` | `claude-opus-5-6`, with server-side fallback when a request is refused |
| OpenAI | `OPENAI_API_KEY` | none, `--model` is required |
| OpenRouter | `OPENROUTER_API_KEY` | none, `--model` is required |

## 11. IDE

- **Overlay.** `ide/apply.sh` must turn a clean checkout of the pinned commit into the IDE with no manual step. `ide/export.sh` must reproduce the patch from that tree. (P3)
- **Cuts.** Automatic update, feedback, onboarding, journal, debugger and collaboration panels are removed. (P4)
- **Stage.** Lists the scenes, plays, pauses, scrubs and restarts, has a slider for each parameter, and shows charts, readouts, laws and Lean references. A click on a reference must open its source at the right line.
- **Scene files.** The Stage must follow unsaved edits. An invalid file must show its error and keep the last good picture.
- **Responsiveness.** Scenes open off the interface thread. While one opens, only the newest request may wait. (P5)
- **Lean.** Highlighting, the Lean server through `lake serve`, and a goals panel that uses `$/lean/plainGoal` and `$/lean/plainTermGoal`.
- **Privacy.** Telemetry, crash reports, automatic updates and sign-in are off by default. Settings live in GrandPhysics's own folders, apart from an installed Zed.

Actions: `stage::Open`, `stage::OpenToTheSide`, `stage::TogglePlay`, `stage::Restart`, `stage::ToggleGoals`.

## 12. Web player

- It is a static site. `web/dist` must work from any folder of a web server and without network access.
- `gp.wasm` exports `gp_alloc`, `gp_call` and `gp_free_result`. A request is JSON with `catalog`, `open`, `frame` or `close`, and the answer is `{"ok": ...}` or `{"error": "..."}`.
- Every chart must have a table view. Every control must work from the keyboard. Motion must start paused when the system asks for reduced motion.
- `gp serve` must bind to the local machine and refuse other host names.

## 13. Verified Rust

`verified/src/lib.rs` uses safe Rust without floating point. `translate.sh` writes `lean/GpVerified.lean`, which must not be edited. Each public function must have a theorem in `lean/Specs.lean` that states that it returns and what it returns.

## 14. Design propositions

| | Statement | Lean |
|---|---|---|
| P1 | Explicit Euler multiplies energy by `(1 + h²)^n`. Symplectic Euler conserves a shadow energy. | `Integrators` |
| P2 | Frames survive encoding. Clamped parameters are legal. | `SceneIR` |
| P3 | Edits without a common file commute. | `Overlay` |
| P4 | The crates reachable from the application are the least set that builds. | `Trimming` |
| P5 | A one-place mailbox holds the newest request. | `Mailbox` |
| P6 | One crossover between two devices. An error of ε in costs loses at most 2ε. | `Planner` |
| P7 | A sound check makes every accepted draft sound. | `Gate` |
| P8 | Refreshing by hash equals indexing again. | `Index` |

## 15. Roadmap

| | Milestone | Accepted when | Target |
|---|---|---|---|
| M1 | macOS build, signed | A clean Mac opens the app and plays all twelve scenes | Q1 2027 |
| M2 | Elaborated index of PhysLib | Scanner and exporter agree on at least 99.5% of names | Q1 2027 |
| M3 | Fields and electromagnetism | Gauss's law is checked on a moving charge | Q1 to Q2 2027 |
| M4 | Deeper trim of Zed | 191 workspace crates, editor tests pass | Q2 2027 |
| M5 | Scenes checked against Lean types | A changed type fails the scene at build time | Q2 to Q3 2027 |
| M6 | CUDA, Metal and ROCm kernels | The planner is within 10% of the best device | Q2 to Q3 2027 |
| M7 | Relativity and statistical ensembles | Averages match closed forms within three standard errors | Q3 to Q4 2027 |
| M8 | Windows and Linux packages | Two machines produce the same hash | Q3 to Q4 2027 |
| M9 | TPU through PJRT | Forces agree with the CPU to 1e-4 relative error | Q3 to Q4 2027 |
| M10 | Study with learners | Protocol registered in advance, data published | Q2 to Q4 2027 |

Targets are proposals and have not been matched to staffing.
