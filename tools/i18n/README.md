# Translating the interface

The languages in `lang/` were machine-translated, one language per agent, from the template
(`lang/template.toml`, which `ta-tools i18n lang` writes from the sources). These scripts
(plain Python 3.11+) do the bookkeeping; `BRIEF.md` is what a translator is given, and
`glossary/<code>.md` the terms each language chose.

**New strings** (after changing interface text):

1. `./target/release/ta-tools i18n lang` adds them to every language, empty (they show in
   English meanwhile). It ends with the texts the sources still have that nothing it knows
   translates any more, if there are any: they would be shown in English from then on.
2. `python tools/i18n/topup.py` writes them to `scratch/i18n/chunks/topup.toml`, each with a
   number.
3. One translator per language, given `BRIEF.md`, writes `scratch/i18n/<code>/topup.toml` (the
   numbers with the translations) and runs `python tools/i18n/merge.py <code> "<name>"` until it
   is clean. Merging keeps the translations already in `lang/<code>.toml`, and lists what looks
   wrong (left in English, capitals lost, too long for a button).
4. `ta-tools i18n lang` again (it puts the template's source-file comments back), then look
   at the screens: `TA_LANG=<code>` with `--screenshot`, and `TA_I18N_MISSING=1` to log text
   shown without a translation.

**The same words, the same translation.** The English is the key, so two places that say the
same words share what a language says there. Where a word means two things (SHARE a score,
SHARE metal with an ally; Clear a search, Clear weather) other languages have two words for
it: give one of the places other English words. Look too at what a button that was there
already is said of now: Portuguese and Italian may have turned it to agree with an update,
and here it is a mod.

**A new language:** `python tools/i18n/split.py` writes the whole template to
`scratch/i18n/chunks/chunk_NN.toml` (250 strings each, numbered); the translator writes the
glossary first, then every chunk, and the language's `name` (in its own words) goes to `merge.py`.
Then its code goes into `ta_data::lang::LANGUAGES`, its way with numbers and capitals into
`ta_ui::i18n` (`grouped`, `decimal`, `upper`), and it is there: in the launcher's and the game's
lists, for the mods' files, in the tests that run in every language. The interface's fonts cover
Latin, Greek and Cyrillic (Sofia Sans; not Vietnamese) and Chinese, Japanese and Korean (Windows'
own); right-to-left scripts (Arabic, Hebrew) are beyond egui for now.
