# Hybrid AI: what we found and what we chose

Written on 1 January 2027. The requirements are in [`SPECS.md`](../../SPECS.md#16-local-and-cloud-ai), and the phases are in [`ROADMAP.md`](../../ROADMAP.md).

## The idea

The assistant runs on the learner's own machine. It needs no account, no key and no network after one download. A learner who wants a stronger model can add a key and use a cloud provider. Both use the same tools, and in both the simulator and the Lean kernel decide what is true.

That last point makes a small model useful here. It does not have to be right about a number. It has to choose the scene that measures it.

## The engine

Local models run on **Smiley Core**, the inference engine of [Nafs-Aql](https://github.com/rismanmattotorang/nafsaql), by the author of GrandPhysics. We copied `rust/crates/smiley-core` at commit `30b3d65974439eda49e88f3911f84728dac3c8a5` into `crates/smiley-core`. It is Apache-2.0 and written in Rust, so there is no C++ to build and no server to install. Each change is marked with `// grandphysics:`. These are the changes:

| Change | Why |
|---|---|
| The MiniCPM5 pre-tokenizer and chat template | The default model needs them |
| Llama models whose heads are wider than the hidden size | MiniCPM5 1B is one, and was refused |
| `Engine::reading` and `Engine::cost` | To show progress while a long conversation is read |
| NEON kernels in `neon.rs`, for weights, attention, `exp` and the cache | Apple silicon and other ARM machines ran portable code |
| `simd_name` reports NEON only where its kernels run | The name was wrong before |

**Check.** We compared tokens with the Hugging Face `tokenizers` package on 60 KB of text from this repository. MiniCPM5 gave 9,664 of 9,664 equal tokens, and Qwen3 gave 9,363 of 9,363.

**Limits.** The engine uses the CPU only. It has kernels for AVX2 and NEON. The NEON kernels give the same sums as the portable code to the last bit, which a test checks for every format.

## Local models

A model is in the list only if it meets all of these:

1. Its maker publishes scores in mathematics or science that lead its size.
2. Its license allows free use.
3. Smiley Core runs it, and we have seen it answer.
4. The file has a fixed revision and a checksum that we compared with a full download. The 14B model is the exception to points 3 and 4, see below.

| Model | File | License | Scores that the maker reports | Tools |
|---|---|---|---|---|
| [MiniCPM5 2B](https://huggingface.co/openbmb/MiniCPM5-2B), the default | 1.6 GB | Apache-2.0 | AIME 2026 86.5, GPQA Diamond 70.2, MATH-500 94.6, BFCL v4 66.6 | Yes |
| [MiniCPM5 1B](https://huggingface.co/openbmb/MiniCPM5-1B), for little memory | 0.7 GB | Apache-2.0 | none in its text | Yes |
| [Nanbeige4.3 3B](https://huggingface.co/Nanbeige/Nanbeige4.3-3B) | 2.8 GB | Apache-2.0 | AIME 2026 95.1, GPQA Diamond 89.4, IMO 75.9 | Yes |
| [Qwen3 4B Thinking 2507](https://huggingface.co/Qwen/Qwen3-4B-Thinking-2507) | 2.5 GB | Apache-2.0 | AIME 2025 81.3, GPQA Diamond 65.8 | Yes |
| [VibeThinker 3B](https://huggingface.co/WeiboAI/VibeThinker-3B) | 1.9 GB | MIT | IMO-AnswerBench 76.4 | No |
| [OpenReasoning Nemotron 14B](https://huggingface.co/nvidia/OpenReasoning-Nemotron-14B) | 9.0 GB | CC-BY-4.0 | AIME 2025 82.0, GPQA Diamond 71.6 | No |

These scores are for the full-precision models with long reasoning. A 4-bit file with a reasoning limit will score lower. We have not repeated the benchmarks. The container has too little memory for the 14B model, so we have neither run it nor compared its checksum with a download.

**Why MiniCPM5 2B and not a Qwen model.** The request named small Qwen variants as an example. MiniCPM5 2B is smaller than Qwen3 4B, its maker reports higher scores in mathematics, science and tool use, and it writes almost twice as fast. Qwen3 4B stays in the list.

**Nanbeige4.3 3B** reports the best scores of its size. Its 22 layers run twice for each token, and its official file uses a SentencePiece vocabulary and the Q5_K format, so the engine learned all three. We compared it with llama.cpp (build 13842) on one prompt with the most likely word each time: the tokens were the same until two words had equal probability, and the text after that said the same. Its tokenizer gave the same tokens as the `sentencepiece` library on our 16 samples. It is not the default, because it reads 3.6 times as many bytes for each word as MiniCPM5 2B. On the four Xeon cores it read 22 and wrote 7 tokens a second, and [it answered 34 of our 35 unseen questions](../agents.md#measurements).

**Not chosen:**

- Qwen3 1.7B got the sign of gravity wrong in our test question.
- DeepSeek-R1-0528-Qwen3-8B needs a context scaling that the engine lacks, and scores lower than the 2B default on AIME 2025 (76.3).
- Qwen4 35B-A3B needs a GPU to be pleasant. It works through a [local server](#acceleration).

### Speed

Measured with `cargo run --release -p gp-local --example chat` on 4 cores of a 2.1 GHz Xeon with AVX2, 17 GB of memory and a measured 42 GB/s. One question of about 850 tokens, one run each.

| Model | Reads | Writes |
|---|---|---|
| MiniCPM5 1B | 136 tokens/s | 44 tokens/s |
| MiniCPM5 2B | 49 tokens/s | 18 tokens/s |
| VibeThinker 3B | 42 tokens/s | 15 tokens/s |
| Qwen3 4B Thinking | 30 tokens/s | 10 tokens/s |

The same program on GitHub's machines, with MiniCPM5 1B and one question of about 840 tokens, one run each on 1 January 2027. These machines are shared, so a computer of one's own may be faster.

| Machine | Reads | Writes |
|---|---|---|
| Windows, AMD EPYC 7763, 2 cores, AVX2 | 70 tokens/s | 30 tokens/s |
| Intel Mac, Core i7-8700B, 4 cores, AVX2 | 65 tokens/s | 29 tokens/s |
| Apple M1, virtual, 3 cores, portable code | 18 tokens/s | 9 tokens/s |

Writing is limited by memory, because each token reads all weights once. The estimate `0.7 × bandwidth / file size` gives 43, 19, 15 and 12 tokens/s here, so GrandPhysics uses it to say whether a model is slow before it is downloaded.

Reading is the larger cost for an agent. At 49 tokens/s, a system prompt of 4,000 tokens takes 80 seconds. So the prompt must be short, and its beginning must never change, because the engine keeps what it has read.

## Cloud models

Checked in the documentation of each provider on 31 December 2026 and 1 January 2027. The list has only models that lead in mathematics and science.

| Provider | Models, best first |
|---|---|
| [Claude](https://platform.claude.com/docs/en/about-claude/models/overview) | Opus 5.6 (default), Fable 5.2, Sonnet 5.6 |
| [OpenAI](https://platform.openai.com/docs/models) | GPT-6.3 Astra, GPT-6.2 Sol |
| [OpenRouter](https://openrouter.ai/models) | Gemini 4 Neon, GPT-6.3 Astra, Claude Opus 5.6, DeepSeek V4 Pro, Qwen4 Max, Kimi K3.1 Pro |
| [DeepSeek](https://api-docs.deepseek.com) | V4 Pro, Flash |

Rankings used: [MathArena](https://matharena.ai) overall has GPT-6.3 Astra at 97.7% and Gemini 4 Neon at 84.8%. BenchLeader of 1 January 2027 has GPT-6.3 Astra at 85.8 and Opus 5.6 at 84.1 for reasoning. We could not open openrouter.ai from the container, so its model names come from the [Mastra gateway list](https://mastra.ai/models/gateways/openrouter).

## The harness

The harness is the program around the model: what it is shown, which tools it may use, and what happens when it makes a mistake. For small models it matters more than for large ones.

| Source | What it shows | What we do |
|---|---|---|
| Mingbird ([arXiv 2610.02001](https://arxiv.org/abs/2610.02001)) | A 2B model scored 0.82 with a harness made for it, and 0.02 to 0.27 in others. The largest part was a gate at the end that refuses to finish too early (0.10 lost without it), then feedback from a check (0.05). The confidence intervals of the single parts include zero. | A finish gate: numbers must come from a tool, and cited names must exist. |
| Beyond Fluent Generation ([2609.07370](https://arxiv.org/abs/2609.07370)) | Models under 2B often call tools with wrong arguments. | Calls are read tolerantly and checked. An error lists the valid names. |
| Freehand ([2612.02442](https://arxiv.org/abs/2612.02442)) | Strong models do best with few rules, weaker ones with more structure. | The cloud model gets all tools and few rules. The local model gets a route and few tools. |
| Nafs-Aql, `docs/research/harness_gaps.md` | Routing, evidence before the question, and a stable beginning of the prompt | The same three, on this project's library |

**Memory.** Three kinds, all in files that the learner can read and delete:

1. The conversation. When it gets long, old tool results go first, then old turns become a summary.
2. The learner: what they asked, which predictions were wrong, and what they want to be reminded of.
3. Knowledge: scenes and Lean declarations, found through [`gp-know`](../../crates/gp-know).

## Acceleration

Reading a prompt is arithmetic, and writing an answer is memory traffic. The engine treats them apart.

**The processor** reads a prompt in chunks of 64 tokens, so each weight is unpacked once for all of them. It takes four rows of weights at a time (`rows_k` in `smiley-core/src/simd.rs`). The numbers of 64 tokens fill more than the fastest cache. One row at a time reads all of them again for each row, and the core waits. Four rows share each load. Every result is the same to the last bit.

| 512 tokens, four Xeon cores at 2.3 GHz | One row | Four rows |
|---|---|---|
| MiniCPM5 1B | 164 tokens/s | 224 tokens/s |
| MiniCPM5 2B | 63 tokens/s | 83 tokens/s |

We also wrote the inner step for AVX-512 VNNI, with two instructions instead of six. It brought 2 to 11 % without the change above and made things slower with it, so it is gone. ARM still takes one row at a time.

**A graphics processor** can read prompts through Vulkan, Metal or Direct3D 12 (`gp-local/src/gpu.rs`). It runs every layer in the same 8-bit arithmetic and returns the keys and values to the processor's cache. The processor then writes the answer. That division has three reasons:

- Most of a question to this assistant is reading: evidence, results and rules are long, and answers are short.
- Nothing else in the engine changes, so sampling, tool calls and the store of conversations need no second version.
- A device that fails costs one chunk. The processor reads that chunk again and goes on.

The engine gives one chunk to each of the two, compares the times, and keeps the faster one. The first answer never waits, because the weights move to the device in the background.

| Check | Result |
|---|---|
| Weights in the device's form against the decoder of the format | Equal, for Q4_K, Q5_K and Q6_K |
| MiniCPM5 1B, software driver against processor, first layer | 2.5e-7 apart |
| The same, probabilities of the next token | Divergence 0.004. The processor differs from itself by 0.006 when each input moves by one part in a million, because the arithmetic has 8 bits |
| A device lost in the middle of a prompt | The answer is the same as without it |
| A real one: AMD Radeon Pro 555X (2 GB) through Metal, 512 tokens with MiniCPM5 1B | 98 to 108 tokens a second, against 63 to 69 on the four cores of that iMac while another program used part of them. Divergence 0.002 |

This one card is all we have tested, so the switch is off at first. `gp ai use local --gpu on` turns it on, and so does the switch in the AI settings of the IDE.

Not supported there: models of the Qwen family, which stay on the processor. For large models a local server such as Ollama, LM Studio or llama.cpp is better. GrandPhysics uses it like a local model: no key, and nothing leaves the machine. This path is tested against a server on a processor only.
