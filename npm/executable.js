"use strict";

/** The path of the banderole executable for this computer. */
exports.executable = () => {
  const platform = `${process.platform}-${process.arch}`;
  const extension = process.platform === "win32" ? ".exe" : "";
  try {
    return require.resolve(`@zhom/banderole-${platform}/banderole${extension}`);
  } catch {
    throw new Error(
      `banderole has no executable for this computer (${platform}).\n` +
        "It runs on macOS, Windows and Linux with glibc, on x64 and arm64.\n" +
        "If yours is one of these, install again without --omit=optional or --no-optional.",
    );
  }
};
