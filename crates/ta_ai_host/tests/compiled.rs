//! Modules compiled once and kept on disk (`ta_ai_host::compiled`): found again by an engine of the
//! same settings, compiled again when the file kept is not whole, and no more kept than the last
//! used. (A test of its own: where modules are kept is set once for the program.)

mod common;

use std::time::Instant;

use ta_ai_host::{AiFiles, Backend, Engine, ModuleAi, compiled};

fn kept(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut files: Vec<_> = std::fs::read_dir(dir).map(|d| d.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "cwasm")).collect()).unwrap_or_default();
    files.sort();
    files
}

#[test]
fn a_module_is_compiled_once_and_kept() {
    common::with_stack(|| {
        let Some(modules) = common::modules() else { return };
        let dir = std::env::temp_dir().join(format!("ta-reborn-compiled-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        compiled::keep_in(dir.clone());
        let starter = modules.get("starter");
        let sim = common::synthetic(2, 21);

        // Compiled, and kept.
        let t = Instant::now();
        Engine::new(Backend::Cranelift).unwrap().load(&starter).unwrap();
        let compiling = t.elapsed();
        let files = kept(&dir);
        assert_eq!(files.len(), 1, "{files:?}");

        // Found again by another engine (as the game's next run), and it plays.
        let engine = Engine::new(Backend::Cranelift).unwrap();
        let t = Instant::now();
        engine.load(&starter).unwrap();
        let found = t.elapsed();
        assert_eq!(kept(&dir), files, "nothing more kept");
        let mut ai = ModuleAi::new(&engine, &starter, 0, &[], &AiFiles::none(), &sim).unwrap();
        assert!(ai.think(&sim).is_ok());
        println!("the starter kit compiled in {:.0} ms, found kept in {:.0} ms", compiling.as_secs_f64() * 1000.0, found.as_secs_f64() * 1000.0);

        // Another engine's settings: kept apart.
        Engine::new(Backend::Pulley).unwrap().load(&starter).unwrap();
        assert_eq!(kept(&dir).len(), 2);

        // A file not as kept (cut short, or changed): compiled again, and kept again whole.
        let bytes = std::fs::read(&files[0]).unwrap();
        std::fs::write(&files[0], &bytes[..bytes.len() / 2]).unwrap();
        Engine::new(Backend::Cranelift).unwrap().load(&starter).unwrap();
        assert_eq!(std::fs::read(&files[0]).unwrap(), bytes, "kept again as it was");
        let mut changed = bytes.clone();
        let last = changed.len() - 1;
        changed[last] ^= 1;
        std::fs::write(&files[0], &changed).unwrap();
        let engine = Engine::new(Backend::Cranelift).unwrap();
        engine.load(&starter).unwrap();
        assert_eq!(std::fs::read(&files[0]).unwrap(), bytes);

        // No more than the last used: those kept before it, older, go as another is kept; and
        // what a game that stopped while writing one left, a day on.
        for i in 0..compiled::KEPT_MOST {
            std::fs::write(dir.join(format!("old{i:02}.cwasm")), b"old").unwrap();
        }
        let (stale, fresh) = (dir.join("stale.1.part"), dir.join("fresh.2.part"));
        std::fs::write(&stale, b"part").unwrap();
        std::fs::write(&fresh, b"part").unwrap();
        let two_days_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(2 * 24 * 60 * 60);
        std::fs::File::options().append(true).open(&stale).unwrap().set_modified(two_days_ago).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(50));
        Engine::new(Backend::Cranelift).unwrap().load(&starter).unwrap();
        Engine::new(Backend::Cranelift).unwrap().load(&modules.get("simple")).unwrap();
        let now = kept(&dir);
        assert_eq!(now.len(), compiled::KEPT_MOST, "{now:?}");
        assert!(files.iter().all(|f| now.contains(f)), "the starter kit's, used since, kept");
        assert!(!stale.exists() && fresh.exists(), "a day's leftovers gone, a fresh one (another game's, being written) kept");
        let _ = std::fs::remove_dir_all(&dir);
    });
}
