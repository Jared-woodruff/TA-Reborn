//! The game's data in the player's language, as the mods in play translate it (`td`), apart from
//! the interface's own languages (`t`). In a process of its own, its cases in order, as
//! tests/i18n.rs: the language is the whole process's.

use ta_ui::i18n::{PSEUDO_CODE, data_generation, set_data_sources, set_game_words, set_language, t, td};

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

    // Without a mod's word for it: the interface's own for the original's plain words, the data's
    // Destroyer by another than the achievement's; then what the original's files say themselves,
    // read once for each language; then the English.
    write("interface/de.toml", "[language]\nname = \"Deutsch\"\n[strings]\n\"Metal Extractor\" = \"Metallextraktor\"\n\"Destroyer\" = \"Zerstörer!\"\n\"Destroyer (ship)\" = \"Zerstörer\"\n");
    let read = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let times = read.clone();
    set_game_words(Some(std::sync::Arc::new(move |code: &str| {
        times.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let words = |list: &[(&str, &str)]| list.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        if code == "de" { words(&[("Metal Extractor", "Metallförderer"), ("Zipper", "Reißer"), ("Commander", "Führer")]) } else { words(&[]) }
    })));
    set_language("de", &dirs).unwrap();
    assert_eq!((td("Metal Extractor"), t("Metal Extractor")), ("Metallextraktor", "Metallextraktor"), "a button and a sentence say the same");
    assert_eq!((td("Destroyer"), t("Destroyer")), ("Zerstörer", "Zerstörer!"));
    assert_eq!((td("Zipper"), td("Commander"), td("Peewee")), ("Reißer", "Führer", "Peewee"));
    set_data_sources(mods.clone());
    assert_eq!(td("Commander"), "Befehlshaber", "a mod's word before the original's");
    set_language("de", &dirs).unwrap();
    assert_eq!(read.load(std::sync::atomic::Ordering::Relaxed), 1, "the files are read once, however often the language is set");
    set_language("fr", &dirs).unwrap();
    assert_eq!((td("Metal Extractor"), td("Zipper")), ("Metal Extractor", "Zipper"));

    // The pseudo-language marks what the interface has words for; the rest of the data stays as it is.
    set_language(PSEUDO_CODE, &dirs).unwrap();
    assert_eq!((td("Metal Extractor"), td("Zipper")), ("[Métál Éxtráctór]", "Zipper"));
    set_language("", &dirs).unwrap();
    assert_eq!((td("Commander"), td("Destroyer")), ("Commander", "Destroyer"));
    let _ = std::fs::remove_dir_all(&root);
}
