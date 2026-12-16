//! Builds the blocking engine (network and element hiding rules) from the
//! bundled filter lists at compile time, so the browser loads a ready engine
//! instead of parsing ~140 000 rules on every startup. Also records each
//! list's version and size, which downloaded updates are judged against.

use std::error::Error;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::{env, fs};

use adblock::Engine;

// The library uses more of this module than the build script does.
#[allow(dead_code)]
#[path = "src/header.rs"]
mod header;
#[path = "src/rules.rs"]
mod rules;

use header::FilterList;

fn main() -> Result<(), Box<dyn Error>> {
    // Read at run time: `env!` would bake in the checkout the script was
    // compiled for, which goes stale when checkouts share a target directory.
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR")?);
    let filters_dir = manifest_dir.join("../../resources/filters");
    let out_dir = PathBuf::from(env::var("OUT_DIR")?);
    let mut texts = Vec::new();
    let mut facts = String::from("[\n");
    for list in FilterList::ALL {
        let path = filters_dir.join(list.file_name());
        println!("cargo::rerun-if-changed={}", path.display());
        let text = fs::read_to_string(&path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        let header = header::parse_header(list, &text)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        writeln!(
            facts,
            "    BundledList {{ version: {}, rules: {}, expires_secs: {} }},",
            header.version.get(),
            header::rule_count(&text),
            header.expires.as_secs(),
        )?;
        texts.push(text);
    }
    facts.push(']');
    fs::write(out_dir.join("bundled_lists.rs"), facts)?;

    let lists: Vec<&str> = texts.iter().map(String::as_str).collect();
    let engine = Engine::new_with_filter_set(rules::filter_set(&lists));
    fs::write(out_dir.join("bundled.dat"), engine.serialize())?;
    Ok(())
}
