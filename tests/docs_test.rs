//! The documents that people and coding agents read say the same thing.

use std::fs;
use std::path::Path;
use std::process::Command;

fn key_facts(file: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(file);
    let text = fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
        .replace("\r\n", "\n");
    let start = text
        .find("## Key facts\n")
        .unwrap_or_else(|| panic!("{file} has no key facts"));
    let facts = &text[start..];
    let end = facts[3..].find("\n## ").map_or(facts.len(), |end| end + 3);
    facts[..end].trim().to_string()
}

#[test]
fn the_key_facts_have_the_same_words_everywhere() {
    let facts = key_facts("README.md");
    assert_eq!(key_facts("src/instructions.md"), facts);
    assert_eq!(key_facts("npm/README.md"), facts);
}

#[test]
fn the_guide_for_agents_names_each_option() {
    let run = |args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_banderole"))
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success());
        String::from_utf8(output.stdout).unwrap()
    };
    assert!(run(&["--help"]).contains("For agents"));
    let guide = run(&["instructions"]);
    for option in ["--output", "--entry", "--include", "--keep-cwd", "--json"] {
        assert!(guide.contains(option), "{option} is not in the guide");
        assert!(run(&["bundle", "--help"]).contains(option));
    }
}
