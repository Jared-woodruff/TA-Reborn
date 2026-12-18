//! Embeds the computer players' kit in `ta-tools`, for `ai new` to write into a new computer
//! player's project: the contract (`sdk/wit`), the kit's crates (`sdk/ta-reborn-ai`,
//! `crates/ta_ai_api`, `crates/ta_fixed`), the game's own computer player for the starter kit
//! (`crates/ta_ai`, without its tests and the parts over the game's simulation), the example and
//! the starter, the kit's lock file and settings, and the licences. `src/ai.rs` makes the crates'
//! manifests whole for a project of their own.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

fn main() {
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR")).join("../..");
    let mut files: Vec<(String, PathBuf)> = Vec::new();
    // (Each crate's manifest and sources, by its place in the kit.)
    let crates: [(&str, &str); 6] = [
        ("kit/ta-reborn-ai", "sdk/ta-reborn-ai"),
        ("kit/ta_ai_api", "crates/ta_ai_api"),
        ("kit/ta_fixed", "crates/ta_fixed"),
        ("kit/ta_ai", "crates/ta_ai"),
        ("examples/simple", "sdk/examples/simple"),
        ("examples/starter", "sdk/starter"),
    ];
    for (kit, from) in crates {
        let dir = root.join(from);
        files.push((format!("{kit}/Cargo.toml"), dir.join("Cargo.toml")));
        sources(&dir.join("src"), &format!("{kit}/src"), &mut files);
    }
    for name in ["computer-player.wit", "types.wit"] {
        files.push((format!("kit/wit/{name}"), root.join("sdk/wit").join(name)));
    }
    for (kit, from) in [
        ("Cargo.lock", "sdk/Cargo.lock"),
        (".cargo/config.toml", "sdk/.cargo/config.toml"),
        ("kit/LICENSE-MIT", "sdk/LICENSE-MIT"),
        ("kit/LICENSE-APACHE", "sdk/LICENSE-APACHE"),
        ("kit/ta_ai/LICENSE", "LICENSE"),
        // (The kit's workspaces: the versions and features of what its crates depend on.)
        ("workspace/sdk.toml", "sdk/Cargo.toml"),
        ("workspace/game.toml", "Cargo.toml"),
    ] {
        files.push((kit.to_string(), root.join(from)));
    }
    files.sort();
    let mut out = String::from("/// The computer players' kit, by each file's place in it (`build.rs`).\npub static KIT: &[(&str, &[u8])] = &[\n");
    for (kit, path) in &files {
        let path = path.canonicalize().unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        println!("cargo:rerun-if-changed={}", path.display());
        let _ = writeln!(out, "    ({kit:?}, include_bytes!({:?})),", path.display().to_string());
    }
    out.push_str("];\n");
    // (A file added to a crate's sources is in the kit too.)
    for (_, from) in crates {
        println!("cargo:rerun-if-changed={}", root.join(from).join("src").display());
    }
    println!("cargo:rerun-if-changed=build.rs");
    let dest = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR")).join("kit.rs");
    std::fs::write(&dest, out).unwrap_or_else(|e| panic!("{}: {e}", dest.display()));
}

/// A crate's Rust sources under `dir`, as `kit/.../src/...`: not its tests (`tests.rs`,
/// `*_tests.rs`, declared for tests alone) and not the game's own computer player's parts over the
/// game's simulation (`native.rs`, `soak.rs`, `soak/`: its `native` feature, which the kit does
/// not have).
fn sources(dir: &Path, kit: &str, files: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        if path.is_dir() {
            if name != "soak" {
                sources(&path, &format!("{kit}/{name}"), files);
            }
        } else if name.ends_with(".rs") && name != "tests.rs" && !name.ends_with("_tests.rs") && name != "native.rs" && name != "soak.rs" {
            files.push((format!("{kit}/{name}"), path));
        }
    }
}
