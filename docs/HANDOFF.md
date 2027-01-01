# Handoff

For whoever continues the work, with nothing but this repository. Read `CLAUDE.md` first for the map, commands and rules, then `ROADMAP.md`. Update this note with every push that changes the state.

## State

- `main` holds Phases 0 to 5, done and tested.
- Branch `claude/project-thread-kmhw1c` holds all of **Phase 6, coverage of PhysLib and QuantumInfo**. It contains everything of `claude/project-thread-0qnphv` (pull request 4) up to commit `0f5cf40`, and brings the roadmap, guide, website, film and paper to the same counts:
  - 26 new scenes, 46 in total, each with a question and law checks.
  - A Library page in the web player (`#library`, key `L`) where every declaration can be read.
  - `gp coverage`, which counts for each area what can be read and what a scene cites.

## In progress

- [ ] Green checks on the pull request to `main`. The owner approves each merge.
- [ ] Work in one branch only. Before you add to either branch, fetch both and merge the newer one.

When a scene is added, the counts change in `README.md`, `ROADMAP.md`, `site/index.html`, `site/check.mjs`, `site/film/film.ts`, `site/public/media/film.vtt`, `paper/main.tex` and the table in `paper/appendix.tex`. Take them from `gp check` and `gp coverage`. The paper has to stay at 10 pages.

## Next

- The two tables under "Later" in `ROADMAP.md`.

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
