# Contributing to Banderole

For a large change, open an issue first and agree on the plan. Search the open issues and pull requests before you start.

## Checks

```sh
./scripts/format.sh
cargo test
```

`format.sh` runs rustfmt and Clippy, and a warning fails CI. The tests need Node.js, npm, pnpm and a network connection. CI runs them on Linux, macOS and Windows, on x64 and arm64.

The "Key facts" in `README.md`, `npm/README.md` and `src/instructions.md` have the same words. A test compares them.

## Contributor License Agreement

Each contributor agrees to the [Contributor License Agreement](CONTRIBUTOR_LICENSE_AGREEMENT.md) with a checkbox in the pull request. You keep the rights to your contribution.
