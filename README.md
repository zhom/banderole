# Banderole

[![Tests](https://github.com/zhom/banderole/actions/workflows/test.yml/badge.svg)](https://github.com/zhom/banderole/actions/workflows/test.yml)
[![npm](https://img.shields.io/npm/v/banderole-cli)](https://www.npmjs.com/package/banderole-cli)
[![crates.io](https://img.shields.io/crates/v/banderole)](https://crates.io/crates/banderole)
[![License: MIT](https://img.shields.io/badge/license-MIT-111417)](https://github.com/zhom/banderole/blob/main/LICENSE)
<a href="https://gitdebt.com/zhom/banderole?ref=readme"><picture><source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/zhom/banderole/badge.svg?signal=active&theme=dark"><img alt="zhom/banderole on gitdebt" src="https://api.gitdebt.com/api/repos/zhom/banderole/badge.svg?signal=active&theme=light"></picture></a>

Banderole makes one executable from a Node.js project, on Linux, macOS and Windows (x64 and arm64).

```sh
npx banderole-cli bundle /path/to/project
```

The executable contains your app, all its dependencies and a portable Node binary, so the people who run it do not need Node.js. On the first launch it unpacks to a cache directory, and later launches start from there.

Projects with dynamic imports and non-JavaScript files work without patches, unlike with [Node.js SEA](https://nodejs.org/api/single-executable-applications.html) or [pkg](https://github.com/yao-pkg/pkg). Banderole ships a stock Node binary and your real dependency tree, not a patched runtime and a virtual filesystem.

## Installation

You need no Rust toolchain, compiler or linker to bundle a project.

```sh
# Run it once, without an install
npx banderole-cli bundle .

# Install the `banderole` command from npm
npm install --global banderole-cli

# Install a prebuilt binary with cargo-binstall
cargo binstall banderole

# Compile it yourself. Only this one needs Rust and a C compiler
cargo install banderole
```

You can also download an archive from the [releases](https://github.com/zhom/banderole/releases). It contains `banderole` and `banderole-launcher`. Keep the two files in the same directory, because each bundle starts with a copy of the launcher.

On Linux, banderole and the executables it makes need glibc 2.28 or later, the same as Node.js.

## Usage

```sh
# Bundle a project using the project name
banderole bundle /path/to/project

# Bundle with custom output path
banderole bundle /path/to/project --output /path/to/output/executable

# Bundle with custom name
banderole bundle /path/to/project --name my-app

# Bundle with both custom output and name
banderole bundle /path/to/project --output /path/to/my-app --name my-app
```

The executable runs on the operating system and architecture that you bundle on.

On macOS it gets an ad hoc signature. To distribute it, sign it again with your own identity. On Windows, sign it with `signtool` as you sign other programs.

## Features

- [x] Linux, macOS and Windows, on x64 and arm64
- [x] The Node.js version from `.nvmrc` or `.node-version`
- [x] TypeScript projects, with automatic detection of the compiled output directory
- [x] Workspaces (only pnpm workspaces tested)
- [ ] Only the executable has permissions to read and execute bundled files

## Performance

Measured on linux-x64 (Ryzen 9 8945HX) with Node 22.24.0, against [`@yao-pkg/pkg`](https://github.com/yao-pkg/pkg) 6.27.0 building the same app. Startup is the median of 60 runs, with the two executables in random order in each round.

| | trivial app | | app with deps<br>(express, lodash, chalk, dayjs) | |
|---|---|---|---|---|
| | banderole | pkg | banderole | pkg |
| Executable size | 34,300,348 B | 74,379,526 B | 36,322,322 B | 77,615,751 B |
| Startup (median) | 16.8 ms | 24.3 ms | 57.3 ms | 74.7 ms |
| Peak memory (RSS) | 43.0 MiB | 48.7 MiB | 63.8 MiB | 72.8 MiB |

pkg embeds the Node binary without compression, and its `--compress` option does not change that. Banderole compresses the Node binary with zstd and ships only the executable itself, so a bundle is about half the size. On Linux it also removes the symbols from the Node binary if `strip` (from binutils) is installed. Without `strip`, the trivial app is 37,307,103 B.

The first launch is slower, because it unpacks the app: 123 ms for the trivial app and 192 ms for the app with dependencies.

### Large projects

The first launch takes longer with a larger dependency tree. Later launches do not, because the launcher reads one small file and then starts Node.

| `node_modules` | files | bundle time | first launch | later launches |
|---|---|---|---|---|
| none | 0 | 3.3 s | 123 ms | 16.8 ms |
| 14 MB | 5,500 | 3.0 s | 141 ms | 16.6 ms |
| 100 MB (real npm tree) | 14,926 | 3.5 s | 220 ms | 54.2 ms |
| 142 MB | 27,500 | 3.8 s | 211 ms | 16.5 ms |
| 755 MB | 110,000 | 7.5 s | 637 ms | 17.1 ms |

In the 100 MB row, the app loads express, lodash and dayjs, and Node needs the extra time to resolve them. The other rows are generated trees that the app does not load, and they compress better than real ones.

## Repository

<a href="https://gitdebt.com/zhom/banderole?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/zhom/banderole/chart.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/zhom/banderole/chart.svg?theme=dark&animate=1" />
    <img alt="zhom/banderole star history" src="https://api.gitdebt.com/api/repos/zhom/banderole/chart.svg?theme=light&animate=1" />
  </picture>
</a>

<a href="https://gitdebt.com/zhom/banderole?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/zhom/banderole/stats/heatmap.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/zhom/banderole/stats/heatmap.svg?theme=dark&animate=1" />
    <img alt="zhom/banderole commit skyline" src="https://api.gitdebt.com/api/repos/zhom/banderole/stats/heatmap.svg?theme=light&animate=1" />
  </picture>
</a>

## License

MIT
