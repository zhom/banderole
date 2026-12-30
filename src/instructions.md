# Banderole for coding agents

## Key facts

- What it is: a command-line tool that makes one executable from a Node.js project.
- Price: free and open source (MIT). There is no account and no paid plan.
- Start: `npx banderole-cli bundle .` in the project.
- Platforms: Linux, macOS and Windows, on x64 and arm64. The executable runs on the system you bundle on.
- Main difference: it packs a stock Node.js binary and the installed `node_modules`. Dynamic imports, native modules and data files work, and there is no asset list to keep.

## Bundle a project

1. Install the dependencies and build the project: `npm ci`, then `npm run build` if there is one.
2. Run `banderole bundle . --output out/my-app --json`.
3. Run `./out/my-app` (on Windows `.\out\my-app.exe`) and compare it with `node <start file>`.

`npx banderole-cli` runs the same command without an install. No command asks a question.

On success, `--json` prints one line on stdout:

```json
{"output":"/work/out/my-app","bytes":36322322,"name":"my-app","version":"1.0.0","nodeVersion":"22.24.0","platform":"linux-x64","entry":"index.js","warnings":[]}
```

`warnings` names dependencies that are not installed and a packed `.env` file. A failure exits with a code that is not 0 and prints the reason on stderr.

## The start file

Banderole takes the first one of these:

1. `--entry <file>`, relative to the project
2. "main" in package.json
3. "bin" in package.json: the only command, or the one with the name of the package
4. `index.js`

Set `--entry` when none of them starts the app, for example `--entry dist/main.js` for NestJS.

## What goes into the executable

- If the start file is in `dist`, `build`, `lib`, `out` or the `outDir` of tsconfig.json: that directory. If the app also reads files from other directories, copy them there in the build step.
- If not: the whole project directory, without `.git` and executables that Banderole made.
- The installed packages in "dependencies", "optionalDependencies" and "peerDependencies", with everything they need. "devDependencies" stay out. A package that the app loads at run time must be in "dependencies".
- A `.env` file in the bundled directory. Each person who has the executable can read it.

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

There is no cross-compilation. Bundle on each system and architecture. The GitHub Action does this for all six: https://github.com/zhom/banderole-action

## Sign the executable

On macOS the executable has an ad hoc signature. Before you distribute it, sign it with your own identity: `codesign --force --sign "<identity>" --options runtime <file>`. On Windows, sign it with `signtool`. Do not run `strip` on it.

## Errors

- `package.json not found`: give the directory that has the package.json of the app. In a monorepo, this is the package, not the root.
- `The start file ... does not exist`: build the project, or set `--entry`.
- `Cannot find module` when the executable runs: the package is not in "dependencies", or it was not installed when you bundled.
- `banderole-launcher is missing`: keep `banderole-launcher` in the same directory as `banderole`.

Frameworks, benchmarks and source: https://github.com/zhom/banderole
