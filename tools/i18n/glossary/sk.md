# Slovak (sk) glossary: TA Reborn interface

Voice: the player is addressed with "vy" (lower case), terse: "Vyberte", "Postavte", "Kliknite".
Buttons are infinitives or nouns, as in Slovak Windows (ULOŽIŤ, ZRUŠIŤ, SPÄŤ). Avoid gendered past
tense about the player (nouns or the present). Capitals stay capitals.
Placeholders are filled with nominative words: word the sentence round them ("jednotka {unit}",
"Postaviť: {unit}"). Counts: "Jednotky: {n}". Quotes „…“. Key names stay English.
Graphics levels: NÍZKA / STREDNÁ / VYSOKÁ / ULTRA / VLASTNÁ (ÚROVEŇ GRAFIKY).
Difficulties: Ľahká / Normálna / Ťažká (obtiažnosť). AI is feminine ("ťažká AI").
Large numbers: 10 000; decimal comma. Arm and Core are masculine and uninflected ("frakcia Arm").

| English | Slovenčina |
|---|---|
| Commander | veliteľ (Veliteľ) |
| metal / energy | kov / energia |
| unit / building | jednotka / budova |
| factory | továreň |
| constructor, builder | staviteľ (pl. stavitelia) |
| kbot / vehicle / aircraft | kbot (pl. kboty) / vozidlo / lietadlo (category LETECTVO) |
| hovercraft / ship / submarine | vznášadlo / loď / ponorka |
| wreck | vrak |
| reclaim | recyklovať, recyklácia |
| repair / guard / patrol | opraviť / strážiť / hliadkovať (HLIADKA) |
| attack / move | útok / presun (ZAÚTOČIŤ, PRESUNÚŤ) |
| fight (attack-move) | boj (BOJOVAŤ, útok za pochodu) |
| capture / resurrect | obsadiť / vzkriesiť |
| load / unload | naložiť / vyložiť |
| hold fire / return fire / fire at will | nestrieľať / opätovať paľbu / voľná paľba |
| hold position / maneuver / roam | držať pozíciu / manévrovať / voľný pohyb |
| self-destruct | autodeštrukcia |
| cloak / cloaked | maskovanie / zamaskovaný |
| radar / sonar / jammer | radar / sonar / rušička |
| line of sight / sight | priama viditeľnosť / dohľad |
| fog of war | vojnová hmla |
| mapped / unmapped | zmapovaná / nezmapovaná |
| skirmish | šarvátka |
| campaign / mission / briefing | kampaň / misia / inštruktáž |
| scenario / conquest | scenár / dobývanie |
| multiplayer / lobby | hra viacerých hráčov / lobby |
| host (person) / host a game / join | hostiteľ / založiť hru / pripojiť sa |
| replay / highlights | záznam / najlepšie momenty |
| saved game / autosave / quick save | uložená hra / automatické uloženie / rýchle uloženie |
| map editor / mod | editor máp / mod (pl. mody) |
| features (map) / tiles / tile set | objekty / dlaždice / sada dlaždíc |
| package | balík |
| archives / encyclopaedia | archív / encyklopédia |
| timeline / credits | kronika / tvorcovia |
| jukebox / launcher | jukebox / launcher |
| settings / options / key bindings / controls | nastavenia / možnosti / priradenie klávesov / ovládanie |
| nuke / anti-nuke | jadrová raketa / protiraketa |
| stockpile / queue / squad, group | zásoba / rad / skupina |
| ally / enemy / team | spojenec / nepriateľ / tím |
| victory / defeat | víťazstvo / porážka |
| computer player | počítačový hráč (AI) |
| D-gun | D-Gun |
| the Galactic War | Galaktická vojna |
| build power / build time | stavebný výkon / čas stavby |
| income / spending / storage | príjem / výdaje / sklad |
| health / kills / losses | zdravie / zabitia / straty |
| idle / selection / side | nečinný / výber / strana |
| career / service record / achievements / rank | kariéra / služobný záznam / úspechy / hodnosť |
| benchmark / frame rate | benchmark / snímky za sekundu |
| crash report / update | hlásenie o páde / aktualizácia |
| skin / livery | skin / lak |

## Units (crates/ta_data/src/game_words.rs)

| English | Slovenčina |
|---|---|
| Commander / Decoy Commander | Veliteľ / Falošný veliteľ |
| Kbot Lab / Adv. Kbot Lab | Laboratórium kbotov / Pokročilé laboratórium kbotov |
| Vehicle Plant / Adv. Vehicle Plant | Továreň na vozidlá / Pokročilá továreň na vozidlá |
| Aircraft Plant / Adv. Aircraft Plant | Letecká továreň / Pokročilá letecká továreň |
| Shipyard / Adv. Shipyard | Lodenica / Pokročilá lodenica |
| Hovercraft Platform / Seaplane Platform | Plošina vznášadiel / Plošina hydroplánov |
| Krogoth Gantry | Montovňa Krogothov |
| Construction Kbot, Vehicle, Aircraft, Ship, Sub, Hovercraft, Seaplane | Stavebný kbot, Stavebné vozidlo, Stavebné lietadlo, Stavebná loď, Stavebná ponorka, Stavebné vznášadlo, Stavebný hydroplán |
| Adv. Construction ... | Pokročilý/á/é stavebný/á/é ... |
| Resurrection Kbot | Kriesiaci kbot |
| Metal Extractor / Moho Mine / Underwater Metal Extractor | Ťažič kovu / Moho baňa / Podvodný ťažič kovu |
| Metal Maker / Moho Metal Maker / Floating Metal Maker | Výrobník kovu / Moho výrobník kovu / Plávajúci výrobník kovu |
| Metal Storage / Energy Storage (Underwater ...) | Sklad kovu / Sklad energie (Podvodný ...) |
| Solar Collector / Wind Generator / Tidal Generator | Solárny kolektor / Veterná turbína / Prílivová elektráreň |
| Geothermal Powerplant / Fusion Reactor / Cloakable Fusion Reactor | Geotermálna elektráreň / Fúzny reaktor / Maskovateľný fúzny reaktor |
| Underwater Fusion Plant / Fusion Power Plant / Hydration Plant | Podvodná fúzna elektráreň / Fúzna elektráreň / Zavlažovacia stanica |
| Radar Tower / Advanced Radar Tower | Radarová veža / Pokročilá radarová veža |
| Sonar Station / Advanced Sonar Station / Targeting Facility | Sonarová stanica / Pokročilá sonarová stanica / Zameriavacia stanica |
| Light Laser Tower / Torpedo Launcher / Advanced Torpedo Launcher | Ľahká laserová veža / Torpédomet / Pokročilý torpédomet |
| Dragon's Teeth / Floating Dragon's Teeth / Fortification Wall | Dračie zuby / Plávajúce dračie zuby / Obranný múr |
| Air Repair Pad / Galactic Gate / Implosion Device / Alien Beacon | Letecká opravovňa / Galaktická brána / Implózne zariadenie / Mimozemský maják |
| Mobile Artillery / Missile Frigate / Doomsday Machine / Truck | Mobilné delostrelectvo / Raketová fregata / Stroj skazy / Nákladné auto |
| Area Mine / Focused Mine / HE Area Mine / Precision Mine / Nuclear Mine | Plošná mína / Sústredená mína / Silná plošná mína / Presná mína / Jadrová mína |

## The Windows setup (`installer/texts.toml`, beside NSIS's own words)

Total Annihilation and TA Reborn are masculine ("sa nenašiel", "bol nainštalovaný"). A button named in a
sentence: "kliknite na tlačidlo Prehľadávať".

| English | Slovenčina |
|---|---|
| Setup | tento sprievodca, or left out ("Hra sa našla tu") |
| original game / your copy of Total Annihilation | pôvodná hra / vaša kópia Total Annihilation |
| shortcut / log / administrator rights | odkaz / denník / oprávnenia správcu |
| Browse / Finish / Retry / No | Prehľadávať / Dokončiť / Znova / Nie |
| Get it on Steam / Detect again | Získať na Steame / Hľadať znova |
| the launcher's Play page | stránka Hrať v launcheri |
