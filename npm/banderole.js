#!/usr/bin/env node
"use strict";

const { spawnSync } = require("node:child_process");
const { executable } = require("./executable.js");

let command;
try {
  command = executable();
} catch (error) {
  console.error(error.message);
  process.exit(1);
}

const result = spawnSync(command, process.argv.slice(2), { stdio: "inherit" });
if (result.error) {
  console.error(`banderole did not start: ${result.error.message}`);
  process.exit(1);
}
if (result.signal) {
  process.kill(process.pid, result.signal);
}
process.exit(result.status ?? 1);
