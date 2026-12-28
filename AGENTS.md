# Agent Instructions

- Always run ./scripts/format.sh after your changes
- To release, set the version in Cargo.toml, run `cargo check`, commit, and push a tag `v<version>`. `.github/workflows/release.yml` then makes the GitHub release and publishes to crates.io and npm.
