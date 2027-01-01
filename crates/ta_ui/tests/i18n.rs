//! Switching the interface's language. The language is the whole process's, so this test runs
//! in a process of its own: among the library's unit tests, which run side by side on threads
//! of one process and read their text in English, it turned some of their text into the test
//! language's or the pseudo-language's while it ran ("[2 / 10 h]" for "2 / 10 h"). One test,
//! its cases in order, for the same reason.

use std::sync::Arc;

use ta_ui::i18n::{PSEUDO_CODE, generation, language, languages, letters, of_map, set_language, t, tf, upper, upper_name};
use ta_ui::theme::{self, Weight};

/// How wide a title is in `ctx`, by the letters it is set in.
fn title(ctx: &egui::Context) -> f32 {
    let mut wide = 0.0;
    // (Twice: the fonts of another language are put in at the start of the frame after.)
    for _ in 0..2 {
        ctx.run_ui(Default::default(), |ui| wide = ui.painter().layout_no_wrap("SKIRMISH".to_owned(), theme::display(30.0), egui::Color32::WHITE).size().x).drop_without_applying_deltas();
    }
    wide
}

#[test]
fn languages_translate_and_fall_back_to_english() {
    let dir = std::env::temp_dir().join(format!("ta_ui_i18n_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("xx.toml"), "[language]\nname = \"Test\"\n[strings]\n\"SKIRMISH\" = \"GEFECHT\"\n\"{n} units\" = \"{n} Einheiten\"\n\"EMPTY\" = \"\"\n").unwrap();
    std::fs::write(dir.join("template.toml"), "[strings]\n").unwrap();
    let dirs = vec![dir.clone()];
    let langs = languages(&dirs);
    assert_eq!(langs[0].0, "en");
    assert!(langs.iter().any(|(c, n)| c == "xx" && n == "Test"));
    assert!(!langs.iter().any(|(c, _)| c == "template"));

    set_language("xx", &dirs).unwrap();
    assert_eq!(t("SKIRMISH"), "GEFECHT");
    assert_eq!(t("CAMPAIGN"), "CAMPAIGN");
    assert_eq!(t("EMPTY"), "EMPTY");
    assert_eq!(tf("{n} units", &[("n", &12)]), "12 Einheiten");
    assert_eq!(language(), "xx");

    // Set again as it was, nothing has changed, nor is a word of it kept twice; with other words, it has.
    let (now, word) = (generation(), t("SKIRMISH").as_ptr());
    assert!(now > 0);
    set_language("xx", &dirs).unwrap();
    assert_eq!((generation(), t("SKIRMISH").as_ptr()), (now, word));
    std::fs::write(dir.join("xx.toml"), "[language]\nname = \"Test\"\n[strings]\n\"SKIRMISH\" = \"PLÄNKELEI\"\n").unwrap();
    set_language("xx", &dirs).unwrap();
    assert!(generation() > now && t("SKIRMISH") == "PLÄNKELEI");

    // The letters it is written in: those that stand in it often, small and capital, not one in a name here and there (ø), nor a
    // letter that has no capital of its own (ß's is two); Chinese has faces of its own.
    let often = |letters: &str| (0..12).map(|k| format!("\"word {k}\" = \"{letters}\"\n")).collect::<String>();
    std::fs::write(dir.join("yy.toml"), format!("[language]\nname = \"Letters\"\n[strings]\n{}\"a name\" = \"Bjørn\"\n", often("äß 战 e"))).unwrap();
    set_language("yy", &dirs).unwrap();
    assert_eq!(letters(), ['Ä', 'ß', 'ä']);
    // A menu theme's titles are in its own letters in a language that is written in letters it has, and in the interface's own in
    // one it cannot write (Georgian here): not in both.
    let ctx = egui::Context::default();
    theme::install(&ctx);
    let ours = title(&ctx);
    let face = Arc::new(theme::ui_face(Weight::Regular).to_vec());
    assert!(theme::set_letters(&ctx, Some(&face)));
    let theirs = title(&ctx);
    assert!((theirs - ours).abs() > 1.0, "{theirs} and {ours}: the same letters");
    std::fs::write(dir.join("zz.toml"), format!("[language]\nname = \"Others\"\n[strings]\n{}", often("ა"))).unwrap();
    set_language("zz", &dirs).unwrap();
    assert_eq!((letters(), title(&ctx)), (vec!['ა', 'Ა'], ours));
    set_language("yy", &dirs).unwrap();
    assert_eq!(title(&ctx), theirs, "back in one it can");

    // A name in capitals: a word of ours as the language writes them, anyone else's name with its own i in Turkish.
    std::fs::write(dir.join("tr.toml"), "[language]\nname = \"Türkçe\"\n[strings]\n\"Digital\" = \"Dijital\"\n").unwrap();
    std::fs::write(dir.join("el.toml"), "[language]\nname = \"Ελληνικά\"\n[strings]\n\"Reborn\" = \"Αναγέννηση\"\n").unwrap();
    set_language("tr", &dirs).unwrap();
    assert_eq!((upper("gemi").as_str(), upper_name(t("Digital")).as_str(), upper_name("Timberline").as_str()), ("GEMİ", "DİJİTAL", "TIMBERLINE"));
    set_language("el", &dirs).unwrap();
    assert_eq!((upper_name(t("Reborn")).as_str(), upper_name("Timberline").as_str()), ("ΑΝΑΓΕΝΝΗΣΗ", "TIMBERLINE"));
    // What a map says of itself, with how many it is for: one sentence after the other as the language writes them.
    let dunes = ta_data::game_words::OWN_MAPS.iter().find(|words| words.starts_with("A sea of dunes")).unwrap();
    std::fs::write(dir.join("ja.toml"), format!("[language]\nname = \"日本語\"\n[strings]\n\"{dunes}\" = \"砂丘の海。\"\n\"Up to {{n}} players.\" = \"最大{{n}}人。\"\n")).unwrap();
    std::fs::write(dir.join("de.toml"), format!("[language]\nname = \"Deutsch\"\n[strings]\n\"{dunes}\" = \"Ein Dünenmeer.\"\n\"Up to {{n}} players.\" = \"Bis zu {{n}} Spieler.\"\n")).unwrap();
    for (code, said) in [("ja", "砂丘の海。最大4人。"), ("de", "Ein Dünenmeer. Bis zu 4 Spieler.")] {
        set_language(code, &dirs).unwrap();
        assert_eq!(of_map(&format!("{dunes} Up to 4 players.")), said);
    }

    set_language(PSEUDO_CODE, &dirs).unwrap();
    assert_eq!(t("CAMPAIGN"), "[CÁMPÁÍGN]");
    assert_eq!(tf("Range {range}", &[("range", &300)]), "[Rángé 300]");

    assert!(set_language("nope", &dirs).is_err());
    assert_eq!(t("SKIRMISH"), "SKIRMISH");
    set_language("", &dirs).unwrap();
    assert_eq!(language(), "");
    let _ = std::fs::remove_dir_all(&dir);
}
