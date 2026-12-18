# The computer players' kit

Computer players for TA Reborn, made as mods. A computer player is a WebAssembly component the
game runs in a sandbox, in lockstep on every computer in the battle: on its turn (every 15 ticks,
half a second of the battle, the players' turns spread over them) it reads the battle as its side
sees it and gives its orders, as the game's own computer players do.

| Folder | What | Licence |
|---|---|---|
| `wit/` | The contract, `ta-reborn:computer-player@1.0.0`: the world `player` imports `battle` (the catalogue of types, the turn), `queries` (the ground, sight, the rules, building, units) and `log`, and exports `init` and `think` | MIT OR Apache-2.0 |
| `ta-reborn-ai/` | The kit: the contract made Rust, the battle as `ta_ai_api` reads it (`Battle`, `Queries`, `Command`), a `ComputerPlayer` trait and `export_computer_player!` | MIT OR Apache-2.0 |
| `examples/simple/` | A small computer player: builds extractors, power and a factory, sends its tanks in waves (`wave=n`) | MIT OR Apache-2.0 |
| `starter/` | The starter kit: the game's own computer player (`crates/ta_ai`), built as a module. Built as it is, it plays as the game's own does, move for move (`difficulty=easy\|normal\|hard`, `persona=balanced\|rush\|turtle\|tech\|air\|naval\|random`) | GPL-3.0-or-later, as the game |
| `tests/misbehave/` | A module that misbehaves as its options say, for the game's tests | MIT OR Apache-2.0 |

## Writing one

```rust
use ta_reborn_ai::{Battle, Command, ComputerPlayer, Options};

struct Mine { player: u8 }

impl ComputerPlayer for Mine {
    fn new(player: u8, _options: &Options, _battle: &Battle) -> Result<Self, String> {
        Ok(Mine { player })
    }

    fn think(&mut self, battle: &Battle) -> Vec<Command> {
        Vec::new()
    }
}

ta_reborn_ai::export_computer_player!(Mine);
```

A `cdylib` crate depending on `ta-reborn-ai`, as `examples/simple` does. `new` sees the battle
as it starts (its catalogue of unit, weapon and feature types, the map through its queries) and
may refuse to play, with a reason; `think` gives the turn's orders, every one of them the
player's own.

## Building and trying one

```
rustup target add wasm32-unknown-unknown
cd sdk
cargo build --release
```

`.cargo/config.toml` builds for `wasm32-unknown-unknown`, with an 8 MiB stack in the module's
memory. The game runs components: make the module one with the `wit-component` crate, as the
game's repository does with
`cargo run -p ta_ai_host --example componentize -- <module.wasm> <component.wasm>`. Then, for
now behind a developer's switch, `TA_AI_MODULE=<component.wasm>[:k=v,k=v]` makes every computer
player of a battle the module (`TA_AI_MODULE_PLAYERS=1,2`: those players), its options those
after the colon, with the slot's `difficulty` and `persona` unless they name their own:

```
TA_AI_MODULE=scratch/starter.wasm:persona=rush cargo run -p ta_game -- --map "Coast To Coast"
```

## The rules

- **The same on every computer.** Nothing outside the battle reaches a module: no clock, no
  files, no network, no randomness but the battle's seed, no threads. WebAssembly's arithmetic is
  exact, floats too (the game makes NaNs canonical, and functions such as `sin` are compiled into
  the module), so a module decides the same everywhere; the battle's own numbers are fixed point
  (`Fx`, 65536 to 1.0).
- **Its side's view.** A module sees its own units and its allies' whole, the enemy's in sight as a
  player sees them, those on radar or sonar alone as contacts, every feature, and the map; its
  questions are answered as a player of its side would learn the answers. Units come sparse, with
  the number of unit slots; features come once, then as they change.
- **Allowances.** Each think may burn 1,000,000,000 fuel (WebAssembly instructions, about) and
  ask the game for 40,000,000 units of work (about a map cell looked at: each query costs a call
  and what it may look at, charged before it looks, a search every cell within its radius; the
  way's blockers cost what their searches look at, charged as they look); a start, four times as
  much. They are about four times what the starter kit's heaviest think took (four hard computer
  players half an hour into a battle on Red River). Memory is held to 512 MiB, all of a module's
  memories together. Calls nest at most 24,576 slots deep, counted the same on every computer:
  each function that calls others counts a slot for each of its parameters and locals and each
  value on its operand stack at its highest, and 16 more (several hundred ordinary frames; the
  starter kit takes 819 at the most: keep recursion bounded). A think gives at most 4,096
  commands naming 65,536 units all told; a call hands the game at most 16 MiB; 64 log lines a
  call (1,024 bytes each) reach the game's log, the rest counted.
- **Failing.** A module that panics, runs past an allowance, nests its calls past the stack's,
  names a unit type, weapon, feature or weapon slot the battle has not, or orders another
  player's units is stopped for good, the same tick on every computer, and the game's own
  computer player (normal) plays on in its place. Its log says why.

The game's side is `crates/ta_ai_host` (docs/ARCHITECTURE.md, "Computer players made as mods").
Its tests build this kit (`target/ai-modules`), run the misbehaving module, play the example, and
play the starter kit against the game's own on a made-up battle and on the installed game's maps,
command for command and checksum for checksum.
