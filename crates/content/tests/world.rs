//! The real world of 1490: its content compiles, the committed content file is up to date with it, the map's county
//! table numbers counties and holders as the sim does, a year of it saves and replays exactly, and ten years of it
//! played by the AI make war and peace and replay exactly.

use std::sync::Arc;

use portolan_content::compile::{compile, read_files};
use portolan_content::{CONTENT_DIR, CONTENT_FILE, root};
use portolan_sim::command::Command;
use portolan_sim::content::{Content, World};
use portolan_sim::session::Session;
use portolan_sim::state::State;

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
fn what_each_nation_knew_of_the_world_in_1490() {
    let world = world();
    let state = State::start(&world.content, 1483);
    let n = |id: &str| world.content.nation(id).unwrap();
    let c = |id: &str| world.content.county(id).unwrap();
    let knows = |nation: &str, county: &str| state.knowledge[n(nation).index()].knows(c(county));

    // Latin Christendom knew Europe, North Africa's coast, the Levant and the Atlantic; not the Andes.
    assert!(knows("castile", "lisbon"), "Castile did not know Lisbon");
    assert!(knows("castile", "cairo"), "Castile did not know Cairo");
    assert!(knows("portugal", "azores"), "Portugal did not know the Azores");
    assert!(knows("portugal", "western-cape"), "Portugal did not know the Cape after Dias (1488)");
    assert!(knows("castile", "gran-canaria"), "Castile did not know the Canaries");
    assert!(!knows("castile", "cusco"), "Castile knew Cusco in 1490");

    // The Ming knew Malacca and the Malay world; not Lisbon.
    assert!(knows("ming", "melaka"), "the Ming did not know Malacca");
    assert!(!knows("ming", "lisbon"), "the Ming knew Lisbon in 1490");

    // The Aztecs knew their own world only.
    assert!(knows("aztecs", "tenochtitlan"), "the Aztecs did not know Tenochtitlan");
    assert!(!knows("aztecs", "lisbon"), "the Aztecs knew Lisbon in 1490");
    assert!(!knows("aztecs", "cusco"), "the Aztecs knew Cusco in 1490");

    // The Islamic world reached from Morocco to India and the Indian Ocean.
    assert!(knows("morocco", "fes"));
    assert!(knows("delhi", "delhi"));
    assert!(knows("kilwa", "lindi"));

    // Every nation knows its own capital, and the world is not one nation's knowledge.
    for (i, nation) in world.content.nations.iter().enumerate() {
        assert!(state.knowledge[i].knows(nation.capital), "{} does not know its own capital", nation.name);
    }
    assert!(state.knowledge[n("castile").index()].count() < state.counties.len());
}

#[test]
fn seats_start_with_their_historical_walls_of_1490() {
    let world = world();
    let content = &world.content;
    let state = State::start(content, 1483);
    let walls = |id: &str| portolan_sim::counties::walls(content, &state, content.county(id).unwrap());

    // P-58's ten Italian citadels (data/map/towns-1490.json) start with level 3 walls.
    for id in ["milan", "pavia", "verona", "turin", "pisa", "ferrara", "mantua", "padua", "genoa", "naples"] {
        assert_eq!(walls(id), 3, "{id} should have a citadel (walls=3) in agreement with towns-1490.json");
    }
    // Florence had stone walls but no citadel in 1490; Venice was defended by its lagoon, not walls.
    assert_eq!(walls("florence"), 2);
    assert_eq!(walls("venice"), 0);
    // Small Italian walled towns previously unwalled under the pop>=75k rule now start walled.
    for id in ["asti", "lodi", "fermo", "ancona"] {
        assert!(walls(id) >= 1, "{id} should start walled in 1490");
    }
    // Worldwide historical examples: imperial/fortress seats walled, unwalled capitals open.
    assert_eq!(walls("beijing"), 3);
    assert_eq!(walls("istanbul"), 3);
    assert_eq!(walls("lubeck"), 2);
    assert_eq!(walls("la-rochelle"), 2);
    assert_eq!(walls("rabat"), 2);
    assert_eq!(walls("cusco"), 2);
    assert_eq!(walls("tenochtitlan"), 0);
    assert_eq!(walls("yamashiro"), 0);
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

/// Ten years of the world with every nation played by the AI: wars are declared, fought and ended by peace, and the
/// game replays exactly. The step-5 slice: how the Ottomans fare against their neighbors.
#[test]
fn ten_years_of_the_ai() {
    use portolan_sim::event::Event;
    let world = world();
    let content = &world.content;
    let ottomans = content.nation("ottomans").unwrap();
    let mut session = Session::new_game(Arc::clone(&world), 1483);
    let start = std::time::Instant::now();
    let (mut wars, mut peaces, mut battles, mut taken, mut occupied) = (0, 0, 0, 0, 0);
    let mut ottoman_log = Vec::new();
    let name = |n: portolan_sim::ids::NationId| content.nations[n.index()].name.clone();
    let mut hash_at_two_years = 0;
    for day in 0..3650 {
        if day == 730 {
            hash_at_two_years = session.hash();
        }
        session.run_ai(&[]);
        let mut events = Vec::new();
        session.advance(&mut events);
        let day = portolan_sim::calendar::format(session.state().day);
        for e in &events {
            match e {
                Event::WarDeclared { war, attacker, defender } => {
                    wars += 1;
                    // Every war the AI declares is for a claim.
                    let claim = session.state().war(*war).and_then(|w| w.claim);
                    assert!(claim.is_some(), "{} declared war on {} with no claim", name(*attacker), name(*defender));
                    if [*attacker, *defender].contains(&ottomans)
                        || session.state().wars.last().is_some_and(|w| w.side_of(ottomans).is_some())
                    {
                        ottoman_log.push(format!("{day}: {} declares war on {}", name(*attacker), name(*defender)));
                    }
                }
                Event::PeaceMade { attacker, defender, counties, subject, .. } => {
                    peaces += 1;
                    if [*attacker, *defender].contains(&ottomans) {
                        ottoman_log.push(format!(
                            "{day}: peace between {} and {}: {counties} counties{}",
                            name(*attacker),
                            name(*defender),
                            subject.map_or(String::new(), |s| format!(", {} made a subject", name(s)))
                        ));
                    }
                }
                Event::BattleFought { .. } => battles += 1,
                Event::CountyTaken { county, from, to } => {
                    taken += 1;
                    if *from == Some(ottomans) || *to == ottomans {
                        let who = |n: Option<portolan_sim::ids::NationId>| n.map_or("no one".into(), name);
                        ottoman_log.push(format!(
                            "{day}: {} from {} to {}",
                            content.counties[county.index()].name,
                            who(*from),
                            name(*to)
                        ));
                    }
                }
                Event::CountyControlChanged { .. } => occupied += 1,
                Event::CommandRejected { issuer, reason, .. } if *issuer == ottomans => {
                    ottoman_log.push(format!("{day}: rejected: {reason}"))
                }
                _ => {}
            }
        }
    }
    let elapsed = start.elapsed();
    let state = session.state();
    let o = &state.nations[ottomans.index()];
    let men: u32 = state.armies.iter().filter(|a| a.owner == ottomans).map(|a| a.men).sum();
    println!(
        "ten years in {:.1} s: {wars} wars, {peaces} peaces, {battles} battles, {occupied} sieges, {taken} counties changed hands; {} wars on",
        elapsed.as_secs_f64(),
        state.wars.len()
    );
    println!(
        "the Ottomans: {} counties, {} ducats, {} men under arms, {} manpower, exhaustion {}",
        state.holdings_of(ottomans).count(),
        o.treasury / 100,
        men,
        o.manpower,
        o.exhaustion
    );
    for line in &ottoman_log {
        println!("  {line}");
    }
    let mut sizes: Vec<(usize, String)> = (0..content.nations.len())
        .map(|i| (state.holdings_of(portolan_sim::ids::NationId::new(i)).count(), content.nations[i].name.clone()))
        .collect();
    sizes.sort();
    sizes.reverse();
    println!("largest: {:?}", &sizes[..12]);
    assert!(wars > 0 && peaces > 0 && battles > 0);
    // Wars for reasons, not every year everywhere (the world of 1490 gives 57 to 77 over five seeds).
    assert!((20..=85).contains(&wars), "{wars} wars in ten years");
    let replayed = Session::replay(Arc::clone(&world), &session.replay_bytes().unwrap()).unwrap();
    assert_eq!(replayed.hash(), session.hash());
    // The AI is deterministic too: the same seed plays the same game.
    let mut again = Session::new_game(Arc::clone(&world), 1483);
    for _ in 0..730 {
        again.run_ai(&[]);
        again.advance(&mut Vec::new());
    }
    assert_eq!(again.hash(), hash_at_two_years);
}
