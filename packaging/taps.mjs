// Writes the Homebrew formula and the Scoop manifest of a release:
//   node packaging/taps.mjs <version> <directory with the release archives> <tap> <bucket>

import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const [version, archives, tap, bucket] = process.argv.slice(2);
if (!version || !archives || !tap || !bucket) {
  console.error("Usage: node packaging/taps.mjs <version> <archives> <tap> <bucket>");
  process.exit(1);
}

const REPOSITORY = "https://github.com/zhom/banderole";
const DESCRIPTION = "Makes one executable from a Node.js project";

const download = (target, extension, tag = `v${version}`) =>
  `${REPOSITORY}/releases/download/${tag}/banderole-${target}.${extension}`;
const sha256 = (target, extension) =>
  createHash("sha256")
    .update(readFileSync(join(archives, `banderole-${target}.${extension}`)))
    .digest("hex");

const source = (target) =>
  `url "${download(target, "tar.gz")}"\n      sha256 "${sha256(target, "tar.gz")}"`;

mkdirSync(join(tap, "Formula"), { recursive: true });
writeFileSync(
  join(tap, "Formula", "banderole.rb"),
  `class Banderole < Formula
  desc "${DESCRIPTION}"
  homepage "${REPOSITORY}"
  license "MIT"

  on_macos do
    on_arm do
      ${source("aarch64-apple-darwin")}
    end
    on_intel do
      ${source("x86_64-apple-darwin")}
    end
  end

  on_linux do
    on_arm do
      ${source("aarch64-unknown-linux-gnu")}
    end
    on_intel do
      ${source("x86_64-unknown-linux-gnu")}
    end
  end

  def install
    # banderole looks for the launcher in its own directory.
    libexec.install "banderole", "banderole-launcher"
    bin.install_symlink libexec/"banderole"
  end

  test do
    (testpath/"app/package.json").write '{"name":"app","main":"start.js"}'
    (testpath/"app/start.js").write 'console.log("bundled", process.argv[2])'
    ENV["XDG_CACHE_HOME"] = testpath/"cache"
    system bin/"banderole", "bundle", "app", "--output", "out"
    assert_equal "bundled test", shell_output("./out test").strip
  end
end
`,
);

const windows = (target) => ({
  url: download(target, "zip"),
  hash: sha256(target, "zip"),
});
const updated = (target) => ({ url: download(target, "zip", "v$version") });

mkdirSync(join(bucket, "bucket"), { recursive: true });
writeFileSync(
  join(bucket, "bucket", "banderole.json"),
  `${JSON.stringify(
    {
      version,
      description: `${DESCRIPTION}, with its dependencies and Node.js`,
      homepage: REPOSITORY,
      license: "MIT",
      architecture: {
        "64bit": windows("x86_64-pc-windows-msvc"),
        arm64: windows("aarch64-pc-windows-msvc"),
      },
      bin: "banderole.exe",
      checkver: "github",
      autoupdate: {
        architecture: {
          "64bit": updated("x86_64-pc-windows-msvc"),
          arm64: updated("aarch64-pc-windows-msvc"),
        },
      },
    },
    null,
    4,
  )}\n`,
);
