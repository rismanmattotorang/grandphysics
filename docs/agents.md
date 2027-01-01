# The assistant

The assistant answers questions about physics, asks the learner to predict, builds simulations and proves claims. It is one program for local and cloud models, in `crates/gp-agent`. This page says how it works, why, what was measured, and what it cannot do. The requirements are in [section 11 of the specification](../SPECS.md#the-assistant).

## One question

1. **Look.** The program searches the [knowledge graph](knowledge.md) for the question and puts up to eight passages before it. The open simulation is added when the learner points at it or the search finds it. This happens before the model runs, because a small model often does not know that it should search.
2. **Answer.** The model reads the notes, thinks within a limit, and calls tools. A local model has five: `calculate`, `run_scene`, `sweep`, `find_knowledge` and `read_declaration`. A cloud model has these and all tools of `gp mcp`.
3. **Check.** Each equation in the answer is computed again, and each Lean name is looked up in the library. When a small model gives a number that no tool worked out, it is told to calculate it. The learner sees what was wrong and then the new answer. There is one such round.
4. **Grounds.** The answer ends with *What this rests on*: theorems and definitions with a link to their line, simulations with their settings, calculations, files that the Lean kernel accepted, or *not checked*. The program writes this list from what happened. The model has no part in it.

## Made for small models

| Problem of a small model | What the program does |
|---|---|
| It reads slowly: about 50 tokens a second | The system text and the tools are short and never change, so the engine reads them once. They are read when the panel opens. The question comes last. |
| It gets lost in JSON | Tool results are a few plain lines |
| It makes slips in tool calls: a title instead of an id, a label instead of a slider, `Real.pi` instead of `pi` | The program corrects what has only one meaning. For everything else it lists the valid names. |
| It goes in circles | The same call gets the old result. An answer that ends with such a call counts as the answer. After a few repeats or at the step limit it is told to answer, and then its tools are taken away. The engine stops a text when four fifths of its last 256 tokens stood in it before. |
| It thinks without end | One budget of 512 tokens for the whole question, and at most 256 after a tool |
| It loses the thread of long work | `/scene` and `/prove` are led by the program: draft, check, show the errors, draft again, up to four times |
| It tells the learner that a wrong prediction is right | `/quiz` needs no model. The simulator runs both settings and decides. |

Anyone can ask for a rule here to be left out: `gp ai eval` has `--no-evidence`, `--no-tools`, `--no-checks` and `--bare`.

## Memory

| What | Where | How to delete it |
|---|---|---|
| The conversation. When it gets long, old tool results go first, and then old turns become a short digest. | `chats/` in GrandPhysics's folder | The panel's history, or the settings |
| The learner: topics, wrong predictions, and notes that they asked to be kept | `learner.md` in the same folder, a text file that they can edit | `/forget`, or the settings |
| Physics: theorems, notes of the library and simulations | The knowledge graph | |

`/memory` shows the learner's page. Two switches in the settings turn the first two off. A passage about the learner enters a question only when it has the same topic.

## In the IDE

The panel speaks the [Agent Client Protocol](https://agentclientprotocol.com) with a second process of the IDE itself, so a model that needs much memory never blocks the editor. `gp agent` offers the same to other editors. Choices of model and thinking in the panel are the settings of `ai.json`, the same as on the settings page.

When a provider cannot be reached before its first word, a local model answers and says so. When no model is there, the panel says what to do and links to the settings.

## Measurements

MEASUREMENTS

## Limits

- The checks find wrong arithmetic and invented names. They do not find a wrong idea in correct words. *Not checked* marks an answer that rests on the model alone.
- An equation with units or letters in it is not computed again.
- The library is searched in English.
- A search that misses the right theorem is not repaired by a small model. Two of the four library questions of the tuning half fail for this reason.
- No study with learners has been done.

## Sources

What we took from others, and why, is in [the research note](research/hybrid-ai.md#the-harness). The order of evidence before the question and the unchanging beginning of the prompt come from [Nafs-Aql](https://github.com/rismanmattotorang/nafsaql). No code of its harness is copied.
