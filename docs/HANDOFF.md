# Handoff

For whoever continues the work, with nothing but this repository. Read `CLAUDE.md` first for the map, commands and rules, then `ROADMAP.md`. Update this note with every push that changes the state.

## State

- `main` holds Phases 0 to 5, done and tested. Pull request 2 (index of all PhysLib from compiled modules) is merged.
- Branch `claude/project-thread-kmhw1c` holds **Phase 6, coverage of PhysLib and QuantumInfo**:
  - 19 new scenes, so 39 in total, each with a question and law checks.
  - A Library page in the web player (`#library`, key `L`) where every declaration can be read: `crates/gp-cli/src/library.rs` writes the data, `web/src/Library.tsx` shows it.
  - `gp coverage`, which counts for each area what can be read and what a scene cites.

## In progress

- [ ] `npm test` in `web` with the Library page, and a look at every new scene in light and dark
- [ ] New counts of scenes, laws and declarations in `README.md`, `site/index.html`, `site/check.mjs`, `site/film/film.ts`, `paper/main.tex` and `paper/appendix.tex`. Find the old ones by searching for `twenty`, `20`, `44` and `68`. Take the new ones from `gp check` and `gp coverage`. The paper has to stay at 10 pages.
- [ ] Phase 6 in `ROADMAP.md`, and `gp coverage` and the Library page in `docs/guide` and `SPECS.md`
- [ ] Full sweep, pull request to `main`, green checks. The owner approves each merge.

## Next

- Areas without a scene: mathematics, string theory, and the tools for Lean. They are mostly algebra and can be read in the Library.
- From an older plan, never done: a deeper trim of Zed, scenes checked against the types of their Lean definitions, and packages for Windows and Linux.
- The table under "Later" in `ROADMAP.md` needs accounts, hardware, a budget or people.
- The default branch on GitHub is still `claude/project-thread-v2zge7`. The owner can change it to `main` under Settings, General. Pull request 3 would bring that old branch up to `main`. It is not needed once the default branch is `main`.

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
