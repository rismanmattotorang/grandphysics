# Handoff

For whoever continues the work, with nothing but this repository. Read `CLAUDE.md` first for the map, commands and rules, then `ROADMAP.md`. Update this note with every push that changes the state.

## State

- `main` is the default branch and holds Phases 0 to 5, done and tested.
- Branch `claude/project-thread-0qnphv`, pull request 4 to `main`, holds **Phase 6, coverage of PhysLib and QuantumInfo**. It contains all of the older branch `claude/project-thread-kmhw1c`.
  - 26 new scenes, so 46 in total, each with a question and law checks. The last seven are `least_action`, `data_processing`, `many_copies`, `natural_units`, `spinor`, `anomaly` and `fluxes`.
  - A Library page in the web player (`#library`, key `L`). Each declaration opens with its statement, an explanation and its source with the proof. Where the author wrote no comment, the explanation is the note of the section and the file. `crates/gp-cli/src/library.rs` writes the data, `web/src/Library.tsx` shows it, and `web/tests/browser.mjs` checks all 32,684.
  - `gp coverage`, which counts for each area what can be read and what a scene cites.
- Pull request 3 updates an old branch only. It is not needed, and the owner can close it.

Tested so far on this branch: the unit tests of `gp-sim`, `gp-lean` and `gp-cli`, the browser test, and the Lean proofs in `lean/`.

## In progress

- [ ] A look at every new scene in light and dark. Nobody has looked at them yet.
- [ ] `cargo test -p gp_stage` in `zed/` with the new scenes
- [ ] New counts of scenes, laws and declarations in `README.md`, `site/index.html`, `site/check.mjs`, `site/film/film.ts`, `paper/main.tex` and `paper/appendix.tex`. Find the old ones by searching for `twenty`, `20`, `44` and `68`. Take the new ones from `gp check` and `gp coverage`. The paper has to stay at 10 pages.
- [ ] Phase 6 in `ROADMAP.md`, and `gp coverage`, the Library page and the `end` line of an index entry in `docs/guide` and `SPECS.md`. `NOTICE.md` has to say that the player's data now holds PhysLib source.
- [ ] Full sweep and green checks. The owner approves each merge.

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
