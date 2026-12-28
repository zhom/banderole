#!/usr/bin/env node
"use strict";

const { spawnSync } = require("node:child_process");

const platform = `${process.platform}-${process.arch}`;
const extension = process.platform === "win32" ? ".exe" : "";

let executable;
try {
  executable = require.resolve(`@zhom/banderole-${platform}/banderole${extension}`);
} catch {
  console.error(
    `banderole has no executable for this computer (${platform}).\n` +
      "It runs on macOS, Windows and Linux with glibc, on x64 and arm64.\n" +
      "If yours is one of these, install again without --omit=optional or --no-optional.",
  );
  process.exit(1);
}

const result = spawnSync(executable, process.argv.slice(2), { stdio: "inherit" });
if (result.error) {
  console.error(`banderole did not start: ${result.error.message}`);
  process.exit(1);
}
if (result.signal) {
  process.kill(process.pid, result.signal);
}
process.exit(result.status ?? 1);
