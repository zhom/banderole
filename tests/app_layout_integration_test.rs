//! Bundles small projects with the layouts that people have, and runs the result.

mod common;

use common::BundlerTestHelper;
use serde_json::Value;
use serial_test::serial;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use tempfile::TempDir;

struct Sandbox(TempDir);

impl Sandbox {
    fn new(files: &[(&str, &str)]) -> Self {
        let sandbox = Self(TempDir::new().unwrap());
        for (name, content) in files {
            let path = sandbox.project().join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        }
        sandbox
    }

    fn project(&self) -> PathBuf {
        self.0.path().join("project")
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(BundlerTestHelper::get_bundler_path().unwrap());
        command
            .args(["bundle", ".", "--no-compression"])
            .args(args)
            .current_dir(self.project());
        command
    }

    /// Bundle to a file outside of the project and return the path from `--json`.
    fn bundle(&self, args: &[&str]) -> Value {
        let output = self
            .command(&["--json", "--output", "../out/app"])
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "{}", text(&output.stderr));
        serde_json::from_slice(&output.stdout).expect("one line of JSON on stdout")
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).trim().to_string()
}

fn run(bundle: &Value, directory: &Path, args: &[&str]) -> Output {
    Command::new(bundle["output"].as_str().unwrap())
        .args(args)
        .current_dir(directory)
        .output()
        .unwrap()
}

fn stdout(bundle: &Value, directory: &Path, args: &[&str]) -> String {
    let output = run(bundle, directory, args);
    assert!(output.status.success(), "{}", text(&output.stderr));
    text(&output.stdout)
}

#[test]
#[serial]
fn a_command_without_main_starts_from_bin() {
    let sandbox = Sandbox::new(&[
        ("package.json", r#"{"name":"tool","bin":"cli/run.js"}"#),
        ("cli/run.js", "console.log(process.argv.slice(2).join())"),
    ]);
    let bundle = sandbox.bundle(&[]);
    assert_eq!(bundle["entry"], "cli/run.js");
    assert_eq!(stdout(&bundle, sandbox.0.path(), &["a", "b"]), "a,b");
}

#[test]
#[serial]
fn a_server_beside_a_frontend_build_starts() {
    let sandbox = Sandbox::new(&[
        ("package.json", r#"{"name":"web","main":"server.js"}"#),
        (
            "server.js",
            "console.log(require('fs').readdirSync('dist')[0])",
        ),
        ("dist/app.js", ""),
    ]);
    assert_eq!(
        stdout(&sandbox.bundle(&[]), sandbox.0.path(), &[]),
        "app.js"
    );
}

#[test]
#[serial]
fn a_build_directory_with_its_own_manifest_works() {
    let sandbox = Sandbox::new(&[
        (
            "package.json",
            r#"{"type":"commonjs","main":"dist/index.js"}"#,
        ),
        ("dist/package.json", r#"{"type":"module"}"#),
        ("dist/index.js", "import 'node:fs'; console.log('module')"),
    ]);
    assert_eq!(
        stdout(&sandbox.bundle(&[]), sandbox.0.path(), &[]),
        "module"
    );
}

#[test]
#[serial]
fn a_nested_package_finds_its_dependencies() {
    let sandbox = Sandbox::new(&[
        ("package.json", r#"{"dependencies":{"a":"1","b":"2"}}"#),
        ("index.js", "console.log(require('a'), require('b'))"),
        (
            "node_modules/a/package.json",
            r#"{"dependencies":{"b":"1"}}"#,
        ),
        (
            "node_modules/a/index.js",
            "module.exports = 'a ' + require('b')",
        ),
        (
            "node_modules/a/node_modules/b/package.json",
            r#"{"dependencies":{"c":"1"}}"#,
        ),
        (
            "node_modules/a/node_modules/b/index.js",
            "module.exports = 'b1 ' + require('c')",
        ),
        ("node_modules/b/package.json", "{}"),
        ("node_modules/b/index.js", "module.exports = 'b2'"),
        ("node_modules/c/package.json", "{}"),
        ("node_modules/c/index.js", "module.exports = 'c'"),
    ]);
    let bundle = sandbox.bundle(&[]);
    assert_eq!(stdout(&bundle, sandbox.0.path(), &[]), "a b1 c b2");
}

#[test]
#[serial]
fn the_user_directory_is_kept_on_request() {
    let sandbox = Sandbox::new(&[
        ("package.json", r#"{"main":"index.js"}"#),
        ("index.js", "console.log(process.cwd())"),
    ]);
    let user = sandbox.0.path().canonicalize().unwrap();
    let same = |found: &str| Path::new(found).canonicalize().unwrap() == user;

    let default = sandbox.bundle(&[]);
    assert!(!same(&stdout(&default, &user, &[])));

    let kept = sandbox.bundle(&["--keep-cwd"]);
    // The second launch starts from the cache.
    for _ in 0..2 {
        assert!(same(&stdout(&kept, &user, &[])));
    }
}

#[test]
#[serial]
fn a_missing_start_file_fails_before_the_bundle() {
    let sandbox = Sandbox::new(&[("package.json", r#"{"main":"dist/main.js"}"#)]);
    let output = sandbox.command(&["--json"]).output().unwrap();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    let error = text(&output.stderr);
    assert!(
        error.contains("dist/main.js") && error.contains("--entry"),
        "{error}"
    );
}

#[test]
#[serial]
fn warnings_name_what_can_go_wrong() {
    let sandbox = Sandbox::new(&[
        ("package.json", r#"{"dependencies":{"express":"5"}}"#),
        ("index.js", ""),
        (".env", "KEY=1"),
    ]);
    let warnings = sandbox.bundle(&[])["warnings"].to_string();
    assert!(
        warnings.contains(".env") && warnings.contains("express"),
        "{warnings}"
    );
}

#[test]
#[serial]
fn an_executable_in_the_project_stays_out_of_the_next_one() {
    let sandbox = Sandbox::new(&[
        ("package.json", r#"{"name":"again"}"#),
        (
            "index.js",
            "console.log(require('fs').readdirSync('.').join())",
        ),
    ]);
    for _ in 0..2 {
        assert!(sandbox.command(&[]).status().unwrap().success());
    }
    let bundle = sandbox.bundle(&[]);
    assert_eq!(
        stdout(&bundle, sandbox.0.path(), &[]),
        "index.js,package.json"
    );
}

const COMMAND_WITH_DATA: [(&str, &str); 5] = [
    (
        "package.json",
        r#"{"name":"@acme/notes","version":"2.1.0","type":"module","bin":"dist/cli.js"}"#,
    ),
    (
        "dist/cli.js",
        "import { readFileSync } from 'node:fs';
         const read = (path) => readFileSync(new URL(path, import.meta.url), 'utf8');
         process.title = 'notes';
         console.log(JSON.parse(read('../package.json')).version, read('../templates/a.txt'));",
    ),
    ("templates/a.txt", "template"),
    ("src/cli.ts", ""),
    ("notes.md", ""),
];

#[test]
#[serial]
fn a_directory_beside_the_build_is_named_and_can_be_included() {
    let sandbox = Sandbox::new(&COMMAND_WITH_DATA);
    let alone = sandbox.bundle(&[]);
    assert_eq!(alone["entry"], "dist/cli.js");
    assert_eq!(alone["warnings"].as_array().unwrap().len(), 1);
    let warning = alone["warnings"][0].as_str().unwrap();
    assert!(warning.contains("--include templates"), "{warning}");

    // An executable of an earlier run, with a name that is in the code.
    assert!(sandbox.command(&[]).status().unwrap().success());
    let whole = sandbox.bundle(&["--include", "templates"]);
    assert_eq!(whole["warnings"].as_array().unwrap().len(), 0);
    assert_eq!(stdout(&whole, sandbox.0.path(), &[]), "2.1.0 template");
}

#[test]
#[serial]
fn an_included_path_must_be_in_the_project() {
    let sandbox = Sandbox::new(&COMMAND_WITH_DATA);
    for (path, reason) in [
        ("gone", "does not exist"),
        ("../out", "outside of the project"),
    ] {
        let output = sandbox.command(&["--include", path]).output().unwrap();
        assert!(!output.status.success());
        assert!(
            text(&output.stderr).contains(reason),
            "{}",
            text(&output.stderr)
        );
    }
}

#[test]
#[serial]
fn the_default_name_has_no_scope() {
    let sandbox = Sandbox::new(&COMMAND_WITH_DATA);
    let output = sandbox.command(&["--json"]).output().unwrap();
    let bundle: Value = serde_json::from_slice(&output.stdout).unwrap();
    let path = Path::new(bundle["output"].as_str().unwrap());
    assert_eq!(path.file_stem().unwrap(), "notes");
    assert_eq!(
        path.parent().unwrap().canonicalize().unwrap(),
        sandbox.project().canonicalize().unwrap()
    );
}
