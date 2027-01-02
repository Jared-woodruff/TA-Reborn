//! Computer players that talk. In single-player battles the enemy's computer players greet
//! you, answer what you say (who they are, how they are doing, how many units they have),
//! and taunt you all battle long: at first contact, over your buildings and theirs, your costly
//! units and theirs, their experimental units and yours, units captured, your economy running
//! dry, your Commander under fire, the armies' sizes, the minutes gone by, their last stand;
//! they cry foul at cheats and take defeat with more or less grace. Each is a persona, a name
//! and a title, who remembers the player from battles before (`rivals.rs`): a rematch has its
//! own greeting. Their lines come in as transmissions (`hud/comms.rs`), the link established
//! while they "type", and stay on the chat. Only this computer hears them; nothing here
//! touches the battle. The ENEMY TRANSMISSIONS setting (`ai_chatter`) turned off mutes them
//! from that moment, mid-battle too ([`Chatter::set_muted`]): they go on watching the battle,
//! so turned on again they take it up from there, with no greeting come too late.
//!
//! A mod's sides may speak in a way of their own, with names, a title and lines of theirs
//! (`chatter/*.toml`, `ta_data::chatter`: [`Manners`]).

use std::collections::BTreeMap;
use std::sync::Arc;

use ta_sim::{Locomotion, Sim, SimEvent};
use ta_ui::i18n::{fill, kept, n, t, td};

use crate::chat::ChatLine;
use crate::rivals::{Rival, Rivals};

/// Seconds a computer player keeps quiet after speaking (answers to the player excepted).
const QUIET: f32 = 20.0;
/// Seconds between looks at how the battle goes.
const LOOK: f32 = 20.0;
/// Units lost (or killed) between two looks that make a battle worth a remark.
const BATTLE: u64 = 10;
/// Seconds of silence after which someone may say something.
const IDLE: f32 = 180.0;
/// Seconds between two remarks of a kind that keeps coming up (buildings lost, a stalling
/// economy, the armies' sizes, the Commander under fire).
const AGAIN: f32 = 150.0;
/// Metal a unit costs to count as an experimental (the Krogoth, the Big Bertha...), and a
/// mobile unit to be worth a remark when it is lost (a Goliath, a Bulldog...).
const EXPERIMENTAL: f32 = 4000.0;
const COSTLY: f32 = 700.0;
/// The minutes that get a remark.
const MILESTONES: [u32; 6] = [10, 20, 30, 45, 60, 90];

/// A computer player's manner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Temper {
    /// An Arm officer: correct and dry.
    Proud,
    /// A Core intelligence: cold and clinical.
    Cold,
    /// A mercenary sort: loud and cheeky.
    Brash,
}

/// What prompts a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Moment {
    Greeting,
    Hello,
    GoodGame,
    Taunted,
    Surrender,
    Question,
    Sorry,
    Chat,
    /// Its own Commander was destroyed.
    LostCommander,
    /// The player's Commander was destroyed.
    KilledCommander,
    /// It lost the game.
    Defeated,
    /// The player lost the game.
    Won,
    /// The player launched a nuclear missile.
    NukeIncoming,
    /// It launched one.
    NukeLaunched,
    BattleLost,
    BattleWon,
    Idle,
    Cheat,
    /// The first fight between it and the player.
    FirstContact,
    /// It destroyed one of the player's buildings.
    TookBuilding,
    /// The player destroyed one of its factories or other costly buildings.
    LostBuilding,
    /// It finished an experimental ({unit}); the player did.
    Experimental,
    EnemyExperimental,
    /// The player's energy or metal ran dry.
    Stalling,
    /// {minutes} minutes have gone by.
    Milestone,
    /// Its army is twice the player's; the player's twice its.
    Outnumber,
    Outnumbered,
    /// The player's Commander is under its fire, badly hurt.
    CommanderHit,
    /// One of its units ({unit}, costly) destroyed one of the player's; the player destroyed
    /// one of its.
    KilledUnit,
    LostUnit,
    /// The player destroyed its experimental ({unit}); it destroyed the player's.
    KilledExperimental,
    ExperimentalDown,
    /// The player captured one of its units ({unit}).
    Captured,
    /// Its factories are all gone, and it fights on.
    LastStand,
    /// Its greeting to a player it has met before: who won the last battle, the player or it.
    RematchWon,
    RematchLost,
    /// The player asked who it is ({name}), where it is, how it is doing (winning or not),
    /// what it is building, how many units it has ({units}); offered a truce; paid a
    /// compliment; asked for help.
    AskWho,
    AskWhere,
    AskHowWinning,
    AskHowLosing,
    AskBuild,
    AskCount,
    Truce,
    Compliment,
    Help,
}

const NAMES_PROUD: &[&str] = &["Marshal Hale", "Colonel Voss", "Major Arden", "Captain Reyes", "General Sato", "Commodore Lind", "Brigadier Okafor", "Colonel Brandt"];
const NAMES_COLD: &[&str] = &["Overseer Kaan", "Directive Nine", "Prime Malgrim", "Cortex Theta", "Arbiter Vex", "Unit Zero", "Subroutine Aleph", "Warden Hex"];
const NAMES_BRASH: &[&str] = &["Rook", "Blitz", "Crusher Mags", "Sparks", "Duke", "Tinker", "Scrapjaw", "Boom Lacy"];

/// A way of speaking a mod brings (`ta_data::chatter::Manner`), its words kept for the program's life as TA
/// Reborn's own are.
struct Own {
    /// The sides (upper case) whose computer players speak so; none: any side's may.
    sides: Vec<String>,
    title: &'static str,
    names: Vec<&'static str>,
    /// Whose lines stand in for those it does not give; none: it says nothing then.
    like: Option<Temper>,
    /// Its lines by their moments' keys ([`Moment::key`]).
    lines: BTreeMap<&'static str, Vec<&'static str>>,
}

/// The ways of speaking the mods in play bring, for the computer players of a battle.
#[derive(Clone, Default)]
pub struct Manners(Vec<Arc<Own>>);

impl Manners {
    /// Those of the game's files.
    pub fn read(vfs: &ta_vfs::Vfs) -> Manners {
        Manners::of(&ta_data::chatter::read(vfs))
    }

    fn of(manners: &[ta_data::chatter::Manner]) -> Manners {
        let own = |m: &ta_data::chatter::Manner| Own {
            sides: m.sides.clone(),
            title: kept(&m.title),
            names: m.names.iter().map(|name| kept(name)).collect(),
            like: Temper::like(&m.like),
            lines: m.lines.iter().map(|(&key, lines)| (key, lines.iter().map(|line| kept(line)).collect())).collect(),
        };
        Manners(manners.iter().map(|m| Arc::new(own(m))).collect())
    }
}

/// Who a computer player is to its enemies: its name, and how it speaks.
#[derive(Clone)]
struct Persona {
    name: &'static str,
    /// A mod's way, where it speaks in one.
    own: Option<Arc<Own>>,
    /// Whose lines of TA Reborn's it speaks in, or falls back on.
    temper: Option<Temper>,
}

impl Persona {
    /// What it is: the words under its name on its transmissions (a mod's as the mod translates them;
    /// TA Reborn's are translated where they are shown).
    fn title(&self) -> &'static str {
        match &self.own {
            Some(own) => td(own.title),
            None => self.temper.map_or("", Temper::title),
        }
    }

    /// What it may say at a moment (nothing: it lets it pass), and whether that is a mod's.
    fn lines(&self, moment: Moment) -> (&[&'static str], bool) {
        match self.own.as_ref().and_then(|own| own.lines.get(moment.key())) {
            Some(own) => (own, true),
            None => (self.temper.map_or(&[], |temper| lines(moment, temper)), false),
        }
    }
}

/// A line in the current language: one of TA Reborn's, or a mod's (`own`).
fn in_words(line: &'static str, own: bool) -> &'static str {
    if own { td(line) } else { t(line) }
}

/// A persona for a computer player of `side`. One a mod's way of speaking is for (`manners`) speaks
/// so, two of a side in two ways where there are two. Any other speaks as TA Reborn's do, or in a mod's
/// way for any side: whichever is heard least so far. Of TA Reborn's its temper goes by its side (two of
/// a kind: the second is the loud one, and so on in turn). Its name is one of that temper's, or that
/// way's, drawn by `rng`, which nobody of `taken` has. One the player has met before (`rivals`) comes
/// back one time in two, for a rematch.
fn draw(side: &str, manners: &Manners, taken: &[Persona], rivals: &Rivals, rng: &mut u64) -> Persona {
    let side = side.to_ascii_uppercase();
    let free = |nm: &&'static str| !taken.iter().any(|p| p.name == *nm);
    let theirs: Vec<Option<&Arc<Own>>> = manners.0.iter().filter(|m| m.sides.contains(&side)).map(Some).collect();
    let among = if theirs.is_empty() { std::iter::once(None).chain(manners.0.iter().filter(|m| m.sides.is_empty()).map(Some)).collect() } else { theirs };
    let heard = |way: &Option<&Arc<Own>>| {
        taken.iter().filter(|p| match (&p.own, way) { (Some(a), Some(b)) => Arc::ptr_eq(a, b), (a, b) => a.is_none() && b.is_none() }).count()
    };
    let least = among.iter().map(heard).min().unwrap_or(0);
    let open: Vec<Option<&Arc<Own>>> = among.into_iter().filter(|way| heard(way) == least).collect();
    let own = if open.len() > 1 { open[(next(rng) % open.len() as u64) as usize] } else { open[0] };
    let (temper, names) = match own {
        Some(own) => (own.like, own.names.as_slice()),
        None => {
            let own = match side.as_str() {
                "CORE" => Temper::Cold,
                "ARM" => Temper::Proud,
                _ => Temper::Brash,
            };
            let other = if own == Temper::Brash { Temper::Proud } else { Temper::Brash };
            let count = |temper: Temper| taken.iter().filter(|p| p.own.is_none() && p.temper == Some(temper)).count();
            let temper = if count(own) > count(other) { other } else { own };
            (Some(temper), temper.names())
        }
    };
    let start = (next(rng) % names.len() as u64) as usize;
    let met = |nm: &&'static str| rivals.get(nm).is_some();
    let known: Vec<&'static str> = names.iter().copied().filter(met).filter(free).collect();
    let rematch = (!known.is_empty() && next(rng).is_multiple_of(2)).then(|| known[(next(rng) % known.len() as u64) as usize]);
    let name = rematch
        .or_else(|| (0..names.len()).map(|k| names[(start + k) % names.len()]).find(free))
        // (A temper's names all taken, in the largest battles: another's; a mod's, the same again with a
        // number.)
        .or_else(|| NAMES_PROUD.iter().chain(NAMES_COLD).chain(NAMES_BRASH).copied().filter(|_| own.is_none()).find(free))
        .or_else(|| (2..100).map(|k| kept(&format!("{} {k}", names[start]))).find(free))
        .unwrap_or(names[0]);
    Persona { name, own: own.cloned(), temper }
}

/// What a battle's draw of its personas starts from: its seed.
fn draw_seed(seed: u64) -> u64 {
    seed ^ 0x5DEE_CE66_D1CE_4E5B
}

/// Who fights a battle between computer players, for those who watch it: a persona's name for each
/// of `seats` (its side; none for a seat with a name of its own, a mod's computer player), all
/// different. Drawn from the battle's `seed` and the mods' ways of speaking alone, as a player's
/// enemies are ([`Chatter::new`]) but with no rivals of theirs among them, so that everybody who
/// opens its replay knows them by the same names.
pub fn persona_names(seats: &[Option<&str>], seed: u64, manners: &Manners) -> Vec<Option<&'static str>> {
    let mut rng = draw_seed(seed);
    let mut taken: Vec<Persona> = Vec::new();
    seats
        .iter()
        .map(|side| {
            side.map(|side| {
                let drawn = draw(side, manners, &taken, &Rivals::default(), &mut rng);
                let name = drawn.name;
                taken.push(drawn);
                name
            })
        })
        .collect()
}

/// Every persona, the mods' (`manners`) too, as a rival the player beat last time (`won`) or lost to:
/// captures' (`TA_RIVALS=won|lost`) rematches.
pub fn every_rival(won: bool, manners: &Manners) -> Rivals {
    let mut rivals = Rivals::default();
    let theirs = manners.0.iter().flat_map(|m| &m.names);
    let names: Vec<String> = NAMES_PROUD.iter().chain(NAMES_COLD).chain(NAMES_BRASH).chain(theirs).map(|n| n.to_string()).collect();
    rivals.record(&names, won, 0);
    rivals
}

impl Temper {
    /// What a persona of this manner is: the title under its name on its transmissions.
    fn title(self) -> &'static str {
        match self {
            Temper::Proud => n("FIELD COMMANDER"),
            Temper::Cold => n("MACHINE INTELLIGENCE"),
            Temper::Brash => n("MERCENARY"),
        }
    }

    fn names(self) -> &'static [&'static str] {
        match self {
            Temper::Proud => NAMES_PROUD,
            Temper::Cold => NAMES_COLD,
            Temper::Brash => NAMES_BRASH,
        }
    }

    /// The one a mod's way of speaking falls back on (`ta_data::chatter::LIKE`), if any.
    fn like(word: &str) -> Option<Temper> {
        match word {
            "proud" => Some(Temper::Proud),
            "cold" => Some(Temper::Cold),
            "brash" => Some(Temper::Brash),
            _ => None,
        }
    }
}

impl Moment {
    /// Its key in a mod's file (`ta_data::chatter::MOMENTS`).
    fn key(self) -> &'static str {
        use Moment::*;
        match self {
            Greeting => "greeting",
            RematchWon => "rematch_won",
            RematchLost => "rematch_lost",
            Hello => "hello",
            GoodGame => "good_game",
            Taunted => "taunted",
            Surrender => "surrender",
            Question => "question",
            Sorry => "sorry",
            Chat => "chat",
            LostCommander => "lost_commander",
            KilledCommander => "killed_commander",
            Defeated => "defeated",
            Won => "won",
            NukeIncoming => "nuke_incoming",
            NukeLaunched => "nuke_launched",
            BattleLost => "battle_lost",
            BattleWon => "battle_won",
            Idle => "idle",
            Cheat => "cheat",
            FirstContact => "first_contact",
            TookBuilding => "took_building",
            LostBuilding => "lost_building",
            Experimental => "experimental",
            EnemyExperimental => "enemy_experimental",
            Stalling => "stalling",
            Milestone => "milestone",
            Outnumber => "outnumber",
            Outnumbered => "outnumbered",
            CommanderHit => "commander_hit",
            KilledUnit => "killed_unit",
            LostUnit => "lost_unit",
            // (The player destroyed its; it destroyed the player's.)
            KilledExperimental => "lost_experimental",
            ExperimentalDown => "killed_experimental",
            Captured => "captured",
            LastStand => "last_stand",
            AskWho => "ask_who",
            AskWhere => "ask_where",
            AskHowWinning => "ask_how_winning",
            AskHowLosing => "ask_how_losing",
            AskBuild => "ask_building",
            AskCount => "ask_how_many",
            Truce => "truce",
            Compliment => "compliment",
            Help => "help",
        }
    }
}

fn lines(moment: Moment, temper: Temper) -> &'static [&'static str] {
    use Moment::*;
    use Temper::*;
    match (moment, temper) {
        (Greeting, Proud) => &const { [n("Commander. May the better tactician win."), n("Arm forces in position. Good luck, Commander."), n("Let's keep this clean, Commander."), n("Commander. Let's give the historians something to write about."), n("All units, the enemy is in theatre. Begin.")] },
        (Greeting, Cold) => &const { [n("Target acquired. Resistance is inefficient."), n("Your consciousness will be patterned. Eventually."), n("Initiating conquest protocol."), n("Your biological limitations have been factored in."), n("Patterning facilities stand ready for your arrival.")] },
        (Greeting, Brash) => &const { [n("Hope you brought a spare Commander!"), n("Let's see what you've got!"), n("Build fast. It won't matter, but build fast."), n("Mind if I take your base? Thanks!"), n("Ooh, a new victim. I mean, opponent.")] },
        (Hello, Proud) => &const { [n("Greetings, Commander."), n("Good luck to you too."), n("Likewise, Commander. Now, to business.")] },
        (Hello, Cold) => &const { [n("Greeting acknowledged."), n("Salutations are irrelevant."), n("Hello. Goodbye soon.")] },
        (Hello, Brash) => &const { [n("Hey yourself!"), n("gl hf. Mostly hf for me."), n("Hi! Bye! Mostly bye.")] },
        (GoodGame, Proud) => &const { [n("gg, Commander."), n("Good game. Well fought.")] },
        (GoodGame, Cold) => &const { [n("gg. Data retained for analysis."), n("Game assessment: good.")] },
        (GoodGame, Brash) => &const { [n("gg!"), n("gg. Rematch?")] },
        (Taunted, Proud) => &const { [n("Big words from a small army."), n("We'll see who's laughing when the smoke clears."), n("Save your breath for the debriefing."), n("Bluster won't hold a ridge, Commander.")] },
        (Taunted, Cold) => &const { [n("Insolence logged."), n("Your threat rating has been downgraded."), n("Noise detected. Ignoring."), n("Emotional outburst detected. How quaint.")] },
        (Taunted, Brash) => &const { [n("Oh, it's ON now."), n("Talk is cheap. Tanks aren't."), n("Come over here and say that."), n("Says the one who's losing. Probably. I haven't checked.")] },
        (Surrender, Proud) => &const { [n("The Arm does not surrender."), n("Not while I have a Commander standing.")] },
        (Surrender, Cold) => &const { [n("Surrender is not in my programming."), n("Negative.")] },
        (Surrender, Brash) => &const { [n("Ha! Never!"), n("You first.")] },
        (Question, Proud) => &const { [n("That's classified, Commander."), n("Wouldn't you like to know.")] },
        (Question, Cold) => &const { [n("Query rejected."), n("Insufficient clearance.")] },
        (Question, Brash) => &const { [n("Dunno. Probably!"), n("Ask me after the battle.")] },
        (Sorry, Proud) => &const { [n("Apology accepted. The attack continues.")] },
        (Sorry, Cold) => &const { [n("Apology noted. Irrelevant.")] },
        (Sorry, Brash) => &const { [n("No you're not!")] },
        (Chat, Proud) => &const { [n("Stay focused, Commander."), n("Less talk, more metal."), n("Noted."), n("Mind the war, Commander.")] },
        (Chat, Cold) => &const { [n("Irrelevant."), n("Processing... still irrelevant."), n("Your words are being archived."), n("Your input has been compressed. To nothing.")] },
        (Chat, Brash) => &const { [n("Uh huh."), n("Cool story."), n("Keep typing. I'll keep building."), n("Typing won't save you, but I respect the effort.")] },
        (LostCommander, Proud) => &const { [n("Commander down! All units, hold the line!"), n("You'll pay for that.")] },
        (LostCommander, Cold) => &const { [n("Command unit lost. Rerouting."), n("Critical failure. Compensating.")] },
        (LostCommander, Brash) => &const { [n("My Commander! That was my favourite!"), n("Okay, THAT hurt.")] },
        (KilledCommander, Proud) => &const { [n("Your Commander has fallen."), n("Commander eliminated. Stand down."), n("The war is over for you, Commander.")] },
        (KilledCommander, Cold) => &const { [n("Enemy command unit terminated."), n("Your Commander has been decommissioned."), n("Your consciousness is ready for patterning.")] },
        (KilledCommander, Brash) => &const { [n("Boom! Did you need that?"), n("Scratch one Commander!"), n("And THAT'S how it's done!")] },
        (Defeated, Proud) => &const { [n("gg. Well fought, Commander."), n("The Arm will remember this."), n("Well played. I salute you, Commander.")] },
        (Defeated, Cold) => &const { [n("This is not the end. The Core is eternal."), n("Defeat recorded. Backup consciousness activating."), n("Shutting down. Your designation has been remembered.")] },
        (Defeated, Brash) => &const { [n("gg... I'll be back. With more tanks."), n("Fine. FINE. gg."), n("Okay, okay, you win. This time!")] },
        (Won, Proud) => &const { [n("gg, Commander. You fought well."), n("Victory. Better luck next time."), n("Your forces fought bravely. It wasn't enough.")] },
        (Won, Cold) => &const { [n("Your consciousness will be patterned. gg."), n("Conquest complete."), n("Resistance ended. Your tactics are archived for study.")] },
        (Won, Brash) => &const { [n("Too easy! gg."), n("gg! Rematch? I'll go easy. Maybe."), n("gg! Same time tomorrow?")] },
        (NukeIncoming, Proud) => &const { [n("Nuclear launch detected! Take cover!"), n("A nuke? So that's how it's going to be.")] },
        (NukeIncoming, Cold) => &const { [n("Nuclear launch detected. Calculating losses."), n("Crude. Effective.")] },
        (NukeIncoming, Brash) => &const { [n("Is that a NUKE?!"), n("Oh no. Oh no no no.")] },
        (NukeLaunched, Proud) => &const { [n("Missile away. Nothing personal, Commander.")] },
        (NukeLaunched, Cold) => &const { [n("Look up, Commander."), n("Special delivery.")] },
        (NukeLaunched, Brash) => &const { [n("Heads up! Literally!"), n("Special delivery!")] },
        (BattleLost, Proud) => &const { [n("A costly engagement. We'll regroup."), n("You fight well. For now."), n("We'll be back, and in greater numbers.")] },
        (BattleLost, Cold) => &const { [n("Acceptable losses."), n("Losses within projections. Mostly."), n("Units lost. Replacements already in production.")] },
        (BattleLost, Brash) => &const { [n("That was my best army!"), n("Lucky shots. All of them."), n("Okay, that one was on me.")] },
        (BattleWon, Proud) => &const { [n("Your forces were outmatched."), n("Send more. We'll wait."), n("Next time, bring more than that.")] },
        (BattleWon, Cold) => &const { [n("Your forces were inadequate."), n("Enemy attrition: optimal."), n("Your offensive has been neutralised.")] },
        (BattleWon, Brash) => &const { [n("Is that all you've got?"), n("Who's next?"), n("Thanks for the target practice!")] },
        (Idle, Proud) => &const { [n("Quiet out there, Commander. Too quiet."), n("Still building? So are we."), n("Planning something, Commander? I'd hope so.")] },
        (Idle, Cold) => &const { [n("Your silence has been noted."), n("Scanning... still there, Commander?"), n("Inactivity detected. Are you malfunctioning?")] },
        (Idle, Brash) => &const { [n("Hello? Anyone home?"), n("I'm getting bored over here."), n("Wake me up when something explodes.")] },
        (Cheat, Proud) => &const { [n("That's hardly fair, Commander."), n("Cheating? The Arm expected better.")] },
        (Cheat, Cold) => &const { [n("Anomaly detected. Cheat logged."), n("Rule violation recorded.")] },
        (Cheat, Brash) => &const { [n("Cheater! I saw that!"), n("Oh, come ON!")] },
        (FirstContact, Proud) => &const { [n("Contact. So this is where you've been hiding."), n("Enemy forces sighted. Engaging."), n("There you are, Commander."), n("Eyes on the enemy. Here we go.")] },
        (FirstContact, Cold) => &const { [n("Hostile units located. Initiating elimination."), n("Contact established. Probability of your survival: declining."), n("Target acquired."), n("Biological signatures located. Commencing cleanup.")] },
        (FirstContact, Brash) => &const { [n("Found you!"), n("Oh, hello there!"), n("Tag, you're it!"), n("There you are! I was getting lonely.")] },
        (TookBuilding, Proud) => &const { [n("One less building for you to worry about."), n("Your base is thinning out, Commander."), n("Structure destroyed. Next."), n("Your base planning could use some work, Commander.")] },
        (TookBuilding, Cold) => &const { [n("Structure dismantled. Recycling recommended."), n("Your infrastructure is deteriorating."), n("Demolition complete."), n("Structure reclassified: rubble.")] },
        (TookBuilding, Brash) => &const { [n("Oops! Was that important?"), n("Kaboom! Next!"), n("I'm redecorating your base."), n("Bet that one was important!")] },
        (LostBuilding, Proud) => &const { [n("That was well defended. Impressive."), n("A setback. Nothing more."), n("You'll pay for that one."), n("A clean strike. I'll remember it.")] },
        (LostBuilding, Cold) => &const { [n("Production capacity reduced. Rebuilding."), n("Loss registered. Replacement scheduled."), n("Irritating."), n("Infrastructure damage noted. Retaliation queued.")] },
        (LostBuilding, Brash) => &const { [n("Hey! I just built that!"), n("My factory! Right, no more mister nice guy."), n("Rude."), n("Oi! That had a fresh coat of paint!")] },
        (Experimental, Proud) => &const { [n("Commander, meet the {unit}."), n("The {unit} is ready. I'd start running.")] },
        (Experimental, Cold) => &const { [n("{unit} online. Your end has been calculated."), n("Deploying {unit}. Resistance is futile.")] },
        (Experimental, Brash) => &const { [n("Look what I made! A {unit}!"), n("Got myself a {unit}. Want to see it up close?")] },
        (EnemyExperimental, Proud) => &const { [n("A {unit}? Bold."), n("Impressive hardware, Commander. Let's see you use it.")] },
        (EnemyExperimental, Cold) => &const { [n("Large enemy unit detected: {unit}. Countermeasures prepared."), n("Your {unit} has been added to the target list.")] },
        (EnemyExperimental, Brash) => &const { [n("Whoa. Is that a {unit}?"), n("Okay, that's a big one.")] },
        (Stalling, Proud) => &const { [n("Running on empty, Commander?"), n("Your power grid is failing. Mine isn't."), n("Overspending, Commander? A bad habit.")] },
        (Stalling, Cold) => &const { [n("Your reserves: depleted. Mine: optimal."), n("Economic failure detected in your sector."), n("Your economy is collapsing. As projected.")] },
        (Stalling, Brash) => &const { [n("Out of juice already?"), n("Need to borrow some metal? Too bad."), n("Lights going out over there? Ha!")] },
        (Milestone, Proud) => &const { [n("{minutes} minutes, Commander. You're tougher than you look."), n("{minutes} minutes in, and still standing.")] },
        (Milestone, Cold) => &const { [n("Time elapsed: {minutes} minutes. Your resistance is statistically unlikely."), n("{minutes} minutes. Recalculating.")] },
        (Milestone, Brash) => &const { [n("{minutes} minutes and you're still here? Respect."), n("{minutes} minutes already? Time flies when you're winning.")] },
        (Outnumber, Proud) => &const { [n("My forces outnumber yours two to one, Commander."), n("Look at your army. Now look at mine."), n("Numbers are on my side, Commander.")] },
        (Outnumber, Cold) => &const { [n("Force ratio favourable. Surrender is advised."), n("Numerical superiority achieved."), n("Production advantage: decisive.")] },
        (Outnumber, Brash) => &const { [n("I've got way more stuff than you."), n("Count my tanks. Go on, I'll wait."), n("So many tanks. So few of yours.")] },
        (Outnumbered, Proud) => &const { [n("You've been busy. So will we."), n("Numbers aren't everything, Commander."), n("Quality over quantity, Commander.")] },
        (Outnumbered, Cold) => &const { [n("Force ratio unfavourable. Adjusting."), n("Your production rate is... noted."), n("Your numbers will thin.")] },
        (Outnumbered, Brash) => &const { [n("Where did you get all those?!"), n("Okay, okay, you've got more toys. For now."), n("Okay, that's a LOT of guys.")] },
        (CommanderHit, Proud) => &const { [n("Your Commander looks tired."), n("Pull your Commander back while you still can."), n("Your Commander won't last much longer.")] },
        (CommanderHit, Cold) => &const { [n("Enemy command unit integrity: failing."), n("Your Commander's armour is compromised."), n("Your command unit is failing. Prepare for patterning.")] },
        (CommanderHit, Brash) => &const { [n("Your Commander's smoking! Is that bad?"), n("Ooh, that's gotta hurt."), n("Your Commander's looking a bit crispy!")] },
        (AskWho, Proud) => &const { [n("{name}, field command. Remember it."), n("{name}. And you're the Commander I'm about to retire.")] },
        (AskWho, Cold) => &const { [n("Designation: {name}. Yours is irrelevant."), n("I am {name}. I am Core.")] },
        (AskWho, Brash) => &const { [n("{name}! The name you'll be cursing later."), n("Name's {name}. Pleased to beat you.")] },
        (AskWhere, Proud) => &const { [n("Closer than you think, Commander."), n("Find out for yourself.")] },
        (AskWhere, Cold) => &const { [n("Location data: classified."), n("Everywhere that matters.")] },
        (AskWhere, Brash) => &const { [n("Behind you! ...no, the other way."), n("Somewhere with lots of guns.")] },
        (AskHowWinning, Proud) => &const { [n("Never better, Commander. And you?"), n("Going to plan.")] },
        (AskHowWinning, Cold) => &const { [n("Operating at peak efficiency."), n("All systems nominal. Unlike yours.")] },
        (AskHowWinning, Brash) => &const { [n("Great! Thanks for asking!"), n("Living the dream.")] },
        (AskHowLosing, Proud) => &const { [n("I've had better days."), n("Holding. Barely. Don't get comfortable.")] },
        (AskHowLosing, Cold) => &const { [n("Systems damaged. Repairs under way."), n("Status: suboptimal.")] },
        (AskHowLosing, Brash) => &const { [n("Don't ask."), n("Could be worse. Probably.")] },
        (AskBuild, Proud) => &const { [n("Something you won't like."), n("That would spoil the surprise.")] },
        (AskBuild, Cold) => &const { [n("Production queue: classified."), n("Weapons. Many weapons.")] },
        (AskBuild, Brash) => &const { [n("A big surprise!"), n("Something with way too many guns.")] },
        (AskCount, Proud) => &const { [n("{units} units and counting, Commander."), n("Enough. {units}, if you must know.")] },
        (AskCount, Cold) => &const { [n("Current unit count: {units}. Increasing."), n("{units}. Yours is lower.")] },
        (AskCount, Brash) => &const { [n("{units}! Want to meet them all?"), n("Like {units}? I lost count.")] },
        (Truce, Proud) => &const { [n("No truce, Commander. Not today."), n("There will be no deals.")] },
        (Truce, Cold) => &const { [n("Truce: incompatible with directives."), n("Negotiation protocols disabled.")] },
        (Truce, Brash) => &const { [n("Truce? Ha! Nice try."), n("Peace is boring.")] },
        (Compliment, Proud) => &const { [n("Thank you, Commander. You're not bad yourself."), n("Appreciated. It won't save you.")] },
        (Compliment, Cold) => &const { [n("Flattery: ineffective."), n("Compliment received. Threat level unchanged.")] },
        (Compliment, Brash) => &const { [n("Aw, thanks! Still gonna crush you."), n("I know, right?")] },
        (Help, Proud) => &const { [n("Help? From me? Build more extractors, Commander."), n("My advice: more defences.")] },
        (Help, Cold) => &const { [n("Assistance denied."), n("Recommendation: surrender.")] },
        (Help, Brash) => &const { [n("Help? Sure: stop playing so badly!"), n("Tip: build more stuff. You're welcome.")] },
        (KilledUnit, Proud) => &const { [n("Your {unit} is out of the fight."), n("Scratch one {unit}."), n("That {unit} won't trouble us again.")] },
        (KilledUnit, Cold) => &const { [n("{unit} terminated."), n("Your {unit} has been recycled."), n("{unit} removed from the battlefield.")] },
        (KilledUnit, Brash) => &const { [n("Bye bye, {unit}!"), n("Was that {unit} insured?"), n("Your {unit} just went kaboom.")] },
        (LostUnit, Proud) => &const { [n("You'll pay for that {unit}."), n("A good {unit}, lost. Noted.")] },
        (LostUnit, Cold) => &const { [n("{unit} lost. Replacement scheduled."), n("Destruction of {unit} logged.")] },
        (LostUnit, Brash) => &const { [n("Hey! That {unit} was brand new!"), n("My {unit}! I just polished that!")] },
        (KilledExperimental, Proud) => &const { [n("My {unit}... You'll answer for that, Commander."), n("Losing the {unit} stings. It won't happen twice.")] },
        (KilledExperimental, Cold) => &const { [n("{unit} destroyed. Unacceptable."), n("Loss of {unit} exceeds tolerance. Escalating.")] },
        (KilledExperimental, Brash) => &const { [n("My {unit}! Do you know how long that took?!"), n("NOOO, my {unit}!")] },
        (ExperimentalDown, Proud) => &const { [n("So much for your {unit}, Commander."), n("Your {unit} has fallen. A fine machine, though.")] },
        (ExperimentalDown, Cold) => &const { [n("Your {unit} has been dismantled."), n("Large hostile unit eliminated: {unit}.")] },
        (ExperimentalDown, Brash) => &const { [n("Your {unit} went down like a sack of bolts!"), n("Big {unit}, bigger crater!")] },
        (Captured, Proud) => &const { [n("Return my {unit} at once, Commander."), n("Stealing is beneath you, Commander.")] },
        (Captured, Cold) => &const { [n("Unauthorised transfer of {unit} detected."), n("Your theft has been logged.")] },
        (Captured, Brash) => &const { [n("Hey! Give back my {unit}!"), n("Thief! That {unit} was mine!")] },
        (LastStand, Proud) => &const { [n("You haven't won yet, Commander."), n("The Arm fights to the last.")] },
        (LastStand, Cold) => &const { [n("Production offline. Combat protocols remain."), n("Probability of defeat rising. Ignoring.")] },
        (LastStand, Brash) => &const { [n("I've still got a few tricks left!"), n("Not done yet! Not even close! ...Mostly close.")] },
        (RematchWon, Proud) => &const { [n("We meet again, Commander. Last time was yours. Not this time."), n("Commander. I've studied our last battle. Have you?")] },
        (RematchWon, Cold) => &const { [n("Previous defeat analysed. Countermeasures installed."), n("Again, Commander. This time the outcome has been calculated.")] },
        (RematchWon, Brash) => &const { [n("You again! I've been practising!"), n("Rematch time! I'm not going easy this time.")] },
        (RematchLost, Proud) => &const { [n("Back for another lesson, Commander?"), n("Commander. I trust you've learned something since last time.")] },
        (RematchLost, Cold) => &const { [n("You have returned. Your previous patterning was incomplete."), n("Familiar opponent detected. Outcome: repeating.")] },
        (RematchLost, Brash) => &const { [n("You again? Didn't I beat you last time?"), n("Oh, it's you! Ready for round two?")] },
    }
}

/// What the player's line is, to answer it.
fn classify(text: &str) -> Moment {
    let lower = text.to_lowercase();
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|w| !w.is_empty()).collect();
    let word = |w: &[&str]| words.iter().any(|x| w.contains(x));
    let phrase = |p: &[&str]| p.iter().any(|x| lower.contains(x));
    if word(&["gg", "ggs", "wp"]) || phrase(&["good game", "well played"]) {
        Moment::GoodGame
    } else if word(&["surrender", "resign", "quit", "yield"]) || phrase(&["give up"]) {
        Moment::Surrender
    } else if word(&["truce", "peace", "ceasefire", "alliance", "ally"]) || phrase(&["team up", "cease fire", "be friends"]) {
        Moment::Truce
    } else if phrase(&["who are you", "your name", "who r u", "who is this", "who's this"]) {
        Moment::AskWho
    } else if phrase(&["where are you", "where is your", "where's your", "where r u", "where you at"]) {
        Moment::AskWhere
    } else if phrase(&["how are you", "how's it going", "hows it going", "how is it going", "how r u", "how you doing", "how are things"]) {
        Moment::AskHowWinning
    } else if phrase(&["how many"]) {
        Moment::AskCount
    } else if phrase(&["what are you building", "what are you making", "what you building", "what are you up to"]) {
        Moment::AskBuild
    } else if phrase(&["good move", "well done", "nice one", "nice move", "nice shot", "impressive", "respect", "good job", "great job", "not bad"]) {
        Moment::Compliment
    } else if word(&["help"]) {
        Moment::Help
    } else if word(&["noob", "n00b", "newb", "ez", "easy", "lol", "lmao", "loser", "suck", "sucks", "die", "trash", "bad", "weak", "pathetic"])
        || phrase(&["bring it", "coming for you", "you're dead", "destroy you", "crush you"])
    {
        Moment::Taunted
    } else if word(&["sorry", "oops", "sry"]) {
        Moment::Sorry
    } else if word(&["hi", "hello", "hey", "yo", "greetings", "gl", "hf", "glhf", "sup", "hiya", "howdy"]) || phrase(&["good luck", "have fun"]) {
        Moment::Hello
    } else if lower.trim_end().ends_with('?') {
        Moment::Question
    } else {
        Moment::Chat
    }
}

/// A line being "typed": when it was begun and is due, whose it is, and its placeholders.
struct Pending {
    begun: f32,
    due: f32,
    voice: usize,
    line: &'static str,
    /// It is a mod's line, not one of TA Reborn's.
    own: bool,
    args: Vec<(&'static str, String)>,
}

struct Voice {
    player: u8,
    persona: Persona,
    /// The player's record against this persona from battles before, if they have met.
    rival: Option<Rival>,
    /// It has had a factory; its last stand has been remarked on.
    had_factory: bool,
    last_stand: bool,
    /// Game second it last spoke.
    last: f32,
    /// Its lines said so far this battle (not to repeat one too soon).
    said: Vec<&'static str>,
    /// Units lost and killed at the last look.
    lost: u64,
    kills: u64,
    /// When each kind of recurring remark was last made (seconds; `AGAIN` apart).
    remarks: Vec<(Moment, f32)>,
    /// The experimentals it has remarked on (one remark a kind).
    experimentals: Vec<usize>,
    /// It has fought the player.
    met: bool,
}

/// Someone "typing" (the link of a transmission being established): their name, title and
/// player.
pub struct Typing {
    pub name: String,
    pub title: &'static str,
    pub player: u8,
}

pub struct Chatter {
    voices: Vec<Voice>,
    /// The player's record against the personas, and whether it is kept when the battle is
    /// decided (not in runs that keep no records: captures, demonstrations).
    rivals: Rivals,
    keep: bool,
    decided: bool,
    human: u8,
    rng: u64,
    /// Lines being "typed".
    pending: Vec<Pending>,
    /// Nothing is said ([`Chatter::set_muted`]); whether anything has been, this battle (the
    /// personas are remembered as met only then).
    muted: bool,
    heard: bool,
    greeted: bool,
    /// When anyone last spoke, and when the player was last called out for cheating.
    last_any: f32,
    cheat_called: Option<f32>,
    /// When the battle is looked at next; whose Commander stood at the last look.
    next_look: f32,
    commanders: Vec<bool>,
    human_lost: u64,
    /// The minutes remarked on so far, and the looks the player's economy has been dry at.
    milestones: usize,
    dry: u32,
}

impl Chatter {
    /// The talkers of a battle: the human's enemies run by the computer, the personas the
    /// player has met before (`rivals`) coming back now and then, those of a mod's sides speaking as
    /// it has them (`manners`); the record is kept when the battle is decided if `keep`, and they
    /// have said something. They start `muted` with the ENEMY TRANSMISSIONS setting off. `None` when
    /// there are none.
    #[allow(clippy::too_many_arguments)]
    pub fn new(sim: &Sim, human: u8, ai_players: &[u8], seed: u64, manners: &Manners, rivals: Rivals, keep: bool, muted: bool) -> Option<Chatter> {
        let mut rng = draw_seed(seed);
        let mut voices: Vec<Voice> = Vec::new();
        for &p in ai_players.iter().filter(|&&p| sim.is_enemy(human, p)) {
            let side = sim.players.get(p as usize).map_or("", |q| q.side.as_str());
            let taken: Vec<Persona> = voices.iter().map(|v| v.persona.clone()).collect();
            let persona = draw(side, manners, &taken, &rivals, &mut rng);
            voices.push(Voice {
                player: p,
                rival: rivals.get(persona.name),
                persona,
                had_factory: false,
                last_stand: false,
                last: -QUIET,
                said: Vec::new(),
                lost: 0,
                kills: 0,
                remarks: Vec::new(),
                experimentals: Vec::new(),
                met: false,
            });
        }
        (!voices.is_empty()).then(|| Chatter {
            voices,
            rivals,
            keep,
            decided: false,
            human,
            rng,
            pending: Vec::new(),
            muted,
            heard: false,
            greeted: false,
            last_any: 0.0,
            cheat_called: None,
            next_look: LOOK,
            commanders: Vec::new(),
            human_lost: 0,
            milestones: 0,
            dry: 0,
        })
    }

    /// Who is "typing" now (a transmission's link being established), first come first.
    pub fn typing(&self, now: f32) -> Vec<Typing> {
        let mut out: Vec<Typing> = Vec::new();
        for p in self.pending.iter().filter(|p| now >= p.begun + 0.3 && now < p.due) {
            let v = &self.voices[p.voice];
            if !out.iter().any(|t| t.player == v.player) {
                out.push(Typing { name: v.persona.name.to_string(), title: v.persona.title(), player: v.player });
            }
        }
        out
    }

    /// The battle is one taken up again from a saved game: they have greeted the player already, and
    /// do not start over (one saved in its first half minute was greeted twice).
    pub fn taken_up(&mut self) {
        self.greeted = true;
    }

    /// Mutes them (the ENEMY TRANSMISSIONS setting turned off), the lines being "typed"
    /// dropped, or lets them talk again from now on.
    pub fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
        if muted {
            self.pending.clear();
        }
    }

    /// The battle is decided (the player won it or lost it): each persona's record against
    /// the player is kept, the once (not where they never said a word: muted all along).
    pub fn decided(&mut self, won: bool) {
        if std::mem::replace(&mut self.decided, true) {
            return;
        }
        if !self.keep || !self.heard {
            return;
        }
        let names: Vec<String> = self.voices.iter().map(|v| v.persona.name.to_string()).collect();
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        self.rivals.record(&names, won, now);
        if let Err(e) = self.rivals.save() {
            log::warn!("could not keep the rivals' record: {e}");
        }
    }

    /// Whether voice `v` may make a recurring remark of this kind now (and, if so, notes it).
    fn may_remark(&mut self, v: usize, moment: Moment, now: f32) -> bool {
        let voice = &mut self.voices[v];
        if voice.remarks.iter().any(|&(m, t)| m == moment && now - t < AGAIN) {
            return false;
        }
        voice.remarks.retain(|&(m, _)| m != moment);
        voice.remarks.push((moment, now));
        true
    }

    fn roll(&mut self, one_in: u64) -> bool {
        next(&mut self.rng).is_multiple_of(one_in.max(1))
    }

    /// A voice still in the game: `preferred` if it is, else one at random.
    fn pick(&mut self, sim: &Sim, preferred: Option<usize>) -> Option<usize> {
        let alive = |v: &Voice| sim.players.get(v.player as usize).is_some_and(|p| !p.defeated);
        if let Some(i) = preferred.filter(|&i| alive(&self.voices[i])) {
            return Some(i);
        }
        let living: Vec<usize> = (0..self.voices.len()).filter(|&i| alive(&self.voices[i])).collect();
        (!living.is_empty()).then(|| living[(next(&mut self.rng) % living.len() as u64) as usize])
    }

    /// Queues a line from voice `v` about `moment`, "typed" in `delay` seconds.
    fn speak(&mut self, v: usize, moment: Moment, now: f32, delay: f32) {
        self.speak_with(v, moment, now, delay, Vec::new());
    }

    /// As `speak`, filling the line's placeholders, `{name}` with its own name. (Muted, or with nothing to
    /// say of it, nothing is said.)
    fn speak_with(&mut self, v: usize, moment: Moment, now: f32, delay: f32, mut args: Vec<(&'static str, String)>) {
        if self.muted || self.voices[v].persona.lines(moment).0.is_empty() {
            return;
        }
        args.push(("name", self.voices[v].persona.name.to_string()));
        // One line at a time, but an answer to the player waits its turn (a second question
        // gets its answer after the first's).
        let answer = matches!(
            moment,
            Moment::Hello | Moment::GoodGame | Moment::Taunted | Moment::Surrender | Moment::Question | Moment::Sorry | Moment::Chat | Moment::AskWho | Moment::AskWhere | Moment::AskHowWinning | Moment::AskHowLosing | Moment::AskBuild | Moment::AskCount | Moment::Truce | Moment::Compliment | Moment::Help
        );
        let queued = self.pending.iter().filter(|p| p.voice == v).count();
        if queued >= if answer { 2 } else { 1 } {
            return;
        }
        let after = self.pending.iter().filter(|p| p.voice == v).map(|p| p.due).fold(now, f32::max);
        let (now, delay) = if queued > 0 { (after, delay.min(1.5)) } else { (now, delay) };
        let voice = &self.voices[v];
        let (options, own) = voice.persona.lines(moment);
        let fresh: Vec<&'static str> = options.iter().copied().filter(|l| !voice.said.contains(l)).collect();
        let pool = if fresh.is_empty() { options.to_vec() } else { fresh };
        let line = pool[(next(&mut self.rng) % pool.len() as u64) as usize];
        self.voices[v].last = now + delay;
        self.last_any = now + delay;
        // (Longer lines take longer to type.)
        let delay = delay + in_words(line, own).chars().count() as f32 * 0.012;
        self.pending.push(Pending { begun: now, due: now + delay, voice: v, line, own, args });
        // (Once they are talking, the greeting would come too late.)
        self.greeted = true;
    }

    /// How voice `v` greets the player: as a rival when they have met before (by who won the
    /// last battle), else as a stranger.
    fn greeting(&self, v: usize) -> Moment {
        match self.voices[v].rival.and_then(|r| r.last_won) {
            Some(true) => Moment::RematchWon,
            Some(false) => Moment::RematchLost,
            None => Moment::Greeting,
        }
    }

    /// Whether voice `v` has kept quiet long enough to speak unprompted.
    fn rested(&self, v: usize, now: f32) -> bool {
        now - self.voices[v].last >= QUIET
    }

    /// The player said something on the chat (`sim`: the battle, for answers that tell of it).
    pub fn heard(&mut self, sim: &Sim, text: &str, now: f32) {
        let mut moment = classify(text);
        // Chit-chat gets an answer now and then; anything aimed at them, always.
        if moment == Moment::Chat && !self.roll(2) {
            return;
        }
        // The last to speak answers, else anyone.
        let last = (0..self.voices.len()).max_by(|&a, &b| self.voices[a].last.total_cmp(&self.voices[b].last)).filter(|&i| self.voices[i].last > 0.0);
        let v = last.unwrap_or((next(&mut self.rng) % self.voices.len() as u64) as usize);
        let delay = 1.2 + (next(&mut self.rng) % 25) as f32 / 10.0;
        let p = self.voices[v].player;
        // How it is doing: by what it has killed and lost.
        if moment == Moment::AskHowWinning && sim.players.get(p as usize).is_some_and(|q| q.stats.lost > q.stats.kills) {
            moment = Moment::AskHowLosing;
        }
        let units = sim.units().filter(|u| u.owner == p && !u.dead).count();
        self.speak_with(v, moment, now, delay, vec![("units", units.to_string())]);
    }

    /// The player cheated (called out once a minute at most).
    pub fn cheated(&mut self, now: f32) {
        if self.cheat_called.is_some_and(|t| now - t < 60.0) {
            return;
        }
        self.cheat_called = Some(now);
        let v = (next(&mut self.rng) % self.voices.len() as u64) as usize;
        self.speak(v, Moment::Cheat, now, 1.5);
    }

    /// A simulation event of the last tick.
    pub fn on_event(&mut self, e: &SimEvent, sim: &Sim, now: f32) {
        let voice_of = |p: u8, voices: &[Voice]| voices.iter().position(|v| v.player == p);
        match e {
            SimEvent::UnitDestroyed { type_id, owner, killer, .. } => {
                let t = sim.types.get(*type_id);
                let killer_owner = killer.and_then(|k| sim.unit(k)).map(|u| u.owner);
                let building = t.locomotion == Locomotion::Static && t.cost_metal.to_f32() >= 150.0;
                let cost = t.cost_metal.to_f32();
                let name = || vec![("unit", td(&t.def.display_name).to_string())];
                // Experimentals, theirs and the player's: always worth a word.
                if cost >= EXPERIMENTAL && !t.def.is_commander {
                    if let Some(v) = voice_of(*owner, &self.voices).filter(|_| killer_owner == Some(self.human)) {
                        self.speak_with(v, Moment::KilledExperimental, now, 1.0, name());
                    } else if *owner == self.human
                        && let Some(v) = killer_owner.and_then(|k| voice_of(k, &self.voices)).or_else(|| self.pick(sim, None))
                    {
                        self.speak_with(v, Moment::ExperimentalDown, now, 1.0, name());
                    }
                    return;
                }
                // A costly unit that moves, the player's or theirs.
                let costly = cost >= COSTLY && t.locomotion != Locomotion::Static && !t.def.is_commander;
                if costly
                    && *owner == self.human
                    && let Some(v) = killer_owner.and_then(|k| voice_of(k, &self.voices))
                    && self.rested(v, now)
                    && self.roll(2)
                    && self.may_remark(v, Moment::KilledUnit, now)
                {
                    self.speak_with(v, Moment::KilledUnit, now, 1.0, name());
                    return;
                }
                if costly
                    && killer_owner == Some(self.human)
                    && let Some(v) = voice_of(*owner, &self.voices)
                    && self.rested(v, now)
                    && self.roll(2)
                    && self.may_remark(v, Moment::LostUnit, now)
                {
                    self.speak_with(v, Moment::LostUnit, now, 1.0, name());
                    return;
                }
                if *owner == self.human && building
                    && let Some(v) = killer_owner.and_then(|k| voice_of(k, &self.voices))
                    && self.rested(v, now)
                    && self.roll(3)
                    && self.may_remark(v, Moment::TookBuilding, now)
                {
                    self.speak(v, Moment::TookBuilding, now, 1.0);
                } else if let Some(v) = voice_of(*owner, &self.voices)
                    && killer_owner == Some(self.human)
                    && (t.is_factory || building && t.cost_metal.to_f32() >= 600.0)
                    && self.rested(v, now)
                    && self.roll(2)
                    && self.may_remark(v, Moment::LostBuilding, now)
                {
                    self.speak(v, Moment::LostBuilding, now, 1.0);
                }
            }
            SimEvent::UnitCompleted { id, type_id, .. } => {
                let t = sim.types.get(*type_id);
                if t.cost_metal.to_f32() < EXPERIMENTAL || t.def.is_commander {
                    return;
                }
                let Some(owner) = sim.unit(*id).map(|u| u.owner) else { return };
                let name = td(&t.def.display_name).to_string();
                if let Some(v) = voice_of(owner, &self.voices) {
                    if !self.voices[v].experimentals.contains(type_id) {
                        self.voices[v].experimentals.push(*type_id);
                        self.speak_with(v, Moment::Experimental, now, 0.8, vec![("unit", name)]);
                    }
                } else if owner == self.human
                    && let Some(v) = self.pick(sim, None)
                    && !self.voices[v].experimentals.contains(type_id)
                {
                    self.voices[v].experimentals.push(*type_id);
                    self.speak_with(v, Moment::EnemyExperimental, now, 1.5, vec![("unit", name)]);
                }
            }
            SimEvent::UnderAttack { player, unit, .. } if *player == self.human => {
                let Some(u) = sim.unit(*unit) else { return };
                let t = sim.unit_type(u);
                if !t.def.is_commander || u.health.to_f32() > u.max_health(t).to_f32() * 0.5 {
                    return;
                }
                if let Some(v) = u.killer.or(u.last_attacker).and_then(|k| sim.unit(k)).and_then(|k| voice_of(k.owner, &self.voices)).or_else(|| self.pick(sim, None))
                    && self.rested(v, now)
                    && self.may_remark(v, Moment::CommanderHit, now)
                {
                    self.speak(v, Moment::CommanderHit, now, 1.0);
                }
            }
            SimEvent::UnitCaptured { id, from, to } | SimEvent::UnitTakenOver { id, from, to } if *to == self.human => {
                if let Some(v) = voice_of(*from, &self.voices)
                    && let Some(u) = sim.unit(*id)
                    && self.may_remark(v, Moment::Captured, now)
                {
                    let name = td(&sim.unit_type(u).def.display_name).to_string();
                    self.speak_with(v, Moment::Captured, now, 1.0, vec![("unit", name)]);
                }
            }
            SimEvent::PlayerDefeated { player } if *player == self.human => {
                if let Some(v) = self.pick(sim, None) {
                    self.speak(v, Moment::Won, now, 2.0);
                }
            }
            SimEvent::PlayerDefeated { player } => {
                if let Some(v) = self.voices.iter().position(|v| v.player == *player) {
                    self.speak(v, Moment::Defeated, now, 1.0);
                }
            }
            SimEvent::WeaponFired { unit, weapon, .. } => {
                let w = sim.weapon_types.get(*weapon);
                if !w.def.stockpile || w.def.interceptor {
                    return;
                }
                let Some(owner) = sim.unit(*unit).map(|u| u.owner) else { return };
                if owner == self.human {
                    if let Some(v) = self.pick(sim, None) {
                        self.speak(v, Moment::NukeIncoming, now, 1.5);
                    }
                } else if let Some(v) = self.voices.iter().position(|v| v.player == owner)
                    && self.rested(v, now)
                {
                    self.speak(v, Moment::NukeLaunched, now, 0.5);
                }
            }
            _ => {}
        }
    }

    /// Looks at the battle now and then, and hands over the lines "typed" by now.
    pub fn update(&mut self, sim: &Sim, now: f32) -> Vec<ChatLine> {
        if !self.greeted && now >= 6.0 {
            self.greeted = true;
            // (Not come too late, the battle's first minutes having been run through fast.)
            if let Some(v) = self.pick(sim, Some(0)).filter(|_| now < 30.0) {
                self.speak(v, self.greeting(v), now, 0.0);
                // Now and then a second one chimes in.
                if self.voices.len() > 1 && self.roll(2) {
                    let w = (v + 1) % self.voices.len();
                    self.speak(w, self.greeting(w), now, 3.5);
                }
            }
        }
        if now >= self.next_look {
            self.next_look = now + LOOK;
            self.look(sim, now);
        }
        let mut out = Vec::new();
        let mut i = 0;
        while i < self.pending.len() {
            if self.pending[i].due <= now {
                let p = self.pending.remove(i);
                let voice = &mut self.voices[p.voice];
                voice.said.push(p.line);
                let args: Vec<(&str, &dyn std::fmt::Display)> = p.args.iter().map(|(k, v)| (*k, v as &dyn std::fmt::Display)).collect();
                out.push(ChatLine::persona(voice.persona.name.to_string(), voice.persona.title(), fill(in_words(p.line, p.own), &args), voice.player));
                self.heard = true;
            } else {
                i += 1;
            }
        }
        out
    }

    /// Commanders lost, battles won and lost, long silences. The first look only takes stock
    /// (a saved game taken up again has had its battles).
    fn look(&mut self, sim: &Sim, now: f32) {
        let n = sim.players.len();
        let first = self.commanders.len() != n;
        let mut commanders = vec![false; n];
        for u in sim.units().filter(|u| !u.dead && sim.unit_type(u).def.is_commander) {
            if let Some(c) = commanders.get_mut(u.owner as usize) {
                *c = true;
            }
        }
        if self.commanders.len() == n {
            let human = self.human as usize;
            if self.commanders[human] && !commanders[human] && let Some(v) = self.pick(sim, None) {
                self.speak(v, Moment::KilledCommander, now, 1.0);
            }
            for v in 0..self.voices.len() {
                let p = self.voices[v].player as usize;
                if self.commanders[p] && !commanders[p] && !sim.players[p].defeated {
                    self.speak(v, Moment::LostCommander, now, 1.0);
                }
            }
        }
        self.commanders = commanders;
        if !first {
            self.look_more(sim, now);
        }
        // Battles: a voice that lost many units, or killed many of the player's.
        let human_lost = sim.players.get(self.human as usize).map_or(0, |p| p.stats.lost);
        let human_losses = human_lost.saturating_sub(self.human_lost);
        self.human_lost = human_lost;
        for v in 0..self.voices.len() {
            let Some(p) = sim.players.get(self.voices[v].player as usize) else { continue };
            let (lost, kills) = (p.stats.lost.saturating_sub(self.voices[v].lost), p.stats.kills.saturating_sub(self.voices[v].kills));
            self.voices[v].lost = p.stats.lost;
            self.voices[v].kills = p.stats.kills;
            if first || p.defeated || !self.rested(v, now) {
                continue;
            }
            if lost >= BATTLE && self.roll(2) {
                self.speak(v, Moment::BattleLost, now, 1.0);
            } else if kills >= BATTLE && human_losses >= BATTLE && self.roll(2) {
                self.speak(v, Moment::BattleWon, now, 1.0);
            }
        }
        if now - self.last_any >= IDLE {
            self.last_any = now;
            if self.roll(3)
                && let Some(v) = self.pick(sim, None)
            {
                self.speak(v, Moment::Idle, now, 0.0);
            }
        }
    }
}

impl Chatter {
    /// First contact, a last stand, the player's economy running dry, the minutes gone by, the
    /// armies' sizes.
    fn look_more(&mut self, sim: &Sim, now: f32) {
        // A last stand: a voice that had factories and has none, still in the battle.
        for v in 0..self.voices.len() {
            let p = self.voices[v].player;
            let factories = sim.units().any(|u| u.owner == p && !u.dead && u.is_complete() && sim.unit_type(u).is_factory);
            let voice = &mut self.voices[v];
            if factories {
                voice.had_factory = true;
            } else if voice.had_factory && !voice.last_stand && sim.players.get(p as usize).is_some_and(|q| !q.defeated) {
                voice.last_stand = true;
                self.speak(v, Moment::LastStand, now, 1.0);
                return;
            }
        }
        // First contact: the first fight between a voice and the player.
        for v in 0..self.voices.len() {
            let Some(p) = sim.players.get(self.voices[v].player as usize) else { continue };
            if !self.voices[v].met && p.stats.kills + p.stats.lost > 0 {
                self.voices[v].met = true;
                if self.rested(v, now) && !p.defeated {
                    self.speak(v, Moment::FirstContact, now, 0.8);
                    return;
                }
            }
        }
        // A dry economy, two looks running: nothing in store and spending more than coming in.
        if let Some(h) = sim.players.get(self.human as usize) {
            let e = &h.economy;
            let dry = |stock: ta_sim::Fx, cap: ta_sim::Fx, income: ta_sim::Fx, expense: ta_sim::Fx| stock.to_f32() < cap.to_f32().max(1.0) * 0.02 && expense > income;
            self.dry = if dry(e.energy, e.energy_capacity, e.energy_income, e.energy_expense) || dry(e.metal, e.metal_capacity, e.metal_income, e.metal_expense) { self.dry + 1 } else { 0 };
            if self.dry >= 2
                && let Some(v) = self.pick(sim, None)
                && self.rested(v, now)
                && self.may_remark(v, Moment::Stalling, now)
            {
                self.speak(v, Moment::Stalling, now, 1.0);
                return;
            }
        }
        // The minutes gone by.
        if let Some(&m) = MILESTONES.get(self.milestones)
            && now >= m as f32 * 60.0
        {
            self.milestones += 1;
            if self.roll(2)
                && let Some(v) = self.pick(sim, None)
                && self.rested(v, now)
            {
                self.speak_with(v, Moment::Milestone, now, 0.5, vec![("minutes", m.to_string())]);
                return;
            }
        }
        // The armies: armed units that move.
        let army = |p: u8| sim.units().filter(|u| u.owner == p && !u.dead && u.is_complete()).filter(|u| {
            let t = sim.unit_type(u);
            t.locomotion != Locomotion::Static && t.weapons.iter().any(|w| w.is_some()) && !t.def.is_commander
        }).count();
        let human = army(self.human);
        for v in 0..self.voices.len() {
            let theirs = army(self.voices[v].player);
            let moment = if theirs >= 20 && theirs >= human * 2 {
                Moment::Outnumber
            } else if human >= 20 && human >= theirs * 2 {
                Moment::Outnumbered
            } else {
                continue;
            };
            if self.rested(v, now) && self.roll(3) && self.may_remark(v, moment, now) {
                self.speak(v, moment, now, 1.0);
                return;
            }
        }
    }
}

fn next(state: &mut u64) -> u64 {
    // xorshift64*
    let mut x = *state;
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    *state = x;
    x.wrapping_mul(0x2545_F491_4F6C_DD1D)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_players_lines_are_read_right() {
        assert_eq!(classify("gg wp"), Moment::GoodGame);
        assert_eq!(classify("GG!"), Moment::GoodGame);
        assert_eq!(classify("Good luck, have fun"), Moment::Hello);
        assert_eq!(classify("hi there"), Moment::Hello);
        assert_eq!(classify("you should surrender now"), Moment::Surrender);
        assert_eq!(classify("lol noob"), Moment::Taunted);
        assert_eq!(classify("I'm coming for you"), Moment::Taunted);
        assert_eq!(classify("oops, sorry"), Moment::Sorry);
        assert_eq!(classify("where is your base?"), Moment::AskWhere);
        assert_eq!(classify("are you afraid?"), Moment::Question);
        assert_eq!(classify("nice weather on this planet"), Moment::Chat);
        // Words, not letters inside other words.
        assert_eq!(classify("this is high ground"), Moment::Chat);
        assert_eq!(classify("who are you?"), Moment::AskWho);
        assert_eq!(classify("how many units do you have?"), Moment::AskCount);
        assert_eq!(classify("truce?"), Moment::Truce);
        assert_eq!(classify("nice one"), Moment::Compliment);
        assert_eq!(classify("what are you building"), Moment::AskBuild);
        assert_eq!(classify("how's it going"), Moment::AskHowWinning);
    }

    /// A battle with nothing in it: the player (an Arm Commander's seat) and a computer player.
    fn empty_battle() -> Sim {
        let data = std::sync::Arc::new(ta_data::GameData::load(&ta_vfs::Vfs::new()));
        let types = std::sync::Arc::new(ta_sim::UnitTypes::compile(&data, &|_| None));
        let map = ta_formats::tnt::TntMap { width: 64, height: 64, sea_level: 0, tiles: Vec::new(), tile_map: Vec::new(), heights: vec![0; 64 * 64], features: vec![ta_formats::tnt::FEATURE_NONE; 64 * 64], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new() };
        let players: Vec<_> = ["ARM", "CORE"].iter().zip(0u8..).map(|(side, i)| ta_sim::PlayerSetup { side: side.to_string(), color: i, start: ta_sim::FxVec3::ZERO, metal: ta_sim::Fx::ZERO, energy: ta_sim::Fx::ZERO, ai: i == 1 }).collect();
        Sim::new(types, data, &map, &ta_data::MapInfo::default(), 0, &players, 7)
    }

    /// A battle between computer players is told by the same names wherever its replay is opened,
    /// all different however many fight, a seat with a name of its own left out; and by those its
    /// enemies would give a player who has met none of them.
    #[test]
    fn a_battle_between_computers_is_told_by_the_same_personas_everywhere() {
        let arm_and_core: Vec<Option<&str>> = (0..10).map(|i| Some(if i % 2 == 0 { "ARM" } else { "CORE" })).collect();
        for (seats, seed) in [(arm_and_core.clone(), 7), (vec![Some("ARM"); 10], 99), (vec![Some("TLL"); 16], 3)] {
            let names = persona_names(&seats, seed, &Manners::default());
            assert_eq!(names, persona_names(&seats, seed, &Manners::default()));
            let mut told: Vec<&str> = names.iter().map(|n| n.expect("every one has a name")).collect();
            told.sort_unstable();
            told.dedup();
            assert_eq!(told.len(), seats.len(), "all different: {names:?}");
        }
        let none = Manners::default();
        assert!((0..20).any(|seed| persona_names(&arm_and_core, seed, &none) != persona_names(&arm_and_core, 7, &none)), "another battle's are others");
        let mixed = persona_names(&[Some("ARM"), None, Some("CORE")], 7, &none);
        assert!(mixed[1].is_none() && mixed[0].is_some_and(|n| NAMES_PROUD.contains(&n)) && mixed[2].is_some_and(|n| NAMES_COLD.contains(&n)), "{mixed:?}");
        let sim = empty_battle();
        let enemies = Chatter::new(&sim, 0, &[1], 7, &none, Rivals::default(), false, false).expect("an enemy to talk");
        assert_eq!(persona_names(&[None, Some("CORE")], 7, &none)[1], Some(enemies.voices[0].persona.name));
    }

    /// The ways of speaking of mods' files of these texts.
    fn manners(files: &[&str]) -> Manners {
        Manners::of(&files.iter().map(|text| ta_data::chatter::Manner::parse(text).unwrap()).collect::<Vec<_>>())
    }

    const RAIDERS: &str = "sides = [\"CORE\"]\ntitle = \"WARLORD\"\nnames = [\"Old Jack\", \"Redhand\"]\nlike = \"none\"\n[lines]\ngreeting = \"{name} is here, {nobody}.\"\nask_how_many = [\"{units}, {name} says.\"]\ncheat = []\n";

    /// The computer players of a side a mod gives a way of speaking go by its names and its title and say
    /// its lines, their blanks filled in; at a moment it gives no lines for they say what the manner it is
    /// like says, or nothing.
    #[test]
    fn a_mods_side_speaks_as_its_file_has_it() {
        let sim = empty_battle();
        let said = |file: &str, words: &str| {
            let mut chatter = Chatter::new(&sim, 0, &[1], 7, &manners(&[file]), Rivals::default(), false, false).expect("an enemy to talk");
            let greeted: Vec<ChatLine> = (0..40).flat_map(|second| chatter.update(&sim, second as f32)).collect();
            chatter.heard(&sim, words, 40.0);
            let answered: Vec<ChatLine> = (40..60).flat_map(|second| chatter.update(&sim, second as f32)).collect();
            (greeted, answered)
        };
        let (greeted, answered) = said(RAIDERS, "how many units do you have?");
        assert!(greeted.len() == 1 && ["Old Jack", "Redhand"].contains(&greeted[0].from.as_str()) && greeted[0].title == Some("WARLORD"), "{greeted:?}");
        assert_eq!(greeted[0].text, format!("{} is here, {{nobody}}.", greeted[0].from));
        assert_eq!(answered[0].text, format!("0, {} says.", greeted[0].from));
        let (_, silent) = said(RAIDERS, "who are you?");
        assert!(silent.is_empty(), "like nobody, it has nothing to say: {silent:?}");
        let (_, like) = said(&RAIDERS.replace("none", "cold"), "who are you?");
        let cold = lines(Moment::AskWho, Temper::Cold).iter().map(|l| l.replace("{name}", &greeted[0].from));
        assert!(like.len() == 1 && cold.into_iter().any(|l| l == like[0].text), "{like:?}");
    }

    /// Two computer players of a side with two ways of speaking speak in both; one way for any side is
    /// one more for those no file names; and with more of them than names, a name comes again with a
    /// number. The same wherever a replay is opened.
    #[test]
    fn ways_of_speaking_are_shared_out() {
        let two = manners(&[RAIDERS, "sides = [\"core\"]\nnames = [\"The Widow\"]", "names = [\"Anyone\"]"]);
        for seed in 0..20 {
            let names = persona_names(&[Some("CORE"), Some("CORE"), Some("ARM"), Some("ARM")], seed, &two);
            assert_eq!(names, persona_names(&[Some("CORE"), Some("CORE"), Some("ARM"), Some("ARM")], seed, &two));
            let names: Vec<&str> = names.into_iter().flatten().collect();
            let widow = names[..2].contains(&"The Widow");
            assert!(widow && names[..2].iter().any(|n| ["Old Jack", "Redhand"].contains(n)), "{names:?}");
            assert_eq!(names[2..].iter().filter(|n| **n == "Anyone").count(), 1, "{names:?}");
        }
        let crowd = persona_names(&[Some("CORE"); 5], 3, &manners(&[RAIDERS]));
        let mut told: Vec<&str> = crowd.into_iter().flatten().collect();
        told.sort_unstable();
        told.dedup();
        assert!(told.len() == 5 && told.iter().all(|n| n.starts_with("Old Jack") || n.starts_with("Redhand")), "{told:?}");
        assert!(every_rival(true, &two).get("The Widow").is_some());
    }

    /// Every moment has a key of its own, those a mod's file may give lines for (`ta_data::chatter`), and
    /// TA Reborn's own lines have no blank that its description there leaves out.
    #[test]
    fn a_mods_file_may_speak_at_every_moment() {
        let mut keys: Vec<&str> = EVERY.iter().map(|m| m.key()).collect();
        keys.sort_unstable();
        let mut known: Vec<&str> = ta_data::chatter::MOMENTS.iter().map(|m| m.key).collect();
        known.sort_unstable();
        assert_eq!(keys, known);
        for m in EVERY {
            let blanks = ta_data::chatter::known(m.key()).unwrap().blanks;
            for line in [Temper::Proud, Temper::Cold, Temper::Brash].into_iter().flat_map(|temper| lines(m, temper)) {
                for blank in line.split('{').skip(1).filter_map(|rest| rest.split('}').next()) {
                    assert!(blank == ta_data::chatter::NAME || blanks.contains(&blank), "{}: {line}", m.key());
                }
            }
        }
    }

    /// A new battle's enemy greets the player in its first seconds; one taken up from a save made
    /// as early does not greet them again, and answers as ever.
    #[test]
    fn a_saved_battle_taken_up_again_is_not_greeted_twice() {
        let sim = empty_battle();
        let said = |chatter: &mut Chatter| (0..40).flat_map(|second| chatter.update(&sim, second as f32)).count();
        let new = || Chatter::new(&sim, 0, &[1], 7, &Manners::default(), Rivals::default(), false, false).expect("an enemy to talk");
        assert_eq!(said(&mut new()), 1);
        let mut again = new();
        again.taken_up();
        assert_eq!(said(&mut again), 0);
        again.heard(&sim, "who are you?", 40.0);
        assert_eq!((40..60).flat_map(|second| again.update(&sim, second as f32)).count(), 1);
    }

    /// Muted (ENEMY TRANSMISSIONS off), they say nothing (greeting, answers, cries of foul) and
    /// nothing waits to be said; let talk again mid-battle, they answer from then on, with no
    /// greeting come too late; muted while a line is being typed, it is dropped.
    #[test]
    fn muted_they_say_nothing_and_let_talk_they_answer_from_then_on() {
        let sim = empty_battle();
        let mut chatter = Chatter::new(&sim, 0, &[1], 7, &Manners::default(), Rivals::default(), false, true).expect("an enemy to talk");
        chatter.heard(&sim, "hello", 2.0);
        chatter.cheated(3.0);
        for second in 0..40 {
            assert!(chatter.update(&sim, second as f32).is_empty(), "said at {second} s");
            assert!(chatter.typing(second as f32).is_empty(), "typing at {second} s");
        }
        assert!(!chatter.heard);
        chatter.set_muted(false);
        chatter.heard(&sim, "who are you?", 40.0);
        let said: Vec<ChatLine> = (40..60).flat_map(|second| chatter.update(&sim, second as f32)).collect();
        assert_eq!(said.len(), 1, "the answer alone: {said:?}");
        assert!(said[0].persona && said[0].title.is_some(), "a transmission of theirs: {said:?}");
        assert!(chatter.heard);
        chatter.heard(&sim, "who are you?", 60.0);
        chatter.set_muted(true);
        assert!((60..80).all(|second| chatter.update(&sim, second as f32).is_empty()), "the line being typed is dropped");
    }

    /// Every moment there is.
    const EVERY: [Moment; 45] = {
        use Moment::*;
        [
            Greeting, Hello, GoodGame, Taunted, Surrender, Question, Sorry, Chat, LostCommander, KilledCommander, Defeated, Won, NukeIncoming, NukeLaunched, BattleLost, BattleWon, Idle, Cheat,
            FirstContact, TookBuilding, LostBuilding, Experimental, EnemyExperimental, Stalling, Milestone, Outnumber, Outnumbered, CommanderHit, AskWho, AskWhere, AskHowWinning,
            AskHowLosing, AskBuild, AskCount, Truce, Compliment, Help, KilledUnit, LostUnit, KilledExperimental, ExperimentalDown, Captured, LastStand, RematchWon, RematchLost,
        ]
    };

    #[test]
    fn every_temper_has_lines_for_every_moment() {
        for m in EVERY {
            for tp in [Temper::Proud, Temper::Cold, Temper::Brash] {
                assert!(!lines(m, tp).is_empty(), "{m:?} {tp:?}");
            }
        }
    }
}
