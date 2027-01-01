# Roadmap

Each phase rests on the one before it. A phase is **green** when every item in its acceptance test passes on a clean checkout. `scripts/sweep.sh` runs the tests.

| Phase | Goal | Status |
|---|---|---|
| [0. Foundation](#phase-0-foundation) | One simulator, proved design, a build that anyone can repeat | Done |
| [1. Visualization](#phase-1-visualization) | Fields, three dimensions and new physics | Done |
| [2. Experience](#phase-2-experience) | A learner predicts, tests and understands without a manual | Done |
| [3. Agents](#phase-3-agents) | AI that works with checked tools | Done |
| [4. Platforms](#phase-4-platforms) | The IDE on macOS, built and tested on hosted machines | Done |
| [5. Launch](#phase-5-launch) | Website, film, README and paper | Done |
| [6. Coverage](#phase-6-coverage) | All of PhysLib and QuantumInfo can be read, and every area with something to draw has a scene | In review |
| [Later](#later) | What needs people, hardware or time we do not have yet | Open |

## Phase 0. Foundation

Everything else reads from here: the scene contract, the law checks, the index, the proofs and the patch to Zed.

- [x] Scene contract, simulator, twelve scenes, law checks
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

**Acceptance.** The CI run leaves a downloadable application.

## Phase 5. Launch

- [x] Final sweep across all phases
- [x] New screenshots and an introduction film
- [x] Website on GitHub Pages with the live player
- [x] README and paper revised to the released version

**Acceptance.** Every number and picture in the public texts comes from the released commit.

## Phase 6. Coverage

- [x] Every folder of PhysLib, QuantumInfo and PhyslibAlpha compared with the index. No declaration is missing.
- [x] A library page where all 32,684 declarations can be read by area
- [x] 19 new scenes, so 20 of the 23 areas have one. Mathematics, string theory and the tools for Lean have none.
- [x] `gp coverage` prints the count for each area

**Acceptance.** A test finds every declaration in exactly one area. Every new scene asks a question, and its laws hold at both ends of every slider.

A scene cites 156 declarations. Most of the others are algebra or steps of a proof, and a picture of them would show nothing. Within Quantum information, the helper lemmas in `ForMathlib` have no scene for that reason.

## Later

These were planned earlier and have not been started.

| Item | State |
|---|---|
| Packages of the IDE for Windows and Linux | Linux builds from source. Windows has not been built. |
| Scenes checked against the types of their Lean definitions | `gp check` compares names and proofs, and a person compares the formula |
| A deeper trim of Zed | The patch stays small on purpose, so that Zed can be upgraded |

These need something that development in the cloud cannot supply.

| Item | Needs |
|---|---|
| Signed and notarized macOS application | An Apple developer account |
| GPU timings, CUDA and ROCm kernels | A machine with the hardware |
| TPU backend through PJRT | Access to a TPU |
| Success rates of AI authors | A budget for model calls |
| Study with learners | Participants and an approved protocol |
