# Work with agents

A language model can write a convincing animation of something false. GrandPhysics therefore lets it propose and leaves the decision to the simulator and the Lean kernel.

## Connect

In the IDE there is nothing to connect. Any other client of the [Model Context Protocol](https://modelcontextprotocol.io) can start the same server:

```json
{
  "mcpServers": {
    "grandphysics": { "command": "gp", "args": ["mcp", "--root", "/path/to/grandphysics"] }
  }
}
```

Set `GP_LEAN` to the path of a `lean` binary if Lean is not on your `PATH`.

## Five roles

Each role is a prompt that sets a way of working.

| Role | Try this |
|---|---|
| `tutor` | "I forgot everything about orbits. Start with what I would guess wrong." |
| `scene-author` | "A bead on a rotating hoop, with the energy in the rotating frame." |
| `prover` | "Show that the energy of a damped oscillator never increases." |
| `experimenter` | "How does the pendulum's period depend on its release angle near 180°?" |
| `referee` | "Here are five claims from a lecture. Which are proved, which are only measured?" |

## Ten tools

| Tool | What it does |
|---|---|
| `list_scenes` | Lists scenes, sliders, readings and open questions |
| `run_scene` | Returns readings at a time and the error of every law |
| `sweep` | Measures one reading against one slider |
| `judge_challenge` | Gives the answer to a question after the learner has chosen |
| `search_declarations`, `read_declaration` | Find and read Lean source |
| `scene_format` | Explains scene files |
| `check_scene` | Runs a draft at its defaults and at both ends of every slider |
| `save_scene` | Saves a checked scene in `scenes/`, and never replaces a file |
| `check_lean` | Asks the kernel about every theorem in a file |

## What the checks do not cover

- A scene that passes keeps its stated quantities constant. It may still model the wrong system. Read its equation.
- A theorem that passes is true as stated. The statement may not say what you meant. Read it, too.
- `check_lean` refuses imports that can run programs, but it is not a sandbox. A draft runs with your rights.
- We have tested the tools with scripted clients and the official protocol library. We have not measured how often a given model succeeds.

## From the command line

```sh
ant auth login   # or set ANTHROPIC_API_KEY, ant CLI: https://platform.claude.com/docs/en/cli-sdks-libraries/cli/quickstart
gp ai scene "two coupled pendulums" -o coupled.gpscene.json
gp ai lean "the sum of two even numbers is even" -o Even.lean
```

`gp ai` drafts, checks and repairs up to four times, and saves only what passed. The default model, Claude Opus 5.6, requires 30-day data retention on your account. For others, set `OPENAI_API_KEY` or `OPENROUTER_API_KEY` and add `--provider` and `--model`.
