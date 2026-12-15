//! Builds the blocking engine (network and element hiding rules) from the
//! bundled filter lists at compile time, so the browser loads a ready engine
//! instead of parsing ~140 000 rules on every startup.

use std::error::Error;
use std::path::PathBuf;
use std::{env, fs};

use adblock::Engine;

#[path = "src/rules.rs"]
mod rules;

/// Lists in `resources/filters/`, in the order they are added.
const LISTS: [&str; 3] = ["easylist.txt", "easyprivacy.txt", "easylistportuguese.txt"];

fn main() -> Result<(), Box<dyn Error>> {
    // Read at run time: `env!` would bake in the checkout the script was
    // compiled for, which goes stale when checkouts share a target directory.
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR")?);
    let filters_dir = manifest_dir.join("../../resources/filters");
    let mut texts = Vec::new();
    for name in LISTS {
        let path = filters_dir.join(name);
        println!("cargo::rerun-if-changed={}", path.display());
        let text = fs::read_to_string(&path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        texts.push(text);
    }
    let lists: Vec<&str> = texts.iter().map(String::as_str).collect();
    let engine = Engine::new_with_filter_set(rules::filter_set(&lists));
    let out = PathBuf::from(env::var("OUT_DIR")?).join("bundled.dat");
    fs::write(&out, engine.serialize())?;
    Ok(())
}
