//! Writes the generated TypeScript of the API contract (`just gen`).

use std::path::PathBuf;

fn main() -> std::io::Result<()> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(ocash_api::typescript::OUTPUT_DIR);
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join("types.ts"), ocash_api::typescript::types_ts())?;
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::fs::write(
        dir.join("message-keys.json"),
        ocash_api::message_keys::scan(&root).to_json(),
    )?;
    std::fs::write(
        dir.join("currencies.json"),
        ocash_api::typescript::currencies_json(),
    )?;
    Ok(())
}
