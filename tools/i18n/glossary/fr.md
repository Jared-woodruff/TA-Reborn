# French (fr) glossary: TA Reborn

Conquest progression: campaign journal = journal; transport berth = place de transport;
veteran berth = place de vétéran; deploy = déployer; in reserve = en réserve.
Compatibility playback = lecture de compatibilité.

Typography: no-break space (U+00A0) before `:` `;` `?` `!` and inside « », and as the
thousands separator (15 000). Exception: the classic panel's lines drawn in TA's bitmap font
(`hud_classic.rs` "Kills: {n}", "Losses: {n}", "Units: {n}...") use a plain space.
Player addressed as "vous". Buttons/captions in capitals keep accents (É, À, Ç).
Map names and unit names that are names (Peewee, Krogoth...) stay in English; units named by what
they are are translated (the table at the end). "l'unité {unit}" avoids le/la/l' before a unit name.

| English | French |
|---|---|
| Commander | Commandant |
| metal / energy | métal / énergie |
| unit | unité |
| building | bâtiment |
| factory | usine |
| constructor, builder | constructeur |
| kbot | kbot |
| vehicle | véhicule |
| aircraft | avion (tab AVIONS) |
| hovercraft (HOVER tab) | aéroglisseur (AÉROGL.) |
| ship / submarine | navire / sous-marin |
| wreck | épave |
| reclaim | récupérer / récupération |
| repair / mend | réparer |
| guard | protéger |
| patrol | patrouiller / patrouille |
| attack | attaquer |
| fight (attack-move) | combattre (attaque en mouvement); classic button COMBAT |
| force fire | tir forcé |
| hold fire / return fire / fire at will | cessez-le-feu / riposte / tir à volonté |
| fire orders / move orders | ordres de tir / ordres de mouvement |
| hold position / maneuver / roam | tenir position / manœuvre / libre |
| self-destruct | autodestruction (classic short: AUTO-D) |
| cloak / decloak / cloaked | camoufler / se découvrir / camouflé |
| radar / sonar / jammer | radar / sonar / brouilleur |
| line of sight | ligne de vue |
| fog of war | brouillard de guerre |
| mapped / unmapped | cartographiée / non cartographiée |
| skirmish | escarmouche |
| campaign / mission | campagne / mission |
| briefing | briefing |
| scenario | scénario |
| conquest | conquête |
| multiplayer | multijoueur |
| lobby | salon |
| host / join | héberger (hôte) / rejoindre |
| spectator | spectateur |
| replay | replay |
| highlights | temps forts |
| saved game / save | partie sauvegardée / sauvegarde |
| autosave / quick save | sauvegarde auto / sauvegarde rapide |
| map editor | éditeur de cartes |
| mod / load order | mod / ordre de chargement |
| package (a mod's download, as the launcher installs it) | paquet (a map pack stays pack de cartes) |
| the game passes this one over (a later definition it ignores: the mod check) | le jeu ignore cette définition |
| archives | archives |
| encyclopaedia | encyclopédie |
| timeline | chronologie |
| credits | crédits |
| jukebox | juke-box |
| launcher | lanceur |
| settings / options | paramètres / options |
| controls / key bindings | commandes / touches |
| nuke / anti-nuke | missile nucléaire / antinucléaire |
| stockpile | stock |
| transport, load / unload | transport, charger / décharger |
| queue | file (d'attente), mettre en file |
| control group / squad | groupe (de contrôle) / escouade |
| ally / enemy / team | allié / ennemi / équipe |
| victory / defeat | victoire / défaite |
| computer player (AI) | joueur ordinateur (IA) |
| Easy / Normal / Hard (MEDIUM) | Facile / Normal / Difficile (MOYEN) |
| D-gun | D-gun (canon désintégrateur) |
| the Galactic War | la Guerre galactique |
| Arm / Core | l'Arm / le Core (never translated) |
| extractor / metal deposit (spot) | extracteur / gisement de métal |
| storage / income / spending | stockage / revenu / dépense |
| build power | puissance de construction |
| build time | temps de construction; caption DURÉE (as the classic panel's "Durée {time}") |
| wave | vague |
| veteran ranks Recruit / Veteran / Hardened / Elite | Recrue / Vétéran / Aguerri / Élite |
| kills (count) / KILLS header | destructions / DÉTRUITES |
| losses | pertes |
| idle | inactif (with a noun), au repos (bare status/count) |
| cheats | triches / codes de triche |
| wallpaper / screenshot | fond d'écran / capture d'écran |
| photo mode | mode photo |
| Perspective (mode) | Perspective |
| tile / tile set | tuile / jeu de tuiles |
| start position | position de départ |
| feature (map) | élément de décor |
| sea level | niveau de la mer |
| health bars | barres de vie |
| health | santé (caption SANTÉ) |
| graphics level | niveau graphique |
| ray tracing | ray tracing |
| SAVE (editor button, 84 px) / SAVED (saved-game tag, 62 px) / UNSAVED | SAUVER (ENREGISTRER needs ~95 px) / SAUVÉE / NON SAUVÉE |
| REPLAY (briefing button, replay caption, tag) | REPLAY |
| ON / OFF (unit power button; OFF is also settings toggles) | ACTIVÉ / DÉSACTIVÉ |
| LOCKED / NEXT / DONE (mission list) | BLOQUÉ / SUIVANT / TERMINÉ |
| instant build (cheat) | construction éclair |
| patterning (lore) | transfert (de conscience) |
| nanolathe (lore) | nanolathe (kept) |
| race (mod catalogue) | race |
| gunship | hélicoptère de combat |
| rescan / re-scan | ACTUALISER |
| Escape / Esc (key names) | kept in English, as the brief asks |
| graphics levels LOW / MEDIUM / HIGH / ULTRA / CUSTOM | BAS / MOYEN / ÉLEVÉ / ULTRA / PERSO. (hints: "Le niveau bas") |
| galaxy size SMALL / MEDIUM / LARGE (LARGE is also the photo size) | PETIT / MOYEN / GRAND (masculine, as the shared MOYEN) |
| conquest opposition RELAXED / STANDARD / HARD | DÉTENDU / STANDARD / DIFFICILE |
| resign | abandonner (REALLY RESIGN?: VRAIMENT ABANDONNER ?) |
| scenario kinds SURVIVE / ENDLESS / HOLD / ESCORT / STRIKE / AGAINST THE CLOCK / RACE | SURVIE / SANS FIN / CONTRÔLE / ESCORTE / FRAPPE / CONTRE LA MONTRE / COURSE |
| gamepad stick / D-pad / (hold) | stick / croix directionnelle / (maintenir) |
| engine orders FULL AHEAD / HALF AHEAD / ASTERN | AVANT TOUTE / AVANT DEMIE / EN ARRIÈRE |
| stats headers METAL / ENERGY MADE, SPENT | MÉTAL / ÉNERGIE PROD., DÉP. (the table already overflows its 720 px) |
| {n} min / h / days ago | il y a {n} min / h / j (j reads for any count) |
| Recycle Bin (Windows' own name) | Corbeille |
| crash report | rapport de plantage |
| changelog / WHAT'S NEW | journal des modifications / NOUVEAUTÉS |
| update / UPDATE NOW / INSTALL NOW | mise à jour / METTRE À JOUR / INSTALLER (GET THE UPDATE is also METTRE À JOUR) |
| header pill UPDATE v{version} / UPDATING TO v{version} | v{version} DISPONIBLE / PASSAGE EN v{version} (kept short: the header is crowded) |
| VERSION {version} IS OUT (title) / "is out" in sentences | VERSION {version} DISPONIBLE / est sortie |
| READY (the update, over its progress bar) | PRÊTE (agrees with la version / la mise à jour) |
| release (a published version) | version (version publiée) |
| Setup (TA Reborn's installer), its setup file | programme d'installation (another program's installer: installateur, as GOG's) |
| the download (the file) | le fichier téléchargé |
| list of SHA-256 sums (checksum list) | liste des sommes SHA-256 (SHA-256 and curl kept) |
| free software | logiciel libre |
| GNU General Public License, version 3 or any later version | Licence publique générale GNU (GNU GPL), version 3 ou toute version ultérieure (the FSF's French name) |
| benchmark (nav, page title, the game's plate) | benchmark (m.), BENCHMARK (BANC D'ESSAI reads oddly as an event: "pendant le benchmark") |
| RUN BENCHMARK / RUN AGAIN / MEASURING / NOT RUN YET | LANCER LA MESURE / RELANCER / MESURE EN COURS / PAS ENCORE LANCÉ (LANCER LE BENCHMARK overflows the 180 px button; LANCER LE TEST would read as the settings test) |
| a run of the benchmark / EARLIER RUNS / THE RUN IN TIME | passage / PASSAGES PRÉCÉDENTS / LE PASSAGE AU FIL DU TEMPS |
| SCORED {when} | ÉVALUÉ {when} (ÉVALUÉ IL Y A 19 MIN, ÉVALUÉ HIER) |
| SINCE {when} (the change since the run before) | PAR RAPPORT À {when} (PAR RAPPORT À HIER, PAR RAPPORT À IL Y A 2 J: "depuis il y a" is avoided) |
| much the same (a change under 1%) / The run before scored {score} | quasi inchangé / Le passage précédent a obtenu {score} |
| OPEN REPORT FILE (opens the run's JSON; two buttons share 45% of the row) | OUVRIR LE FICHIER (its tooltip names the file) |
| its slowest frames held {fps} a second / near enough to stay smooth | Ses images les plus lentes : {fps} par seconde au test, au-dessus de l'objectif de {target} / assez près de l'objectif de {target} pour que l'image reste fluide |
| score / reference computer / CLASS | score / ordinateur de référence / CLASSE (the classes are unit names, kept) |
| graphics card / processor / memory / driver / screen | carte graphique / processeur / mémoire / pilote / écran |
| settings test / recommended settings / APPLIED | test des paramètres / paramètres recommandés / ✔ APPLIQUÉS |
| frames a second / FPS | images par seconde / FPS (as LIMITE DE FPS) |
| frame (one picture; FRAME column) / slowest frame | image / image la plus lente |
| 1% LOW / 0.1% LOW, "the lows" | 1 % MIN / 0,1 % MIN (decimal comma, no-break space before %), "min" (BAS is the graphics level) |
| simulation tick | cycle de simulation (as "30 cycles de simulation par seconde") |
| graphics levels in sentences ("at High", "Even Low") | au niveau élevé, même le niveau bas (lower case) |
| On / Off (a setting's value, sentence case) | Activé / Désactivé |
| now {value} (the player's current setting) | actuellement {value} |
| no antialiasing / {n}× antialiasing | sans anticrénelage / avec anticrénelage {n}× (they fill "{samples} tout du long") |
| GB / MB / GB/s (ms, ns, Hz kept) | Go / Mo / Go/s |
| threads (processor) | threads |
| drawn at a lower resolution | rendu à une résolution inférieure |
| expansion (Core Contingency, Battle Tactics) | extension |
| staged battles | batailles mises en scène |
| accessibility / reduced motion / reduced flashes | accessibilité / mouvements réduits / flashs réduits |
| cursor / high-contrast cursor / message duration | curseur / curseur contrasté / durée des messages |
| keyboard pointer / player markers / battle event history | curseur au clavier / repères joueurs / journal de bataille |
| screen-reader announcements / controller dead zone | annonces du lecteur / zone morte manette |
| unit skin / base skin / skin pack | apparence d’unités / apparence de base / pack d’apparence |
| local profile / allegiance / career XP | profil local / allégeance / XP de carrière |
| commander dossier / service record / achievements | dossier du commandant / états de service / succès |
| rank progress / map source | progression du grade / source de carte |
| livery / pattern / texture slot / trim (skin editor) | livrée / motif / emplacement de texture / liseré |
| PROFILE (launcher page) / COMMANDERS (tab: the profiles of this device) | PROFIL / COMMANDANTS (COMMANDANTS SUR CET APPAREIL, as JOUEURS SUR CET APPAREIL) |
| device | appareil |
| SWITCH TO (makes a profile the active one) / ACTIVE PROFILE / MANAGE PROFILES | ACTIVER / PROFIL ACTIF / GÉRER LES PROFILS (switching profiles in sentences: changer de profil) |
| OPEN PROFILE FOLDER | OUVRIR LE DOSSIER (as OPEN MUSIC FOLDER; its tooltip names the folder) |
| motto / profile picture | devise (DEVISE) / portrait |
| showcase / SHOW ON / REMOVE FROM YOUR PROFILE | vitrine (VITRINE) / AFFICHER SUR / RETIRER DE VOTRE PROFIL |
| Serving since {date} / {time} played / {faction} allegiance | En service depuis le {date} / {time} de jeu / Allégeance {faction} |
| {percent}% won; mode table heads Won / Finished / Time | {percent} % gagnées; Gagnées / Terminées / Temps (feminine, agreeing with batailles) |
| BEST BATTLES (a battle's best figures) / LATEST BATTLES / BATTLES FINISHED | RECORDS / BATAILLES RÉCENTES / BATAILLES TERMINÉES |
| FAVOURITE UNITS / XP BY SOURCE / BY MODE | UNITÉS PRÉFÉRÉES / XP PAR SOURCE / PAR MODE |

## Achievements (succès)

Descriptions in the imperative with vous (Remportez, Détruisez, Construisez, Produisez,
Atteignez le grade {n}, Terminez, Jouez); names are free, short titles, all distinct.

| English | French |
|---|---|
| tiers BRONZE / SILVER / GOLD / PLATINUM | BRONZE / ARGENT / OR / PLATINE |
| categories CAMPAIGN / SKIRMISH / MULTIPLAYER / COMBAT / INDUSTRY / SERVICE | CAMPAGNE / ESCARMOUCHE / MULTIJOUEUR / COMBAT / INDUSTRIE / CARRIÈRE (SERVICE is rank and career) |
| service record / FROM YOUR SERVICE RECORD | états de service / D’APRÈS VOS ÉTATS DE SERVICE |
| secret achievement / SECRET (tag) | succès secret / SECRET |
| earned / EARNED / NOT EARNED / IN PROGRESS | obtenu / OBTENUS / NON OBTENUS / EN COURS (ACHIEVEMENT UNLOCKED: SUCCÈS DÉBLOQUÉ) |
| THE MOMENT (the picture taken when earned) | L’INSTANT |
| in one battle / alone (no allied player) | en une seule bataille / sans aucun allié |
| another person / other people (multiplayer) | un autre joueur humain / d’autres joueurs humains |
| amounts of metal / energy | 100 000 de métal / 1 000 000 d’énergie (as the scenarios) |
| moho mine / fusion reactor / missile silo / strategic missile | mine Moho / réacteur à fusion / silo à missiles / missile stratégique |
| long-range / rapid-fire plasma cannon / experimental unit | canon à plasma à longue portée / à tir rapide / unité expérimentale |

## Career ranks (grades, `ta_config::profiles::RANKS`, one every five levels)

The French Army's grades, in order (Major was already the OF-3, Commandant being the Commander).
France has nothing between soldat de 1re classe and caporal, so Lance Corporal is caporal
suppléant (its attested French name); Warrant Officer is aspirant, the step between adjudant-chef
and sous-lieutenant. Level = niveau; rank = grade ("Grade suivant : {rank} au niveau {level}",
"au-delà du plus haut grade"); promoted = Promotion / PROMOTION (not the gendered promu);
service star = étoile de service (ÉTOILES DE SERVICE).

| English | French |
|---|---|
| Recruit / Private | Recrue / Soldat |
| Private First Class / Lance Corporal | Soldat de 1re classe / Caporal suppléant |
| Corporal / Sergeant | Caporal / Sergent |
| Staff Sergeant / Master Sergeant | Sergent-chef / Adjudant |
| Sergeant Major / Warrant Officer | Adjudant-chef / Aspirant |
| Second Lieutenant / Lieutenant | Sous-lieutenant / Lieutenant |
| Captain / Major / Lieutenant Colonel / Colonel | Capitaine / Major / Lieutenant-colonel / Colonel |
| Brigadier / Major General / Lieutenant General / General | Général de brigade / Général de division / Général de corps d’armée / Général |
| Commander (the top rank, as the unit) | Commandant |
| XP sources (chips "{source} +{xp}") | Destructions, Construction, Captures, Économie, Temps de jeu, Résultat, Bataille, Succès |

## Map editor (éditeur de cartes)

Status-bar hints: "Left" (the left button, clicked, held or dragged) is "Clic gauche", then
"Glisser", "Ctrl+clic", "Ctrl+glisser"; key names, "[ ]" and the " · " separators kept, a
no-break space before each colon ("Clic gauche : élever · Shift : abaisser · [ ] : taille du
pinceau"). The pointer's fragments stay lower case: hauteur {h} · {d} sous l'eau · tuile {x}, {z}.
Tooltips and the keys page's lines in the infinitive (Enregistrer…, Déplacer la vue); save in
sentences is enregistrer, on buttons SAUVER. Quoted map names in « » with no-break spaces.

| English | French |
|---|---|
| tool tiles RAISE / LOWER / SMOOTH / FLATTEN / LEVEL / TILES / COPY / FEATURES / STARTS (~60 px) | ÉLEVER / ABAISSER / LISSER / APLANIR / NIVEAU / TUILES / COPIE / DÉCOR / DÉPARTS (FEATURES and STARTS are also the view's switches) |
| brush / eraser (brush size, eraser size) | pinceau / gomme (taille du pinceau, taille de la gomme) |
| the level (the Level tool's height) / take the level | le niveau / relever le niveau (as "Ctrl+clic … relève sa hauteur") |
| marker (a start position's) | repère |
| contour (height map) | courbe de niveau |
| impassable ground | sol infranchissable |
| KEYS & MOUSE (118 px button) / KEYS AND MOUSE (its page) | COMMANDES (TOUCHES & SOURIS overflows) / CLAVIER ET SOURIS |
| FRAME MAP (96 px) / the whole map in view | TOUT VOIR (VUE GLOBALE overflows) / toute la carte à l'écran |
| the keys page's sections THE VIEW / THE TOOLS / THE MAP / EDITS | LA VUE / LES OUTILS / LA CARTE / ÉDITION (as the Edit menu) |
| TEST PLAY / BACK TO THE EDITOR | TESTER / RETOUR À L'ÉDITEUR |
| SAVE AS (dialog title, as the button SAVE AS… = SAUVER SOUS…) | SAUVER SOUS |
| a map of its own (a mod of its own) | une carte à part entière (un mod à part entière) |
| REPLACE YOUR MAP? / REPLACE IT | REMPLACER VOTRE CARTE ? / REMPLACER |
| PROBLEMS: {n} / WHAT TO PUT RIGHT / warnings / Show me | PROBLÈMES : {n} / À CORRIGER / avertissements / Voir sur la carte |
| let go of (a copy, a selection: Esc) | abandonner (the FORGET COPY button stays OUBLIER LA COPIE) |
| Point at the map (status bar, no pointer on it) | Survolez la carte |

## Map editor: view switches and key caps

| English | fr |
|---|---|
| GRID (switch: the tiles' grid) | GRILLE |
| HEIGHTS (switch: the height map) | HAUTEURS |
| BLOCKED (switch: impassable ground) | BLOQUÉ |
| Arrows (key cap: the arrow keys) | Flèches |
| Wheel (key cap: the mouse wheel) | Molette |

## Map editor: pictures, features and the copy tool

| English | fr |
|---|---|
| picture (an image file) / IMPORT A PICTURE / drop one on the window | image / IMPORTER UNE IMAGE / déposez-en une sur la fenêtre (tooltips: en déposer une) |
| art (the map's painted ground, what a picture becomes beside its heights) | texture (TEXTURE DE TOUTE LA CARTE, "comme sa texture"): "image" would clash with the picture; the tile picker's ART view stays IMAGE |
| tile brush / BRUSH SIZE | pinceau de tuiles / TAILLE DU PINCEAU |
| grey picture / a pixel a cell | image en niveaux de gris / un pixel par case |
| cell (a map cell) | case |
| USE IT AS / HEIGHTS AS A PICTURE / FROM A PICTURE… / EXPORT HEIGHTS… | UTILISER COMME / HAUTEURS EN IMAGE / À PARTIR D'UNE IMAGE… / EXPORTER LES HAUTEURS… |
| LOWEST / HIGHEST (the heights black and white become) | MINIMUM / MAXIMUM |
| Dither (checkbox) | Tramage |
| (Ctrl+Z takes it back) | (Ctrl+Z pour annuler) |
| undo names Import heights / Import picture | Importer des hauteurs / Importer une image |
| PLACE / SCATTER (the feature tool's modes) / DENSITY | PLACER / SEMER (as "semer des mines"; DISPERSER crowds the row beside AU HASARD) / DENSITÉ |
| ALL WORLDS (chip) / {n} of every world | TOUS MONDES (filter style, as "toutes catégories"; TOUS LES MONDES is 1.45× wider) / {n} de tous les mondes |
| PASTE WITH / RELATIVE (chip shown right after HEIGHTS) | COLLER AVEC / RELATIVES (reads on from HAUTEURS) |
| Placing {name} (a feature picked with Alt+click) | À placer : {name} |

## Mod validation (the launcher's check of a mod, its report)

| English | fr |
|---|---|
| check / data check (of a mod) / THE CHECK (group: the check itself) | vérification (des données) / LA VÉRIFICATION |
| finding (an item of the report) / Search findings… | résultat (as "Consultez les résultats ci-dessous") / Rechercher un résultat… (as "Rechercher un paramètre") |
| badges ERRORS FOUND / NOTHING TO CHECK | ERREURS DÉTECTÉES / RIEN À VÉRIFIER (beside PROBLÈMES DÉTECTÉS, ÉCHEC DE LA VÉRIFICATION) |
| filters ERRORS / WARNINGS / NOTES / INHERITED; card tags ERROR / WARNING / NOTE | ERREURS / AVERTISSEMENTS / NOTES / HÉRITÉ; ERREUR / AVERTISSEMENT / NOTE |
| origin tags CAUSED BY THIS MOD / INHERITED | IMPUTABLE À CE MOD (no agreement to break beside ERREUR, NOTE) / HÉRITÉ (masculine singular: one string is the filter, the card's tag and "Le filtre HÉRITÉ les affiche") |
| count against the mod / not its doing | pénaliser le mod / il n’y est pour rien |
| original game / dependency (a mod another needs) | jeu original / dépendance |
| HOW TO FIX / HIDE THE FIX | COMMENT CORRIGER / MASQUER LA CORRECTION |
| groups PACKAGING / MENUS & SIDES (build menus, factions) | EMPAQUETAGE / MENUS ET CAMPS ("&" as ET, as FICHIERS ET DOSSIERS) |
| SHOW ALL {n} (a group's findings, always more than 30) | AFFICHER LES {n} |
| checked {when} (after "Version {version} ·") | vérifiée {when} (agrees with Version) |
| {checked} of {total} files | {checked} sur {total} fichiers (as "{shown} sur {total} mods") |
| map library | bibliothèque de cartes |

## Conquête (`apps/ta_game/src/conquest_ui/`, `hud/conquest.rs`)

`{rank}` comes in capitals (RECRUE, VÉTÉRAN, AGUERRI, ÉLITE): "Promu au grade {rank}" (the
Commander, masculine), "GRADE DU COMMANDANT : {rank}". The faction as a people is "le camp {side}"
(l'ARM and le CORE take different articles). Counts that can be 1 as "Batailles jusqu'à la
capitale : {n}". The in-battle goals stay infinitives, as "Détruire le Commandant ennemi".

| English | French |
|---|---|
| BATTLE FOR {name} / LAUNCH BATTLE | BATAILLE POUR {name} / LANCER LA BATAILLE |
| landing zone / the enemy's bases | zone de largage (as the scenarios' "votre largage") / bases ennemies |
| {name} TAKEN / {name} HOLDS (holds out) | {name} CONQUIS / {name} RÉSISTE |
| battle report / REPORT / LAST BATTLE | rapport de bataille / RAPPORT / DERNIÈRE BATAILLE |
| CAMPAIGN RECORD (opens the journal; 186 px in its 200 px button) / the record (cleared) | JOURNAL DE CAMPAGNE / l'historique |
| home system / HOME (tag) | système d'origine / ORIGINE |
| within reach / jumps (along the lanes) | à portée / sauts |
| debrief tiles VETERANS HOME / NEWLY RANKED / FALLEN | VÉTÉRANS RENTRÉS / NOUVEAUX PROMUS / TOMBÉS |
| Veterans standing (live count in battle) | Vétérans en vie |
| could not land here and wait at home | n'ont pas pu débarquer ici et attendent en réserve |
| rewards MINES / REACTORS / TANK PLANT / AIRFIELD / WAR COLLEGE / SENSOR ARRAY / SUPPLY DEPOT | MINES / RÉACTEURS / USINE DE CHARS / AÉRODROME / ÉCOLE DE GUERRE / RÉSEAU DE CAPTEURS / DÉPÔT LOGISTIQUE |
| reward / REWARD(S) / IT BRINGS / TAKING IT BRINGS / AT STAKE | récompense / RÉCOMPENSE(S) / SON APPORT / À LA CLÉ / EN JEU |
| Gained / Lost {reward}: {effect} | Récompense obtenue / perdue : {reward} – {effect} (the reward names mix genders, so no participle agrees with them) |
| A {unit} joins each battle / reinforcement(s) | Une unité {unit} vous rejoint à chaque bataille / renfort(s) |
| counter-attack / strikes back / it lands / beat it off / break it up | contre-attaque / riposte / l'attaque aboutira / repousser / briser |
| UNDER ATTACK / DEFEND / DEFENCE OF {name} | SOUS ATTAQUE (screen reader: attaqué) / DÉFENDRE (beside ATTAQUER) / DÉFENSE DE {name} |
| {name} HELD / {name} LOST; Battle {n}: held / lost | {name} CONSERVÉ / {name} PERDU; Bataille {n} : système conservé / perdu |
| YOUR BASE / THE ATTACKERS | VOTRE BASE / LES ASSAILLANTS |
| uncharted / charted / BEYOND YOUR SENSORS | inexploré (la capitale : inexplorée) / cartographié / AU-DELÀ DE VOS CAPTEURS |

## Conquête : les atouts du Commandant (`conquest.rs`, `conquest_ui/perks.rs`)

A perk is an atout (m.), as in Call of Duty's French. The perks' names are role nouns of the
French Army: sapeur (combat engineer), intendant (quartermaster: quartier-maître is a naval rating
in French). "half as fast again" = moitié plus vite / moitié plus de; "half its energy" = moitié
moins d'énergie; "a quarter more/harder" = un quart de … en plus.

| English | French |
|---|---|
| perk / Commander's perks (the battle strip's label) | atout / Atouts du Commandant |
| PROMOTION (the choice's title) / {rank} · CHOOSE A PERK | PROMOTION / {rank} · CHOISISSEZ UN ATOUT |
| CHOOSE / LATER (buttons) | CHOISIR / PLUS TARD |
| COMBAT ENGINEER / REINFORCED ARMOUR / MARKSMAN | SAPEUR / BLINDAGE RENFORCÉ / FIN TIREUR (TIREUR D'ÉLITE would echo the rank ÉLITE) |
| FIELD INSTRUCTOR / CAPACITORS / QUARTERMASTER | INSTRUCTEUR / CONDENSATEURS / INTENDANT |
| A perk to choose / Promoted: a perk to choose | Un atout à choisir / Promu : un atout à choisir (the Commander, masculine, as "Promu au grade {rank}") |

## The unit encyclopaedia and its wallpapers (`encyclopaedia.rs`, `showroom.rs`)

| English | Français |
|---|---|
| STAND / MOVE / FIRE (what the unit on show does: segments of one control) | REPOS / MOUVEMENT / TIR |
| YOUR SCREEN (a wallpaper's size, beside 1080p...) | VOTRE ÉCRAN |
| RESET VIEW (the camera back to the front of the unit) | VUE INITIALE |
| BUILT BY / BUILDS (the details' links along the build chain) | CONSTRUITE PAR / PEUT CONSTRUIRE |
| ALL KINDS (beside ALL SIDES) | TOUS LES TYPES |
| {n} UNITS / {n} OF {total} UNITS (the list's subtitle) | {n} UNITÉS / {n} SUR {total} UNITÉS |
| Name and numbers (the wallpaper's words, on or off) | Nom et chiffres |

## The battle's result screen (`result.rs`)

| English | Français |
|---|---|
| SUMMARY / PLAYERS / GRAPHS (the debrief's tabs) | RÉSUMÉ / JOUEURS / GRAPHIQUES (the chart is le graphique) |
| BATTLE TIME (a figure's caption, beside CONSTRUITES, MÉTAL PROD.) | DURÉE (DURÉE DE LA BATAILLE overflows a figure card) |
| BEST UNIT / Still standing / Destroyed in the battle | MEILLEURE UNITÉ / Toujours en vie (as Vétérans en vie) / Détruite au combat (feminine: l'unité) |
| KEY MOMENTS / First blood | MOMENTS CLÉS / Premier sang (as the highlights' PREMIER SANG) |
| Your Commander fell at {clock} (time into the battle) | Votre Commandant est tombé après {clock} de bataille (as the profile's "après {clock} de bataille") |
| REMATCH (button: the same skirmish again) | REVANCHE |

## The launcher's map library (`pages/maps.rs`)

| English | Français |
|---|---|
| YOUR FAVOURITES (section heading: the starred maps; a count follows each heading) | VOS FAVORIS |
| TA REBORN MAPS (section heading: TA Reborn's own maps) | CARTES TA REBORN (as Apparence TA Reborn) |
| MORE MAPS (section heading: every other map) | AUTRES CARTES (PLUS DE CARTES can read as "no more maps") |
| TA REBORN MAP (caption of the banner in a map's details) | CARTE TA REBORN |
| optimised for its engine / balanced for every start (each start position as good as the others) | optimisées pour son moteur / positions de départ équilibrées (in the banner: équilibrée pour chaque position de départ) |

## Notes de saison et thème Halloween (`seasonal.rs`, `settings.rs`, `pages/skins.rs`)

The season's notes are jokes, adapted with French idioms: stockings are souliers (by the
fireplace, as in Petit Papa Noël), "Metal is metal" is "Le métal n'a pas d'odeur" (after L'argent
n'a pas d'odeur), "Celebrate responsibly" is "À consommer avec modération", the New Year's
Commander joke opens on "Bonne année, bonne santé…", and trick or treat is "Des bonbons ou un
sort" ("Le Core jette toujours le même : le D-gun"). Straight apostrophes, as the battle's tips on
the same plate.

| English | Français |
|---|---|
| FESTIVE / NEW YEAR / SPOOKY FIELD NOTES | NOTES DE TERRAIN FESTIVES / NOTES DE TERRAIN DU NOUVEL AN / NOTES DE TERRAIN D'OUTRE-TOMBE |
| HALLOWEEN (seasonal theme, beside AUTOMATIQUE, NOËL, NOUVEL AN) / Halloween (skin) | HALLOWEEN / Halloween |
| Silent night, holy night (the carol) | Douce nuit, sainte nuit |
| nuclear silo | silo nucléaire |
| radar blips | échos (radar) |
| jump scare | faire sursauter |
| coolant | liquide de refroidissement |
| Santa / Christmas tree / fairy lights | le père Noël / le sapin / les guirlandes |
| witching purple / pumpkin orange (skin) | violet sorcière / orange citrouille |

## Skins: Reborn and Heritage (`pages/skins.rs`, `pages/skin_editor.rs`, `skins.rs`)

| English | French |
|---|---|
| TANKS (the skin preview's units: a tab beside KBOTS, COMMANDERS, AIRCRAFT, BUILDINGS) | CHARS (as USINE DE CHARS) |
| TA REBORN'S / TA'S ORIGINALS (the skin editor's UNITS row: what a skin is painted on) | DE TA REBORN / ORIGINAUX DE TA |
| TA's originals (the LIVERY fact of a skin painted on TA's own units) | Originaux de TA |
| FADE (slider beside WEAR and GRIME: paint bleached by the sun) | DÉCOLORATION (the tip: peinture blanchie par le soleil) |
| Rebuilt in detail (Reborn's card) / TA as it was (Heritage's card) | Reconstruit en détail / TA tel qu’il était (TA masculine, le jeu) |
| armour plates / bolts / road wheels (what Reborn adds to every unit) | plaques de blindage / boulons / galets de roulement |

## The enemy Commanders' transmissions (`chatter.rs`, `hud/comms.rs`)

Every persona says vous to the player (the player masculine, as "Vous vous êtes bien battu").
The officer is correct and dry (Commandant at the end, "Noté.", "Cela"); the machine speaks in
log fragments ("Perte : {unit}.", "Destruction consignée : {unit}.", "… en cours"); the mercenary
is colloquial (Bon, Hé !, Eh oh !, badaboum, "J’ai pas vérifié") and shouts in capitals (Et VOILÀ le
travail !, NOOON).
`{unit}` (Goliath, Krogoth...) is masculine where French needs a gender, as French names its
machines (le Goliath) and as the earlier lines ("mon {unit}", "Un {unit} ?"); wordings without
agreement come first: hors de combat, à terre, "Perte : {unit}", "l’unité {unit}" (also where
"de {unit}" would need elision before a vowel). The lines added in 2026-10 use ’; the earlier
chatter lines kept their straight apostrophes.

| English | French |
|---|---|
| FIELD COMMANDER / MACHINE INTELLIGENCE / MERCENARY (persona titles) | COMMANDANT DE TERRAIN (as "{name}, commandement de terrain") / INTELLIGENCE ARTIFICIELLE / MERCENAIRE |
| patterning (be patterned, ready for patterning) | transfert (de conscience) (être transféré, prêt pour le transfert; as the lore) |
| Scratch one {unit} / Commander | Un {unit} de moins / Un Commandant de moins |
| a unit captured: unauthorised transfer / theft | transfert de propriété non autorisé (not bare transfert: that is patterning) / vol |
| Begin (an officer's order) | Exécution |
| target practice | tir aux pigeons |
| rematch / round two | revanche / deuxième round (manche for the officer) |

## A replay made into a video (`film.rs`, the replay bar's EXPORT VIDEO)

| English | Français |
|---|---|
| EXPORT VIDEO (the replay bar's 126 px button and the dialog's) / Export video (its title) / EXPORTING VIDEO | EXPORT VIDÉO (EXPORTER LA VIDÉO overflows the 126 px button) / Export vidéo / EXPORT DE LA VIDÉO |
| video / Videos folder (Windows' own name) / the video's writer | vidéo / dossier Vidéos / l'encodeur vidéo |
| big moments / its biggest moments | grands moments (as "Recherche des grands moments du replay…") / ses plus grands moments |
| WHAT (row) / The whole battle / A stretch of it / Its big moments | CONTENU / Toute la bataille / Un extrait / Ses grands moments |
| FROM HERE / TO HERE (the stretch's start / end set to where the replay is) | DÉBUT ICI / FIN ICI |
| PICTURE (row) / picture (a frame of video) / pictures a second | IMAGE / image / images par seconde |
| 30 a second / 60 a second (segments beside 1080p) | 30 i/s / 60 i/s (no-break space) |
| QUALITY Standard / High / Best | QUALITÉ Standard / Élevée / Maximale (feminine, agreeing with qualité) |
| camera Director / Cinematic / As you set it | Réalisateur / Cinématique / Telle que réglée (Caméra du réalisateur / Caméra cinématique / Caméra telle que réglée) |
| ON THE PICTURE / Scoreboard and kill feed / Titles | SUR L'IMAGE / Tableau des scores et fil des destructions / Titres |
| Battle sounds | Sons de la bataille |
| SHOW IN FOLDER (170 px) / WATCH IT / BACK TO THE REPLAY | OUVRIR LE DOSSIER (AFFICHER DANS LE DOSSIER overflows) / REGARDER / RETOUR AU REPLAY |
| VS (the title card's "A vs B") | VS |
| {size} GB / {size} MB | {size} Go / {size} Mo (no-break space) |

## The companion screen (`companion.rs`, `hud/companion.rs`: the map and intel in a second window)

| English | Français |
|---|---|
| companion screen (pause button, setting, window title) | écran compagnon (ÉCRAN COMPAGNON, FERMER L'ÉCRAN COMPAGNON; as "application compagnon") |
| second display | second moniteur ("l'écran compagnon sur votre second écran" would say écran twice) |
| intel (military intelligence) | renseignements |
| EVENTS (the event log's caption) / LOOK (an attack's 44 px button) | ÉVÉNEMENTS / VOIR (as "({key} pour voir)") |
| {count} units / {count} kills (a player's card) | Unités : {count} / Détruites : {count} (read for any count, as the classic panel and the cast's DÉTRUITES) |
| {count} more (rows that do not fit) | {count} de plus (as "Clic : un de plus") |
| Click: look · Right-click: send the selection · Alt+click: ping | Clic : centrer la vue · Clic droit : envoyer la sélection · Alt+clic : signaler (ping = signaler) |

The page's later words (`companion/`, `companion_map.rs`, `companion_watch.rs`, `companion_cards.rs`).
The map's legend is lower case. A player's card is "un joueur" in the tips ("Un clic sur un joueur"):
carte would read as the map beside it. A factory row's tips name the factory ("sélectionner l'usine")
rather than agree a pronoun with {name}; "{unit} destroyed" is "unité {unit} détruite", as "l'unité
{unit}". Straight apostrophes and no-break spaces, as the HUD's other strings.

| English | Français |
|---|---|
| COMPANION DISPLAY (the option: which monitor it fills) | MONITEUR COMPAGNON (beside ÉCRAN COMPAGNON) |
| Display {number} (a monitor, as Windows numbers it) / (not connected) | Écran {number} (as Windows' own display settings) / (non connecté) |
| KEY / DISPLAY / EVERY BATTLE (the menu card's captions) | TOUCHE / AFFICHAGE / CHAQUE BATAILLE |
| WHOLE MAP (switch) / METAL, SIGHT, RANGES | CARTE ENTIÈRE / MÉTAL, VUE, PORTÉES |
| legend: unit, constructor, aircraft, ship, building, factory, defence | unité, constructeur, avion, navire, bâtiment, usine, défense |
| legend: radar contact, out of sight, never seen, radar's reach, metal, wreck, last seen | contact radar, hors de vue, jamais vu, portée radar, métal, épave, déjà repéré |
| Drag: select / Right-drag: line up (a formation line) / Middle-drag: move the view / Wheel: zoom | Glisser : sélectionner / Clic droit + glisser : aligner / Clic milieu + glisser : déplacer la vue / Molette : zoom |
| 3 MIN / BATTLE (the charts' span) / SPENDING MOST | 3 MIN / BATAILLE / GROSSES DÉPENSES (no adjective to agree with the units) |
| STALLED (a factory's build, short of resources) / UPGRADING (a factory) | À L'ARRÊT (as une usine à l'arrêt) / MISE À NIVEAU |
| with nothing to build / making {unit} (a factory) | sans rien à construire / produit {unit} (as "Produit : {name}") |
| GIVE / GIVE {n} (units to an ally) / them (the ally, in its tips) | DONNER / DONNER {n} / cet allié |
| figures (a player's numbers) / Figures hidden | chiffres / Chiffres masqués |
| caster's console: REPLAY / LIVE / SEE ALL / FOLLOW / CAST | REPLAY / DIRECT / TOUT VOIR / SUIVRE / DIFFUSION (as Vue diffusion) |
| tabs PRODUCTION / MOMENTS / ACTION; FIGHTS NOW / KILLS | PRODUCTION / MOMENTS (grands moments) / ACTION; COMBATS EN COURS / DÉTRUITES |
| SEEK (jumps to a big moment) | ALLER ("Aller quelques secondes avant ce moment") |
| see through a player's eyes / YOUR TEAM'S EYES / Vision: your team | voir ce que voit un joueur / VUE DE VOTRE ÉQUIPE / Vision : votre équipe |
| at work (factories) / Nothing being built | en activité / Rien en construction |
| {player}: under attack (a watched player's units) | {player} : unités attaquées (no participle agreeing with the player) |

## The benchmark's scenes and tests (`benchmark.rs`, `pages/benchmark.rs`, `ta_ui/src/benchmark.rs`)

The effect names are the settings' own (REFLETS DE L'EAU, SURFACES HD...) written as labels. They
fill sentences of either gender and number, so the sentences hold no participle agreeing with
them: "Élevé, sans {effect}", "{effect} : {ms} ms ({share} %) au niveau élevé".

| English | Français |
|---|---|
| quick run / full run (QUICK RUN: the 220 px button and the banner's status) / first benchmark (the list of runs) | passage rapide / passage complet (PASSAGE RAPIDE / PASSAGE COMPLET, as a run is a passage) / premier benchmark |
| QUICK BENCHMARK (the game's plate) | BENCHMARK RAPIDE |
| effects test / EFFECTS TEST | test des effets / TEST DES EFFETS (as test des paramètres) |
| High, everything on / High, {effect} off / Effects test · {effect} off | Élevé, tout activé / Élevé, sans {effect} / Test des effets · sans {effect} |
| the storm (Highland Rift's thunderstorm, the tests' seconds) / the twenty thousand | l'orage / les vingt mille unités |
| scene (of the benchmark) / staged scenes / THE SCENES / EACH SCENE / ALL SCENES (total row) | scène / scènes orchestrées ("scènes mises en scène" says scène twice) / LES SCÈNES / CHAQUE SCÈNE / TOUTES LES SCÈNES |
| stutters / STUTTERS / {n} stutters | saccades / SACCADES / Saccades : {n} |
| render pass; the legend Shadows / Reflections / The scene / Particles / Water and effects / Bloom / Finishing / Between passes | passe (f.); Ombres / Reflets / La scène / Particules / Eau et effets / Bloom / Finition / Entre les passes |
| WHERE THE GRAPHICS CARD'S TIME GOES / WHAT EACH EFFECT COSTS / FRAME TIMES | OÙ PASSE LE TEMPS DE LA CARTE GRAPHIQUE / LE COÛT DE CHAQUE EFFET / DURÉE DES IMAGES (as "la durée des images") |
| MIDDLE FRAME / 1 IN 10 (100) LONGER THAN / under {fps} | IMAGE MÉDIANE / 1 SUR 10 (100) DÉPASSE / moins de {fps} |
| effects Soft shadows / Full resolution / Weather / Heat haze / 3D trees and rocks / HD surfaces | Ombres douces / Pleine résolution / Météo / Brume de chaleur / Arbres et rochers 3D / Surfaces HD |
| chips Battle fleets / Air war / Dogfights / Gantries (bridges over the void) / River crossing (a ford) | Flottes de guerre / Guerre aérienne / Duels aériens / Passerelles / Passage à gué |
| chips Nano-lathes / Space world / Mass battle / Snowfall / Night lights / Desert sunset | Nanolathes / Monde spatial (as cartes spatiales) / Bataille massive / Chute de neige / Lumières de nuit / Désert au couchant |
| moments Riding in a Stumpy / In the void / A base rising / Twenty thousand | À bord d'un Stumpy / Dans le vide / Une base qui s'élève / Vingt mille |

## Mode photo, juke-box et menu de pause (`photo.rs`, `jukebox.rs`, `app.rs`, `battle_history.rs`)

The looks are tiles about 100 px wide (10.5 px lettering: VISION NOCTURNE, 88 px, is the most that
fits); the battle's pace, the weather and the guides are segments sharing the panel's 320 px. The
pace agrees with its caption LA BATAILLE. Straight apostrophes, as photo mode's earlier strings.

| English | Français |
|---|---|
| looks NATURAL / CINEMATIC / WAR FILM / NOIR / VINTAGE / ARCTIC | NATUREL / CINÉMA / FILM DE GUERRE / NOIR / VINTAGE / ARCTIQUE |
| looks GOLDEN HOUR / THERMAL / NIGHT SIGHT | HEURE DORÉE / THERMIQUE / VISION NOCTURNE |
| THE BATTLE (photo mode's pace; a group of the pause menu's buttons) | LA BATAILLE |
| pace FROZEN / SLOW / LIVE; THE BATTLE IN SLOW MOTION | FIGÉE (as LA BATAILLE EST FIGÉE) / LENTE / DIRECT (as television's DIRECT); LA BATAILLE AU RALENTI |
| weather THE WORLD'S / RAIN | D'ORIGINE / PLUIE |
| long / wide lenses | longues focales / grands-angles |
| TILT (the horizon's roll) | INCLINAISON |
| CONTRAST / WARMTH / FILM GRAIN / COLOUR FRINGE | CONTRASTE / CHALEUR / GRAIN / FRANGE COLORÉE |
| RESET THE LOOK (a 150 px button) | RÉINITIALISER |
| SHAPE (the photo's aspect) / GUIDES / THIRDS / GOLDEN / CENTRE | FORMAT / REPÈRES / TIERS / NOMBRE D'OR / CENTRE |
| CAPTION (stamped into the photo's corner) | LÉGENDE |
| SCREENSHOT (a key hint) | CAPTURE D'ÉCRAN (CAPTURE alone would read as capturing a unit) |
| YOUR FORCES (the pause menu's card of the battle so far) | VOS FORCES |
| notice (battle event history) / 1 NOTICE / {n} NOTICES | avis / 1 AVIS / {n} AVIS |
| track (the jukebox) / 1 TRACK / {n} TRACKS | morceau / 1 MORCEAU / {n} MORCEAUX ({list} · MORCEAU {n} SUR {count}); the launcher's music control says piste |
| NOW PLAYING / Silent (no track playing) | LECTURE EN COURS / Silence |
| Shuffle / Repeat (the jukebox's toggles) | Lecture aléatoire / Répétition (tooltips "Répétition : désactivée"; the button's name stays Répéter) |
| music volume | volume de la musique ("Volume de la musique : {n} %") |

## La Guerre galactique : chronique et archives (`lore.rs`, `timeline.rs`, `timeline/galaxy.rs`)

Le CORE (masculine) and l'ARM; nothing agrees with ARM in gender (L'ARM riposta, L'ARM A PERDU, Ceux
de l'ARM disent). The ARM's name: "pour le bras spiral où ils se cachaient et pour les armes qu'il
leur faudrait" (ARM evokes armes). Narration in the passé simple, as the earlier lore; straight
apostrophes. Years with a no-break space: AN 3 977, ANNÉES 212–3 977. The memory fragment's speaker
has no gender ("J'ai péri", "la ville de ma naissance"). The field manual and reports say vous.

| English | Français |
|---|---|
| THE PATTERNING (era) / patterned / WHAT IS PATTERNED | LE TRANSFERT / transféré ("verrait sa conscience transférée") / CE QUI EST TRANSFÉRÉ |
| a pattern (a stored mind) / THE PATTERN ARCHIVE | empreinte (mentale) ("Le CORE est une empreinte") / LES ARCHIVES DES EMPREINTES |
| the refusers / THE DECLARATION OF THE REFUSAL | les réfractaires / LA DÉCLARATION DU REFUS |
| the Patterning Edict / the Edict / EDICT ONE | l'Édit du transfert / l'Édit / ÉDIT PREMIER |
| collection / collection ships, fleets / patterning hall | la collecte / vaisseaux, flottes de collecte / centre de transfert |
| the Galactic Gates / a Gate | les Portes galactiques / une Porte |
| the Central Consciousness / CORE PRIME, Empyrrean, Hydross, Lusch, Temblor, Gelidus | la Conscience centrale / kept |
| the front / lead from the front | le front / commander en première ligne |
| BURNED WORLDS (the galaxy's key) / THE ARM | MONDES CALCINÉS / L'ARM |
| (cloning) vat | cuve (cuves de clonage; LA CUVE D'EMPYRREAN) |
| contingency / the contingency worlds, forces | plan de secours / mondes de secours, forces de secours |
| chronicle / PLAY THE CHRONICLE / FIGHT IT (caption before the campaigns) | chronique / LIRE LA CHRONIQUE / COMBATTRE |
| BEFORE THE WAR / AFTER (datelines) / THE ARCHIVE (era, sender) | AVANT LA GUERRE / APRÈS / LES ARCHIVES |
| heavy assault walker / the walker | marcheur d'assaut lourd / le marcheur (deux usines Krogoth Gantry, une Krogoth Gantry) |
| disintegrator gun / blacked out | canon désintégrateur / caviardé |
| stamps RECOVERED / BY ORDER OF THE COUNCIL / TRANSMITTED ON ALL BANDS | RÉCUPÉRÉ / PAR ORDRE DU CONSEIL / ÉMIS SUR TOUTES LES BANDES |
| stamps RESTRICTED / CLASSIFIED / FOR TRAINING USE / UNDELIVERED | CONFIDENTIEL / SECRET DÉFENSE / POUR L'INSTRUCTION / NON DISTRIBUÉE |
| stamps INTERCEPTED / FLAGGED FOR CORRECTION / SEALED UNTIL NEEDED | INTERCEPTÉ / SIGNALÉ POUR CORRECTION / À OUVRIR EN CAS DE BESOIN |
| INTERCEPT (a document) / SURVEY / THREAT ASSESSMENT / Subject: | INTERCEPTION / ÉTUDE / ÉVALUATION DE LA MENACE / Objet : |

## Mod check findings (assembled pieces)

| English | fr |
|---|---|
| feature / faction / build option / wreckage | élément de décor / camp / option de construction / épave |
| "{whats}: {what} is missing." | "{whats} : {what} manque." (labels as "modèle de {name}", descriptions with their article: "l’unité {name}") |
| {list} and/or {item}; ({count} times); {n} more | et / ou; ({count} fois); {n} de plus |

## The mod report: OVERVIEW, FINDINGS, HOW TA REBORN PLAYS IT (`pages/mod_report.rs`, `validation.rs`)

What a mod uses of TA's later patched engines (TA 3.1, Escalation's, Total Mayhem's) and how TA
Reborn plays it. "Play" stays jouer, as "TA Reborn joue le jeu original". Curly ’ and no-break
spaces, as the report's other strings.

| English | fr |
|---|---|
| the report's tabs OVERVIEW / FINDINGS / PROJECT REVIEW | VUE D’ENSEMBLE / RÉSULTATS / EXAMEN DU PROJET |
| HOW TA REBORN PLAYS IT (section) / plays (the engine plays a feature) | COMMENT TA REBORN LE JOUE / jouer |
| tags PLAYED / NOT USED (played as in the engine the mod was made for / not used) | COMPATIBLE / NON UTILISÉ (sentences open "Non utilisés : …", agreeing with fichiers, programmes) |
| as made {played}, not used {unused} (the library's summary) | tel que conçu {played}, non utilisé {unused} |
| verdicts Errors to put right / Warnings to look at / Nothing for the data checks | Erreurs à corriger / Avertissements à examiner / Aucune donnée à vérifier |
| IN THIS MOD / FIX FIRST / SEE ALL {n} FINDINGS / SHOW FEWER | DANS CE MOD / À CORRIGER D’ABORD / VOIR TOUS LES RÉSULTATS ({n}) / AFFICHER MOINS |
| {n} OF ONE KIND (a card of one check's findings with one fix) | {n} DU MÊME TYPE |
| COMPATIBILITY (the library's caption) / READ THE REVIEW / known gaps / Seen in play | COMPATIBILITÉ / LIRE L’EXAMEN / problèmes connus (as PROBLÈMES CONNUS) / Constaté en jeu |
| build list (TA 3.1's [CANBUILD], the computer players') | liste de construction |
| menu pages / download lists (TA's download TDFs) | pages de menu / listes de téléchargement |
| side panel / page arrows / orders / build place (a slot of TA's 64-pixel grid) | panneau latéral / flèches de page / ordres / emplacement (de construction) |
| classic / modern interface | interface classique / interface moderne |
| patch / the patched engines of later years / engine | correctif / les versions modifiées du moteur des années suivantes / moteur |
| weapon ID / unit value (a script's) / cloak (unit value 111) | ID d’arme (les ID) / valeur d’unité / camouflage |
| sides / campaigns of its own; TA's own computer players | camps / campagnes propres au mod; joueurs ordinateur d’origine de TA |

## A mod's presentation in the launcher (`pages/mods.rs`, `crates/ta_data/src/presentation.rs`)

A mod's banner, gameplay preview, icon, screenshots and links in the MODS library, and the mod
check's notes on them, under the report's group PRÉSENTATION. The notes use curly ’ and no-break
spaces, as the report's other strings; the mods page's strings keep straight apostrophes, as that
page's earlier ones (LIRE L'APERÇU, CAPTURES D'ÉCRAN). `mod.toml`, `media/banner.png` and `{key}`
(a manifest key: banner, preview, icon, screenshots) stay as they are: "L’entrée {key} de mod.toml
désigne {path}".

| English | Français |
|---|---|
| PRESENTATION (the report's group of notes) | PRÉSENTATION |
| banner (the card and the top of the mod's page) | bannière |
| gameplay preview (an animated GIF of the mod in play) | aperçu en jeu (as captures en jeu) |
| PLAY PREVIEW (the banner's button, with motion reduced) | LIRE L'APERÇU (as LIRE LA CHRONIQUE) |
| icon (a mod's) | icône |
| SCREENSHOTS / Screenshot {n} of {count} / {n} of {count} | CAPTURES D'ÉCRAN / Capture d'écran {n} sur {count} / {n} sur {count} |
| MOD PAGE (a link to the mod's web page, beside its links) | PAGE DU MOD |
| the mod's media folder / a path from the mod's folder | le dossier media du mod / un chemin relatif au dossier du mod |
| frames (of a GIF) | images |
| shows blurred / shows sharp | paraît floue / reste nette |
| … at best (the size to aim for) | … idéalement (au mieux would read as a grudging limit) |
| still picture / picture editor | image fixe / éditeur d’images |
| link / web address | lien / adresse web |

## A mod's interface theme (`pages/mods.rs`, `settings.rs`, `presentation.rs`)

A mod's `[theme]` draws its battles' HUD in colours, pictures and a font of its own; the mod's page
previews it under THÈME D'INTERFACE, the game's options Interface turn it off. HUD stays le HUD. The
mods page's and the settings' strings keep straight apostrophes, the notes curly ’; all put a
no-break space before the colon. The HUD's own metal (its side's tiles, where a picture would go)
is son propre fond métallique, shown à la place: "métal" alone reads as the resource.

| English | Français |
|---|---|
| interface theme / INTERFACE THEME (a mod page's caption) | thème d'interface / THÈME D'INTERFACE |
| MODS' INTERFACE THEMES (the switch) / in the game's Interface options | THÈMES D'INTERFACE DES MODS / dans les options Interface du jeu |
| HUD / panels | le HUD / panneaux |
| accent (a theme's colour) | couleur d’accentuation (Windows' own) |
| font / font file | police (as POLICE) / fichier de police |
| the HUD draws its own metal there | le HUD affiche à la place son propre fond métallique |
| the HUD keeps TA Reborn's own (colour, font) | le HUD utilise à la place la couleur de TA Reborn / garde la police de TA Reborn |
| a tile (a picture repeated across the panels) | tuile |
| a contrast of {ratio}:1 / {least}:1 reads well | un contraste de {ratio}:1 / Dès {least}:1, elle se lit bien |
| the theme's {key} (a manifest key) / a colour key | l’entrée {key} du thème / la couleur {key} |
| side ([theme.sides.arm]) | camp |

## A mod's conflicts and the TA Reborn it needs (`main.rs`, `modlist.rs`, `pages/mods.rs`, `presentation.rs`)

| English | Français |
|---|---|
| cannot be on with (a load order's problem / the mod page's line under "requires {mods}") | {name} ne peut pas être activé en même temps que {other} (no-break space) : désactivez l'un des deux / incompatible avec {mods} (the problems keep straight apostrophes, as "qui n'est pas activé") |
| TA Reborn {version} or later / this is {current} (this TA Reborn's version) | TA Reborn {version} ou version ultérieure / vous avez la {current} |
| NEEDS A NEWER TA REBORN (a card's red lamp, for screen readers) | NÉCESSITE UN TA REBORN PLUS RÉCENT |
| requires_reborn (mod.toml's key, kept) / the oldest TA Reborn the mod plays in | requires_reborn / la plus ancienne version de TA Reborn où le mod fonctionne |

## A mod's manifest as the check reads it, and its load order (`presentation.rs`, `validation.rs`, `mod_order.rs`)

`mod.toml`, `[table]`, `[{table}]`, `depends`, `load_after`, `conflicts`, `panel_texture` and
`tags = ["units"]` stay as written; a manifest key is une entrée (feminine: elle, la), as "L’entrée
{key} de mod.toml". `{found}` and `{expected}` fill "L’entrée {key} de mod.toml est {found} alors
qu’elle attend {expected}": noun phrases with their article. The check's notes use curly ’ and
no-break spaces; the launcher's own lines (`modlist.rs`, `mods.rs`) keep straight apostrophes.

| English | Français |
|---|---|
| key (of mod.toml) / value / table / [table] line / manifest | entrée / valeur / table / ligne [table] / manifeste |
| text in quotes / a whole number / a number / true or false | du texte entre guillemets / un nombre entier / un nombre / true ou false (TOML's own words) |
| a date / a list in square brackets / a table | une date / une liste entre crochets / une table |
| an unknown key read past / a value of another kind left out | inconnue de TA Reborn, qui l’ignore / TA Reborn l’écarte |
| a slip of the pen | une faute de frappe |
| need each other in a circle / nest more than 64 deep | dépendent les uns des autres en boucle / s’imbriquent sur plus de 64 niveaux |
| plates (the HUD's, a theme's picture behind them) / the side's own metal plates | plaques / les plaques métalliques propres au camp |
| line spacing / its letters show at {percent}% of their size | hauteur de ligne, interligne / ses lettres s’affichent à {percent} % de leur taille |
| one frame in {stride} (a preview played with fewer of its frames) / choppier | une sur {stride} / plus saccadé |
| TURN OFF {name} (a mod, beside TURN ON {name}) / STOP PREVIEW (beside PLAY PREVIEW) | DÉSACTIVER {name} / ARRÊTER L'APERÇU |

## États de service endommagés, profils illisibles et touches du lanceur (`app/profile_page.rs`, `app/profiles.rs`, `pages/play.rs`, `app/polish.rs`)

The launcher's KEYBOARD SHORTCUTS name the keys as French keyboards print them (Ctrl+1, Maj+Tab,
Alt+Origine): an exception to the key-name rule above, for `polish.rs` only; Cmd and Option stay.
États de service is masculine plural (ils sont mis de côté, illisibles). Screen-reader words agree by
ear: "{content} : trouvé" sounds right whatever the gender and number of {content}. Sizes keep the
French units (16 Mo, 1 Mio), as the rest of this file. Page names in sentences in capitals, as the
rail shows them: la page JOUER, la page PROFIL, la page CARTES. Counts of maps made and not: "Cartes
importées : {n} ; non créées : {failed}.", "Aucune des cartes choisies n'a pu être créée ({n})."

| English | Français |
|---|---|
| key labels Shift / Enter / Esc / Home / End (launcher shortcuts) | Maj / Entrée / Échap / Origine / Fin (Alt, Ctrl, Tab, Cmd, Option kept) |
| unreadable (a profile, service record, map) | illisible (ILLISIBLE, PROFILS ILLISIBLES, ÉTATS DE SERVICE ILLISIBLES) |
| career file / set aside / put back (the damaged career.toml) | fichier de carrière / mettre de côté / remettre en place |
| START A FRESH CAREER… (buttons) / START A FRESH CAREER? (title) | NOUVELLE CARRIÈRE… / COMMENCER UNE NOUVELLE CARRIÈRE ? |
| PUT IT RIGHT / CAREER NEEDS ATTENTION (the Play page's title) | CORRIGER / CARRIÈRE À VÉRIFIER (as the "à vérifier" of needs attention) |
| MOVE TO RECYCLE BIN (button) | METTRE À LA CORBEILLE |
| YOURS AND ALLIES / ENEMY UNITS (the armies' skins) / YOUR SKINS (filter) | VOUS ET VOS ALLIÉS / ENNEMIS / VOS APPARENCES |
| {name} IS INSTALLED ALREADY (a skin) / KEEP BOTH / id | L’APPARENCE {name} EST DÉJÀ INSTALLÉE (the noun carries the agreement) / GARDER LES DEUX / identifiant |
| hue / saturation / brightness (colour picker) | Teinte / Saturation / Luminosité |
| screen-reader marks OK / Not present / Error; {content}: found / not found | OK / Absent / Erreur; trouvé / introuvable |
| LEGAL / THE PROJECT (About page headings) | MENTIONS LÉGALES / LE PROJET |
| Supreme Commander's (still to come): the commanders' enhancements / upgrading buildings in place / shields / stealth fields / teleporting | les améliorations des commandants / la mise à niveau des bâtiments sur place (never amélioration twice) / boucliers / champs de furtivité / téléportation |
| the launcher's footer (its activity chips and save status) / the Mods page | la barre d'état du lanceur (as "Réessayer dans la barre d'état") / la page MODS (as la page CARTES) |
| Held until the import ends (beside greyed controls) / then import these (the maps or factions chosen; one string serves both tabs) / Update: import it again | Indisponible pendant l'importation / puis importez votre sélection / Mise à jour : à réimporter |
| experimental features / EXPERIMENTAL (tag) | fonctions expérimentales / EXPÉRIMENTAL |

## Supreme Commander's upgrades in place and enhancements (`orders.rs`, `hud/enhance.rs`, `hud/deck.rs`, `hud/info.rs`, `hud_classic.rs`)

A building upgrading itself into its higher-tech version is a mise à niveau (as "la mise à niveau des
bâtiments sur place"); a commander's enhancement is an amélioration (f.: installée, celle-ci, la
retirer), never the other way round. Enhancement and weapon names come from Forged Alliance's data in
English, often starting with a vowel: no "de {name}" before them ("Installe {name}", "(remplace
{name})", "Nécessite d'abord {name}"), nothing agreeing with them ("{weapon} : puissance accrue").
Straight apostrophes and no-break spaces, as the HUD's other strings.

| English | Français |
|---|---|
| upgrade (in place) / Upgrade (the order: radial, tip) / UPGRADE (classic button, tip title) / UPGR | mise à niveau (sur place) / Mettre à niveau / MISE À NIVEAU / NIV+ |
| upgrading into {name} / about to upgrade into {name} | Mise à niveau vers {name} / Mise à niveau imminente vers {name} |
| enhancement / ENHANCEMENTS (info page) / ENHANCE (build menu tab, classic button) / ENH | amélioration / AMÉLIORATIONS / AMÉLIORER (beside ÉCONOMIE, CAPTEURS) / AMÉL. |
| slot (LCH, RCH, Back: the data's names, kept) / one a slot / parts (an enhancement's) | emplacement / un par emplacement / modules |
| install / installed / being installed / installing / take out | installer / installée / en cours d'installation / Installe {name} / retirer (Retire {name}) |
| {duration} on its own build power | {duration} avec sa propre puissance de construction |
| Stop calls it off, its metal back | Arrêter l'annule, métal remboursé |
| Shift: queued | Shift : en file |
| Builds {n} more kinds (an enhancement's effect) / {more} others | Options de construction +{n} (as Santé +{n}, Vue +{n}) / {more} de plus |
| Mends {n} hit points a second | Régénère {n} de santé par seconde |
| {n} of the selection upgrade | Unités de la sélection concernées : {n} |
| refusals after "Ordre impossible :" it has no build power / cannot upgrade into that / needs another enhancement first | aucune puissance de construction / aucune mise à niveau vers ce type / nécessite d'abord une autre amélioration |
| SOUNDTRACK (Options, Sound) | BANDE-SON |
| BY SIDE (its choice) | PAR CAMP |
| Supreme Commander music (the mod) | Musique de Supreme Commander |
| Menu theme | Thème du menu |
| Building theme {n} | Thème de construction {n} |
| Briefing {n} | Briefing {n} |
| THE MENUS / BRIEFINGS / FILMS (the soundtrack's parts) | MENUS / BRIEFINGS / CINÉMATIQUES |
| MENU THEME (Options, Interface) | THÈME DES MENUS |
| MENUS (the Supreme Commander dialog's tab) | MENUS |
| Supreme Commander menus (the mod) | Menus de Supreme Commander |
| Lettering / Labels / Accent / Panels / Lines / Buttons (the colours' swatches) | Texte / Libellés / Accentuation / Panneaux / Lignes / Boutons |

## L'assistant d'importation de Supreme Commander et TOUT METTRE À JOUR (`pages/supcom_wizard.rs`, `supcom_wizard.rs`, `supcom.rs`)

A part (one of the four imports) is un élément (m.), never une partie: the wizard's first step is LA PARTIE
(THE GAME, a key shared with the cheats' panel). The four names are all feminine and `{parts}` may hold one
or several, so the sentences around it put a noun before the colon that carries the agreement: "Éléments
créés par une ancienne version de TA Reborn : {parts}.", "Éléments pas encore importés : {parts}.",
"Importations de Supreme Commander créées par … : {parts}.". A part's status line has no participle to agree
with its name: "Rien n'a été créé : …". Straight apostrophes and no-break spaces, as the dialog's other strings.

| English | Français |
|---|---|
| part / ticked / Tick a part to make | élément / coché / Cochez un élément à créer |
| the maps / the factions / the music / the menus' look (`{parts}`) | les cartes / les factions / la musique / l'apparence des menus |
| the wizard's steps THE GAME / WHAT TO MAKE / IMPORTING / DONE | LA PARTIE (shared) / SÉLECTION / IMPORTATION / TERMINÉ |
| UPDATE ALL / IMPORT IN ONE GO… / CHOOSE IN DETAIL… | TOUT METTRE À JOUR (as UPDATE ALL · {n}) / TOUT IMPORTER… / CHOISIR EN DÉTAIL… |
| NOT NOW / PLAY A SKIRMISH | PAS MAINTENANT (as "Pas maintenant : …") / JOUER UNE ESCARMOUCHE (as START A SKIRMISH) |
| the Supreme Commander imports (the four together) | les importations de Supreme Commander |
| the dialog's tabs / the MAPS tab | les onglets de la fenêtre / l'onglet CARTES |
| {time} to make (a card) / and {time} to make (the total) | {time} de création / et {time} pour tout créer |
| on the Mods and Maps pages | sur les pages MODS et CARTES |

## Les capacités de TA Reborn (`game/abilities.rs`, `hud/abilities.rs`, `hud/deck.rs`, `hud_classic.rs`, `validation/abilities.rs`)

Remote viewing has a noun, vision à distance (the information page, the classic tooltip, the key
binding's parenthesis, the mod check's overview), and a verb, observer à distance (the order's label,
the card's status, the pointer hint, the findings). The classic buttons are VUE À DISTANCE and, short,
VISION (VUE alone is sight, as "Vue +{n}"). Stuns are paralyser, as TA's paralysis (Paralysé,
"Insensible à la paralysie"). The mod keys in the findings are masculine, as "un WorkerTime": un
minrange, aucun paralyzetime, son paralyzetime. The HUD's strings keep straight apostrophes, the mod
check's curly ’; all put a no-break space before : ; and %.

| English | Français |
|---|---|
| weapon toggle / TOGGLE (the classic button when the toggle's own name does not fit) | changement d'armes / CHANGER |
| its other weapons / its own (the toggle's tooltip) | ses autres armes / ses propres armes |
| view from afar / remote viewing / REMOTE VIEW, VIEW | observer à distance / vision à distance / VUE À DISTANCE, VISION |
| for as long as its energy is paid | tant que l'énergie le permet |
| stealth field / sonar stealth field | champ de furtivité / champ de furtivité sonar |
| its side's units (fields, auras) | les unités de son camp |
| regeneration aura / mends (other units) / {rate} hit points a second | aura de régénération / régénère / {rate} de santé par seconde |
| minimum range / Fires no nearer than {range} | portée minimale / Portée minimale {range} (as "Portée {range}") |
| stun / Stuns for {secs} s / TA's paralyzers (paralyzer=1) | paralysie / Paralyse pendant {secs} s / arme paralysante au sens de TA |

## Les sons des mods (`validation.rs` : modules sonores, jeux de sons ; `supcom_factions.rs`)

| English | Français |
|---|---|
| sound add-on (`gamedata/sound_<name>.tdf`) | module sonore |
| sound set (a section of `[SOUNDSETS]`) | jeu de sons (as jeu de tuiles): "le jeu de sons {name}", "{key} du jeu de sons {set}" |
| firing sound under the water / firing loop / its end | son de tir sous l’eau / boucle de tir / fin de la boucle de tir (de {name}) |
| a category's base (its `base` key) | base de la catégorie {category} |
| a side's alerts (its announcer) | alertes (as UNIT REPLIES' help) |
| stream information (FLAC) | informations de flux |
| the units' sounds (after "Création de {unit}") | l'ensemble des sons des unités (an article after "de" would read "de les") |

## Les effets des mods (`validation.rs` : effets de particules dans `effects/*.tdf`, l’aspect d’une arme, la couleur du faisceau d’adjacence)

Mod keys and values (`rgbcolor`, `thickness`, `kind=spark…`, `direction`, `AdjacencyBeamColor`, `emit-sfx`)
stay as written; a key with its value is "l’entrée {key}={value} de {name}", as the sound sets'. Spring
(the engine) is a name: "comme le fait Spring". An effect "s’affiche" (it plays nothing: il n’affiche rien).

| English | Français |
|---|---|
| effect (a particle effect: a section of `effects/*.tdf`) | effet : "l’effet {name} (effects/*.tdf)", "effet de {name} pour emit-sfx {sfx}" |
| burst (a section within an effect, of one kind: spark, ember, glow…) | gerbe (f., as une gerbe d’étincelles) : "La gerbe {burst} de {effect}", "Donnez-lui kind=…" |
| particle | particule |
| muzzle flash / trail (a weapon's GAF animations) | flamme de bouche de {name} / traînée de {name} |
| fire / trail / hit / water hit effect | effet de tir / de traînée / d’impact / d’impact sur l’eau de {name} (as "son de tir de {name}") |
| its kind's own (colours, width, value: its kind's defaults) | propre à son type : "dans les couleurs propres à son type", "la valeur propre à son type est utilisée" |
| beam (Supreme Commander's adjacency beam) | faisceau |
| an effect costs every frame it plays | un effet coûte du temps à chaque image tant qu’il s’affiche |

## Les boucliers (`hud/shield.rs`, `hud/deck.rs`, `hud/abilities.rs`, `validation/abilities.rs`)

A shield is a bouclier (as "chaque bouclier" in the archives); a shield bubble a bulle de bouclier, bulle
for short (f.: la leur, celle d’une amélioration); a shield whose hit points run out s'effondre (son
effondrement) and revient. Its hit points are santé, as a unit's ("{health} de santé"). The HUD's strings
keep straight apostrophes, the mod check's curly ’; all put a no-break space before : and ;. A shield's
mod keys are entrées: "des entrées de bouclier".

| English | Français |
|---|---|
| shield / Shield {now} / {most} (the card's gauge) | bouclier / Bouclier {now} / {most} (as "Santé {now} / {max}") |
| shield bubble / bubble | bulle de bouclier / bulle |
| personal shield | bouclier personnel |
| collapse / collapsed / after collapsing | s'effondrer / effondré / après son effondrement |
| Shield off / Shield down: short of energy / coming up in {secs} s / back in {secs} s | Bouclier désactivé / Bouclier inactif : trop peu d'énergie / Bouclier actif dans {secs} s / de retour dans {secs} s |
| shield keys (a mod's) | entrées de bouclier |

## La logistique (`game.rs`, `hud/deck.rs`, `hud/logistics.rs`, `hud_classic.rs`, `validation/logistics.rs`)

Mods can give units air transports with slots, teleporting, drones and factories that move. The
order is Téléporter (an infinitive, as Déplacer, Décharger); a unit se téléporte. Its charge (energy
over some seconds, paid before it goes) is sa charge ("une fois sa charge payée"). The HUD's strings
keep straight apostrophes, the mod check's curly ’; all put a no-break space before : ; and %. The
mod keys are masculine: son Unit, un Count, le Piece d’un drone. The overview's second line agrees
with Logistique: "Jouée comme le décrit docs/MODDING.md".

| English | Français |
|---|---|
| teleport (the order) / to teleport / teleporting | Téléporter / se téléporter / téléportation |
| TELEPORT / WARP (TA's 1997 panel: long and short) | TÉLÉPORTER / TÉLÉP. |
| Charging to teleport / About to teleport (the card) | Charge de la téléportation : {pct} % / Téléportation imminente |
| charge (a teleport's) | charge ("une charge de téléportation") |
| drone / {name} drone (the mod check's reference) / Keeps {n} drones | drone (m.) / drone de {name} / "Drones ({name}) : {n}" |
| slot (an air transport's, for one passenger) / transport slots (TransportSlots) | emplacement / emplacements de transport; sizes as labels: petits : {small}, moyens : {medium}, grands : {large} |
| factory that moves (MobileFactory) | usine mobile |
| TA Reborn's logistics (the report's overview) | Logistique de TA Reborn |

## Les façons de reprendre, les listes de mods, la bataille rapide et OPTIMISER POUR CE PC (`pages/play.rs`, `pages/mod_order.rs`, `pages/maps.rs`, `pages/benchmark.rs`, `app.rs`, `app/events.rs`)

A mod is le mod, so "what needs it" (the mods that depend on it, any number) is "ce qui en dépend" and "what
it needs" is "ce dont il a besoin". A map's mod or map pack are both masculine: "un mod ou un pack de cartes
désactivé. Activez-le". A placeholder may appear no more often than in the English (merge.py counts them).
Straight apostrophes and no-break spaces, as the launcher's other strings; the skins' notices keep ’. The
search keyword lists are matched with the English ones too: French words, with the unaccented spellings
players type (as the earlier lists), lower case.

| English | Français |
|---|---|
| WAYS BACK IN (caption over the buttons after a crash) / WAYS BACK IN BELOW (PLAY's well) / SEE BELOW | POUR REPRENDRE / OPTIONS CI-DESSOUS / VOIR CI-DESSOUS |
| CONTINUE FROM AUTOSAVE / WATCH TO THE CRASH / TRY WITHOUT MODS | REPRENDRE LA SAUVEGARDE AUTO / REVOIR JUSQU'AU PLANTAGE / ESSAYER SANS MODS |
| SAFE GRAPHICS / TRY DIRECT3D 12 / TRY VULKAN; once (for one start) | GRAPHISMES SANS ÉCHEC (as mode sans échec) / ESSAYER DIRECT3D 12 / ESSAYER VULKAN; une fois |
| NEXT MISSION / ALL SAVES AND REPLAYS | MISSION SUIVANTE / SAUVEGARDES ET REPLAYS |
| THE LOAD ORDER HAS A PROBLEM / MODS NEED ATTENTION / FIX IT / CHECK THE LOAD ORDER | PROBLÈME D'ORDRE DE CHARGEMENT / MODS À VÉRIFIER (as CARRIÈRE À VÉRIFIER) / CORRIGER / VOIR L'ORDRE DE CHARGEMENT |
| mod set (a named load order) / MOD SET / SAVE AS SET… / YOUR SETS / Unsaved order | liste de mods (f.) / LISTE DE MODS / SAUVER EN LISTE… / VOS LISTES / Ordre non enregistré |
| roll back (a mod to the version its update replaced) / ROLL BACK TO {version} | rétrograder (RÉTROGRADER, RÉTROGRADER {name} ?) / RÉTROGRADER EN {version} |
| AS A MOD OF ITS OWN / a mod's download (a package not installed yet) | COMME UN MOD À PART / le fichier téléchargé d'un mod |
| SHOW HIDDEN / SHOW {name} / MANAGE {name} IN MODS / TURN ON {name} | VOIR LES MASQUÉS / VOIR {name} / GÉRER {name} DANS MODS / ACTIVER {name} |
| OVERHAUL (a mod kind, beside NEW RACE, TOTAL CONVERSION) | REFONTE |
| QUICK BATTLE's options: OPPONENTS / SURPRISE ME | ADVERSAIRES / SURPRENEZ-MOI |
| EDIT MAP / REMOVE MAP (one's own map) / CAMPAIGN MISSIONS / OPEN THE CAMPAIGN | MODIFIER LA CARTE / RETIRER LA CARTE / MISSIONS DE CAMPAGNE / OUVRIR LA CAMPAGNE |
| OPTIMISE FOR THIS PC / WHAT APPLY CHANGES / WHAT APPLY CHANGED / BENCHMARK REPORT | OPTIMISER POUR CE PC / CHANGEMENTS À APPLIQUER / CHANGEMENTS APPLIQUÉS / RAPPORT DU BENCHMARK |
| The benchmark run {when} … ({when}: à l'instant, hier, il y a 2 j) | Le passage du benchmark effectué {when} … |
| ELSEWHERE IN THE LAUNCHER / the search's kinds PAGE, SKIN | AILLEURS DANS LE LANCEUR / PAGE, APPARENCE |
| SKIP THE INTRO | PASSER L'INTRO |
| credits roles DEVELOPMENT / QUALITY ASSURANCE / VOICE | DÉVELOPPEMENT / ASSURANCE QUALITÉ / VOIX |
| Level {level} · {rank} (the level first) | Niveau {level} · {rank} |

## Le bonus des joueurs ordinateur, +showranges et le tir plus cher que le stockage (`setup.rs`, `menu.rs`, `app.rs`, `result.rs`, `pages/maps.rs`, `chat.rs`, `controls.rs`, `hud/ranges.rs`, `hud/info.rs`, `hud/companion_map.rs`)

A computer player's bonus (Forged Alliance's AIx: more income and build power, the same prices) is le bonus
(invariable, as the mod check's bonus d’adjacence); the row's caption BONUS has five letters beside DIFFICULTÉ and ADVERSAIRES. "This much more"
is worded with the percentage chosen ("augmentent de ce pourcentage", "d'autant plus vite"). Stockpile is
stock, so a shot's price is "d'énergie stockée", never "en stock". Straight apostrophes and no-break
spaces, as the game's other strings.

| English | Français |
|---|---|
| bonus / BONUS (a seat's row, QUICK BATTLE's row) | bonus (m., invariable) / BONUS |
| COMPUTER BONUS · {who} / Computer bonus: {who} | BONUS DE L'IA · {who} / Bonus de l'IA : {who} |
| this much more / faster (the percentage chosen) / at the same prices | augmentent de ce pourcentage / d'autant plus vite / aux mêmes coûts |
| Blast {range} (a weapon's blast radius, captioned on the map) / the blast of their weapons | Explosion {range} / le rayon d'explosion de leurs armes |
| every range (+showranges) / construction, jamming (in its list) | toutes les portées / construction, brouillage |
| Each shot needs {need} energy in storage; you / its player can store {have} | Chaque tir exige {need} d'énergie stockée ; vous ne pouvez / son joueur ne peut en stocker que {have} |
| Waiting for energy to fire: {have} of {need} | En attente d'énergie pour tirer : {have} sur {need} |
| Minimap: {look_click} / Look there (the controls reference) | Minicarte : {look_click} / Centrer la vue à cet endroit (as the companion map's "Clic : centrer la vue") |

## Scénarios, bandes-son, préréglages de mutateurs, types d'icônes et traductions des mods ; l'atmosphère de la carte (`editor/ui.rs`, `scenario.rs`, `pages/mod_report.rs`, `settings.rs`, `validation.rs`, `validation/content.rs`, `validation/looks.rs`, `validation/translations.rs`)

A mod's mutator preset is un préréglage de mutateurs (le préréglage, as the MUTATORS tab's
PRÉRÉGLAGE); a soundtrack's list is its liste, a [[track]] un morceau (as the jukebox's) and the part
it plays (menu, battle…) its rôle ("joue le rôle {part}", "rôle pour rôle"), never élément, which is
a part of the Forged Alliance import. An icon type is un type d'icône, its shape une forme. The
Scenarios page is la page SCÉNARIOS (as la page MODS), the MUTATORS tab l'onglet MUTATEURS, the
options' SOUND "la catégorie SON des options", SOUNDTRACK in a sentence BANDE-SON. A key of a
scenario, a list, a preset or a lang file is une entrée (as mod.toml's): a finding about one opens
"L'entrée shape={shape} du type d'icône {name} …", and a preset left as TA has it is "le jeu laisse
{name} comme dans TA". A lang file's strings are des entrées or des textes; its placeholders are des
variables entre accolades, and the example "English" = "Translation" is written "Anglais" =
"Traduction". Curly apostrophes in the mod check's and the report's strings, straight ones in the
editor's, the settings' and scenario.rs's, as their neighbours; no-break spaces before : and ;.

| English | Français |
|---|---|
| mutator preset / preset / SCENARIOS & PRESETS (the mod report's group) | préréglage de mutateurs / préréglage / SCÉNARIOS ET PRÉRÉGLAGES |
| a soundtrack's list / track / part (menu, briefing, battle…) / its parts for TA's music | liste / morceau / rôle / rôle pour rôle |
| icon type / shape / icon type {name} (a reference) | type d'icône / forme / le type d’icône {name} |
| key (of a scenario, list, preset or lang file) / strings (a lang file's) | entrée / entrées, textes |
| placeholders in braces | variables entre accolades |
| switch (no_air, no_naval…) | interrupteur |
| force (a scenario's) / the game data / the side data | force / les données du jeu / les données des camps |
| id (a scenario's) / slash | identifiant / barre oblique |
| the Scenarios page / the MUTATORS tab / the options' SOUND | la page SCÉNARIOS / l'onglet MUTATEURS / la catégorie SON des options |
| DRAWN AS / Its planet's / In place of its planet's (map editor) | ASPECT / Celui de sa planète / Remplace celui de sa planète |
| weather Its world's / In place of its world's / Clear / Showers / Rain all the time (map editor) | Celle de son monde / Remplace celle de son monde / Dégagé / Averses / Pluie continue |
| An hour of its own / ITS HOUR / Where a player's is TA's day (map editor) | Heure au choix / SON HEURE / Si le joueur a choisi Jour de TA |
| OTHERS / The others: {names} (SOUNDTRACK's other soundtracks) | AUTRES / Les autres : {names} |
| LANGUAGES (the mod report's figure) | LANGUES |

## Les joueurs ordinateur des mods (`mod_ai.rs`, `pages/mods.rs`, `validation/computers.rs`, `presentation.rs`)

A mod's computer player is un joueur ordinateur (pl. joueurs ordinateur, as everywhere); TA Reborn's
own are "ceux de TA Reborn", one of them "le joueur ordinateur de TA Reborn". Its WebAssembly module
is son module (m.), a component of the contract un composant, the computer players' contract (the
WIT interface) le contrat des joueurs ordinateur, the kit (the SDK) le kit, its sandbox son bac à
sable, the game's engine le moteur du jeu; build (compile) is compiler ("Compilez-le avec ta-tools ai
build", "Compilez-le en mode release"), as Recompilez for BOS scripts. A seat is une place (as Place
libre), a computer's seat la place d'un ordinateur. An option is une option, its choices des choix
(invariable), its default sa valeur par défaut, an id un identifiant; battles' records are les
sauvegardes et les replays. The battle's notice is "{player} ne joue plus : {why}. Le joueur
ordinateur de TA Reborn prend le relais.": {player} is "IA (TA42)", feminine, so each {why} is a
clause on elle ("elle n'a pas pu démarrer", "elle est tombée en panne"), or on son module. The tools,
the code and the folder ai stay as written: "le dossier ai du mod", ta-tools ai build,
wit-component, wasm32-unknown-unknown, relaxed SIMD, WASI, export_computer_player!,
[[computer_player]]. Curly apostrophes and no-break spaces in the mod check's strings
(computers.rs, presentation.rs); straight apostrophes in mod_ai.rs and pages/mods.rs, as their
neighbours.

| English | Français |
|---|---|
| computer player / computer players (a mod's) | joueur ordinateur / joueurs ordinateur |
| COMPUTER PLAYER / COMPUTER PLAYERS (the mod card's chip) | JOUEUR ORDINATEUR / JOUEURS ORDINATEUR |
| module (WebAssembly) / component / the computer players' contract | module / composant / le contrat des joueurs ordinateur |
| kit (the SDK) / sandbox / the game's engine | kit / bac à sable / le moteur du jeu |
| seat / a computer's seat | place / la place d'un ordinateur |
| option / choice / default / id | option / choix / valeur par défaut / identifiant |
| letters (a to z), digits, hyphens and underscores | lettres de a à z, chiffres, traits d’union et tirets bas |
| the mod's ai folder | le dossier ai du mod |
| {player} stopped (the battle's notice) | {player} ne joue plus |
| TA Reborn's own (computer players) | ceux de TA Reborn |
| PLAY AGAINST IT / PLAY AGAINST… (with a menu of them) / PLAY AGAINST {name} (the Mods page's buttons) | JOUER CONTRE LUI / JOUER CONTRE… / JOUER CONTRE {name} |
| FOLLOWS YOUR SIGNALS / TALKS IN THE CHAT (a computer player's tags) | SUIT VOS SIGNAUX (as "Je suivrai vos signaux") / PARLE DANS LA DISCUSSION (the chat is la discussion, as the battle's DISCUSSION; its lines are des répliques) |
| COMPUTER PLAYERS · {n} (the Mods page's switch) / Back to every mod | JOUEURS ORDINATEUR · {n} / Revenir à tous les mods |
| the game's skirmish page / a multiplayer lobby, multiplayer lobbies | la page d'escarmouche du jeu / un salon multijoueur, des salons multijoueurs (as batailles multijoueurs) |
| for any computer's seat, enemy or ally / in the seats against you | pour toute place d'ordinateur, ennemie ou alliée (agreeing with place) / aux places adverses |
| to choose for (a seat) / Offered for every computer's seat (once this mod is on) | à choisir pour / Proposé pour toute place d'ordinateur (une fois ce mod activé) |
| opponents and allies of their own / bring computer players of their own (mods) | leurs propres adversaires et alliés / apporter leurs propres joueurs ordinateur |
| MOD INFO says what / MOD INFO says why | INFOS DU MOD indique ce qui ne va pas / INFOS DU MOD en donne la raison (the button's name a singular subject, as "INFOS DU MOD en vérifie un") |
| A seat starts with this choice (an option's default) | Les places sont d'abord réglées sur ce choix (as the mod check's "les places sont d'abord réglées sur son premier choix") |
| TA Reborn's own computer player plays its seats instead | le joueur ordinateur de TA Reborn joue à sa place |
| the battle's chat | la discussion de la bataille |

Skirmish page (2026-12): the starts are dealt by the game unless the player chooses them.

| English | French |
|---|---|
| DEAL AGAIN (deal = the game gives each player a start by its own rule, not at random) | REDISTRIBUER |
| Let the game deal every start again | Laisser le jeu redistribuer toutes les positions de départ |
| CHOOSE STARTS (capitals: the starts on the skirmish page's map) | CHOISIR LES DÉPARTS |
| RANDOM STARTS | DÉPARTS ALÉATOIRES |
| A free start (a start no player has) | Une position de départ libre |
| {n} V {n} (a match-up chip: players against players) | {n} V {n} |
| DEFAULTS (the rules dialog's button, the rules as TA Reborn's own) | PAR DÉFAUT |
| STANDARD (the rules tag: nothing changed) | STANDARD |
| {n} more set up, for a larger map | {n} en réserve, pour une carte plus grande |

Mods page (2026-12): the load order is headed by the base game; the mods that are off wait under it.

| English | French |
|---|---|
| BASE (the plate at the head of the load order, standing for the base game) | BASE |
| OFF · {n} (the heading of the installed mods that are off, under the load order) | DÉSACTIVÉS · {n} |
| No files in common with the other mods on | Aucun fichier en commun avec les autres mods activés |

## Reborn AI et les mods inclus dans le jeu (`setup.rs`, `game.rs`, `mod_ai.rs`, `lobby/`, `modlist.rs`, `pages/mods.rs`)

TA Reborn's own computer player is named Reborn AI: kept in English everywhere, with no article ("Reborn AI
prend le relais", "Reborn AI (Difficile)"). The mod a computer player comes with is the mod it is issu de; the
lobby's "here" is du salon. A mod's name after version or copie goes behind "du mod" (autre version du mod
{name}, votre copie du mod {name}), never "de {name}": names may begin with a vowel. Straight apostrophes and
no-break spaces, as the lobby's and the launcher's other strings.

| English | Français |
|---|---|
| Reborn AI (the name) | Reborn AI |
| the mod a computer player here comes with / the mods these computer players come with | le mod dont est issu un joueur ordinateur du salon / les mods dont sont issus ces joueurs ordinateur |
| Computer players from mods | Les joueurs ordinateur issus de mods |
| CHECKING THE COMPUTER PLAYERS… (under a person's name in the lobby: 136 px) | VÉRIFICATION DES IA… |
| NO {name} / OTHER VERSION OF {name} (a mod, under a person's name) | SANS {name} / AUTRE VERSION : {name} (the state first: the line is cut at the column's end) |
| {name}: no {mod} / {name}: another version of {mod} (the host's list) | {name} : sans le mod {mod} / {name} : autre version du mod {mod} |
| seat other computer players | choisissez d'autres joueurs ordinateur |
| COMES WITH TA REBORN (tag, also after "{kind} ·") / Comes with TA Reborn (a mod's folder) | INCLUS DANS TA REBORN / Inclus dans TA Reborn (inclus: masculine singular and plural alike, after JOUEURS ORDINATEUR · as after MOD ·) |
| This mod comes with TA Reborn and is updated with it / if you would rather not have it | Ce mod est inclus dans TA Reborn et mis à jour avec lui / si vous préférez vous en passer |

## Le lanceur redessiné et l'écran de chargement (`library/head.rs`, `pages/finder.rs`, `pages/loadouts.rs`, `pages/mod_order.rs`, `pages/score.rs`, `pages/skins.rs`, `pages/tray.rs`, `ta_ui/src/settings.rs`)

| English | Français |
|---|---|
| HIDDEN, under FILTERS | MASQUÉS, sous FILTRES |
| Search mods / skins… / battles… (a library's or a list's own box) | Chercher des mods / des apparences… / des batailles… |
| out of reach (mods in the extra folder) / CANNOT BE REACHED (the folder itself) | hors d'atteinte / INACCESSIBLE |
| {n} not installed (may be 1) | {n} à installer |
| wins over {name} / gives way to {name} (load order) | l'emporte sur {name} / cède devant {name} |
| THE RUN / BEST YET / the card (a benchmark's score as a picture) | CE PASSAGE / RECORD / la fiche (never la carte: a map) |
| SURPRISE / ANOTHER (a skin drawn by lot) | SURPRISE / UNE AUTRE |
| UNDER WAY / ALL IN / Up next (downloads and installs) | EN COURS / TOUT EST PRÊT / Suivant |
| Made (one key for a map and for a whole part of the import) | Terminé (agrees with neither) |
| back to how it came / as it came / CHANGED (settings) | revenus à leur état d'origine / dans leur état d'origine / MODIFIÉS |

## The look of 1997 (December 2026)

| English | Français |
|---|---|
| medal (what an achievement earns you; the achievement is what you do) | médaille |
| wear a medal / take it off (up to five on the profile) | porter / retirer |
| the commanders of this device / change commander | commandants de cet appareil / changer de commandant |
| the wall (behind the title menu, with both sides' signs) | le mur |
| win rate / duration (a battle's) | taux de victoire / durée |

## Units named by what they are (`crates/ta_data/src/game_words.rs`)

Names on buttons and cards; many follow the original game of 1997. Advanced / Adv. = évolué; Construction = de construction; Launcher = Lance-; Tech Level = Niveau tech..

| English | Français |
|---|---|
| Commander | Commandant |
| Decoy Commander | Commandant leurre |
| Kbot Lab | Labo de Kbots |
| Adv. Kbot Lab | Labo de Kbots évolué |
| Vehicle Plant | Usine de véhicules |
| Adv. Vehicle Plant | Usine de véhicules évoluée |
| Aircraft Plant | Usine aéronautique |
| Adv. Aircraft Plant | Usine aéronautique évoluée |
| Shipyard | Chantier naval |
| Adv. Shipyard | Chantier naval évolué |
| Hovercraft Platform | Plate-forme à aéroglisseurs |
| Seaplane Platform | Plate-forme à hydravions |
| Krogoth Gantry | Chantier de Krogoth |
| Construction Kbot | Kbot de construction |
| Adv. Construction Kbot | Kbot de construction évolué |
| Construction Vehicle | Véhicule de construction |
| Adv. Construction Vehicle | Véhicule de construction évolué |
| Construction Aircraft | Avion de construction |
| Adv. Construction Aircraft | Avion de construction évolué |
| Construction Ship | Navire de construction |
| Advanced Construction Sub | Sous-marin de construction évolué |
| Construction Hovercraft | Aéroglisseur de construction |
| Construction Seaplane | Hydravion de construction |
| Resurrection Kbot | Kbot de résurrection |
| Metal Extractor | Extracteur de métal |
| Moho Mine | Mine Moho |
| Underwater Metal Extractor | Extracteur de métal sous-marin |
| Metal Maker | Convertisseur de métal |
| Moho Metal Maker | Convertisseur Moho |
| Floating Metal Maker | Convertisseur de métal flottant |
| Metal Storage | Dépôt de métal |
| Underwater Metal Storage | Dépôt de métal sous-marin |
| Energy Storage | Dépôt d'énergie |
| Underwater Energy Storage | Dépôt d'énergie sous-marin |
| Solar Collector | Capteur solaire |
| Wind Generator | Éolienne |
| Tidal Generator | Centrale marémotrice |
| Geothermal Powerplant | Centrale géothermique |
| Fusion Reactor | Réacteur à fusion |
| Cloakable Fusion Reactor | Réacteur à fusion camouflable |
| Underwater Fusion Plant | Centrale à fusion sous-marine |
| Fusion Power Plant | Centrale à fusion |
| Hydration Plant | Centrale d'hydratation |
| Radar Tower | Tour radar |
| Advanced Radar Tower | Tour radar évoluée |
| Sonar Station | Station sonar |
| Advanced Sonar Station | Station sonar évoluée |
| Targeting Facility | Station de ciblage |
| Light Laser Tower | Tour laser légère |
| Torpedo Launcher | Lance-torpilles |
| Advanced Torpedo Launcher | Lance-torpilles évolué |
| Dragon's Teeth | Dents de dragon |
| Floating Dragon's Teeth | Dents de dragon flottantes |
| Fortification Wall | Mur de fortification |
| Air Repair Pad | Aire de réparation |
| Galactic Gate | Porte galactique |
| Implosion Device | Bombe à implosion |
| Alien Beacon | Balise extraterrestre |
| Mobile Artillery | Artillerie mobile |
| Missile Frigate | Frégate lance-missiles |
| Doomsday Machine | Apocalypsus |
| Truck | Camion |
| Area Mine | Mine de zone |
| Focused Mine | Mine ciblée |
| HE Area Mine | Mine de zone explosive |
| Precision Mine | Mine de précision |
| Nuclear Mine | Mine nucléaire |

## The Windows setup (`installer/texts.toml`, beside NSIS's own words)

The reader is "vous", as in the game and in NSIS. A button named in a sentence, as NSIS has it, without quotation
marks: "cliquez sur Parcourir".

| English | Français |
|---|---|
| Setup | le programme d'installation, or left out ("Le jeu a été trouvé ici") |
| to close Setup | pour quitter le programme d'installation (short of room: pour quitter l'installation) |
| original game / your own copy of Total Annihilation | jeu original / votre propre exemplaire de Total Annihilation |
| shortcut / logs / administrator rights | raccourci / journaux / droits d'administrateur |
| Browse / Finish / Retry / No | Parcourir / Fermer / Recommencer (Windows' word in a message box, not NSIS's "Réessayer") / Non |
| Get it on Steam / Detect again | L'obtenir sur Steam / Rechercher à nouveau |
| the launcher's Play page | la page JOUER du lanceur |
