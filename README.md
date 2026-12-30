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
- Main difference: it packs a stock Node.js binary, the files of the app and the installed `node_modules` as they are. Dynamic imports and native modules work without configuration.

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

A command-line tool that reads or writes files of its user needs `--keep-cwd`. It then starts in the directory of the user. Without the option, the app starts in the directory with its own files, so a server finds `./public`.

```sh
banderole bundle . --keep-cwd --output out/my-command
./out/my-command ./notes.txt
```

The app starts from "main" in package.json, then "bin", then `index.js`. Choose another file with `--entry`, for example in a NestJS project:

```sh
npm run build
banderole bundle . --entry dist/main.js --output out/api
```

If the start file is in `dist`, `build`, `lib`, `out` or the `outDir` of tsconfig.json, only that directory, package.json and the dependencies are packed. Add other files and directories with `--include`. Banderole prints a warning when the code names one that is not packed.

```sh
banderole bundle . --include templates --output out/my-app
```

Scripts can read the result as JSON, or call the npm package:

```sh
banderole bundle . --output out/my-app --json
```

```js
import { bundle } from "banderole-cli";

const { output, bytes, warnings } = await bundle({ project: ".", output: "out/my-app" });
```

The Node.js version comes from `.nvmrc` or `.node-version`.

### Sign it

On macOS the executable has an ad hoc signature. It runs on your computer, but macOS blocks it after a download in a browser until you sign and notarize it with your own identity. On Windows, SmartScreen can warn about an executable without a signature. Sign it with `signtool`.

## Frameworks

These packages make the executable at the end of the build, without the source files of the project:

| Framework | Package | How |
| --- | --- | --- |
| Next.js | [`banderole-next`](https://www.npmjs.com/package/banderole-next) | `next build && banderole-next` |
| Astro | [`astro-banderole`](https://www.npmjs.com/package/astro-banderole) | `integrations: [banderole()]` |
| Nuxt | [`nuxt-banderole`](https://www.npmjs.com/package/nuxt-banderole) | `modules: ["nuxt-banderole"]` |
| SvelteKit | [`svelte-adapter-banderole`](https://www.npmjs.com/package/svelte-adapter-banderole) | `adapter: banderole()` |

Express, Fastify, NestJS and command-line tools need no package.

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
    with:
      keep-cwd: true # for a command-line tool that reads files of its user
```

The other options are in [banderole-action](https://github.com/zhom/banderole-action).

## For coding agents

`banderole instructions` prints a guide with the commands, the JSON output, what goes into the executable and how to fix each error. No command asks a question. To give an agent the skill that points to it:

```sh
npx skills add zhom/banderole
```

## FAQ

### How is it different from pkg?

[pkg](https://github.com/yao-pkg/pkg) finds the files that the code reads by static analysis and serves them from a virtual filesystem. A path that the code builds at run time must be in its `assets` list. Banderole packs whole directories and the installed dependencies as normal files. pkg can bundle for other systems, and Banderole cannot.

### How is it different from Node.js SEA?

A [single executable application](https://nodejs.org/api/single-executable-applications.html) of Node.js embeds one script and the assets that you list in a configuration file. Most projects need a bundler first. Banderole needs none: it packs the files and `node_modules`.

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

"devDependencies", `.git`, and executables that Banderole made. If the start file is in a build directory such as `dist`, everything outside of it too, except for package.json and what you name with `--include`. A `.env` file in a packed directory goes in, and Banderole prints a warning about it.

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

A larger `node_modules` makes only the first launch slower: 637 ms with 110,000 files. The table is in [docs/benchmarks.md](https://github.com/zhom/banderole/blob/main/docs/benchmarks.md).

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
