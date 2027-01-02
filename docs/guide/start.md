# Start

GrandPhysics comes in three forms that share one simulator. The **player** runs in a browser. The **IDE** adds Lean source and proof goals. The **`gp` command** checks scenes, searches libraries and serves tools to agents.

![The gallery of scenes in the player](../images/player-gallery.jpg)

## Play now

Open the [player](https://rismanmattotorang.github.io/grandphysics/play/). Pick *Orbits and vis-viva* and answer its question before you move a slider.

To run it on your own machine, install [Rust](https://rustup.rs) and [Node.js](https://nodejs.org) 22 or later.

```sh
git clone https://github.com/rismanmattotorang/grandphysics && cd grandphysics
cargo run --release -p gp-cli -- repo update      # clones PhysLib
cd web && npm install && npm run core && npm run data && npm run dev
```

## Install the command

```sh
cargo install --path crates/gp-cli
gp scenes
gp check          # runs every law and looks up every cited theorem
gp bench          # measures your machine
```

## Build the IDE

The IDE is Zed at a pinned commit with our patch. Compiling it took 12 minutes on a cloud machine with four cores. First install what Zed needs on [macOS](https://zed.dev/docs/development/macos) or [Linux](https://zed.dev/docs/development/linux).

```sh
./ide/apply.sh                        # gets Zed and applies the patch
cd zed && cargo run --release -p zed
```

If Zed's repository is already on your disk, `./ide/apply.sh ../zed` copies from it and leaves your clone alone.

You can also skip the build. The [releases](https://github.com/rismanmattotorang/grandphysics/releases) have these files. Every successful [IDE](https://github.com/rismanmattotorang/grandphysics/actions/workflows/ide.yml) run also offers them under *Artifacts*, to people signed in to GitHub.

| Computer | File | How to start it |
|---|---|---|
| Mac with Apple silicon | `grandphysics-macos-arm64` | Open `GrandPhysics.app`. macOS blocks the first start, because Apple has not signed it. Allow it under *System Settings > Privacy & Security > Open Anyway*. |
| Mac with an Intel processor | `grandphysics-macos-x86_64` | The same |
| Linux with an x86-64 processor | `grandphysics-linux-x86_64` | Unpack it and run `bin/grandphysics`. `./install.sh` adds it to the menu, and `./install.sh --remove` takes it away. It needs glibc 2.35 and a Vulkan driver. On a computer without a graphics card, use Ubuntu 24.04 or newer: the window stays black with the software driver of Ubuntu 22.04 (Mesa 23.2). |
| Windows with an x86-64 processor | `grandphysics-windows-x86_64` | Unpack it and run `grandphysics.exe`. It is not signed, so Windows warns at the first start. Choose *More info > Run anyway*. |

After your own build, `ide/bundle-macos.sh`, `ide/bundle-linux.sh` or `ide/bundle-windows.sh` packs the binary in the same way.

The first time you open a folder, the IDE asks whether you trust it. Scenes play either way. Lean and the GrandPhysics tools for agents start only after you choose *Trust and Continue*.

## Turn on Lean

Proof goals need [Lean](https://lean-lang.org/install/). Before you open a file from PhysLib, fetch the compiled libraries that it uses:

```sh
cd repos/physlib && lake exe cache get
```

Without that step, Lean compiles Mathlib when the first file opens, and this takes hours.

## Next

- [Use the player](player.md)
- [Use the IDE](ide.md)
- [Teach with it](teach.md)
- [Explore with it](research.md)
- [Write a scene](scene-files.md)
- [Work with agents](agents.md)
