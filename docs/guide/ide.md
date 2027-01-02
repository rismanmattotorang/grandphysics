# Use the IDE

![Lean source, a live scene and the open proof goal in one window](../images/ide-goals.jpg)

## The Stage

Open the command palette and run `stage: open`, or press the play button above a Lean file or a scene file. `stage: open to the side` keeps the source beside it. A click on a Lean reference under the picture opens that declaration at its line.

| Command | What it does |
|---|---|
| `stage: open` | Opens the Stage |
| `stage: open to the side` | Opens it next to the current file |
| `stage: ask library` | Opens the Stage with the cursor in the question field |
| `stage: toggle play` | Plays or pauses |
| `stage: restart` | Goes back to the start |
| `stage: toggle goals` | Shows or hides the Lean goals |

## Ask the library

Type a question into the field at the top right of the Stage, such as "why does a big swing take longer". Theorems, notes and scenes appear as you type. Hold the pointer over one to see its file, its line and why it was found. Click it to open it, or press Enter for the first one. Escape clears the field. This search runs on your computer and needs no AI model.

*Go on from here*, at the end of the same column, lists scenes and theorems that are linked to the scene you see, and names the link.

## Lean goals

Open a Lean project as its own folder, so that its server starts in the right place. The goals panel then shows what is left to prove at the cursor.

## Scenes that follow your typing

Open a file that ends in `.gpscene.json` and then the Stage. The picture follows unsaved edits. If a formula is wrong, the Stage shows the error and keeps the last good picture.

## The agent panel

![The assistant answers beside a live scene](../images/ide-agent.jpg)

The panel opens with the *Physics Assistant*, which runs on your machine. The first time, choose *AI Assistant Settings* to download a model. Then ask, or type `/` to see what else it does:

| Command | What it does |
|---|---|
| `/quiz pendulum` | Asks you to predict, and lets the simulator decide |
| `/scene a mass on a spring` | Builds a simulation and saves it once its laws hold |
| `/prove` | States a claim in Lean and asks the kernel |
| `/experiment`, `/referee`, `/tutor` | Look for a pattern, test a claim, learn a topic |
| `/memory`, `/forget` | Show or delete what it remembers about you |

An answer ends with *What this rests on*. Click a declaration there to open it, or a simulation to play it. *Not checked* means that the words come from the model alone.

The fields under the input choose the model and how long it thinks. They are the same settings as on the settings page. *Code Agent*, in the menu of the plus sign, is for work on files and needs a model of its own.

[Work with agents](agents.md) explains the tools behind it.

## Privacy

Telemetry, crash reports, automatic updates and account sign-in are off by default. Settings live in GrandPhysics's own folders, so an installed Zed is not affected.
