//! portolan-content build             compile data/content/ into godot/data/content.bin
//! portolan-content check [files...]  check data/content/, or only the given province files with what they need
//! portolan-content schemas           write JSON Schemas for the content files to data/schemas/
//!
//! `npm run content:check` runs `check`, then the checks against the map (scripts/content/check.ts).

use std::process::ExitCode;

use portolan_content::authored;
use portolan_content::compile::{compile, only_provinces, read_files};
use portolan_content::{CONTENT_DIR, CONTENT_FILE, root};
use portolan_sim::content::Content;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("build") => build(),
        Some("check") => check(&args[1..]),
        Some("schemas") => schemas(),
        _ => Err(vec!["usage: portolan-content build | check [province files...] | schemas".into()]),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(problems) => {
            for p in &problems {
                eprintln!("error: {p}");
            }
            ExitCode::FAILURE
        }
    }
}

fn build() -> Result<(), Vec<String>> {
    let files = read_files(&root().join(CONTENT_DIR)).map_err(|e| vec![e.to_string()])?;
    let content = compile(&files)?;
    let bytes = content.to_bytes();
    std::fs::write(root().join(CONTENT_FILE), &bytes).map_err(|e| vec![e.to_string()])?;
    println!("wrote {CONTENT_FILE}: {} ({:.1} MB)", summary(&content), bytes.len() as f64 / 1e6);
    Ok(())
}

fn check(paths: &[String]) -> Result<(), Vec<String>> {
    let dir = root().join(CONTENT_DIR);
    let mut files = read_files(&dir).map_err(|e| vec![e.to_string()])?;
    if !paths.is_empty() {
        let canonical = dir.canonicalize().map_err(|e| vec![e.to_string()])?;
        let keep: Vec<String> = paths
            .iter()
            .map(|p| {
                let path = std::path::Path::new(p).canonicalize().unwrap_or_else(|_| p.into());
                path.strip_prefix(&canonical).map_or_else(|_| p.clone(), |rel| rel.to_string_lossy().replace('\\', "/"))
            })
            .collect();
        files = only_provinces(&files, &keep)?;
    }
    let content = compile(&files)?;
    println!("ok: {}", summary(&content));
    Ok(())
}

fn summary(c: &Content) -> String {
    format!(
        "{} nations, {} provinces, {} counties ({} with a harbor), {} landmarks, {} resources, {} buildings",
        c.nations.len(),
        c.provinces.len(),
        c.counties.len(),
        c.counties.iter().filter(|x| x.port.is_some()).count(),
        c.landmarks.len(),
        c.resources.len(),
        c.buildings.len()
    )
}

fn schemas() -> Result<(), Vec<String>> {
    let dir = root().join("data/schemas");
    let write = |name: &str, schema: schemars::Schema| {
        let text = serde_json::to_string_pretty(&schema).expect("schemas serialize") + "\n";
        std::fs::write(dir.join(format!("{name}.schema.json")), text).map_err(|e| vec![e.to_string()])
    };
    std::fs::create_dir_all(&dir).map_err(|e| vec![e.to_string()])?;
    write("province", schemars::schema_for!(authored::Province))?;
    write("nation", schemars::schema_for!(authored::Nation))?;
    write("rules", schemars::schema_for!(authored::Rules))?;
    write("resources", schemars::schema_for!(Vec<authored::Resource>))?;
    write("buildings", schemars::schema_for!(Vec<authored::Building>))?;
    write("links", schemars::schema_for!(authored::Links))?;
    write("units", schemars::schema_for!(Vec<authored::Unit>))?;
    write("armies", schemars::schema_for!(authored::Armies))?;
    write("religions", schemars::schema_for!(Vec<authored::Religion>))?;
    write("cultures", schemars::schema_for!(Vec<authored::Culture>))?;
    write("knowledge", schemars::schema_for!(authored::Knowledge))?;
    println!("wrote 11 schemas to data/schemas/");
    Ok(())
}
