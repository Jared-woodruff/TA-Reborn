# Croatian (hr) glossary: TA Reborn interface

Voice: standard Croatian (ijekavian), plain enough for the whole region. The player is addressed
with "ti", terse: "Odaberi", "Izgradi", "Klikni". Buttons are imperatives or nouns, as in Croatian
Windows (SPREMI, ODUSTANI, NATRAG, ZATVORI). Avoid gendered past tense about the player (use nouns,
the present or passive: "Pobjeda", "izgubljeno"). Capitals stay capitals. Placeholders are filled
with nominative words: word the sentence round them ("jedinica {unit}", "Izgradi: {unit}").
Counts: "Jedinice: {n}". Quotes „…“. Key names stay English. Decimal comma, thousands 10 000.
Graphics levels: NISKA / SREDNJA / VISOKA / ULTRA / PRILAGOĐENA (razina grafike).
Difficulties: Lako / Normalno / Teško. AI = računalni igrač (AI).

| English | Hrvatski |
|---|---|
| Commander | zapovjednik (Zapovjednik) |
| metal / energy | metal / energija |
| unit / building | jedinica / građevina |
| factory | tvornica |
| constructor, builder | graditelj |
| kbot / vehicle / aircraft | kbot (pl. kboti) / vozilo / zrakoplov |
| hovercraft / ship / submarine | lebdjelica / brod / podmornica |
| wreck | olupina |
| reclaim | reciklirati, recikliranje |
| repair / guard / patrol | popraviti / čuvati / patrola |
| attack / move | napad / kretanje (NAPADNI, IDI) |
| fight (attack-move) | borba (napad u pokretu) |
| capture / resurrect | zauzeti / oživjeti |
| load / unload | ukrcati / iskrcati |
| hold fire / return fire / fire at will | ne pucaj / uzvrati vatru / slobodna paljba |
| hold position / maneuver / roam | drži položaj / manevriraj / slobodno kretanje |
| self-destruct | samouništenje |
| cloak / cloaked | maskiranje / maskiran |
| radar / sonar / jammer | radar / sonar / ometač |
| line of sight / sight | vidno polje / vidokrug |
| fog of war | ratna magla |
| mapped / unmapped | kartirano / nekartirano |
| skirmish | okršaj |
| campaign / mission / briefing | kampanja / misija / brifing |
| scenario / conquest | scenarij / osvajanje |
| multiplayer / lobby | više igrača / predvorje |
| host / join | pokreni igru (domaćin) / pridruži se |
| replay / highlights | snimka / najbolji trenuci |
| saved game / autosave | spremljena igra / automatsko spremanje |
| map / map editor / mod | karta / uređivač karata / mod (pl. modovi) |
| features (map) / tiles / tile set | objekti / pločice / skup pločica |
| archives / encyclopaedia | arhiva / enciklopedija |
| timeline / credits | kronologija / zasluge |
| jukebox / launcher | jukebox / pokretač |
| settings / options / key bindings / controls | postavke / opcije / tipkovni prečaci / upravljanje |
| nuke / anti-nuke | nuklearni projektil / protunuklearna obrana |
| stockpile / queue / squad, group | zaliha / red / skupina |
| ally / enemy / team | saveznik / neprijatelj / tim |
| victory / defeat | pobjeda / poraz |
| computer player | računalni igrač (AI) |
| D-gun | D-Gun |
| the Galactic War | Galaktički rat |
| Arm / Core | Arm / Core (strana Arm, strana Core; "snage Arma", "snage Corea") |
| build power / build time | snaga gradnje / vrijeme gradnje |
| income / spending / storage | prihod / potrošnja / skladište |
| health / kills / losses | zdravlje / uništeno / gubici |
| idle / selection / side | besposlen / odabir / strana |
| career / service record / achievements / rank | karijera / vojni dosje / postignuća / čin |
| benchmark / frames a second | benchmark / sličica u sekundi |
| crash report / update | izvješće o rušenju / ažuriranje |
| skin / livery | skin / bojanje |

## Units (crates/ta_data/src/game_words.rs)

| English | Hrvatski |
|---|---|
| Commander / Decoy Commander | Zapovjednik / Lažni zapovjednik |
| Kbot Lab / Adv. Kbot Lab | Laboratorij za kbote / Napredni laboratorij za kbote |
| Vehicle Plant / Adv. Vehicle Plant | Tvornica vozila / Napredna tvornica vozila |
| Aircraft Plant / Adv. Aircraft Plant | Tvornica zrakoplova / Napredna tvornica zrakoplova |
| Shipyard / Adv. Shipyard | Brodogradilište / Napredno brodogradilište |
| Hovercraft Platform / Seaplane Platform | Platforma za lebdjelice / Platforma za hidroavione |
| Krogoth Gantry | Dok za Krogotha |
| Construction Kbot / Vehicle / Aircraft / Ship / Hovercraft / Seaplane | Građevinski kbot / Građevinsko vozilo / Građevinski zrakoplov / Građevinski brod / Građevinska lebdjelica / Građevinski hidroavion |
| Adv. Construction ... / Advanced Construction Sub | Napredni građevinski ... / Napredna građevinska podmornica |
| Resurrection Kbot | Kbot oživljavač |
| Metal Extractor / Moho Mine / Underwater Metal Extractor | Ekstraktor metala / Moho rudnik / Podvodni ekstraktor metala |
| Metal Maker / Moho Metal Maker / Floating Metal Maker | Pretvarač metala / Moho pretvarač metala / Plutajući pretvarač metala |
| Metal Storage / Energy Storage | Skladište metala / Skladište energije |
| Solar Collector / Wind Generator / Tidal Generator | Solarni kolektor / Vjetrogenerator / Generator plime |
| Geothermal Powerplant / Fusion Reactor / Fusion Power Plant | Geotermalna elektrana / Fuzijski reaktor / Fuzijska elektrana |
| Radar Tower / Sonar Station / Targeting Facility | Radarski toranj / Sonarna postaja / Središte za ciljanje |
| Light Laser Tower / Torpedo Launcher | Laki laserski toranj / Lanser torpeda |
| Dragon's Teeth / Fortification Wall | Zmajevi zubi / Obrambeni zid |
| Air Repair Pad / Galactic Gate | Platforma za popravak zrakoplova / Galaktička vrata |
| Implosion Device / Alien Beacon | Implozijska naprava / Izvanzemaljski odašiljač |
| Mobile Artillery / Missile Frigate / Doomsday Machine / Truck | Mobilno topništvo / Raketna fregata / Stroj sudnjeg dana / Kamion |
| Area / Focused / HE Area / Precision / Nuclear Mine | Prostorna / Usmjerena / Razorna prostorna / Precizna / Nuklearna mina |
| Destroyer (ship) | Razarač |

## The Windows setup (`installer/texts.toml`, beside NSIS's own words)

Here, as NSIS does and unlike the game, the reader is "Vi" with capitals ("Vaše računalo", "Odaberite"). Total
Annihilation and TA Reborn are masculine ("nije pronađen", "TA Reborna").

| English | Hrvatski |
|---|---|
| Setup | ovaj čarobnjak, or left out ("Igra je pronađena ovdje") |
| original game / your copy of Total Annihilation | izvorna igra / Vaš primjerak igre Total Annihilation |
| shortcut / log / administrator rights / uninstall | prečac / zapisnik / administratorska prava / ukloni, uklanjanje |
| Browse / Finish / Retry / No | Pregledaj / Kraj / Pokušaj ponovo / Ne |
| Get it on Steam / Detect again | Nabavi na Steamu / Potraži ponovno |
| the launcher's Play page | stranica Igraj u pokretaču |
