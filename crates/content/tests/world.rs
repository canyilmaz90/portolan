//! The real world of 1483: its content compiles, the committed content file is up to date with it, the map's county
//! table numbers counties and holders as the sim does, and a year of it saves and replays exactly.

use std::sync::Arc;

use portolan_content::compile::{compile, read_files};
use portolan_content::{CONTENT_DIR, CONTENT_FILE, root};
use portolan_sim::command::Command;
use portolan_sim::content::{Content, World};
use portolan_sim::session::Session;

fn world() -> Arc<World> {
    let bytes = std::fs::read(root().join(CONTENT_FILE)).expect("godot/data/content.bin: run npm run content:build");
    Arc::new(Content::load(&bytes).expect("the content file loads"))
}

#[test]
fn the_content_file_is_up_to_date() {
    let files = read_files(&root().join(CONTENT_DIR)).unwrap();
    let content = compile(&files).unwrap_or_else(|problems| panic!("{}", problems.join("\n")));
    let committed = std::fs::read(root().join(CONTENT_FILE)).unwrap();
    assert!(
        content.to_bytes() == committed,
        "{CONTENT_FILE} is out of date with data/content/: run npm run content:build"
    );
}

#[test]
fn the_map_numbers_counties_and_holders_as_the_sim_does() {
    let world = world();
    let content = &world.content;
    let text = std::fs::read_to_string(root().join("godot/data/map/counties.json")).unwrap();
    let table: serde_json::Value = serde_json::from_str(&text).unwrap();
    let holders: Vec<&str> = table["holders"].as_array().unwrap().iter().map(|h| h["id"].as_str().unwrap()).collect();
    assert!(
        holders.iter().eq(content.nations.iter().map(|n| &n.id)),
        "the map's holders differ: run npm run map:export"
    );
    let counties = table["counties"].as_array().unwrap();
    assert_eq!(counties.len(), content.counties.len(), "run npm run map:export");
    for (row, county) in counties.iter().zip(&content.counties) {
        assert_eq!(row["id"], county.id.as_str(), "run npm run map:export");
        let holder = content.provinces[county.province.index()].holder;
        assert_eq!(
            row["holder"].as_u64(),
            holder.map(|h| h.0 as u64),
            "{}'s holder differs: run npm run map:export",
            county.id
        );
    }
}

#[test]
fn a_year_of_the_world_saves_and_replays_exactly() {
    let world = world();
    let ottomans = world.content.nation("ottomans").unwrap();
    let mut session = Session::new_game(Arc::clone(&world), 1483);
    let mut events = Vec::new();
    let mut saved = Vec::new();
    for day in 0..365 {
        if day % 30 == 10 {
            session.submit(ottomans, Command::DebugConquer { count: 500 }).unwrap();
        }
        if day == 200 {
            saved = session.save();
        }
        session.advance(&mut events);
    }
    assert!(events.len() > 5000, "{} events", events.len());
    let replayed = Session::replay(Arc::clone(&world), &session.replay_bytes().unwrap()).unwrap();
    assert_eq!(replayed.hash(), session.hash());

    let mut loaded = Session::load(Arc::clone(&world), &saved).unwrap();
    for day in 200..365 {
        if day % 30 == 10 {
            loaded.submit(ottomans, Command::DebugConquer { count: 500 }).unwrap();
        }
        loaded.advance(&mut Vec::new());
    }
    assert_eq!(loaded.hash(), session.hash());
    // Every county is in a province that exists and is its holder's.
    let state = session.state();
    for c in &state.counties {
        assert_eq!(state.province(c.province).unwrap().holder, c.holder);
    }
    assert!(state.nations.iter().all(|n| n.overlord.is_none_or(|o| o.index() < state.nations.len())));
}
