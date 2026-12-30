// Makes the npm packages from the release archives:
//   node npm/build.mjs <version> <directory with banderole-*.tar.gz and *.zip> <output directory>
// `banderole-cli` has the command. It depends on one package for each platform, and npm installs
// only the one that fits the computer.

import { execFileSync } from "node:child_process";
import { chmodSync, copyFileSync, mkdirSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const TARGETS = {
  "darwin-arm64": "aarch64-apple-darwin",
  "darwin-x64": "x86_64-apple-darwin",
  "linux-arm64": "aarch64-unknown-linux-gnu",
  "linux-x64": "x86_64-unknown-linux-gnu",
  "win32-arm64": "aarch64-pc-windows-msvc",
  "win32-x64": "x86_64-pc-windows-msvc",
};

const [version, archives, output] = process.argv.slice(2);
if (!version || !archives || !output) {
  console.error("Usage: node npm/build.mjs <version> <archive directory> <output directory>");
  process.exit(1);
}

const source = dirname(fileURLToPath(import.meta.url));
const license = join(source, "..", "LICENSE");
const common = {
  version,
  license: "MIT",
  homepage: "https://github.com/zhom/banderole",
  repository: { type: "git", url: "git+https://github.com/zhom/banderole.git" },
};

const writePackage = (directory, manifest) =>
  writeFileSync(join(directory, "package.json"), `${JSON.stringify(manifest, null, 2)}\n`);

for (const [platform, target] of Object.entries(TARGETS)) {
  const [os, cpu] = platform.split("-");
  const windows = os === "win32";
  const directory = join(output, platform);
  mkdirSync(directory, { recursive: true });

  const archive = resolve(archives, `banderole-${target}.${windows ? "zip" : "tar.gz"}`);
  if (windows) {
    execFileSync("unzip", ["-qo", archive, "-d", directory]);
  } else {
    execFileSync("tar", ["-xzf", archive, "-C", directory]);
  }
  const executables = ["banderole", "banderole-launcher"].map((name) => name + (windows ? ".exe" : ""));
  for (const executable of executables) {
    chmodSync(join(directory, executable), 0o755);
  }

  writePackage(directory, {
    name: `@zhom/banderole-${platform}`,
    description: `The ${platform} executable of banderole-cli`,
    ...common,
    os: [os],
    cpu: [cpu],
    ...(os === "linux" && { libc: ["glibc"] }),
    files: executables,
    preferUnplugged: true,
  });
}

const main = join(output, "banderole-cli");
mkdirSync(main, { recursive: true });
const scripts = ["banderole.js", "executable.js", "index.js", "index.d.ts"];
for (const file of [...scripts, "README.md"]) {
  copyFileSync(join(source, file), join(main, file));
}
copyFileSync(license, join(main, "LICENSE"));
writePackage(main, {
  name: "banderole-cli",
  description:
    "Makes one executable from a Node.js project, with its dependencies and Node.js, for Linux, macOS and Windows",
  ...common,
  bugs: "https://github.com/zhom/banderole/issues",
  keywords: [
    "nodejs",
    "single-executable",
    "standalone",
    "binary",
    "bundler",
    "packager",
    "pkg",
    "nexe",
    "sea",
    "cli",
  ],
  bin: { banderole: "banderole.js" },
  main: "index.js",
  types: "index.d.ts",
  files: scripts,
  engines: { node: ">=18" },
  optionalDependencies: Object.fromEntries(
    Object.keys(TARGETS).map((platform) => [`@zhom/banderole-${platform}`, version]),
  ),
});
