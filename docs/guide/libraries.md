# Lean libraries

[PhysLib](https://github.com/leanprover-community/physlib) is the first library. Any Lean repository on HTTPS can join it.

```sh
gp repo add https://github.com/owner/lean-project.git
gp repo list
gp repo update            # all of them, or name one
gp search vis viva
gp coverage               # how much of each area a scene draws
```

The index reads source text, so a fresh clone is searchable at once, without building Mathlib. The [player](player.md#read-the-library) shows every declaration of every cloned library after `gp export`.

## When a library changes

`gp repo update` moves a clean checkout forward and reads only the files whose content changed. It counts the declarations that were added, removed or restated, and it names each scene that cites one of them. Reread those scenes before you trust them again. For the built-in scenes, `gp check` keeps failing until someone has: it compares each cited definition and each cited statement with the text that the scene was written from, and shows both when they differ. A checkout with local changes is left alone.

## From Rust to Lean

Where no Lean exists yet, the [`verified`](../../verified) folder shows the other direction. Charon and Aeneas translate safe Rust to Lean functions, and five theorems state what those functions return. Aeneas has no model of floating-point numbers, so this covers the integer skeleton of the simulator and not its decimal arithmetic.
