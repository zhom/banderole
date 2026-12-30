export interface BundleOptions {
  /** The directory that contains package.json. Default: `.` */
  project?: string;
  /** The path of the executable. On Windows, .exe is added if there is no extension. */
  output?: string;
  /** The name of the executable, in the current directory. Default: the name in package.json. */
  name?: string;
  /** The file that starts the app, relative to the project. Default: "main" or "bin", then index.js. */
  entry?: string;
  /** Start the app in the current directory of its user, not beside its own unpacked files. */
  keepCwd?: boolean;
  /** The directory that relative paths start from. Default: the current directory. */
  cwd?: string;
}

export interface Bundle {
  /** The absolute path of the executable. */
  output: string;
  bytes: number;
  name: string;
  version: string;
  nodeVersion: string;
  /** For example `linux-x64`, `darwin-arm64` or `win32-x64`. */
  platform: string;
  /** The file that starts the app, in the executable. */
  entry: string;
  warnings: string[];
}

/** Make an executable from a Node.js project. */
export function bundle(options?: BundleOptions): Promise<Bundle>;
