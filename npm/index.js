"use strict";

const { spawn } = require("node:child_process");
const { executable } = require("./executable.js");

exports.bundle = async ({ project = ".", output, name, entry, include = [], keepCwd, cwd } = {}) => {
  const args = ["bundle", project, "--json"];
  if (output) args.push("--output", output);
  if (name) args.push("--name", name);
  if (entry) args.push("--entry", entry);
  for (const path of include) args.push("--include", path);
  if (keepCwd) args.push("--keep-cwd");

  const child = spawn(executable(), args, { cwd, stdio: ["ignore", "pipe", "pipe"] });
  const text = async (stream) => {
    let content = "";
    for await (const chunk of stream.setEncoding("utf8")) content += chunk;
    return content;
  };
  const exit = new Promise((resolve, reject) => {
    child.on("error", reject);
    child.on("close", resolve);
  });
  const [stdout, stderr, code] = await Promise.all([text(child.stdout), text(child.stderr), exit]);
  if (code !== 0) {
    throw new Error(stderr.trim().replace(/^Error: /, "") || `banderole exited with code ${code}`);
  }
  return JSON.parse(stdout);
};
