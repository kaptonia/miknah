use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(root().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

#[test]
fn every_package_is_named_by_the_version_the_packaging_tool_says() {
    let manifest = read("Cargo.toml");
    let three = manifest.lines().find_map(|l| l.strip_prefix("version = \"").and_then(|r| r.strip_suffix('"'))).expect("a version");
    let small = read("crates/miknah-os/small-version");
    let whole = if small.trim() == "0" { three.to_string() } else { format!("{three}.{}", small.trim()) };
    assert_eq!(miknah_pack::windows::version(&root()), Ok(whole.clone()));
    let said = std::process::Command::new(env!("CARGO_BIN_EXE_miknah-pack")).arg("version").output().expect("the packaging tool starts");
    assert_eq!((said.status.code(), String::from_utf8_lossy(&said.stdout).into_owned()), (Some(0), format!("{whole}\n")));
}

fn sources(dir: &std::path::Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).expect("folder").flatten() {
        let p = e.path();
        if p.is_dir() {
            sources(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

#[test]
fn no_program_says_its_manifests_three_numbers_for_its_version() {
    let mut files = Vec::new();
    for e in std::fs::read_dir(root().join("crates")).expect("crates").flatten() {
        let build = e.path().join("build.rs");
        files.extend(build.is_file().then_some(build));
        let src = e.path().join("src");
        if src.is_dir() {
            sources(&src, &mut files);
        }
    }
    let mut asked = 0;
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap_or_default();
        let shipped = text.split("#[cfg(test)]").next().unwrap_or_default();
        asked += shipped.matches("CARGO_PKG_VERSION").count();
        assert_eq!(shipped.matches("CARGO_PKG_VERSION").count(), shipped.matches("version::of(env!(\"CARGO_PKG_VERSION\"))").count(), "{}: the small number is left out", f.display());
    }
    assert!(asked >= 2, "the window's and the command line's version are read");
}

fn jobs(workflow: &str) -> Vec<(String, String)> {
    let body = workflow.split("\njobs:\n").nth(1).expect("the workflow has jobs");
    let mut v: Vec<(String, String)> = Vec::new();
    for line in body.lines() {
        match line.strip_prefix("  ").and_then(|l| l.strip_suffix(':')).filter(|l| !l.starts_with(' ')) {
            Some(name) => v.push((name.to_string(), String::new())),
            None => {
                if let Some((_, b)) = v.last_mut() {
                    b.push_str(line);
                    b.push('\n');
                }
            }
        }
    }
    v
}

#[test]
fn the_workflow_tests_a_named_test_by_hand_and_whole_cells_otherwise() {
    let w = read(".github/workflows/test.yml");
    let jobs = jobs(&w);
    let job = |n: &str| jobs.iter().find(|(k, _)| k == n).map(|(_, b)| b.as_str()).unwrap_or_else(|| panic!("no job {n}"));
    assert!(w.contains("  workflow_dispatch:\n") && w.contains("options: [macos, linux, windows]"), "started by hand with a cell of three");
    assert!(job("test").contains("if: github.event_name != 'workflow_dispatch'"), "test runs on push and pull request, not by hand");
    let one = job("one");
    assert!(one.contains("if: github.event_name == 'workflow_dispatch'"), "one runs only by hand");
    assert_eq!(jobs.len(), 2, "two jobs: test, one");
    let cells: Vec<(&str, &str)> = job("test").lines().filter_map(|l| l.trim().strip_prefix("- name: ")).zip(job("test").lines().filter_map(|l| l.trim().strip_prefix("os: "))).collect();
    assert_eq!(cells.len(), 3, "three cells");
    let runs_on = one.lines().find_map(|l| l.trim().strip_prefix("runs-on: ")).expect("one names its image");
    for (cell, os) in &cells {
        assert!(runs_on.contains(&format!("'{os}'")), "one runs {cell} on the cell's own image {os}");
    }
    for (cell, os) in &cells[..2] {
        assert!(runs_on.contains(&format!("inputs.cell == '{cell}' && '{os}'")), "one picks {os} for {cell}");
    }
    let only: Vec<&str> = w.lines().filter(|l| l.contains("inputs.only")).collect();
    assert_eq!(only, ["          ONLY: ${{ inputs.only }}"], "the arguments reach the shell only through the environment");
    assert!(one.contains("cargo test --locked --release \"${only[@]}\""), "one tests as the cells test, with the arguments as given");
}
