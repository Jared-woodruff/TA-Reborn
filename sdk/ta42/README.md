# TA42 AI

A computer player that comes with TA Reborn, made as a mod: Reborn AI, the game's own computer
player (`crates/ta_ai`), taken further by nl-saw's TA42 AI (TA Reborn's pull request 248), brought
into a module of the computer players' contract. TA Reborn turns it on once in every profile, as it
does every mod that comes with it (`assets/mods/ta42/`, the folder "Comes with TA Reborn" in the
launcher; a player may turn it off), and a player chooses it for any computer's seat of a skirmish
or a multiplayer battle, as they would any mod's computer player; Reborn AI stays the seats' first
choice.

It is also the kit's whole example: a computer player as large as the game's own (its brain,
`brain/`, some thirty files), behind the kit's `ComputerPlayer` (`src/lib.rs`, about seventy
lines), with options chosen on the skirmish page, lines it says in the battle's chat in each
player's language, TA's AI profiles read from the battle's files and marks on the battlefield that
show its makers what it is about.

## What it adds to Reborn AI

`git diff --no-index crates/ta_ai/src sdk/ta42/brain/src` shows every change; the native-only
files (`native.rs`, the soak harness and the tests that play the game's own simulation) stay
behind.

- **Zones** (`zones.rs`, `threat.rs`): the map cut into squares of 384 pixels, land and water,
  each joined to its neighbours, with a ledger of each one's worth (metal, our buildings) and the
  threat in it, ours and the enemy's, by kind (direct and indirect fire, anti-air, aircraft,
  ships), kept afresh each think from what its side sees and remembers.
- **Demand-led building** (`ta42ai_build.rs`): defences, anti-air and power where the ledger says
  they are wanted, before more of the usual; production held while the economy stalls.
- **Zone forces** (`ta42ai_unit.rs`): groups sent at the enemy's zones worth the most against the
  defence seen there, raiders on the side, recalled when the base is threatened and they can be
  back in time; waves held until the zone ahead can be taken.
- **Retreat and repair** (`army.rs`): units badly hurt where the zone is against them fall back to
  be mended, and hold until they are; units hurt by fire answer it, with those near them, where
  they have a clear shot (`Battle::clear_shot`).
- **The sea** (`navy.rs`): a yard wherever its builders can put one on a war-at-sea map, the navy's
  own advanced yard, a fleet that gives up on what it cannot reach.
- **Transports** (`transport.rs`): engineers dropped on free metal, troops on what the enemy holds,
  by zone.
- **The map's AI profile** (`profile.rs`): TA's maps name a profile (`AIProfile` in the map's OTA:
  `default`, `seabattle`, `hover`...), a file under `ai/` of TA's install with how many of each
  unit its computer player may build, by difficulty. TA42 AI reads it through the battle's files
  (`battle.read_ai_file`): whether the war is at sea always, the limits when its `profile` option
  says to keep to them.
- **Its styles** (`ta42ai.rs`): general, rush, turtle, tech, air, land and naval, each a set of
  priorities over the same decisions.
- **Ground cut off from the base** (`SkirmishAi::place`): a builder carried across the water, with
  free sites round the base that it cannot get to, is not sent searching the base again for a
  while, nor are the others on that ground (each search looks at some twenty thousand places).

## Its options

| Option | Choices | |
|---|---|---|
| `difficulty` | `easy`, `normal` (the first choice), `hard` | Reborn AI's difficulties |
| `style` | `general` (the first choice), `rush`, `turtle`, `tech`, `air`, `land`, `naval`, `random` | Its priorities |
| `profile` | `ignore` (the first choice), `keep` | Whether it keeps to the unit limits of the map's AI profile |

Kept to, the profile's limits give the map's theme (on a sea map, few land units), as TA's own
computer player did, and cost TA42 AI some of its strength: in 60 battles of twenty minutes on hard
against Reborn AI on hard, on fifteen maps (two seeds, each start), it held 50 per cent of the two
sides' worth at the end ignoring them, and 46 per cent keeping to them.

## What it says, and what it marks

Its lines (`mod.toml`'s `[computer_player.lines]`, translated in `lang/`): `ready` as the battle
starts (the zones it charted, the deposits among them), `push` when a force sets out for a new
zone of the enemy's, `recall` when the base is threatened and forces come home. Each is said to its
allies, once in a while at the most.

With `TA_AI_DEBUG=1` the game shows its marks: a circle on every zone with something in it (red
where the enemy's threat is more than twice ours, green where ours is more than twice theirs and we
hold buildings there, yellow between), the enemy's threat and ours written on those the enemy
threatens, its base, and a line from each force to the zone it is making for (yellow for raiders).

## Building it

In TA Reborn's repository, with Rust's WebAssembly target installed:

```
cargo build --release -p ta_tools
target/release/ta-tools ai build sdk/ta42 --mod assets/mods/ta42
```

`--mod` writes the module (`ai/ta42.wasm`) into the mod that comes with the game, not into a
`mod/` of the project's own. The game's tests (`cargo test -p ta_ai_host --test ta42`) check that
the module committed was built from the sources as they are: after changing anything here, build it
again and set `SOURCES` in `crates/ta_ai_host/tests/ta42.rs` to the digest the test prints. The
same test plays the module committed against the one built now, so a change in the kit it builds on
that changes how it plays shows there too. Raise the mod's `version` (`assets/mods/ta42/mod.toml`)
with every change to what it does: records name the version a battle was played with.

`ta-tools soak --mod assets/mods/ta42 --ai "ta42:difficulty=hard"` plays it against Reborn AI with
no window (`--against`, `--map`, `--minutes`, `--seed`; `--details` tells where its thinks' time
went).

## Licence

GPL-3.0-or-later, as TA Reborn: its brain is the game's own computer player changed. The kit it
builds on (`sdk/ta-reborn-ai`, `crates/ta_ai_api`) is MIT OR Apache-2.0.
