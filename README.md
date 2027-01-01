<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="brand/logo-dark.svg">
    <img src="brand/logo-light.svg" alt="GrandPhysics" width="340">
  </picture>
</p>

<p align="center"><b>An IDE for relearning physics. See a law move, change it, then read the theorem that proves it.</b></p>

<p align="center">
  <a href="#start-in-two-minutes">Start</a> ·
  <a href="#what-you-can-do">Features</a> ·
  <a href="#how-it-works">How it works</a> ·
  <a href="paper/main.pdf">Paper</a> ·
  <a href="SPECS.md">Specification</a> ·
  <a href="#status">Status</a>
</p>

<p align="center"><img src="docs/images/hero.svg" alt="A mass on a spring and its orbit in phase space move beside the Lean theorem that says the energy is constant" width="100%"></p>

Most of physics is easier to remember when it moves. Most of it is written down in pages where nothing does. GrandPhysics puts both on one screen: the Lean definition on the left, and the same definition as a moving picture on the right. Drag the mass and the period changes. Under the picture, a line tells you whether energy is still conserved, by how much, and which theorem says it has to be.

It is built from the [Zed](https://zed.dev) editor, and it starts with [PhysLib](https://github.com/leanprover-community/physlib), the physics library for Lean 4.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/ide-stage.png">
    <img src="docs/images/ide-goals.png" alt="The GrandPhysics IDE with an animated harmonic oscillator, its energy chart and its Lean source" width="100%">
  </picture>
</p>

## Start in two minutes

The player runs in your browser. You need [Rust](https://rustup.rs) and [Node.js](https://nodejs.org) 22 or later.

```sh
git clone https://github.com/rismanmattotorang/grandphysics && cd grandphysics
cargo run --release -p gp-cli -- repo update      # clones PhysLib
cd web && npm install && npm run core && npm run data && npm run dev
```

Open the address it prints. Start with the harmonic oscillator, switch the integrator to *Explicit Euler*, and watch a small numerical error break a law of nature.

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

## What you can do

**See a definition move.** Twelve scenes from PhysLib: oscillators, pendulums, orbits, waves, quantum tunnelling, blackbody radiation, an ideal gas, the twin paradox and a crystal chain. Each one links to the Lean source it draws.

**Break a law on purpose.** Every scene measures its own conservation law while it runs. Choose a bad integrator and the check turns red.

**Follow the proof.** The Lean goals panel shows what is left to prove at the cursor, as you type.

**Write your own scene.** A scene is one JSON file with formulas. It reloads as you type, and it cannot run code, so files from other people are safe to open. Start from [`spring-pendulum.gpscene.json`](examples/spring-pendulum.gpscene.json).

**Ask a model, and check its work.** Claude, OpenAI or OpenRouter can draft a scene or a Lean proof. GrandPhysics accepts a proof only after the Lean kernel does.

**Bring your own library.** PhysLib is the first repository. Add others, update them, and see which scenes cite a theorem that changed.

```sh
gp repo add https://github.com/owner/lean-project.git
gp repo update
gp search vis viva
gp check                                        # every law, every cited theorem
gp ai scene "two coupled pendulums" -o coupled.gpscene.json
gp serve coupled.gpscene.json                   # live in the browser
```

`gp` is the command from `cargo install --path crates/gp-cli`. For Claude, sign in first:

```sh
ant auth login   # or set ANTHROPIC_API_KEY, ant CLI: https://platform.claude.com/docs/en/cli-sdks-libraries/cli/quickstart
```

The default model, Claude Opus 5.6, requires 30-day data retention on your account. For the others, set `OPENAI_API_KEY` or `OPENROUTER_API_KEY` and name a `--model`.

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
| One frame of the slowest scene, median | 0.17 ms |
| Index all of PhysLib, 2,024 modules | 0.11 s |
| Index it again after no change | 0.02 s |
| Web player | 61 frames per second |

Run `gp bench` to get the numbers for your machine.

## Status

Version 0.1, an early release.

| | |
|---|---|
| Works, and was tested on Linux | IDE, command-line tool, web player, desktop player, Lean proofs |
| Written but not built yet | IDE on macOS and Windows |
| Written but not tested | Calls to the live model services, real GPU hardware |
| Not started | TPU and other accelerators, a study with learners |

The [roadmap](paper/main.pdf) is in Appendix B of the paper, and [`SPECS.md`](SPECS.md) lists the acceptance test for each milestone.

## Contribute

A good first contribution is a scene. Pick a definition from PhysLib that you wish you had seen move, and read [`CLAUDE.md`](CLAUDE.md), which is written for people as well as for coding agents.

## License

[MIT](LICENSE) for everything written for GrandPhysics. The patch to Zed and the built IDE follow Zed's GPL-3.0-or-later. [`NOTICE.md`](NOTICE.md) explains the split.

<p align="center"><br>Made by the Gaussian R&D Team at <a href="https://gaussian.id">Gaussian.id</a>, #1 Digital Twin company in Indonesia.</p>
