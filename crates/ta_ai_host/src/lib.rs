//! Computer players made as mods: WebAssembly components built against the contract in
//! `sdk/wit` (`ta-reborn:computer-player`), run in a sandbox, in lockstep with the battle as the
//! game's own computer players run.
//!
//! A module reads the battle as its side sees it, through the same window as the game's own
//! computer players (`ta_ai::native::Window`, `SimQueries`): the catalogue once, a turn on each of
//! its turns, and the questions it asks, answered by the simulation. Its commands come back as the
//! game's own computer players' do.

/// The contract's types and the module's imports and exports, as wasmtime gives them.
pub mod bindings {
    wasmtime::component::bindgen!({
        path: "../../sdk/wit",
        world: "player",
        imports: { default: trappable },
    });
}

/// The conversions between the contract's types and the game's (`ta_ai_api`): the file the kit
/// compiles too (`sdk/ta-reborn-ai/src/convert.rs`), over wasmtime's types here.
pub mod convert {
    use crate::bindings::ta_reborn::computer_player::types as wit;
    use ta_ai_api as api;
    include!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../sdk/ta-reborn-ai/src/convert.rs"));
}
