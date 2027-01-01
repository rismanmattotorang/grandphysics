<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="brand/logo-dark.svg">
    <img src="brand/logo-light.svg" alt="GrandPhysics" width="340">
  </picture>
</p>

<h1 align="center">See the law move. Read why it holds.</h1>

<p align="center">An open-source IDE for relearning physics. Live simulations run beside the Lean theorems they draw,<br>and agents work with tools that check what they claim.</p>

<p align="center">
  <a href="https://rismanmattotorang.github.io/grandphysics/"><b>Website</b></a> ·
  <a href="https://rismanmattotorang.github.io/grandphysics/play/"><b>Open the player</b></a> ·
  <a href="docs/guide/start.md">Guide</a> ·
  <a href="paper/main.pdf">Paper</a> ·
  <a href="SPECS.md">Specification</a> ·
  <a href="ROADMAP.md">Roadmap</a>
</p>

<p align="center">
  <a href="https://github.com/rismanmattotorang/grandphysics/actions/workflows/ci.yml"><img src="https://github.com/rismanmattotorang/grandphysics/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI status"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-2456e6" alt="MIT license"></a>
  <img src="https://img.shields.io/badge/Lean-4.37.1-0d1426" alt="Lean 4.37.1">
  <img src="https://img.shields.io/badge/Rust-1.100-0d1426" alt="Rust 1.100">
</p>

<p align="center"><a href="site/public/media/film.mp4"><img src="docs/images/film.gif" alt="Scenes from the film: a double pendulum, a question about an orbit, the IDE with a Lean proof, and agents whose claims are refused or accepted" width="100%"></a></p>
<p align="center"><a href="site/public/media/film.mp4">Watch the film with sound, 1:27</a></p>

Textbooks state laws and hide the motion. Simulations show the motion and hide the law. Proof libraries are exact, and nothing in them moves. GrandPhysics puts the three on one screen. Drag the mass and the period changes. Under the picture, a line says whether energy is still conserved, by how much, and which theorem says it has to be.

It is built from the [Zed](https://zed.dev) editor, and it starts with [PhysLib](https://github.com/leanprover-community/physlib), the physics library for Lean 4.

## Three things to do first

<table>
<tr><td width="50%"><img src="docs/images/player-question.jpg" alt="A question about the year of a planet, with both orbits drawn over each other"></td><td><h3>Guess, then look</h3>Each of the 46 scenes opens with a question. Pick an answer, and both cases run over each other. Nobody marked the right option: the simulator measures it.</td></tr>
<tr><td><h3>Find the pattern</h3>Sweep any slider against any reading. Period against orbit size gives Kepler's third law, and the chart says whether every law held in every run.</td><td><img src="docs/images/player-sweep.jpg" alt="Orbital period against semi-major axis"></td></tr>
<tr><td><img src="docs/images/ide-goals.jpg" alt="The IDE with a Lean proof, a spiralling oscillator and the open proof goal"></td><td><h3>Break it, and read why</h3>Switch the oscillator to <i>Explicit Euler</i>. Energy climbs and the check turns red. The theorem beside it says exactly how fast: a factor of 1 + h² at every step.</td></tr>
</table>

## Start in two minutes

The [player](https://rismanmattotorang.github.io/grandphysics/play/) needs no installation. To run it yourself, install [Rust](https://rustup.rs) and [Node.js](https://nodejs.org) 22 or later.

```sh
git clone https://github.com/rismanmattotorang/grandphysics && cd grandphysics
cargo run --release -p gp-cli -- repo update      # clones PhysLib
cd web && npm install && npm run core && npm run data && npm run dev
```

The [guide](docs/guide/start.md) covers the `gp` command, the IDE and Lean.

<details>
<summary><b>Build the full IDE</b></summary>

<br>

This compiles Zed, which took 12 minutes on a 4-core cloud machine. First install what Zed needs on [macOS](https://zed.dev/docs/development/macos) or [Linux](https://zed.dev/docs/development/linux), and [Lean](https://lean-lang.org/install/) for proof goals.

```sh
./ide/apply.sh                      # gets the pinned Zed and applies the GrandPhysics patch
cd zed && cargo run --release -p zed
```

If you already have Zed's repository on disk, `./ide/apply.sh ../zed` copies from it. Your own clone is not changed.

Open the PhysLib folder, open any `.lean` file, and press the play button above the editor. Commands are under `stage:` in the command palette.

</details>

<details>
<summary><b>Build the desktop player with Tauri</b></summary>

<br>

```sh
cargo install tauri-cli --version "^2" --locked
cd web && npm install && npm run core && npm run data && cd ../desktop && cargo tauri build
```

</details>

## Agents that cannot fool you

A language model can write a convincing animation of something false. Here it proposes, and the simulator and the Lean kernel decide. Ten tools work in the IDE from the first start and in any client of the [Model Context Protocol](https://modelcontextprotocol.io) through `gp mcp`.

<img src="docs/images/ide-agent.jpg" alt="The agent panel beside a live scene" width="100%">

| Role | What you use it for | What stops it from fooling you |
|---|---|---|
| **Tutor** | Learn by predicting, one question at a time | It sees questions without answers |
| **Scene author** | Turn a description into a simulation | A drifting law or an invented citation is refused |
| **Prover** | State a claim in Lean and prove it | Only the kernel accepts |
| **Experimenter** | Look for a law, then try to break it | Every sweep reports its worst error |
| **Referee** | Sort a claim into proved, measured, refuted or open | Each verdict needs a declaration or a run |

For research, these chain together: sweep a parameter, guess a conserved quantity, try to break it over the whole range, then prove it. The path is built and its parts are tested. It has not discovered anything yet.

## Read the whole library

<img src="docs/images/player-library.jpg" alt="The Library page with a theorem of quantum information: its statement, its explanation, the declarations it uses and its source" width="100%">

Press `L` in the player. All 32,684 declarations of Physlib, PhyslibAlpha and QuantumInfo are there, in 23 areas, whether a scene draws them or not. Each opens with its statement, its explanation and its source with the proof. The explanation is the author's own comment. About a third of the declarations have none, and for those the page shows what the author wrote about the section and the file. 224 have no comment of any kind, and the page says so.

## Forty-six scenes

<img src="docs/images/player-field.jpg" alt="Two charges with field lines, a potential map and a sphere that counts the flux" width="100%">

| | |
|---|---|
| **Mechanics** | Oscillators, pendulums, the path of least action, orbits and how to change them, a tumbling racket, colliding galaxies, flow in a pipe, two observers, a change of units |
| **Waves and light** | Travelling waves, light at a surface, charges, light waves, a ringing plasma |
| **Quantum** | Levels, tunnelling, the hydrogen atom |
| **Quantum information** | A fading qubit, guessing a state, noisy channels, entanglement, why noise hides differences, evidence from many copies |
| **Heat** | Blackbody radiation, gases, a piston, a two-level system, the length of a message |
| **Relativity** | Spacetime, twins, spinors that need two turns, natural units, the expanding universe |
| **Matter and particles** | A crystal chain, the Ising magnet, the Higgs potential, quark mixing, why charges are what they are, massive waves, lattice gauge theory, Wick's theorem, families in string theory |

They cite 189 declarations and measure 122 laws. Of the 23 areas of the library, 22 have a scene. The last one holds tools for Lean, with nothing to draw. `gp coverage` prints the table.

A scene can also be one JSON file with formulas. It reloads as you type, and it cannot run code, so files from other people are safe to open. [Write one](docs/guide/scene-files.md).

## The command line

```sh
gp repo add https://github.com/owner/lean-project.git
gp repo update
gp search vis viva
gp check                                        # every law, every cited theorem
gp coverage                                     # what can be read and what a scene draws, by area
gp ai download && gp ask "How long does a ball fall from 20 m?"   # AI on your own machine
gp ai scene "two coupled pendulums" -o coupled.gpscene.json --provider claude
gp serve coupled.gpscene.json                   # live in the browser
```

`gp` is the command from `cargo install --path crates/gp-cli`.

Questions go to a model on your own machine unless you choose a cloud provider. For Claude, OpenAI, OpenRouter or DeepSeek, run `gp ai key set claude` with your own key. It is kept in the keychain of your system. [Work with agents](docs/guide/agents.md) has the details.

## Know what you are looking at

A convincing animation can still be wrong. GrandPhysics keeps three kinds of evidence apart.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/evidence-dark.svg">
  <img src="docs/images/evidence-light.svg" alt="Proved: the Lean kernel accepted the theorem. Checked: the simulator measured the error of the law on this run. Drawn: pixels, good for intuition only." width="100%">
</picture>

One gap stays between the first two. Lean's real numbers cannot be executed, so each scene is a Rust transcription of the definition it cites. The checks test that transcription. They do not prove it.

## How it works

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/pipeline-dark.svg">
  <img src="docs/images/pipeline-light.svg" alt="A Lean library is indexed and cited by a scene. Rust can also be translated to Lean by Charon and Aeneas and proved. Both feed one Rust simulator, which draws in the IDE and in the web player." width="100%">
</picture>

One Rust simulator computes every frame. The IDE draws it natively, and the browser runs the same code as WebAssembly, so the two cannot disagree.

The design was proved before it was built. Eight decisions, such as which integrator to use and when to move work to a GPU, are stated as propositions in [`lean/`](lean/GrandPhysics) and accepted by the Lean kernel. The [paper](paper/main.pdf) explains each one.

| Measured on a 4-core cloud machine | |
|---|---:|
| One frame of the slowest scene, median | 0.26 ms |
| Index all of PhysLib, 2,024 modules | 0.10 s |
| Index it again after no change | 0.02 s |
| Web player | 60 frames per second |

Run `gp bench` to get the numbers for your machine.

## Status

Version 0.1, an early release.

| | |
|---|---|
| Works, and is tested | IDE on Linux, web player, desktop player, command line, agent tools, Lean proofs |
| Builds, passes its tests and plays a scene on hosted machines, not signed by Apple | IDE on macOS, for Intel and Apple silicon |
| Written but not tested | Calls to the live model services, real GPU hardware |
| Not started | Windows build, TPU and other accelerators, a study with learners |

Whether people learn more with GrandPhysics is an open question. The [roadmap](ROADMAP.md) says what comes next and how each phase is tested.

## Contribute

A good first contribution is a scene. Pick a definition from PhysLib that you wish you had seen move, and read [`CLAUDE.md`](CLAUDE.md), which is written for people as well as for coding agents.

## License

[MIT](LICENSE) for everything written for GrandPhysics. The patch to Zed and the built IDE follow Zed's GPL-3.0-or-later. [`NOTICE.md`](NOTICE.md) explains the split.

<p align="center"><br>Made by the Gaussian R&D Team at <a href="https://gaussian.id">Gaussian.id</a>, #1 Digital Twin company in Indonesia.</p>
