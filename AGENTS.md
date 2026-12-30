# Agent Instructions

- Always run ./scripts/format.sh after your changes
- To release, set the version in Cargo.toml, run `cargo check`, commit, and push a tag `v<version>`. `.github/workflows/release.yml` then makes the GitHub release, publishes to crates.io and npm, and updates zhom/homebrew-tap and zhom/scoop-bucket (`packaging/taps.mjs`).
- `src/instructions.md` is the output of `banderole instructions`. When an option, the JSON output or an error changes, change it there, in the README and in `npm/index.d.ts`.
- `src/launcher` is the start of each bundle. `launch.rs` and `slot.rs` there are also modules of the bundler.
- banderole-action and banderole-integrations depend on `--json` through `npm/index.js`.
