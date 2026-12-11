//! A mod's translations never reach the battle: one played in German with a mod that translates
//! every text of the game's data (its `lang/de.toml`, which the interface reads through
//! `ta_ui::i18n::td`) is the very battle played in English without it, checksum for checksum,
//! on the same data and with the same hash for multiplayer. Skipped without a TA install. A
//! process of its own: it switches the interface's language.

use std::sync::Arc;

use ta_ai::{Difficulty, SkirmishAi};
use ta_data::{GameData, MapInfo};
use ta_formats::tdf;
use ta_formats::tnt::TntMap;
use ta_sim::{Fx, FxVec3, PlayerSetup, Sim, UnitTypes};

/// Three minutes of two computer players on Sherwood, from the data `vfs` holds: the battle's
/// checksum every ten seconds.
fn battle(vfs: &ta_vfs::Vfs) -> Vec<u64> {
    let data = Arc::new(GameData::load(vfs));
    let types = Arc::new(UnitTypes::compile(&data, &|p| vfs.read_opt(p)));
    let map = TntMap::parse(&vfs.read_opt("maps/Sherwood.tnt").expect("Sherwood")).unwrap();
    let info = MapInfo::from_ota(&tdf::parse_bytes(&vfs.read_opt("maps/Sherwood.ota").expect("its OTA")));
    let starts = &info.schemas[0].start_positions;
    let sides = [("ARM", "ARMCOM"), ("CORE", "CORCOM")];
    let players: Vec<PlayerSetup> = (0..2)
        .map(|i| PlayerSetup {
            side: sides[i].0.to_string(),
            color: i as u8,
            start: FxVec3::new(Fx::from_f32(starts[i].1), Fx::ZERO, Fx::from_f32(starts[i].2)),
            metal: Fx::from_int(1000),
            energy: Fx::from_int(1000),
            ai: true,
        })
        .collect();
    let mut sim = Sim::new(types.clone(), data.for_map(vfs, "Sherwood"), &map, &info, 0, &players, 7);
    for (i, p) in players.iter().enumerate() {
        sim.spawn_unit(types.id(sides[i].1).expect("the commander"), i as u8, p.start, 0, true);
    }
    let mut ais: Vec<SkirmishAi> = (0..2).map(|i| SkirmishAi::new(i as u8, &sim, Difficulty::Hard)).collect();
    let mut checksums = Vec::new();
    for tick in 1..=30 * 60 * 3 {
        let mut commands = Vec::new();
        for ai in ais.iter_mut() {
            commands.extend(ai.think(&sim));
        }
        sim.step(&commands);
        sim.take_events();
        if tick % 300 == 0 {
            checksums.push(sim.checksum());
        }
    }
    checksums
}

#[test]
fn a_battle_in_another_language_with_a_translating_mod_is_the_same_battle() {
    let Ok(install) = ta_vfs::install::discover(None) else {
        eprintln!("TA install not found; skipping");
        return;
    };
    let english = ta_vfs::mods::mount_enabled(Some(&install.root), None, &[], &[]);
    english.install.as_ref().expect("the install");

    // The mod: a manifest, and every text of the game's data in "German".
    let root = std::env::temp_dir().join(format!("ta_translations_test_{}", std::process::id()));
    let folder = root.join("mods/translated");
    std::fs::create_dir_all(folder.join("lang")).unwrap();
    std::fs::write(folder.join("mod.toml"), "id = \"translated\"\nname = \"Translated\"\nversion = \"1.0\"\n").unwrap();
    let texts = ta_data::lang::data_texts(&english.vfs);
    assert!(texts.len() > 500, "the data's texts: {}", texts.len());
    let strings: toml::Table = texts.iter().map(|t| (t.text.clone(), toml::Value::String(format!("Übersetzt: {}", t.text)))).collect();
    let mut file = toml::Table::new();
    file.insert("strings".into(), toml::Value::Table(strings));
    std::fs::write(folder.join("lang/de.toml"), toml::to_string(&file).unwrap()).unwrap();
    // The interface's own German (a word of it will do).
    std::fs::create_dir_all(root.join("lang")).unwrap();
    std::fs::write(root.join("lang/de.toml"), "[language]\nname = \"Deutsch\"\n\n[strings]\n\"SKIRMISH\" = \"GEFECHT\"\n").unwrap();

    // In English, without the mod.
    ta_ui::i18n::set_language("en", &[]).unwrap();
    let played_in_english = battle(&english.vfs);

    // In German, with it, as the game mounts and reads it.
    let (available, problems) = ta_vfs::mods::scan_folders(&[root.join("mods")]);
    assert!(problems.is_empty(), "{problems:?}");
    let translated = ta_vfs::mods::mount_enabled(Some(&install.root), None, &["translated".to_string()], &available);
    translated.install.as_ref().expect("the install");
    assert_eq!(translated.mods.as_ref().expect("the mod"), &vec!["translated".to_string()]);
    ta_ui::i18n::set_language("de", &[root.join("lang")]).unwrap();
    ta_ui::i18n::set_data_sources(available.iter().map(|m| m.path.clone()).collect());
    assert_eq!(ta_ui::i18n::td("Commander"), "Übersetzt: Commander", "the translations are in use");
    assert_eq!(ta_ui::i18n::t("SKIRMISH"), "GEFECHT");
    let played_in_german = battle(&translated.vfs);

    assert_eq!(played_in_english, played_in_german, "the battle, ten seconds at a time");
    let (before, after) = (ta_data::Compatibility::load(&english.vfs), ta_data::Compatibility::load(&translated.vfs));
    assert_eq!(before.network(), after.network(), "what multiplayer compares");
    assert_eq!(before.global(), after.global(), "what saved games and replays keep");
    // (The data the simulation reads is in English still.)
    let data = GameData::load(&translated.vfs);
    let commander = data.unit("ARMCOM").expect("the Arm Commander");
    assert_eq!(commander.display_name.trim(), "Commander");

    ta_ui::i18n::set_data_sources(Vec::new());
    ta_ui::i18n::set_language("en", &[]).unwrap();
    std::fs::remove_dir_all(&root).ok();
}
