// Shared by the programs' build scripts (`include!`d): the commit a build is made from, as
// `TA_BUILD_COMMIT` (empty outside a git checkout), shown beside the version and written
// into crash reports so a report can be matched with the build's symbols.

fn emit_build_info() {
    let repo = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../..");
    let git = |args: &[&str]| {
        let output = std::process::Command::new("git").args(args).current_dir(&repo).output().ok().filter(|o| o.status.success())?;
        Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
    };
    // Build again when HEAD moves: a new commit, another branch checked out. (Git says where the
    // files are that tell: a worktree's own HEAD is not where its branches are, and its `.git` is
    // a file.)
    let branch = git(&["symbolic-ref", "--quiet", "HEAD"]);
    for file in ["HEAD", "packed-refs"].into_iter().chain(branch.as_deref()) {
        let path = git(&["rev-parse", "--git-path", file]).map(|path| repo.join(path));
        if let Some(path) = path.filter(|path| path.exists()) {
            println!("cargo:rerun-if-changed={}", path.display());
        }
    }
    let commit = git(&["rev-parse", "--short=9", "HEAD"]).unwrap_or_default();
    println!("cargo:rustc-env=TA_BUILD_COMMIT={commit}");
}
