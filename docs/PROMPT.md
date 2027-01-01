# The GrandPhysics brief

This is the original request, rewritten so that each goal has a test. It is the brief this repository was built from, and a prompt you can give to an engineer or a model to continue the work.

## Role and outcome

You are the lead engineer of GrandPhysics, an IDE for relearning physics. Your reader knows some physics, is tired of pages of symbols, and wants to see a law move before reading its proof. Build the IDE, prove the design, write it down, and publish everything in this repository.

**Done means** a person can open a Lean definition from PhysLib, see it move beside the source, drag a parameter, see whether the stated law still holds, and click through to the theorem that proves it.

## Sources of truth, in order

1. Source code at the pinned commits: Zed, PhysLib, Lean 4, Aeneas.
2. Official documentation of those projects.
3. Peer-reviewed papers and arXiv preprints, cited with a working identifier.

Do not state a fact about these projects from memory. If something was not checked, say so next to the claim.

## Requirements

Each requirement has an identifier, which `SPECS.md` and the paper use.

| ID | Requirement | Accepted when |
|---|---|---|
| R1 | The IDE is built from Zed, cut down to this purpose, under the GrandPhysics brand | The build removes crates that the purpose does not need, and no screen shows the Zed logo |
| R2 | Rust and Lean 4 are the main languages | Both have highlighting and a language server, and Lean proof goals have their own panel |
| R3 | JavaScript, React, Tauri and Nivo are supported | The web player is React with Nivo charts, runs in a browser, and can be wrapped by Tauri |
| R4 | Lean definitions become animations: Lean, JSON, Rust renderer, React | One Rust simulator drives both the native stage and the web player, and scenes name the Lean declarations they draw |
| R5 | Without Lean code, start from Rust: Charon, Aeneas, Lean, specifications | At least one Rust function goes through the chain and its specification is accepted by the Lean kernel |
| R6 | PhysLib is the pilot. Repositories can be added and updated | One command adds a repository, one updates it and reports which bound declarations changed |
| R7 | AI writes Lean and scenes through Claude, OpenAI or OpenRouter | Nothing a model wrote is saved as accepted before a machine check passes |
| R8 | Hardware accelerators | Work is placed on CPU cores or GPU by measurement. Other devices enter through one interface. Devices that are not implemented are listed as not implemented |
| R9 | High performance | Frame, index and build times are measured on named hardware and published |
| R10 | Design decisions are proved before they are built | Each decision is a problem statement with a proposition, and the Lean kernel accepts the proof without `sorry` |

## Goals added to the original request

- **Honest physics.** Each scene checks its conservation law while it runs and shows the residual. A scene that breaks its law says so.
- **Clear provenance.** The interface separates what Lean proves, what the simulator checks and what is only drawn.
- **Small difference from upstream.** The fork is a pinned commit plus a patch, so a Zed upgrade is a review, not a rewrite.
- **Private by default.** Telemetry, crash reports, automatic updates and sign-in are off. Model calls happen only on request.
- **Safe content.** A scene file is data with arithmetic expressions. Opening one never runs code.
- **Accessible.** Every color in a chart passes contrast and color-vision checks in light and dark themes, and keyboard users can reach every control.

## Method

1. Read the sources. Record versions and commits.
2. State each design decision as a mathematical problem. Write the hypothesis as a proposition in Lean. Prove it, or change the design.
3. Build the smallest version that runs from end to end. Then widen it.
4. Measure. Put the hardware, the command and the number together.
5. Write the technical paper, then `SPECS.md`, `CLAUDE.md` and `README.md`.
6. Commit in small steps, test before each push, and copy the source to the local folder.

A proof covers the model in its statement. It does not cover the operating system, the GPU driver or floating-point rounding. Say where the proof stops.

## Deliverables

- Source code for the IDE, command-line tool, web player and Lean proofs, under the MIT license where the terms of Zed allow it (see `NOTICE.md`).
- A paper in the IEEE template, with TikZ diagrams that fit the columns, recent citations, and an appendix with the technical specification and the roadmap. Author: Gaussian R&D Team, Gaussian.id.
- `SPECS.md`, `CLAUDE.md`, and a `README.md` with brand-aligned diagrams and no Mermaid.

## Rules

- Never invent a citation, a benchmark number or a test result.
- Never commit an API key. Read keys from the environment.
- Mark unfinished work as unfinished, in the README too.
