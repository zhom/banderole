# banderole-cli

Makes one executable from a Node.js project. It contains the app, its installed dependencies and Node.js, so the people who run it do not need Node.js.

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

```sh
npm install --global banderole-cli
banderole bundle . --output out/my-app
```

You need no Rust toolchain and no compiler. On Linux it needs glibc 2.28 or later.

## Use it from JavaScript

```js
import { bundle } from "banderole-cli";

const { output, bytes, nodeVersion, warnings } = await bundle({
  project: ".",
  output: "out/my-app",
  entry: "dist/server.js",
});
```

`bundle` throws an error with the reason when it fails. The options are `project`, `output`, `name`, `entry`, `include`, `keepCwd` and `cwd`, and the types are in the package.

## For coding agents

`npx banderole-cli instructions` prints a guide with the commands, the JSON output and how to fix each error.

The FAQ and the benchmarks are in the [GitHub repository](https://github.com/zhom/banderole).
