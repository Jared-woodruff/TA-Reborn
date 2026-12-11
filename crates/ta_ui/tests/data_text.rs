//! The game's data in the player's language, as the mods in play translate it (`td`), apart from
//! the interface's own languages (`t`). In a process of its own, its cases in order, as
//! tests/i18n.rs: the language is the whole process's.

use ta_ui::i18n::{PSEUDO_CODE, data_generation, set_data_sources, set_language, t, td};

#[test]
fn mods_translate_the_data_and_never_the_interface() {
    let root = std::env::temp_dir().join(format!("ta_ui_data_text_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let write = |path: &str, text: &str| {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    // The interface's German, and two mods' (the later's named in capitals).
    write("interface/de.toml", "[language]\nname = \"Deutsch\"\n[strings]\n\"SKIRMISH\" = \"GEFECHT\"\n");
    write("first/lang/de.toml", "[strings]\n\"Commander\" = \"Kommandant\"\n\"Light Laser\" = \"Leichter Laser\"\n\"SKIRMISH\" = \"GEKAPERT\"\n\"CAMPAIGN\" = \"GEKAPERT\"\n");
    write("second/Lang/DE.toml", "[strings]\n\"Commander\" = \"Befehlshaber\"\n");
    // (One folder, named in capitals: on a file system that tells case apart, `Lang` and `lang`
    // would be two, and a mod's translations are in one.)
    write("second/Lang/fr.toml", "[strings]\n\"Commander\" = \"Commandant\"\n");
    let dirs = vec![root.join("interface")];
    let mods = vec![root.join("first"), root.join("second")];

    // In English, nothing is translated.
    set_data_sources(mods.clone());
    assert_eq!(td("Commander"), "Commander");

    // German: the data as the mods give it, the later mod's where two do; the interface its own.
    let before = data_generation();
    set_language("de", &dirs).unwrap();
    assert!(data_generation() > before, "a change of language is one of the data's too");
    assert_eq!(td("Commander"), "Befehlshaber", "the later mod in the load order wins");
    assert_eq!(td("Light Laser"), "Leichter Laser");
    assert_eq!(td(" Commander "), "Befehlshaber", "looked up as shown, trimmed");
    assert_eq!(td("Peewee"), "Peewee", "untranslated data reads in English");
    assert_eq!(t("SKIRMISH"), "GEFECHT", "a mod never changes the interface's text");
    assert_eq!(t("CAMPAIGN"), "CAMPAIGN", "nor gives the interface text it lacks");
    assert_eq!(t("Commander"), "Commander", "nor does the interface's catalogue hold the mods' strings");

    // Another language at once, from the same mods.
    set_language("fr", &[]).unwrap_err();
    assert_eq!(td("Commander"), "Commander", "French unavailable: the interface is in English, and so is the data");
    write("interface/fr.toml", "[language]\nname = \"Français\"\n[strings]\n");
    set_language("fr", &dirs).unwrap();
    assert_eq!(td("Commander"), "Commandant");

    // The mods in play changed: their translations with them.
    set_data_sources(vec![root.join("first")]);
    assert_eq!(td("Commander"), "Commander", "the first mod has no French");
    set_language("de", &dirs).unwrap();
    assert_eq!(td("Commander"), "Kommandant");
    set_data_sources(Vec::new());
    assert_eq!(td("Commander"), "Commander", "no mods, no translations");

    // The pseudo-language marks the interface's text; the data stays as it is.
    set_data_sources(mods);
    set_language(PSEUDO_CODE, &dirs).unwrap();
    assert_eq!(td("Commander"), "Commander");
    set_language("", &dirs).unwrap();
    assert_eq!(td("Commander"), "Commander");
    let _ = std::fs::remove_dir_all(&root);
}
