# Banderole for coding agents

## Key facts

- What it is: a command-line tool that makes one executable from a Node.js project.
- Price: free and open source (MIT). There is no account and no paid plan.
- Start: `npx banderole-cli bundle .` in the project.
- Platforms: Linux, macOS and Windows, on x64 and arm64. The executable runs on the system you bundle on.
- Main difference: it packs a stock Node.js binary, the files of the app and the installed `node_modules` as they are. Dynamic imports and native modules work without configuration.

## Bundle a project

1. Install the dependencies and build the project: `npm ci`, then `npm run build` if there is one.
2. Run `banderole bundle . --output out/my-app --json`. Add `--keep-cwd` for a command-line tool that reads or writes files of its user.
3. Read `warnings`. For a file or directory that the code reads and that is not packed, bundle again with `--include <path>`.
4. Run `./out/my-app` (on Windows `.\out\my-app.exe`) from another directory with a command that does real work. `--version` works also when files are missing. Compare the result with `node <start file>`.

`npx banderole-cli` runs the same command without an install. No command asks a question.

On success, `--json` prints one line on stdout:

```json
{"output":"/work/out/my-app","bytes":36322322,"name":"my-app","version":"1.0.0","nodeVersion":"22.24.0","platform":"linux-x64","entry":"dist/server.js","warnings":[]}
```

`warnings` names files that the code can need and that are not packed, dependencies that are not installed, and a packed `.env` file. A failure exits with a code that is not 0 and prints the reason on stderr.

## The start file

Banderole takes the first one of these:

1. `--entry <file>`, relative to the project
2. "main" in package.json
3. "bin" in package.json: the only command, or the one with the name of the package
4. `index.js`

Set `--entry` when none of them starts the app, for example `--entry dist/main.js` for NestJS.

## Frameworks

Next.js, Astro, Nuxt and SvelteKit have a package that bundles their build output: `banderole-next`, `astro-banderole`, `nuxt-banderole` and `svelte-adapter-banderole`. Read the README of the package on npm. For other frameworks, build the project and set `--entry` to the server file.

## What goes into the executable

- If the start file is in `dist`, `build`, `lib`, `out` or the `outDir` of tsconfig.json: that directory and package.json. Add each other file or directory that the app reads with `--include <path>`, for example `--include templates --include locales`.
- If not: the whole project directory, without `.git` and executables that Banderole made.
- The files keep their places in the project, so a path such as `../templates` in `dist/cli.js` works without a change.
- The installed packages in "dependencies", "optionalDependencies" and "peerDependencies", with everything they need. "devDependencies" stay out. A package that the app loads at run time must be in "dependencies".
- A `.env` file in a packed directory. Each person who has the executable can read it.

The files are not encrypted or hidden.

## Paths at run time

The first launch unpacks the app to the cache directory of the user. Later launches start from there.

- By default the app starts in its own unpacked directory. Relative paths such as `./public` find the packed files.
- A command that takes file paths from its user needs `--keep-cwd`. The app then starts in the directory of the user, as with `node`. Read packed files with `__dirname` or `import.meta.dirname`.
- Write data to a directory of the user, not beside the packed files. Each new bundle unpacks to a new directory.

Arguments, stdin, exit codes and signals go to the app as with `node`.

## Node.js version

Put the version in `.nvmrc` or `.node-version`: `24`, `22.24.0` or `lts/krypton`. Without it, the executable has Node.js 22.24.0. A native module works only with the major version it was installed with, so use the same version for `npm ci`.

## Other systems

There is no cross-compilation. Bundle on each system and architecture. This GitHub workflow does it for Linux, macOS and Windows on x64 and arm64, and adds the archives to the GitHub release of each version tag:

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

The inputs `entry`, `include`, `name`, `build`, `test` and `systems` are in https://github.com/zhom/banderole-action

## Sign the executable

On macOS the executable has an ad hoc signature, and macOS blocks it after a download in a browser. Before you distribute it, sign it with your own identity and notarize it: `codesign --force --sign "<identity>" --options runtime <file>`. On Windows, sign it with `signtool`. Do not run `strip` on it.

## Errors

- `package.json not found`: give the directory that has the package.json of the app. In a monorepo, this is the package, not the root.
- `The start file ... does not exist`: build the project, or set `--entry`.
- `ENOENT` for a file of the app when the executable runs: the file is not packed. Use `--include <path>`.
- `ENOENT` for a file of the user: use `--keep-cwd`.
- `Cannot find module` when the executable runs: the package is not in "dependencies", or it was not installed when you bundled.
- `banderole-launcher is missing`: keep `banderole-launcher` in the same directory as `banderole`.

Frameworks, benchmarks and source: https://github.com/zhom/banderole
