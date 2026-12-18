//! Makes a module built for the computer players' contract (`cargo build --release --target
//! wasm32-unknown-unknown` in the kit, `sdk/`) a component, as the game runs them:
//! `cargo run -p ta_ai_host --example componentize -- <module.wasm> <component.wasm>`, then
//! `TA_AI_MODULE=<component.wasm>` plays it in the game.

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [module, component] = &args[..] else {
        eprintln!("usage: componentize <module.wasm> <component.wasm>");
        std::process::exit(2);
    };
    let core = std::fs::read(module)?;
    let bytes = wit_component::ComponentEncoder::default().module(&core)?.validate(true).encode()?;
    std::fs::write(component, &bytes)?;
    println!("{component}: {} bytes", bytes.len());
    Ok(())
}
