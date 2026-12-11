//! A short battle of `ta_ai::soak` on one of TA Reborn's own maps, measured as `ta-tools soak`
//! reports it: each side's incomes, what it built of what its menus offer, its factories' time, its
//! shortages; what is known part of the way through; and the same battle the same, played twice.
//! Skips without a TA install (or TA Reborn's own maps).

use ta_ai::soak::{Battle, Outcome, Report, Setup};

/// Plays the battle `setup` sets up over the game's content: its report, and the report so far
/// at its fourth minute.
fn play(vfs: &ta_vfs::Vfs, setup: Setup) -> (Report, Report) {
    let mut lines = Vec::new();
    let mut out = |line: &str| lines.push(line.to_string());
    let mut battle = Battle::new(vfs, setup, &mut out).expect("the battle sets up");
    let mut so_far = None;
    while battle.tick(&mut out) {
        if battle.played() == 4 * 1800 {
            so_far = Some(battle.so_far());
        }
    }
    let report = battle.finish(&mut out);
    assert!(lines.iter().any(|l| l.starts_with("Mossvale: P0 ARM Normal")), "the lineup is told first: {lines:?}");
    (report, so_far.expect("a look at minute 4"))
}

#[test]
fn a_short_soak_battle_is_measured() {
    let Ok(install) = ta_vfs::install::discover(None) else {
        eprintln!("TA install not found; skipping");
        return;
    };
    let mounted = ta_vfs::mods::mount(Some(&install.root), ta_vfs::builtin_dir().as_deref(), &[], &|m| m.manifest.id.clone());
    mounted.install.unwrap();
    if mounted.builtin.is_err() {
        eprintln!("TA Reborn's own maps not found; skipping");
        return;
    }
    let setup = Setup { map: "Mossvale".into(), minutes: 6, ..Setup::default() };
    let (report, so_far) = play(&mounted.vfs, setup.clone());
    assert_eq!((report.ticks, report.players.len()), (6 * 1800, 2));
    assert!(matches!(report.outcome, Outcome::Standing { .. } | Outcome::Won { .. }));
    assert!(report.income.iter().any(|at| at.minute == 5 && at.metal.iter().all(|&m| m > 0.0)), "{:?}", report.income);
    for p in &report.players {
        assert!(p.factories_finished >= 1, "P{} finished a factory", p.player);
        assert!(p.factories.iter().all(|f| f.seconds > 0 && f.idle_seconds <= f.seconds), "{:?}", p.factories);
        assert_eq!(p.built.values().sum::<u32>(), p.finished, "every unit finished is counted by type");
        assert!(!p.offered.is_empty() && p.never_built.iter().all(|n| p.offered.contains(n)), "what it never built, its menus offer");
        assert!(p.built.keys().filter(|n| p.offered.contains(n)).all(|n| !p.never_built.contains(n)));
        assert!(p.metal_made > 0.0 && p.energy_made > 0.0);
        for share in [p.short_of_metal, p.short_of_energy] {
            assert!(share.is_some_and(|s| (0.0..=1.0).contains(&s)), "{share:?}");
        }
        assert!(p.army_at_end.is_some());
    }
    // Part of the way: what was built up to then, nothing of the end.
    assert_eq!(so_far.outcome, Outcome::Unknown);
    assert!(so_far.checksum.is_none() && so_far.players.iter().all(|p| p.army_at_end.is_none()));
    for (then, end) in so_far.players.iter().zip(&report.players) {
        assert!(then.finished > 0 && then.finished <= end.finished);
    }
    // The same battle again: the same.
    let (again, _) = play(&mounted.vfs, setup);
    assert_eq!(report.checksum, again.checksum);
    assert_eq!(report.players.iter().map(|p| &p.built).collect::<Vec<_>>(), again.players.iter().map(|p| &p.built).collect::<Vec<_>>());
}
