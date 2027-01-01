# Czech (cs) glossary: TA Reborn interface

Voice: the player is addressed with "vy" (lower case), terse: "Vyberte", "Postavte", "Klikněte".
Buttons are infinitives or nouns, as in Czech Windows (ULOŽIT, ZRUŠIT, ZPĚT). Avoid gendered past
tense about the player (use "Máte vyhráno", nouns or the present). Capitals stay capitals.
Placeholders are filled with nominative words: word the sentence round them ("jednotka {unit}",
"Postavit: {unit}"). Counts: "Jednotky: {n}". Quotes „…“. Key names stay English.
Graphics levels: NÍZKÁ / STŘEDNÍ / VYSOKÁ / ULTRA / VLASTNÍ (ÚROVEŇ GRAFIKY).
Difficulties: Lehká / Normální / Těžká (obtížnost). AI is feminine ("těžká AI").
Large numbers: 10 000; decimal comma.

| English | Čeština |
|---|---|
| Commander | velitel (Velitel) |
| metal / energy | kov / energie |
| unit / building | jednotka / budova |
| factory | továrna |
| constructor, builder | stavitel |
| kbot / vehicle / aircraft | kbot (pl. kboty) / vozidlo / letoun (category LETECTVO) |
| hovercraft / ship / submarine | vznášedlo / loď / ponorka |
| wreck | vrak |
| reclaim | recyklovat, recyklace |
| repair / guard / patrol | opravit / chránit / hlídkovat (HLÍDKA) |
| attack / move | útok / pohyb (ZAÚTOČIT, PŘESUNOUT) |
| fight (attack-move) | boj (BOJOVAT, útok za pochodu) |
| capture / resurrect | obsadit / vzkřísit |
| load / unload | naložit / vyložit |
| hold fire / return fire / fire at will | nestřílet / opětovat palbu / volná palba |
| hold position / maneuver / roam | držet pozici / manévrovat / volný pohyb |
| self-destruct | autodestrukce |
| cloak / cloaked | maskování / maskovaný |
| radar / sonar / jammer | radar / sonar / rušička |
| line of sight / sight | přímá viditelnost / dohled |
| fog of war | válečná mlha |
| mapped / unmapped | zmapovaná / nezmapovaná |
| skirmish | potyčka |
| campaign / mission / briefing | kampaň / mise / instruktáž |
| scenario / conquest | scénář / dobývání |
| multiplayer / lobby | hra více hráčů / lobby |
| host (person) / host a game / join | hostitel / založit hru / připojit se |
| replay / highlights | záznam / nejlepší momenty |
| saved game / autosave / quick save | uložená hra / automatické uložení / rychlé uložení |
| map editor / mod | editor map / mod (pl. mody) |
| features (map) / tiles / tile set | objekty / dlaždice / sada dlaždic |
| package | balíček |
| archives / encyclopaedia | archiv / encyklopedie |
| timeline / credits | kronika / tvůrci |
| jukebox / launcher | jukebox / launcher |
| settings / options / key bindings / controls | nastavení / možnosti / klávesové zkratky / ovládání |
| nuke / anti-nuke | jaderná raketa / protiraketa |
| stockpile / queue / squad, group | zásoba / fronta / skupina |
| ally / enemy / team | spojenec / nepřítel / tým |
| victory / defeat | vítězství / porážka |
| computer player | počítačový hráč (AI) |
| D-gun | D-Gun |
| the Galactic War | Galaktická válka |
| build power / build time | stavební výkon / doba stavby |
| income / spending / storage | příjem / výdaje / sklad |
| health / kills / losses | zdraví / zabití / ztráty |
| idle / selection / side | nečinný / výběr / strana |
| career / service record / achievements / rank | kariéra / služební záznam / úspěchy / hodnost |
| benchmark / frame rate | benchmark / snímky za sekundu |
| crash report / update | hlášení o pádu / aktualizace |
| skin / livery | skin / lakování |

## Units (crates/ta_data/src/game_words.rs)

| English | Čeština |
|---|---|
| Commander / Decoy Commander | Velitel / Falešný velitel |
| Kbot Lab / Adv. Kbot Lab | Laboratoř kbotů / Pokročilá laboratoř kbotů |
| Vehicle Plant / Adv. Vehicle Plant | Továrna na vozidla / Pokročilá továrna na vozidla |
| Aircraft Plant / Adv. Aircraft Plant | Letecká továrna / Pokročilá letecká továrna |
| Shipyard / Adv. Shipyard | Loděnice / Pokročilá loděnice |
| Hovercraft Platform / Seaplane Platform | Platforma vznášedel / Platforma hydroplánů |
| Krogoth Gantry | Jeřáb Krogothu |
| Construction Kbot (Vehicle, Aircraft, Ship, Sub, Hovercraft, Seaplane) | Stavební kbot (Stavební vozidlo, letoun, loď, ponorka, vznášedlo, hydroplán) |
| Adv. Construction ... | Pokročilý/á/é stavební ... |
| Resurrection Kbot | Křísicí kbot |
| Metal Extractor / Moho Mine / Underwater Metal Extractor | Těžič kovu / Moho důl / Podvodní těžič kovu |
| Metal Maker / Moho Metal Maker / Floating Metal Maker | Výrobník kovu / Moho výrobník kovu / Plovoucí výrobník kovu |
| Metal Storage / Energy Storage | Sklad kovu / Zásobník energie |
| Solar Collector / Wind Generator / Tidal Generator | Solární kolektor / Větrná elektrárna / Přílivová elektrárna |
| Geothermal Powerplant / Fusion Reactor | Geotermální elektrárna / Fúzní reaktor |
| Radar Tower / Sonar Station / Targeting Facility | Radarová věž / Sonarová stanice / Zaměřovací středisko |
| Light Laser Tower / Torpedo Launcher | Lehká laserová věž / Torpédomet |
| Dragon's Teeth / Fortification Wall | Dračí zuby / Opevňovací zeď |
| Air Repair Pad / Galactic Gate | Opravárenská plošina / Galaktická brána |
| Implosion Device / Alien Beacon | Implozní zařízení / Mimozemský maják |
| Mobile Artillery / Missile Frigate / Doomsday Machine / Truck | Mobilní dělostřelectvo / Raketová fregata / Stroj zkázy / Nákladní vůz |
| Area / Focused / HE Area / Precision / Nuclear Mine | Plošná / Směrová / Plošná trhavá / Přesná / Jaderná mina |
| Destroyer (ship) | Torpédoborec |

## The Windows setup (`installer/texts.toml`, beside NSIS's own words)

Total Annihilation is feminine ("byla nalezena"), TA Reborn masculine ("byl nainstalován"). A button named in
a sentence: "klikněte na tlačítko Procházet".

| English | Čeština |
|---|---|
| Setup | tento průvodce, or left out ("Hra byla nalezena zde") |
| original game / your copy of Total Annihilation | původní hra / vaše kopie Total Annihilation |
| shortcut / log / administrator rights | zástupce / protokol / oprávnění správce |
| Browse / Finish / Retry / No | Procházet / Dokončit / Opakovat / Ne |
| Get it on Steam / Detect again | Získat na Steamu / Hledat znovu |
| the launcher's Play page | stránka Hrát v launcheru |
