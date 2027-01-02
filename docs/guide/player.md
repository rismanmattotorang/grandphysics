# Use the player

## Predict before you play

Most scenes open with a question such as "You make the orbit four times as wide. What happens to the period?" Choose an answer. The player then runs both cases, draws the old one in grey behind the new one, and shows the two numbers. The right answer comes from the simulator.

![A question with its answer and both runs](../images/player-question.jpg)

## Compare runs

*Keep this run* freezes the current motion. Move a slider, and the kept run stays on the stage in grey and in the charts as dashed lines.

## Find a pattern

*Every setting of a slider* runs the scene at 31 settings and charts one reading against one slider. It also reports whether every law held in every run. Each chart has a table view and exports as CSV.

## Read the evidence

The *Laws* tab lists each law with its measured error and its tolerance. The *Lean* tab shows the source that the scene cites. A reference is marked *defines* when the picture draws that definition, and *checks* when the law above is that theorem.

## Read the library

![A theorem with its statement, explanation and uses](../images/player-library.jpg)

Press `L`, or choose *Library*. Every declaration of the cloned libraries is there, sorted by area, whether a scene draws it or not. Search by words of the name or the module, for example `hydrogen energy`. Each line opens to

- the **statement**,
- the **explanation**: the author's comment, or what the author wrote about the section and the file if the declaration has no comment of its own, and links to the declarations that the statement uses,
- the **source** with the proof, its place on GitHub, and the scenes that cite it.

Below a declaration stand the ones it uses, the ones that use it, and its topics. A topic such as *Angular momentum* collects every declaration and scene that names it. The topics come from the Physics Subject Headings of the American Physical Society.

The address of a declaration is `#library/` and its name, so you can send it to someone.

## See how physics hangs together

![The map of the whole library](../images/player-map.jpg)

Press `M`, or choose *see them on a map*. Each dot is a theorem, a definition, a concept or a simulation. Things that use each other lie close together, and what many others use is larger. Drag to move, scroll or pinch to come closer, and choose a dot.

- **Find a thing** takes you to any name, such as `entropy`.
- **Around it** shows the closest things. Choose one to go there.
- **Find the way to** tells how two things are connected. From the simple pendulum to the hydrogen atom it goes through angular momentum, and each step says why it is there.
- **Colour by depth** shows what stands on few others, and what stands on a long chain.

In the terminal, `gp know way scene:simple-pendulum scene:hydrogen` prints the same way with the file and line of each step, and `gp know open` lists what the libraries have not proved yet.

## Share

The address holds the scene and the sliders. Copy it, and someone else sees the same state.

## Keyboard

| Key | Action |
|---|---|
| Space | Play or pause |
| ← and → | Step through time |
| `R` | Start again |
| `K` | Keep this run, or let it go |
| `[` and `]` | Previous and next scene |
| `G` | All scenes |
| `L` | Library |
| `M` | Map |
| `/` | Search |
| `?` | Show this list |
