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
| `gp-know` | `gp-scene`, `gp-sim`, `gp-lean`, `gp-repos` | run a model, use the network, or hold a link without its source |
| `gp-compute` | nothing in this repository | claim a device that it could not calibrate |
| `gp-ai` | `gp-scene`, `gp-lean`, `gp-sim`, `gp-local` | return a draft that failed its check |
| `smiley-core` | nothing in this repository | open a network connection |
| `gp-local` | `smiley-core` | connect to anything except to download a model that the user asked for, or run a file whose checksum is wrong |
| `gp-wasm` | `gp-scene`, `gp-sim` | |
| `gp-cli` | all of the above | |
| `ide/gp_stage` | `gp-scene`, `gp-sim`, `gp-lean`, `gp-repos`, `gp-ai`, `gp-local`, Zed crates | |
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
- **Budget.** `frame` must take less than 2 ms at the 99th percentile on one core at 2.1 GHz. `open` must take less than 50 ms, or 300 ms for a scene that integrates hundreds of bodies.
- **Law checks.** A check holds a law in words, a residual, a tolerance and optionally the Lean theorem. It passes when `residual <= tolerance`. A scene must have at least one.
- **References.** Every Lean name must exist in an indexed repository. `gp check` fails otherwise, and also when the cited declaration contains `sorry`.
- **Meaning.** A name can stay while its meaning changes. `crates/gp-cli/src/cited.json` holds the text that each scene was written from: the whole source of a definition, and the statement of a theorem. `gp check` must fail when a built-in scene cites a declaration whose text is now different, or cites a theorem as a definition or the other way around. After a person has reread the scene, `gp check --accept` stores the new text. The comparison covers the cited declaration itself, not the ones it is built from.
- **Integrators.** A system that conserves energy must use a closed form, a symplectic method, or a higher-order method whose measured drift stays within the tolerance. Explicit Euler is allowed only as a choice that is labeled as such. (P1)

### Parameters

`id`, `symbol`, `label`, `unit`, `min`, `max`, `step`, `default`, and `options` for a choice, whose value is then an index. All numbers must be finite, `min <= default <= max` and `step > 0`. Identifiers use letters, digits, `-` and `_`, and are unique in a scene.

### Challenges

A challenge asks for a prediction before the run. It has `ask`, the settings `from` and `to`, the `reading` to compare `at` a time, `compare` (`ratio` or `difference`), two to five `options` and a reason `why`.

The author never marks the right option. Each option has a `range`, the simulator runs both settings, and the right option is the one whose range holds the result. The result must fall in exactly one range, or the scene is refused.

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
| `field` | `rect`, `nx`, `v`, `inks`. Whole percents from -100 to 100, row by row from the bottom left. |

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
| `challenge` | An optional question, see [Challenges](#challenges) |

Formulas have `+ - * / ^`, parentheses, the constant `pi`, and `sin cos tan asin acos atan sinh cosh tanh exp ln log10 sqrt abs sign floor step min max atan2 hypot mod`.

Limits: 64 KB per file, 12 state variables, 200 shapes, 8 trails, 2,000 characters per formula, depth 48, 600 seconds. Unknown fields and names must be errors. Opening a file must terminate, and must not read, write or connect to anything.

## 7. Index files

Schema `grandphysics.index/1`:

```json
{ "schema": "grandphysics.index/1", "repo": "physlib", "commit": "538ceb7...",
  "modules": { "Physlib.X": { "hash": "<sha256>", "path": "Physlib/X.lean",
    "decls": [{ "name": "X.a", "kind": "theorem", "signature": "...", "line": 12, "end": 15, "doc": "..." }] } } }
```

- `kind` is one of `def`, `abbrev`, `structure`, `class`, `inductive`, `lemma`, `theorem`, `instance`, `axiom` or `opaque`.
- `line` and `end` are the first and the last line of the declaration, with its proof. `end` is absent in the exporter's index.
- `sorry` and `private` appear only when true.
- A refresh must reuse an entry when its hash is equal, and the result must equal a fresh index. (P8)
- `lean/GPExport.lean` writes the same schema from compiled modules, with elaborated types and a `uses` list, which `gp know check --exact` compares with the links that are read from text. `gp index --against` compares the two.
- In the scan, `sorry` means that the text of the declaration contains it. In the exporter's index it must also be true when a proof rests on another declaration of the project that is not proved.
- `gp check --exact <file>` must fail when a cited name is missing from the exporter's index, or rests on `sorry` there. `.github/workflows/index.yml` runs it on all of PhysLib and keeps the index as an artifact.
- `gp coverage` must place every declaration of every library in one area, named after its folder, and count for each area the declarations and the ones a scene cites. `gp export` writes `library.json` with the areas and `library/<area>.json` with their declarations.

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
| GPU through wgpu: Vulkan, Metal, Direct3D 12 | Done. Tested on an AMD Radeon Pro 555X through Metal, and with a software driver through Vulkan. |
| CUDA, ROCm, native Metal | Open, needs the hardware. See [Later](ROADMAP.md#later). |
| TPU and other accelerators through PJRT | Open, needs access to a TPU |

The kernel serves the library and `gp bench`. No built-in scene uses it yet.

## 10. AI authoring

1. Ask the model for a complete file.
2. Screen it. Lean drafts with `sorry`, new axioms, code execution or syntax extensions are refused.
3. Check it. Scenes go through the parser and the law monitor, Lean files through the kernel, where only `propext`, `Classical.choice` and `Quot.sound` may appear.
4. On failure, send the draft and the message back. Stop after `--rounds` drafts, 4 by default.

Only step 3 may accept. (P7) The screen is not a sandbox: a Lean draft runs in the elaborator with the rights of the user.

The model is the one of the [settings](#16-local-and-cloud-ai), a local one by default. `--provider` and `--model` change it for one command.

## 11. Agents

`gp mcp` is a tool server for any agent that speaks the [Model Context Protocol](https://modelcontextprotocol.io) over standard input and output. It answers the stateless revision 2026-07-28 and the earlier ones from 2024-11-05. The IDE starts the same server by itself.

The model proposes, and the simulator and the kernel decide. No tool returns a number or a statement that the model wrote.

| Tool | What it does | Decided by |
|---|---|---|
| `list_scenes` | Scenes, sliders, readings, cited declarations and open questions | |
| `run_scene` | Readings at a time, and every law with its error and tolerance | Simulator |
| `sweep` | One reading against one slider, at up to 101 settings | Simulator |
| `judge_challenge` | The right option of a question, after the learner has answered | Simulator |
| `find_knowledge` | Passages that answer a question in plain words, each with an id, a source and a reason | Library |
| `related` | The links of a passage, each with the line that shows it | Library |
| `search_declarations`, `read_declaration` | Names, statements and source from the cloned libraries | Library |
| `scene_format` | The rules for scene files, with an example | |
| `check_scene` | Runs a scene at its defaults and at both ends of every slider | Simulator and library |
| `save_scene` | Writes `scenes/<id>.gpscene.json` after the same check | Simulator and library |
| `check_lean` | Checks every theorem of a file | Lean kernel |

Five prompts set a way of working:

| Role | Use | How it can fail, and what stops it |
|---|---|---|
| `tutor` | Learn by predicting, with one question at a time | It could give the answer away. The list of scenes shows questions without answers. |
| `scene-author` | Turn a description or a page of a textbook into a simulation | It could draw wrong physics. A drifting law or an invented citation is refused. |
| `prover` | State a claim with its assumptions and prove it | It could prove something else. The role has to name the gap between the statement and the request. |
| `experimenter` | Look for a pattern with sweeps and try to break it | It could fit noise. Each sweep reports the worst law error. |
| `referee` | Sort a claim into proved, measured, refuted or open | It could trust itself. Each verdict needs a declaration or a run. |

Combined, they cover these uses: a lesson that adapts to a wrong prediction, a homework set whose answers are computed, the review of a manuscript's side claims, a search for a conserved quantity followed by its proof, and a map of which textbook results PhysLib still lacks.

Rules:

- A wrong name, slider, reading or value must be an error that lists the right ones. A silent default would answer another question.
- `save_scene` must never replace a file or write outside `scenes/`. It is the only tool that writes to the project.
- `check_lean` must refuse imports that can run programs (`Lean`, `Lake`, `Init`, `Std`). It is not a sandbox: a draft runs in the elaborator with the rights of the user.
- The server reads the project folder and opens no network connection.

### The assistant

`crates/gp-agent` is the assistant of the IDE's agent panel and of `gp ask`. It is one program for every model of [section 16](#16-local-and-cloud-ai). [docs/agents.md](docs/agents.md) has the design and the measurements.

- **Same abilities.** A question, `/quiz`, `/scene`, `/prove`, `/experiment`, `/referee`, `/tutor`, `/memory` and `/forget` must work with a local and with a cloud model.
- **Small models.** A model on this machine gets five tools, and passages from the library before its question. The beginning of its prompt must never change, or it would be read again each time. For `/scene` and `/prove` the program leads, and the model only drafts.
- **Checks.** Each equation in an answer is computed again, and each Lean name is looked up. When one is wrong, the learner sees what was wrong and a second answer.
- **Grounds.** An answer ends with what it rests on: proved or defined in the library, accepted by the kernel, simulated, calculated, or not checked. The program writes this, never the model.
- **Quizzes.** The simulator decides which option is right, without a model.
- **End.** A model that repeats itself, or reaches the limit of steps, must be stopped.
- **Memory.** Conversations and the learner's page are files that the learner can read and delete. Nothing is written when the setting is off.
- **Away.** When the provider cannot be reached before the first word, a local model answers and says so.
- **Protocol.** `gp agent` speaks the [Agent Client Protocol](https://agentclientprotocol.com), version 1, over standard input and output. The IDE starts the same server by itself.

## 12. IDE

- **Overlay.** `ide/apply.sh` must turn a clean checkout of the pinned commit into the IDE with no manual step. `ide/export.sh` must reproduce the patch from that tree. (P3)
- **Cuts.** Automatic update, feedback, onboarding, journal, debugger and collaboration panels are removed. (P4)
- **Stage.** Lists the scenes, plays, pauses, scrubs and restarts, has a slider for each parameter, and shows charts, readouts, laws and Lean references. A click on a reference must open its source at the right line.
- **Questions.** A scene shows its challenge, and a picked option runs both settings over each other. Any run can be kept for comparison.
- **Assistant.** The agent panel opens with the assistant of section 11 and a local model. It needs no account, no key and no set-up except one download. Links in an answer open the declaration at its line, or the simulation.
- **Agent tools.** Zed's own agent stays available as *Code Agent*, with the tools of section 11 from the first start.
- **AI settings.** One page, `stage::OpenAiSettings`, has every setting of [section 16](#16-local-and-cloud-ai), downloads and removes models, and tests keys. A download goes on when the page is closed. A pasted key must leave the page at once.
- **Scene files.** The Stage must follow unsaved edits. An invalid file must show its error and keep the last good picture.
- **Responsiveness.** Scenes open off the interface thread. While one opens, only the newest request may wait. (P5)
- **Lean.** Highlighting, the Lean server through `lake serve`, and a goals panel that uses `$/lean/plainGoal` and `$/lean/plainTermGoal`.
- **Privacy.** Telemetry, crash reports, automatic updates and sign-in are off by default. Settings live in GrandPhysics's own folders, apart from an installed Zed.

Actions: `stage::Open`, `stage::OpenToTheSide`, `stage::TogglePlay`, `stage::Restart`, `stage::ToggleGoals`, `stage::OpenAiSettings`.

## 13. Web player

- It is a static site. `web/dist` must work from any folder of a web server and without network access.
- `gp.wasm` exports `gp_alloc`, `gp_call`, `gp_free_result` and `gp_map`, which takes the bytes of `map.bin`. A request is JSON with `catalog`, `open`, `frame`, `sample`, `judge`, `close`, `around` or `way`, and the answer is `{"ok": ...}` or `{"error": "..."}`.
- The gallery shows every scene with a live preview and finds it by topic or by theorem.
- The Library page (`#library`) must list every declaration in the index, sorted by area of physics. Each must open with its statement, an explanation and its source with the proof. The explanation is the comment of its author. Without one, the page shows the notes of the section and the file, and says that the declaration has no comment.
- `gp coverage` counts, for each area, the declarations that can be read and those that a scene cites.
- A run can be kept. It then stays on the stage in grey and in the charts as dashed lines while the sliders move.
- A sweep charts any reading against any slider with Nivo, and says whether every law held in every run.
- The library page lists every declaration of every area and finds it by name. `#library`, `#library/<area>` and `#library/<declaration>` open it.
- `#map` must show every thing of the knowledge graph at once, find it by name, show what is around it, and name each link on the way between two things. `#map/<id>` and `#map/<id> to <id>` open it. The names, the picture around a thing and the way must work without WebGL.
- The address carries the scene and the sliders, so a link reproduces what is on screen. Pictures export as PNG and charts as CSV.
- Every chart must have a table view. Every control must work from the keyboard. Motion must start paused when the system asks for reduced motion.
- `gp serve` must bind to the local machine and refuse other host names.

## 14. Verified Rust

`verified/src/lib.rs` uses safe Rust without floating point. `translate.sh` writes `lean/GpVerified.lean`, which must not be edited. Each public function must have a theorem in `lean/Specs.lean` that states that it returns and what it returns.

## 15. Design propositions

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

## 16. Local and cloud AI

Local AI is the default. Cloud AI is an option that needs the user's own key. The reasons and the sources are in [`docs/research/hybrid-ai.md`](docs/research/hybrid-ai.md).

### Local models

- `crates/gp-local/models.json` is the whole list. Each entry has a repository, a fixed revision, a file, its size, its SHA-256 checksum, its license, and scores with their source.
- A model **fits** when its weights, two conversations and 300 MB take at most 70% of the memory. It is marked slow above 50%, or below an estimated 3 tokens per second. The IDE must not offer a model that does not fit.
- The default is the first model of the list that fits well. Memory means the limit of the container where there is one.
- A download must continue where it stopped, and must keep 1 GB of the disk free. A file gets its final name only after its checksum matched. A file with a wrong checksum is deleted.
- Only one program may download a model at a time.
- `HF_ENDPOINT` names a mirror of Hugging Face, and `GP_HOME` another folder for models and settings.

### Engine

- One thread runs the model and serves up to two conversations in the same pass.
- A conversation that goes on must not be read again from the start.
- Reasoning has a limit: none for `quick`, 1,024 tokens for `balanced` and 4,096 for `deep`. At the limit the model is told to answer with what it has.
- The same question after the same conversation must give the same answer.
- A tool call with a small error, such as a number written as text, is repaired from the schema of the tool. Text that is no call stays text.
- Cancelling must take effect within one step and keep what was written.

### Cloud models

`crates/gp-ai/cloud.json` lists the providers with the few models that lead in mathematics and science. The first of each is its default.

| Provider | Format | Default model |
|---|---|---|
| Claude | Messages, through the official library, with its server-side fallback when a request is refused | `claude-opus-5-6` |
| OpenAI | Responses, because its current models use tools only there. Conversations are not stored. | `gpt-6.3-astra` |
| OpenRouter | Chat completions | `google/gemini-4-neon` |
| DeepSeek | Chat completions, with the reasoning sent back | `deepseek-v4-pro` |
| A server on this machine | Chat completions, without a key | the first that it lists |

- What a provider signs or encrypts goes back to it unchanged, and never to another model.
- The address of a local server must be a loopback address. Another one is refused, because the conversation would leave the machine.
- A busy or unreachable provider is asked up to three times. An answer that breaks off is an error, never a short answer.
- Cancelling must not wait for the network.

### Keys

- A key comes from the environment variable of its provider, or else from the system keychain: Keychain on macOS, Credential Manager on Windows, Secret Service on Linux.
- A key must never be written to a file, a log or an error message.
- A new key is saved only after the provider accepted it. The test lists models and is not billed.
- Claude also accepts the sign-in of `ant auth login`.

### Settings

One file, `ai.json`, holds every choice and no secret. A file that cannot be read is kept under another name, and the defaults are used. Numbers outside their range are brought into it.

| Setting | Values | Default |
|---|---|---|
| Where it runs | this machine, or the cloud | this machine |
| Model | see above | the best that is downloaded and fits |
| Thinking | quick, balanced, deep | balanced |
| Steps for one question | 1 to 50 | 8 |
| Cloud tokens per day | any number, 0 for no limit | no limit |
| Answer on this machine when the provider cannot be reached | on, off | on |
| Keep conversations, remember progress | on, off | on |

Every failure has a sentence on what happened and one on what the user can do next.

### Commands

`gp ask`, `gp agent`, and `gp ai models`, `download`, `verify`, `remove`, `status`, `use`, `eval` and `key set|test|remove`.

## 17. Knowledge

`gp-know` builds a graph from the cloned libraries, the scenes and the Physics Subject Headings, and finds passages in it. [docs/knowledge.md](docs/knowledge.md) has the design, the measurements and the limits.

- **Sources.** Every link must be found by rule, and name the file and line, the scene or the address that shows it. `gp know check` must find each one again.
- **Ontology.** Things are `declaration`, `doc`, `scene` or `concept`. Links are `uses`, `draws`, `checks`, `part_of`, `about`, `broader` or `related`. Each link may join only the kinds that `Relation::joins` lists.
- **Ids.** `decl:<name>`, `doc:<module>#<heading>`, `scene:<id>` and `concept:<label>` must stay the same as long as the thing keeps its name, so that an answer can cite them.
- **Interface.** `Knowledge::search` takes a question, the open scene, a count and a number of characters. The characters of all passages together must never exceed that number.
- **Reasons.** Each passage must say in one line why it was found.
- **Next steps.** `Knowledge::next` must follow links only, and name the link that leads to each thing.
- **Open proofs.** A passage about a declaration whose proof contains `sorry` must say so first.
- **Local.** Search must work without a model, a network or a graphics card, and answer in less than 20 ms at the 32,684 declarations of the pinned libraries.
- **Quality.** On `crates/gp-know/eval/questions.json` a right source must be among the first five for at least 65 % of the questions. CI runs this. Questions may be added. A question may not be removed or reworded because it fails.

## 18. Roadmap

[ROADMAP.md](ROADMAP.md) lists the phases, their state and the test that ends each one.
