# Work with agents

A language model can write a convincing animation of something false. GrandPhysics therefore lets it propose and leaves the decision to the simulator and the Lean kernel.

## Connect

In the IDE there is nothing to connect: the [agent panel](ide.md#the-agent-panel) opens with the assistant. An editor that speaks the [Agent Client Protocol](https://agentclientprotocol.com) can start the same assistant with `gp agent`.

Any other client of the [Model Context Protocol](https://modelcontextprotocol.io) can start the same server:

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

## Twelve tools

| Tool | What it does |
|---|---|
| `list_scenes` | Lists scenes, sliders, readings and open questions |
| `run_scene` | Returns readings at a time and the error of every law |
| `sweep` | Measures one reading against one slider |
| `judge_challenge` | Gives the answer to a question after the learner has chosen |
| `find_knowledge` | Takes a question in plain words and returns theorems, explanations and scenes, with sources to cite |
| `related` | Follows the links of a result: what it uses, what uses it, which scene shows it |
| `search_declarations`, `read_declaration` | Find a declaration by part of its name, and read its source |
| `scene_format` | Explains scene files |
| `check_scene` | Runs a draft at its defaults and at both ends of every slider |
| `save_scene` | Saves a checked scene in `scenes/`, and never replaces a file |
| `check_lean` | Asks the kernel about every theorem in a file |

## What the checks do not cover

- A scene that passes keeps its stated quantities constant. It may still model the wrong system. Read its equation.
- A theorem that passes is true as stated. The statement may not say what you meant. Read it, too.
- `check_lean` refuses imports that can run programs, but it is not a sandbox. A draft runs with your rights.
- [docs/agents.md](../agents.md) says how often local models answered our test questions correctly. Cloud models have run only against stand-ins, because the project has no keys.

## Ask the library yourself

```sh
gp know ask "why does a damped oscillator never gain energy"
gp know related ClassicalMechanics.DampedHarmonicOscillator.energy_antitone
```

Each result has an id, a file with a line, and the reason why it was found. The search runs on your machine, without a model and without network. When nothing fits, use the terms of the field instead of everyday words.

## From the command line

```sh
gp ai scene "two coupled pendulums" -o coupled.gpscene.json --provider claude
gp ai lean "the sum of two even numbers is even" -o Even.lean --provider claude
```

`gp ai` drafts, checks and repairs up to four times, and saves only what passed. Without `--provider`, the AI of your settings writes the draft. A small local model can manage a simple scene, such as a mass on a spring.

## Choose the AI

The assistant runs on your own machine unless you choose otherwise. In the IDE, open **View, AI Assistant Settings**. In a terminal:

```sh
gp ai models                       # which models fit this machine
gp ai download                     # get the best one, 1.6 GB on most machines
gp ask "How long does a ball fall from 20 m?"
```

For a stronger model, add your own key. It is tested, and then kept in the keychain of your system:

```sh
gp ai key set claude               # or openai, openrouter, deepseek
gp ai use claude
gp ai use local                    # and back
```

A graphics processor can read the questions. Turn on *Let the graphics processor read questions* in the AI settings, or run `gp ai use local --gpu on`. The program times both and keeps the faster one, and the processor takes over if the device fails. This is new and has to be turned on.

For a large model on a graphics processor, start Ollama, LM Studio or llama.cpp and use it as local AI: `gp ai use local --server http://127.0.0.1:11434/v1`.
