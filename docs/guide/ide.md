# Use the IDE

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

The panel has the GrandPhysics tools and roles from the first start. Choose *Configure Providers* to add a key or a local model, then type `/` to pick a role. [Work with agents](agents.md) explains what they can do.

## Privacy

Telemetry, crash reports, automatic updates and account sign-in are off by default. Settings live in GrandPhysics's own folders, so an installed Zed is not affected.
