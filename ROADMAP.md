# Roadmap

Each phase rests on the one before it. A phase is **green** when every item in its acceptance test passes on a clean checkout. `scripts/sweep.sh` runs the tests.

| Phase | Goal | Status |
|---|---|---|
| [0. Foundation](#phase-0-foundation) | One simulator, proved design, a build that anyone can repeat | Done |
| [1. Visualization](#phase-1-visualization) | Fields, three dimensions and new physics | Done |
| [2. Experience](#phase-2-experience) | A learner predicts, tests and understands without a manual | Done |
| [3. Agents](#phase-3-agents) | AI that works with checked tools | Done |
| [4. Platforms](#phase-4-platforms) | The IDE on macOS, Linux and Windows, built and tested on hosted machines | Done |
| [5. Launch](#phase-5-launch) | Website, film, README and paper | Done |
| [6. Coverage](#phase-6-coverage) | All of PhysLib can be read, and every area of physics in it has a scene | Done |
| [7. Local AI](#phase-7-local-ai) | Strong small models run on the learner's own machine | Done |
| [8. Cloud AI and settings](#phase-8-cloud-ai-and-settings) | Cloud providers as an option, keys in the keychain, one page of settings | Done |
| [9. Agents](#phase-9-agents) | An assistant that works the same with a local and a cloud model | Next |
| [10. Knowledge graph](#phase-10-knowledge-graph) | The assistant finds what is proved, with a source for every link | Done |
| [11. Knowledge on screen](#phase-11-knowledge-on-screen) | A learner sees sources for a question, and what to open next | Done |
| [12. Faster engine](#phase-12-faster-engine) | Apple silicon, new model architectures, GPU | Open |
| [Later](#later) | What needs people, hardware or time we do not have yet | Open |

## Phase 0. Foundation

Everything else reads from here: the scene contract, the law checks, the index, the proofs and the patch to Zed.

- [x] Scene contract, simulator, the first twelve scenes, law checks
- [x] Index of Lean sources, repository manager
- [x] Index of all of PhysLib from compiled modules, with every cited theorem looked up in it
- [x] Propositions P1 to P8 in Lean
- [x] Stage, goals panel and Lean language in the IDE
- [x] Web player and Tauri window
- [x] Specifications of the translated Rust, accepted by the kernel
- [x] Sweep script and continuous integration
- [x] `main` on GitHub and the local folder at the same commit

**Acceptance.** `scripts/sweep.sh` passes. CI is green on `main`.

## Phase 1. Visualization

- [x] A field mark, so that scenes can draw scalar fields, with its encoding proved in P2
- [x] Electrostatics: field and potential of point charges, with Gauss's law measured
- [x] Spacetime diagram: Lorentz boosts, with the interval measured
- [x] Two-state system: occupation, energy and entropy against the PhysLib theorems
- [x] Ising model: magnetization through the phase transition
- [x] Higgs potential: rolling to the minimum
- [x] Rigid body: the tennis racket effect
- [x] Galaxy: many bodies, on the compute backends

**Acceptance.** Every new scene cites PhysLib declarations that exist, and its laws hold at both ends of every slider.

## Phase 2. Experience

- [x] Challenges: predict first, then let the simulator answer. Every answer is tested against the simulator.
- [x] Ghost: keep the last run on screen while you change a slider
- [x] Sweep: chart any reading against any slider, in Nivo
- [x] Gallery with live previews, search, and keyboard control of everything
- [x] Links that carry the slider positions, and export of data and pictures
- [x] Playback speed, and a layout that works on a phone

**Acceptance.** Lighthouse accessibility and best-practice scores of 100. No horizontal scroll at 390 pixels. Every control works from the keyboard.

## Phase 3. Agents

- [x] `gp mcp`: a tool server for any agent, with search, run, sweep, scene check and proof check
- [x] The IDE's own agent panel has these tools from the first start
- [x] Five roles as prompts: tutor, scene author, prover, experimenter, referee
- [x] Use cases and limits in `SPECS.md`

**Acceptance.** A protocol test drives every tool. A wrong scene and a false proof are refused.

## Phase 4. Platforms

- [x] IDE build for macOS, on Intel and Apple silicon, in CI
- [x] The IDE starts on macOS, and the Stage plays a scene there
- [x] The IDE's tests pass on macOS, on Intel and Apple silicon
- [x] IDE for Linux, packed, started and tested
- [x] IDE for Windows, packed, started and tested
- [x] The tools for Zed's debugger are cut, since its panel was already gone. More cuts would make the patch larger and each upgrade of Zed harder, so none are planned.

**Acceptance.** One CI run leaves an application for each system, and the Stage plays a scene in each.

## Phase 5. Launch

- [x] Final sweep across all phases
- [x] New screenshots and an introduction film
- [x] Website on GitHub Pages with the live player
- [x] README and paper revised to the released version

**Acceptance.** Every number and picture in the public texts comes from the released commit.

## Phase 6. Coverage

- [x] Every declaration of Physlib, PhyslibAlpha and QuantumInfo in the index, 32,684 at the pinned commit
- [x] A Library page that opens the statement, the explanation and the source of each one
- [x] 26 new scenes, so that 22 of 23 areas have at least one. The last area holds tools for Lean.
- [x] Seven scenes for quantum information and two for units
- [x] `gp coverage`, which counts all of this
- [x] `gp check` compares every cited definition and statement with the text that its scene was written from

**Acceptance.** A browser test compares the page with the index, declaration by declaration. Every cited theorem is in the compiled library and rests on no `sorry`.

Scenes cite 189 declarations. Most of the others are algebra or steps of a proof, and a picture of them would show nothing.

## Phase 7. Local AI

The research is in [`docs/research/hybrid-ai.md`](docs/research/hybrid-ai.md).

- [x] The Smiley Core engine from Nafs-Aql, with tokens equal to those of the reference tokenizer
- [x] Memory, processor and memory speed measured, and a default model that fits them
- [x] Downloads that show progress, continue after a break, and are checked before use. Models can be verified and removed.
- [x] Conversations with reasoning, tool calls, cancelling, and two at a time
- [x] `gp ask` and `gp ai models`, `download`, `verify` and `remove`

**Acceptance.** A real model is downloaded, stopped, continued and verified. Then it answers, calls a tool, stops at its reasoning limit and can be cancelled: `GP_TEST_MODEL=<file> cargo test --release -p gp-local --test model`.

## Phase 8. Cloud AI and settings

- [x] Claude, OpenAI, OpenRouter and DeepSeek with streaming and tools
- [x] A local server (Ollama, LM Studio, llama.cpp) as the path to a GPU
- [x] Keys in the system keychain, with a test for each
- [x] Settings in the IDE: local or cloud, model, limits, privacy, and what to do when something fails

**Acceptance.** Every provider passes the same tests against a mock server, because the project has no keys to test with. No key is ever in a file or a log.

## Phase 9. Agents

- [x] One assistant for local and cloud models, in the IDE's agent panel and as `gp ask`
- [x] A harness for small models: evidence, few tools, repair of tool calls, and a gate that checks the answer
- [x] Memory of the conversation and the learner, which the learner can read and delete
- [x] 140 physics questions with known answers, and what the harness changes: on 35 unseen ones the 2B model goes from 23 to 31 right, and the 1B model from 8 to 28. The cloud was tested with mocks only, because the project has no keys.

**Acceptance.** The report states what was measured with real models and what with mocks.

## Phase 10. Knowledge graph

- [x] Study of Nafs-Aql and of current work on graph retrieval, with reasons for what is taken and what is left
- [x] 149 questions with expected sources, written before the search
- [x] Graph of declarations, sections, scenes and PhySH concepts, with the source of every link
- [x] Search by words, meaning and links, on a CPU and offline, within a fixed number of characters
- [x] `gp know ask`, `related` and `check`, and the tools `find_knowledge` and `related` for agents

**Acceptance.** `gp know check` finds every link again. A right source is among the first five for at least 65 % of the questions. [docs/knowledge.md](docs/knowledge.md) reports also what did not help.

## Phase 11. Knowledge on screen

- [x] The Library page shows what a declaration uses, what uses it, its scenes and its topics, and lists the topics
- [x] The stage finds sources for a question, and says what to open after the scene at hand

**Acceptance.** Browser test and `cargo test -p gp_stage` cover both. Every shown link opens its source.

## Phase 12. Faster engine

- [x] NEON kernels for Apple silicon and other ARM machines, equal to the portable code to the last bit
- [x] The looped architecture of Nanbeige4.3 3B, compared with llama.cpp
- [x] Prompts read four weight rows at a time on Intel and AMD processors, a third faster and equal to the former code to the last bit
- [ ] The same for ARM
- [x] Prompts read by a graphics processor through Vulkan, Metal or Direct3D 12, with the processor as a tested fallback
- [x] The same on a real one: an AMD Radeon Pro 555X through Metal reads 98 to 108 tokens a second, against 63 to 69 on the four busy cores beside it
- [ ] Graphics processors of other makers. Until they are tested it is off, and `gp ai use local --gpu on` turns it on
- [x] The graphics processor for the assistant inside the IDE, with a switch in the AI settings

## Later

These need something that development in the cloud cannot supply.

| Item | Needs |
|---|---|
| Signed and notarized macOS application | An Apple developer account |
| CUDA and ROCm kernels | A machine with the hardware |
| TPU backend through PJRT | Access to a TPU |
| Success rates of AI authors | A budget for model calls |
| Study with learners | Participants and an approved protocol |
