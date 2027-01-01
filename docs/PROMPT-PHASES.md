# The phase brief

The second request, rewritten so that each part has a test. It extends [`PROMPT.md`](PROMPT.md), whose rules still apply.

## Goal

Make GrandPhysics the tool a teacher, a student or a researcher would choose for seeing physics and checking it. Work in phases, from the parts that everything else depends on to the parts that people see first. [`ROADMAP.md`](../ROADMAP.md) holds the phases, their tasks and their status.

## How each phase runs

1. Write the tasks and the acceptance tests of the phase before the code.
2. Fix causes before symptoms. When a check fails, find the first wrong value, correct it there, and add a test that would have caught it.
3. Finish with an end-to-end sweep: core tests, proofs, laws of every scene, IDE tests, and the web player at desktop and phone size in both themes.
4. A phase is green when the sweep passes. Then commit, push to `main`, and bring the local folder to the same commit.
5. A task that cannot be finished is listed as open, with the reason. A phase is not called complete while it has such a task in its acceptance test.

## Points of view

- **Interface.** A first-time visitor understands what to do within ten seconds and reaches every function by keyboard. Measure with Lighthouse and with a contrast check, not with taste alone.
- **Visualization.** Nivo draws charts. Three.js draws space. Both serve the reading: direct labels, one axis, colors that survive color blindness.
- **Agentic AI.** Agents get tools that answer with measured or proved facts. An agent may propose anything, and only a check may accept it.

## Deliverables at the end

- New screenshots in the README, the website and the paper, all taken from the released version.
- A short introduction film, made from the running product.
- A README and a website on GitHub Pages with the restraint of the best enterprise product sites. Palantir's is the reference for quality, not a design to copy.
- A paper without the roadmap, revised to the system as built, ready to submit, with suggestions for further research.

## Limits

- No statement about quality, speed or adoption without a measurement behind it. "World-class" is the aim, and the text does not claim it.
- No invented users, quotes, logos or study results.
