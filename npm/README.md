# banderole-cli

Makes one executable from a Node.js project, for the computer you run it on. The executable has Node.js, your app and its `node_modules` in it, so people who run it need no Node.js.

```sh
npx banderole-cli bundle /path/to/project
```

It runs on Linux with glibc, macOS and Windows, on x64 and arm64. You need no Rust toolchain and no compiler.

To install the `banderole` command:

```sh
npm install --global banderole-cli
banderole bundle /path/to/project --output my-app
```

The options and the benchmarks are in the [GitHub repository](https://github.com/zhom/banderole).
