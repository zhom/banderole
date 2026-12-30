# Banderole

[![Tests](https://github.com/zhom/banderole/actions/workflows/test.yml/badge.svg)](https://github.com/zhom/banderole/actions/workflows/test.yml)
[![npm](https://img.shields.io/npm/v/banderole-cli)](https://www.npmjs.com/package/banderole-cli)
[![crates.io](https://img.shields.io/crates/v/banderole)](https://crates.io/crates/banderole)
[![License: MIT](https://img.shields.io/badge/license-MIT-111417)](https://github.com/zhom/banderole/blob/main/LICENSE)
<a href="https://gitdebt.com/zhom/banderole?ref=readme"><picture><source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/zhom/banderole/badge.svg?signal=active&theme=dark"><img alt="zhom/banderole on gitdebt" src="https://api.gitdebt.com/api/repos/zhom/banderole/badge.svg?signal=active&theme=light"></picture></a>

Banderole makes one executable from a Node.js project. It contains the app, its installed dependencies and Node.js, so the people who run it do not need Node.js.

```sh
npx banderole-cli bundle .
```

## Key facts

- What it is: a command-line tool that makes one executable from a Node.js project.
- Price: free and open source (MIT). There is no account and no paid plan.
- Start: `npx banderole-cli bundle .` in the project.
- Platforms: Linux, macOS and Windows, on x64 and arm64. The executable runs on the system you bundle on.
- Main difference: it packs a stock Node.js binary and the installed `node_modules`. Dynamic imports, native modules and data files work, and there is no asset list to keep.

## Install

You need no Rust toolchain, compiler or linker to bundle a project.

```sh
# Run it once, without an install
npx banderole-cli bundle .

# Install the `banderole` command from npm
npm install --global banderole-cli

# macOS and Linux, with Homebrew
brew install zhom/tap/banderole

# Windows, with Scoop
scoop bucket add banderole https://github.com/zhom/scoop-bucket
scoop install banderole

# Install a prebuilt binary with cargo-binstall
cargo binstall banderole

# Compile it yourself. Only this one needs Rust and a C compiler
cargo install banderole
```

The [releases](https://github.com/zhom/banderole/releases) have an archive for each system with `banderole` and `banderole-launcher`. Keep the two files in the same directory, because each bundle starts with a copy of the launcher.

On Linux, banderole and the executables it makes need glibc 2.28 or later, the same as Node.js.

## Use

Install the dependencies and build the project first. Then bundle it:

```sh
banderole bundle . --output out/my-app
./out/my-app
```

The app starts from "main" in package.json, then "bin", then `index.js`. Choose another file with `--entry`, for example in a NestJS project:

```sh
npm run build
banderole bundle . --entry dist/main.js --output out/api
```

By default the app starts in the directory with its own unpacked files, so a server finds `./public`. A command that reads files of its user must start in the directory of the user:

```sh
banderole bundle . --keep-cwd --output out/my-command
./out/my-command ./notes.txt
```

Scripts can read the result as JSON, or call the npm package:

```sh
banderole bundle . --output out/my-app --json
```

```js
import { bundle } from "banderole-cli";

const { output, bytes, warnings } = await bundle({ project: ".", output: "out/my-app" });
```

The Node.js version comes from `.nvmrc` or `.node-version`. If the start file is in `dist`, `build`, `lib`, `out` or the `outDir` of tsconfig.json, only that directory and the dependencies are packed. If not, the whole project directory is.

On macOS the executable gets an ad hoc signature. To distribute it, sign it again with your own identity. On Windows, sign it with `signtool` as you sign other programs.

## Release for all systems

This GitHub workflow bundles the project on Linux, macOS and Windows (x64 and arm64) for each version tag, and adds the six archives to the GitHub release:

```yaml
on:
  push:
    tags: ["v*"]
permissions:
  contents: write
jobs:
  executables:
    uses: zhom/banderole-action/.github/workflows/release.yml@v1
```

The options are in [banderole-action](https://github.com/zhom/banderole-action).

## For coding agents

`banderole instructions` prints a guide with the commands, the JSON output, what goes into the executable and how to fix each error. No command asks a question. To give an agent the skill that points to it:

```sh
npx skills add zhom/banderole
```

## FAQ

### How is it different from pkg?

[pkg](https://github.com/yao-pkg/pkg) finds the files that the code reads by static analysis and serves them from a virtual filesystem. A path that the code builds at run time must be in its `assets` list. Banderole packs the whole app directory and the installed dependencies as normal files. pkg can bundle for other systems, and Banderole cannot.

### How is it different from Node.js SEA?

A [single executable application](https://nodejs.org/api/single-executable-applications.html) of Node.js embeds one script and the assets that you list in a configuration file. Most projects need a bundler first. Banderole takes the project as it is.

### Do native modules work?

Yes. Bundle with the same major version of Node.js that you installed the dependencies with. Put it in `.nvmrc`.

### Can I bundle for another system?

No. Banderole runs on the system that it bundles for. The [GitHub Action](https://github.com/zhom/banderole-action) runs it on all six.

### Does it hide my source code?

No. The files are packed and compressed, not encrypted. Each person who has the executable can read them.

### Where does the app unpack?

To `~/.cache/banderole` on Linux, `~/Library/Caches/banderole` on macOS and `%LOCALAPPDATA%\banderole` on Windows, on the first launch. Later launches start from there. Each new bundle unpacks to its own directory.

### Does it work with TypeScript, ES modules and workspaces?

Yes. Build a TypeScript project before you bundle it. ES modules run as they do with `node`. In an npm, yarn or pnpm workspace, bundle the package that has the app, not the root.

### Which files stay out?

"devDependencies", `.git`, and executables that Banderole made. A `.env` file in the packed directory goes in, and Banderole prints a warning about it.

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

## Star History

<a href="https://gitdebt.com/zhom/banderole?ref=readme">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/zhom/banderole/chart.svg?theme=dark&animate=1" />
    <img alt="Cumulative GitHub stars for zhom/banderole over time" src="https://api.gitdebt.com/api/repos/zhom/banderole/chart.svg?theme=light&animate=1" />
  </picture>
</a>

## Contributors

<a href="https://gitdebt.com/zhom/banderole?ref=readme">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/zhom/banderole/stats/contributors.svg?theme=dark&animate=1" />
    <img alt="Everyone who has landed commits in zhom/banderole, ranked by commit count" src="https://api.gitdebt.com/api/repos/zhom/banderole/stats/contributors.svg?theme=light&animate=1" />
  </picture>
</a>

To contribute, read [CONTRIBUTING.md](https://github.com/zhom/banderole/blob/main/CONTRIBUTING.md).

## License

MIT
