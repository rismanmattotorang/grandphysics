# The assistant

The assistant answers questions about physics, asks the learner to predict, builds simulations and proves claims. It is one program for local and cloud models, in `crates/gp-agent`. This page says how it works, why, what was measured, and what it cannot do. The requirements are in [section 11 of the specification](../SPECS.md#the-assistant).

## One question

1. **Look.** The program searches the [knowledge graph](knowledge.md) for the question and puts up to eight passages before it. The open simulation is added when the learner points at it or the search finds it. This happens before the model runs, because a small model often does not know that it should search.
2. **Work out.** For a local model the program also reads the quantities in the question, with their units. It fits them into a sheet of 92 formulas and computes the result, or it sets up the simulation that the question describes and takes the reading. A question for a declaration gets a short list to choose from.
3. **Explain.** When there is a result, a local model gets only the result and the question, and puts it into words. When there is none, it reads the passages, thinks within a limit, and calls tools. A local model has five: `calculate`, `run_scene`, `sweep`, `find_knowledge` and `read_declaration`. A cloud model has these and all tools of `gp mcp`.
4. **Check.** Each number in an explanation has to agree with the results, and each equation is computed again. Each Lean name is looked up in the library. A refused explanation is written again, at most twice. After that the program shows its own result and says so.
5. **Grounds.** The answer ends with *What this rests on*: theorems and definitions with a link to their line, simulations with their settings, calculations, files that the Lean kernel accepted, or *not checked*. The program writes this list from what happened. The model has no part in it.

## Made for small models

| Problem of a small model | What the program does |
|---|---|
| It reads slowly: about 50 tokens a second | The system text and the tools are short and never change, so the engine reads them once. They are read when the panel opens. The question comes last. |
| It finds the right formula badly and copies numbers wrongly | The program works the number out first, and the model explains it |
| It gets lost in JSON | Tool results are a few plain lines |
| It makes slips in tool calls: a title instead of an id, a label instead of a slider, `Real.pi` instead of `pi` | The program corrects what has only one meaning. For everything else it lists the valid names. |
| It goes in circles | The same call gets the old result. An answer that ends with such a call counts as the answer. After a few repeats or at the step limit it is told to answer, and then its tools are taken away. The engine stops a text when four fifths of its last 256 tokens stood in it before. |
| It thinks without end | One budget of 512 tokens for the whole question, and at most 256 after a tool |
| It loses the thread of long work | `/scene` and `/prove` are led by the program: draft, check, show the errors, draft again, up to four times |
| It tells the learner that a wrong prediction is right | `/quiz` needs no model. The simulator runs both settings and decides. |

Anyone can ask for a rule here to be left out: `gp ai eval` has `--no-evidence`, `--no-results`, `--no-tools`, `--no-checks` and `--bare`. `--prepared` shows what the program works out before a model reads the question, and needs no model.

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

The set has 140 physics questions in `crates/gp-agent/eval/questions.json`. We tuned the program on the 105 of the `dev` part. The 35 of the `test` part ran once for each column on 2 January 2027, after the last change to the program. The machine is a container with four cores of a server processor at 2.3 GHz and no GPU. Thinking is *Balanced*.

| | MiniCPM5 2B with the program | MiniCPM5 2B alone | MiniCPM5 1B with the program | MiniCPM5 1B alone |
|---|---|---|---|---|
| Numbers (13) | 13 | 9 | 11 | 5 |
| Concepts, multiple choice (5) | 4 | 4 | 3 | 1 |
| Simulations (13) | 12 | 10 | 11 | 2 |
| Library (4) | 2 | 0 | 3 | 0 |
| All (35) | **31 (89 %)** | 23 (66 %) | **28 (80 %)** | 8 (23 %) |
| Half of the answers within | 4 s | 23 s | 4 s | 17 s |
| Nine of ten answers within | 39 s | 29 s | 29 s | 73 s |

- On the 105 questions used for tuning, the 2B model has 96 right (91 %). The two parts agree, so the program did not merely learn the questions.
- 35 questions are few. The true rate of the 2B model may lie anywhere between 74 % and 95 % (Wilson interval, 95 %).
- One team wrote the questions, the 92 formulas and the program. The questions are of the kind that the program is made for: one law, given quantities, one number. Questions of others will be harder. The text of some questions of the `test` part was on screen before the last changes. None of them was used for a change.
- The marking asks for a number in decimals and for the full name of a declaration. The models alone lost answers that way which are right, such as 625/12 and 3√3: three for the 2B model and two for the 1B model. If these count, they have 26 and 10 of 35. The program always writes the number out. A model alone can hardly know the names in the library, so that row says little about it.
- The two models alone ran while other programs used the machine, so their times are upper limits.
- The 1B model works without tools. In an earlier comparison it got worse with them, because it cannot fill in formulas.
- Fast answers are those where the program had the result before the model began. A question without a formula or a scene takes half a minute.
- **Cloud models were not measured.** The project has no keys, so the cloud path is tested with mock servers only. With a key: `gp ai key set claude`, then `gp ai eval --provider claude`.

**Nanbeige4.3 3B**, the larger model, ran the same 35 questions once with the program, after the last change to it: 34 right (13, 5, 13 and 3). Half of the answers came within 43 s and nine of ten within 208 s, while other programs used the machine at times. It was not run alone. MiniCPM5 2B stays the default, because its answers come ten times sooner.

The raw answers are in `crates/gp-agent/eval/results`.

## Limits

- The checks find wrong arithmetic and invented names. They do not find a wrong idea in correct words. *Not checked* marks an answer that rests on the model alone.
- An equation with units or letters in it is not computed again.
- The library is searched in English.
- A search that misses the right theorem is not repaired by a small model. Two of the four library questions of the `test` part failed for the 2B model. In one of the two it found the right declaration and gave its short name, and the marking asks for the full one.
- No study with learners has been done.

## Sources

What we took from others, and why, is in [the research note](research/hybrid-ai.md#the-harness). The order of evidence before the question and the unchanging beginning of the prompt come from [Nafs-Aql](https://github.com/rismanmattotorang/nafsaql). No code of its harness is copied.
