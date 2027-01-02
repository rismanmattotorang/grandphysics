# Explore with GrandPhysics

This page follows one path: from a model, to a pattern, to a claim, to a proof or a counterexample. Each step leaves evidence of a known kind, and the program never mixes them up.

## 1. Write the model

Put the system into a [scene file](scene-files.md). State what you believe is conserved. Check it in the terminal, at its defaults and over the whole range of its sliders:

```sh
gp check my-model.gpscene.json
gp serve my-model.gpscene.json      # watch it in the browser, live while you type
```

## 2. Look for a pattern

Sweep one slider against one reading, in the player or through an agent. In the IDE, start the experimenter in the [agent panel](ide.md#the-agent-panel):

```
/experiment How does the pendulum's period depend on its release angle near 180°?
```

Every sweep reports the worst error of every law. A pattern from runs with a broken law is not a pattern.

## 3. See what is known

```sh
gp know ask "period of a pendulum at large amplitude"
gp know way scene:simple-pendulum scene:harmonic-oscillator
gp know open | head
```

`ask` finds theorems, notes and scenes with their file and line. `way` tells how two things are connected. `open` lists what is not proved yet: statements with an incomplete proof, and the open tasks that the authors wrote down. They are good places to help.

![The way from the simple pendulum to the hydrogen atom on the map](../images/player-way.jpg)

The [map](player.md#see-how-physics-hangs-together) shows the same links.

## 4. Try to prove it

`/prove` states a claim in Lean, asks the kernel, and tries again with its errors. It saves a file only when the kernel accepts every theorem in it, without `sorry` and with the three standard axioms. Read the statement that it proved. It may say less than you meant.

## 5. Sort your claims

`/referee` takes a list of claims and sorts them into proved, measured, refuted and open. Each verdict names a theorem or a run.

## With other programs

- `gp frame orbit --t 1.5` prints one moment of a scene as JSON.
- `gp know export` writes the whole graph as JSON, Turtle, JSON-LD, GraphML or CSV.
- `gp mcp` offers the twelve tools to any client of the Model Context Protocol, see [Work with agents](agents.md).
- `gp repo add` takes in your own Lean repository, see [Lean libraries](libraries.md).

Nobody has discovered anything with this path yet. Its parts are tested, and the checks are strict, so what it accepts is worth reading.
