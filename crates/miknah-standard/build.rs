#[path = "solsrc.rs"]
mod solsrc;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

fn main() {
    let here = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets the manifest dir"));
    let base = here.join("../../base");
    let mut files = sol_files(&base.join("miknah-standard/src"));
    files.push(base.join("galeed-core/contracts/src/GaleedRegistry.sol"));
    files.push(base.join("galeed-core/contracts/src/GaleedSuccessionBook.sol"));
    write(&files, "abi_gen.rs");
}

fn sol_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{} reads: {e}", dir.display()))
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "sol"))
        .collect();
    files.sort();
    files
}

fn write(files: &[PathBuf], leaf: &str) {
    let sources: Vec<(String, String)> = files
        .iter()
        .map(|p| {
            println!("cargo:rerun-if-changed={}", p.display());
            (p.display().to_string(), std::fs::read_to_string(p).unwrap_or_else(|e| panic!("{} reads: {e}", p.display())))
        })
        .collect();
    println!("cargo:rerun-if-changed=solsrc.rs");
    let items = solsrc::read(&sources);
    let mut out = String::new();
    let mut names: Vec<String> = Vec::new();
    for it in &items {
        let c = solsrc::upper_snake(&it.contract);
        let n = solsrc::upper_snake(&it.name);
        let name = match it.kind {
            "function" => format!("{c}_{n}"),
            "event" => format!("{c}_EV_{n}"),
            _ => format!("{c}_ERR_{n}"),
        };
        assert!(!names.contains(&name), "two items take the constant name {name} (an overload, or two contracts' names meeting)");
        names.push(name.clone());
        writeln!(out, "pub const {name}: &str = {:?};", it.sig).expect("writes");
        if it.kind == "function" {
            writeln!(out, "pub const {name}_RETURNS: &str = {:?};", it.returns).expect("writes");
            for (i, rn) in it.return_names.iter().enumerate() {
                if rn.is_empty() {
                    continue;
                }
                let col = solsrc::upper_snake(rn.trim_end_matches('_'));
                writeln!(out, "pub const {name}_COL_{col}: usize = {i};").expect("writes");
            }
        }
        if it.kind == "event" {
            writeln!(out, "pub const {name}_INDEXED: &[bool] = &{:?};", it.indexed).expect("writes");
        }
    }
    for (contract, name, tuple, fields) in solsrc::structs(&sources) {
        let c = solsrc::upper_snake(&contract);
        let n = solsrc::upper_snake(&name);
        writeln!(out, "pub const {c}_T_{n}: &str = {tuple:?};").expect("writes");
        for (i, f) in fields.iter().enumerate() {
            let col = solsrc::upper_snake(f.trim_end_matches('_'));
            writeln!(out, "pub const {c}_T_{n}_COL_{col}: usize = {i};").expect("writes");
        }
    }
    out.push_str("\npub const ITEMS: &[(&str, &str, &str, &[bool])] = &[\n");
    for it in &items {
        writeln!(out, "    ({:?}, {:?}, {:?}, &{:?}),", it.contract, it.kind, it.sig, it.indexed).expect("writes");
    }
    out.push_str("];\n");
    let dest = Path::new(&std::env::var("OUT_DIR").expect("cargo sets OUT_DIR")).join(leaf);
    std::fs::write(&dest, out).unwrap_or_else(|e| panic!("{} writes: {e}", dest.display()));
}
