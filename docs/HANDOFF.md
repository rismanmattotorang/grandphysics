# Handoff

For whoever continues the work, with nothing but this repository. Read `CLAUDE.md` first for the map, commands and rules, then `ROADMAP.md`. Update this note with every push that changes the state.

## State

- `main` is the default branch and holds Phases 0 to 5, done and tested.
- Branch `claude/project-thread-0qnphv`, pull request 4 to `main`, holds **Phase 6, coverage of PhysLib and QuantumInfo**. It contains all of the older branch `claude/project-thread-kmhw1c`.
  - 26 new scenes, so 46 in total, each with a question and law checks. The last seven are `least_action`, `data_processing`, `many_copies`, `natural_units`, `spinor`, `anomaly` and `fluxes`.
  - A Library page in the web player (`#library`, key `L`). Each declaration opens with its statement, an explanation and its source with the proof. Where the author wrote no comment, the explanation is the note of the section and the file. `crates/gp-cli/src/library.rs` writes the data, `web/src/Library.tsx` shows it, and `web/tests/browser.mjs` checks all 32,684.
  - `gp coverage`, which counts for each area what can be read and what a scene cites.
- Pull request 3 updates an old branch only. It is not needed, and the owner can close it.

The branch also contains pull request 5 (`claude/project-thread-kmhw1c`) up to commit `179e59e`. Work in one branch only. Before you add to it, fetch all branches and merge the newer one.

Done on this branch: every new scene looked at in light and dark, `cargo test -p gp_stage` in `zed/` on Linux, and the README, roadmap, guide, website, film and paper brought to 46 scenes, 122 laws and 189 cited declarations.

When a scene is added, the counts change in `README.md`, `ROADMAP.md`, `site/index.html`, `site/check.mjs`, `site/film/film.ts`, `site/public/media/film.vtt`, `paper/main.tex` and the table in `paper/appendix.tex`. Take them from `gp check` and `gp coverage`. The paper has to stay at 10 pages.

## Knowledge graph (Phases 10 and 11)

Branch `claude/project-thread-g2zoar`. Read [knowledge.md](knowledge.md) first.

- `crates/gp-know` is done: graph, search, `gp know`, two tools in `gp-mcp`, tests, and two steps in CI.
- The workflow `index.yml` compares links read from text with the compiled ones and prints the result as a notice. Copy the numbers into `docs/knowledge.md` when they change.
- Still open: Phase 11, the same links in the Library page and in the IDE.
- There are now twelve agent tools. The README, the website and the paper still say ten. They are to be revised at the end, together with the numbers of the new phases.
- Do not tune search on the `test` half of `eval/questions.json`.

## In progress

- [ ] Green checks on pull request 4. The owner approves each merge.

## Next

- Areas without a scene: only the tools for Lean, which have nothing to draw.
- From an older plan, never done: a deeper trim of Zed, scenes checked against the types of their Lean definitions, and packages for Windows and Linux.
- The table under "Later" in `ROADMAP.md` needs accounts, hardware, a budget or people.
- In a cloud container without `release.lean-lang.org`, unzip Lean from its GitHub release and run `elan toolchain link leanprover/lean4:v4.37.1 <folder>`.

## Checks

```sh
cargo run --release -p gp-cli -- repo update physlib   # once, clones PhysLib
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
cargo run --release -p gp-cli -- check examples/*.gpscene.json
cargo run --release -p gp-cli -- coverage
(cd web && npm ci && npm run core && npm run data && npm run build && npm test)
scripts/sweep.sh                                       # everything that runs without the IDE
```

Stop any other `vite preview` of this project before `npm test`, or its server refuses to start.
