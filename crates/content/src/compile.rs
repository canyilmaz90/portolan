//! Content files into the sim's content: read, checked (each file's schema, then every reference between them) and
//! numbered, each kind sorted by id.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use portolan_sim::content as sim;
use portolan_sim::ids::{BuildingId, CountyId, LandmarkId, NationId, ProvinceId, ResourceId};
use serde::de::DeserializeOwned;

use crate::authored::{self as au, Scope};

/// Content files by their path under `data/content/`, such as "provinces/asia/aydin.json".
pub type Files = BTreeMap<String, Vec<u8>>;

pub fn read_files(dir: &Path) -> std::io::Result<Files> {
    let mut files = Files::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(at) = pending.pop() {
        for entry in std::fs::read_dir(&at)? {
            let path = entry?.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|e| e == "json") {
                let name = path.strip_prefix(dir).expect("under dir").to_string_lossy().replace('\\', "/");
                files.insert(name, std::fs::read(&path)?);
            }
        }
    }
    Ok(files)
}

/// What the files hold, parsed.
struct Parsed {
    rules: au::Rules,
    resources: Vec<au::Resource>,
    buildings: Vec<au::Building>,
    units: Vec<au::Unit>,
    armies: au::Armies,
    nations: Vec<au::Nation>,
    provinces: Vec<au::Province>,
    links: au::Links,
    religions: Vec<au::Religion>,
    cultures: Vec<au::Culture>,
    knowledge: au::Knowledge,
}

/// The sim's content from the content files, or every problem found.
pub fn compile(files: &Files) -> Result<sim::Content, Vec<String>> {
    let parsed = parse(files)?;
    let mut problems = Vec::new();
    check(&parsed, &mut problems);
    if !problems.is_empty() {
        return Err(problems);
    }
    Ok(build(&parsed))
}

/// Keeps only the given province files, so agents writing different provinces at once don't fail on each other's
/// unfinished files: a nation whose capital county isn't in them is left out, and the provinces it holds count as no
/// one's, for this check only.
pub fn only_provinces(files: &Files, keep: &[String]) -> Result<Files, Vec<String>> {
    let missing: Vec<String> = keep
        .iter()
        .filter(|p| !files.contains_key(*p))
        .map(|p| format!("{p} is not a content file under data/content/"))
        .collect();
    if !missing.is_empty() {
        return Err(missing);
    }
    let mut out: Files = files
        .iter()
        .filter(|(path, _)| !path.starts_with("provinces/") || keep.contains(path))
        .map(|(p, b)| (p.clone(), b.clone()))
        .collect();
    let mut counties = BTreeSet::new();
    for path in keep {
        let province: serde_json::Value =
            serde_json::from_slice(&out[path]).map_err(|e| vec![format!("{path}: {e}")])?;
        for c in province["counties"].as_array().into_iter().flatten() {
            counties.insert(c["id"].as_str().unwrap_or_default().to_owned());
        }
    }
    let mut nations = BTreeSet::new();
    for (path, bytes) in files.iter().filter(|(p, _)| p.starts_with("nations/")) {
        let nation: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| vec![format!("{path}: {e}")])?;
        if counties.contains(nation["capital"].as_str().unwrap_or_default()) {
            nations.insert(nation["id"].as_str().unwrap_or_default().to_owned());
        } else {
            out.remove(path);
        }
    }
    // Links only between the counties kept.
    if let Some(bytes) = out.get_mut("links.json") {
        let mut value: serde_json::Value =
            serde_json::from_slice(bytes).map_err(|e| vec![format!("links.json: {e}")])?;
        if let Some(list) = value["links"].as_array_mut() {
            list.retain(|l| (0..2).all(|i| counties.contains(l[i].as_str().unwrap_or_default())));
        }
        *bytes = serde_json::to_vec(&value).expect("JSON values serialize");
    }
    // Knowledge: only the nations and counties kept.
    if let Some(bytes) = out.get_mut("knowledge.json") {
        let mut value: serde_json::Value =
            serde_json::from_slice(bytes).map_err(|e| vec![format!("knowledge.json: {e}")])?;
        if let Some(map) = value["nations"].as_object_mut() {
            map.retain(|n, _| nations.contains(n));
        }
        if let Some(spheres) = value["spheres"].as_array_mut() {
            for sphere in spheres {
                if let Some(regions) = sphere["regions"].as_array_mut() {
                    for region in regions {
                        if let Some(list) = region["nations"].as_array_mut() {
                            list.retain(|n| nations.contains(n.as_str().unwrap_or_default()));
                        }
                        if let Some(list) = region["counties"].as_array_mut() {
                            list.retain(|c| counties.contains(c.as_str().unwrap_or_default()));
                        }
                    }
                }
            }
        }
        *bytes = serde_json::to_vec(&value).expect("JSON values serialize");
    }
    for (path, bytes) in out.iter_mut() {
        let key = if path.starts_with("provinces/") {
            "holder"
        } else if path.starts_with("nations/") {
            "overlord"
        } else {
            continue;
        };
        let mut value: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| vec![format!("{path}: {e}")])?;
        if value[key].as_str().is_some_and(|n| !nations.contains(n)) {
            let object = value.as_object_mut().expect("an object, since it has the key");
            if key == "holder" {
                object.insert(key.into(), serde_json::Value::Null);
            } else {
                object.remove(key);
            }
            *bytes = serde_json::to_vec(&value).expect("JSON values serialize");
        }
    }
    Ok(out)
}

fn parse(files: &Files) -> Result<Parsed, Vec<String>> {
    let mut problems = Vec::new();
    fn one<T: DeserializeOwned>(files: &Files, path: &str, problems: &mut Vec<String>) -> Option<T> {
        let Some(bytes) = files.get(path) else {
            problems.push(format!("{path} is missing"));
            return None;
        };
        serde_json::from_slice(bytes).map_err(|e| problems.push(format!("{path}: {e}"))).ok()
    }
    fn under<T: DeserializeOwned>(files: &Files, dir: &str, problems: &mut Vec<String>) -> Vec<T> {
        let prefix = format!("{dir}/");
        files.keys().filter(|p| p.starts_with(&prefix)).filter_map(|p| one(files, p, problems)).collect()
    }
    let rules = one(files, "rules.json", &mut problems);
    let resources = one(files, "resources.json", &mut problems);
    let buildings = one(files, "buildings.json", &mut problems);
    let units = one(files, "units.json", &mut problems);
    let armies = one(files, "armies.json", &mut problems);
    let nations = under(files, "nations", &mut problems);
    let provinces = under(files, "provinces", &mut problems);
    let links = one(files, "links.json", &mut problems);
    let religions = one(files, "religions.json", &mut problems);
    let cultures = one(files, "cultures.json", &mut problems);
    let knowledge = one(files, "knowledge.json", &mut problems);
    match (rules, resources, buildings, units, armies, links, religions, cultures, knowledge) {
        (
            Some(rules),
            Some(resources),
            Some(buildings),
            Some(units),
            Some(armies),
            Some(links),
            Some(religions),
            Some(cultures),
            Some(knowledge),
        ) if problems.is_empty() => Ok(Parsed {
            rules,
            resources,
            buildings,
            units,
            armies,
            nations,
            provinces,
            links,
            religions,
            cultures,
            knowledge,
        }),
        _ => Err(problems),
    }
}

/// Ids are kebab-case: lowercase letters, digits, single hyphens.
fn is_id(id: &str) -> bool {
    !id.is_empty()
        && !id.starts_with('-')
        && !id.ends_with('-')
        && !id.contains("--")
        && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// "#rrggbb" in lowercase.
fn rgb(color: &str) -> Option<sim::Rgb> {
    let hex = color
        .strip_prefix('#')
        .filter(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))?;
    let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

/// A province made in the game is named p<number> in saves and logs, which content may not use.
fn is_runtime_province(id: &str) -> bool {
    id.strip_prefix('p').is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

fn check(c: &Parsed, problems: &mut Vec<String>) {
    let mut ids = |kind: &str, list: Vec<&str>| -> BTreeSet<String> {
        let mut seen = BTreeSet::new();
        for id in list {
            if !is_id(id) {
                problems
                    .push(format!("{kind} id \"{id}\" isn't kebab-case: lowercase letters, digits, single hyphens"));
            }
            if !seen.insert(id.to_owned()) {
                problems.push(format!("duplicate {kind} id \"{id}\""));
            }
        }
        seen
    };
    let counties_of = || c.provinces.iter().flat_map(|p| p.counties.iter().map(move |county| (p, county)));
    let resources = ids("resource", c.resources.iter().map(|r| r.id.as_str()).collect());
    ids("building", c.buildings.iter().map(|b| b.id.as_str()).collect());
    let nations = ids("nation", c.nations.iter().map(|n| n.id.as_str()).collect());
    ids("province", c.provinces.iter().map(|p| p.id.as_str()).collect());
    ids("county", counties_of().map(|(_, county)| county.id.as_str()).collect());
    ids("landmark", counties_of().flat_map(|(_, county)| county.landmarks.iter().map(|l| l.id.as_str())).collect());
    let units = ids("unit", c.units.iter().map(|u| u.id.as_str()).collect());
    let religions = ids("religion", c.religions.iter().map(|r| r.id.as_str()).collect());
    let cultures = ids("culture", c.cultures.iter().map(|r| r.id.as_str()).collect());
    for r in &c.religions {
        if !is_id(&r.icon) || rgb(&r.color).is_none() {
            problems.push(format!("religion \"{}\": its icon isn't a game-icons.net name or its color #rrggbb", r.id));
        }
    }

    let resource_kind = |id: &str| c.resources.iter().find(|r| r.id == id).map(|r| r.kind);
    for r in &c.resources {
        if !is_id(&r.icon) {
            problems.push(format!("resource \"{}\": icon \"{}\" isn't a game-icons.net name", r.id, r.icon));
        }
        if r.value < 0 {
            problems.push(format!("resource \"{}\" is worth less than nothing", r.id));
        }
    }
    for b in &c.buildings {
        let id = &b.id;
        if let Some(p) = &b.produces {
            if !resources.contains(&p.resource) {
                problems.push(format!("building \"{id}\" produces unknown resource \"{}\"", p.resource));
            }
            if b.scope != Scope::County {
                problems.push(format!("building \"{id}\" produces {}, so it belongs to a county", p.resource));
            }
        }
        if b.tax_pct > 100 {
            problems.push(format!("building \"{id}\" raises tax by more than 100%"));
        }
        if let Some(boosts) = &b.boosts {
            if boosts.resources.is_empty() || !(1..=200).contains(&boosts.pct) {
                problems.push(format!("building \"{id}\" boosts some resources by 1% to 200%"));
            }
            for r in boosts.resources.iter().filter(|r| !resources.contains(*r)) {
                problems.push(format!("building \"{id}\" boosts unknown resource \"{r}\""));
            }
            if b.scope != Scope::County {
                problems.push(format!("building \"{id}\" boosts its county's output, so it belongs to a county"));
            }
        }
        if b.produces.is_none() && b.icon.is_none() {
            problems.push(format!("building \"{id}\" needs an icon"));
        }
        if b.fort > 3 || (b.fort > 0 && (b.scope != Scope::County || b.produces.is_some() || b.boosts.is_some())) {
            problems.push(format!("building \"{id}\": walls are 1 to 3 levels, a county's, and do nothing else"));
        }
        if b.fort > 0 && b.start.is_some() {
            problems.push(format!("building \"{id}\": walls come from each county's walls field, not a start rule"));
        }
        if let Some(needs) = &b.needs
            && (needs == id || !c.buildings.iter().any(|x| &x.id == needs))
        {
            problems.push(format!("building \"{id}\" needs unknown building \"{needs}\""));
        }
        if b.icon.as_deref().is_some_and(|i| !is_id(i)) {
            problems.push(format!("building \"{id}\": its icon isn't a game-icons.net name"));
        }
        for m in &b.materials {
            match resource_kind(&m.id) {
                None => problems.push(format!("building \"{id}\" uses unknown resource \"{}\"", m.id)),
                Some(au::ResourceKind::Need) => {}
                Some(_) => problems.push(format!("building \"{id}\" uses {}, which isn't a need", m.id)),
            }
        }
        if b.build_days == 0 || b.cost < 0 || b.upkeep < 0 || b.income < 0 {
            problems.push(format!("building \"{id}\": build days must be positive, and money no less than nothing"));
        }
        if let Some(start) = &b.start
            && (start.rank == 0 || !(1..=5).contains(&start.richness))
        {
            problems.push(format!("building \"{id}\": a start rule has a rank from 1 and a richness of 1 to 5"));
        }
    }
    for p in &c.provinces {
        if is_runtime_province(&p.id) {
            problems.push(format!("province \"{}\": p<number> ids are for provinces made in the game", p.id));
        }
        if p.counties.is_empty() {
            problems.push(format!("province \"{}\" has no county", p.id));
        }
        if !p.counties.iter().any(|county| county.id == p.capital) {
            problems.push(format!("province \"{}\": capital \"{}\" is not one of its counties", p.id, p.capital));
        }
        if let Some(holder) = &p.holder
            && !nations.contains(holder)
        {
            problems.push(format!("province \"{}\" is held by unknown nation \"{holder}\"", p.id));
        }
        for county in &p.counties {
            let id = &county.id;
            if !(1..=12).contains(&county.slots) {
                problems.push(format!("county \"{id}\" has {} slots; a county has 1 to 12", county.slots));
            }
            if county.pop == 0 {
                problems.push(format!("county \"{id}\" has no people"));
            }
            if county.walls > 3 {
                problems.push(format!("county \"{id}\" has walls {}; walls are 0 to 3", county.walls));
            }
            if county.walls_source.trim().is_empty() {
                problems.push(format!("county \"{id}\" has no wallsSource"));
            }
            let mut seen = BTreeSet::new();
            for r in &county.resources {
                if !resources.contains(&r.id) {
                    problems.push(format!("county \"{id}\" has unknown resource \"{}\"", r.id));
                }
                if !(1..=5).contains(&r.richness) {
                    problems.push(format!(
                        "county \"{id}\": its {} is of richness {}; richness is 1 to 5",
                        r.id, r.richness
                    ));
                }
                if !seen.insert(&r.id) {
                    problems.push(format!("county \"{id}\" names {} twice", r.id));
                }
            }
            let seat = format!("{id}'s seat");
            let port = format!("{id}'s harbor");
            let places = std::iter::once((&seat, county.seat))
                .chain(county.port.map(|at| (&port, at)))
                .chain(county.landmarks.iter().map(|l| (&l.id, l.lon_lat)));
            for (id, [lon, lat]) in places {
                if !(-180.0..=180.0).contains(&lon) || !(-90.0..=90.0).contains(&lat) {
                    problems.push(format!("\"{id}\" is at [{lon}, {lat}], off the globe"));
                }
            }
        }
    }
    let county_ids: BTreeSet<&str> = counties_of().map(|(_, county)| county.id.as_str()).collect();
    let mut pairs = BTreeSet::new();
    for link in &c.links.links {
        let (a, b, _, _) = link.ends();
        for end in [a, b].into_iter().filter(|e| !county_ids.contains(e)) {
            problems.push(format!("links.json: unknown county \"{end}\"; run npm run map:export"));
        }
        if a >= b || !pairs.insert((a, b)) {
            problems.push(format!("links.json: [{a}, {b}] is out of order or repeated"));
        }
    }
    for r in c.rules.starting_stock.keys().filter(|r| !resources.contains(*r)) {
        problems.push(format!("rules: starting stock of unknown resource \"{r}\""));
    }
    let r = &c.rules;
    if r.cancel_refund_pct > 100 || r.starting_treasury_months < 0 || r.tax_per_1000_pop < 0 {
        problems.push("rules: a refund is at most 100%, and money no less than nothing".into());
    }
    if !(0..=100).contains(&r.tribute_pct) || !(0..=100).contains(&r.starting_army_pct) {
        problems.push("rules: tribute and the starting army are 0 to 100 percent".into());
    }
    if r.manpower_bp < 0 {
        problems.push("rules: manpower and money no less than nothing".into());
    }
    if r.manpower_refill_months <= 0 || r.regiment_men == 0 || r.march_km_per_day == 0 || r.siege_days == 0 {
        problems.push("rules: refill months, regiment men, a day's march and siege days must be positive".into());
    }
    for u in &c.units {
        let id = &u.id;
        if !is_id(&u.icon) {
            problems.push(format!("unit \"{id}\": its icon isn't a game-icons.net name"));
        }
        if u.cost < 0 || u.upkeep < 0 || u.train_days == 0 || u.speed_pct == 0 {
            problems.push(format!(
                "unit \"{id}\": training days and speed must be positive, and money no less than nothing"
            ));
        }
        if [u.fire, u.shock, u.defence, u.siege].iter().any(|&x| x > 5) {
            problems.push(format!("unit \"{id}\": fire, shock, defence and siege are 0 to 5"));
        }
        if let Some(b) = &u.building
            && !c.buildings.iter().any(|x| &x.id == b)
        {
            problems.push(format!("unit \"{id}\" needs unknown building \"{b}\""));
        }
        for m in &u.materials {
            if resource_kind(&m.id) != Some(au::ResourceKind::Need) {
                problems.push(format!("unit \"{id}\" uses {}, which isn't a known need", m.id));
            }
        }
        for l in &u.local_names {
            for n in l.nations.iter().filter(|n| !nations.contains(*n)) {
                problems.push(format!("unit \"{id}\": \"{}\" names unknown nation \"{n}\"", l.name));
            }
        }
    }
    for (name, shares) in &c.armies.templates {
        for u in shares.keys().filter(|u| !units.contains(*u)) {
            problems.push(format!("armies: template \"{name}\" has unknown unit \"{u}\""));
        }
        if shares.values().sum::<u32>() != 100 {
            problems.push(format!("armies: template \"{name}\"'s shares don't add up to 100"));
        }
    }
    for n in &nations {
        match c.armies.nations.get(n) {
            None => problems.push(format!("armies: nation \"{n}\" has no entry")),
            Some(a) => {
                if !c.armies.templates.contains_key(&a.template) {
                    problems.push(format!("armies: nation \"{n}\" has unknown template \"{}\"", a.template));
                }
                for u in a.forces.keys().filter(|u| !units.contains(*u)) {
                    problems.push(format!("armies: nation \"{n}\" has unknown unit \"{u}\""));
                }
            }
        }
    }
    let holder_of_county: BTreeMap<&str, Option<&String>> =
        counties_of().map(|(p, county)| (county.id.as_str(), p.holder.as_ref())).collect();
    let overlord_of: BTreeMap<&str, Option<&String>> =
        c.nations.iter().map(|n| (n.id.as_str(), n.overlord.as_ref())).collect();
    for n in &c.nations {
        let id = &n.id;
        if rgb(&n.color).is_none() {
            problems.push(format!("nation \"{id}\": color \"{}\" isn't lowercase #rrggbb", n.color));
        }
        flag_problems(id, &n.flag, problems);
        if !religions.contains(&n.religion) {
            problems.push(format!("nation \"{id}\": unknown religion \"{}\"", n.religion));
        }
        if !cultures.contains(&n.culture) {
            problems.push(format!("nation \"{id}\": unknown culture \"{}\"", n.culture));
        }
        if n.government.title.trim().is_empty() || n.house.as_deref().is_some_and(|h| h.trim().is_empty()) {
            problems.push(format!("nation \"{id}\": its government's title or its house is blank"));
        }
        match holder_of_county.get(n.capital.as_str()) {
            None => problems.push(format!("nation \"{id}\": capital county \"{}\" is unknown", n.capital)),
            Some(holder) if *holder != Some(id) => problems.push(format!(
                "nation \"{id}\": capital county \"{}\" is held by {}",
                n.capital,
                holder.map_or("no one", |h| h.as_str())
            )),
            Some(_) => {}
        }
        if let Some(overlord) = &n.overlord {
            if !nations.contains(overlord) {
                problems.push(format!("nation \"{id}\": unknown overlord \"{overlord}\""));
            }
            if n.playable {
                problems.push(format!("nation \"{id}\" is a subject, so it can't be playable"));
            }
            // Up the chain of overlords, never back to itself.
            let mut seen = BTreeSet::from([id.as_str()]);
            let mut up = Some(overlord);
            while let Some(next) = up {
                if !seen.insert(next.as_str()) {
                    problems.push(format!("nation \"{id}\": its overlords go round in a circle"));
                    break;
                }
                up = overlord_of.get(next.as_str()).copied().flatten();
            }
        }
    }

    // knowledge.json: the spheres, and every nation's sphere.
    let mut sphere_ids = BTreeSet::new();
    for sphere in &c.knowledge.spheres {
        if !is_id(&sphere.id) {
            problems.push(format!("knowledge: sphere id \"{}\" isn't kebab-case", sphere.id));
        }
        if !sphere_ids.insert(sphere.id.as_str()) {
            problems.push(format!("knowledge: duplicate sphere \"{}\"", sphere.id));
        }
        for region in &sphere.regions {
            for n in region.nations.iter().filter(|n| !nations.contains(*n)) {
                problems.push(format!(
                    "knowledge: sphere \"{}\" region \"{}\" has unknown nation \"{n}\"",
                    sphere.id, region.name
                ));
            }
            for c in region.counties.iter().filter(|c| !county_ids.contains(c.as_str())) {
                problems.push(format!(
                    "knowledge: sphere \"{}\" region \"{}\" has unknown county \"{c}\"",
                    sphere.id, region.name
                ));
            }
        }
    }
    for (nation, sphere) in &c.knowledge.nations {
        if !nations.contains(nation) {
            problems.push(format!("knowledge: unknown nation \"{nation}\""));
        }
        if !sphere_ids.contains(sphere.as_str()) {
            problems.push(format!("knowledge: nation \"{nation}\" names unknown sphere \"{sphere}\""));
        }
    }
    for nation in &nations {
        if !c.knowledge.nations.contains_key(nation) {
            problems.push(format!("knowledge: nation \"{nation}\" has no sphere"));
        }
    }
    if c.knowledge.link_depth == 0 {
        problems.push("knowledge: linkDepth must be at least 1".into());
    }
}

/// Heraldry's tinctures; a flag may also name #rrggbb.
const TINCTURES: [&str; 9] = ["or", "argent", "gules", "azure", "vert", "sable", "purpure", "tenne", "sanguine"];
/// How several charges may be set (au::Charge::arrangement), and how many each takes (0 for any).
const ARRANGEMENTS: [(&str, u32); 12] = [
    ("2-1", 3),
    ("1-2", 3),
    ("2-2", 4),
    ("3-2-1", 6),
    ("2-1-2", 5),
    ("in-fess", 0),
    ("in-pale", 0),
    ("in-bend", 0),
    ("in-saltire", 2),
    ("in-cross", 5),
    ("in-orle", 0),
    ("semé", 0),
];

/// A nation's flag: its source, and its arms (charges' names are checked against the figures by
/// scripts/content/check.ts, which knows data/flags/).
fn flag_problems(nation: &str, flag: &au::Arms, problems: &mut Vec<String>) {
    if flag.source.as_deref().is_none_or(|s| s.trim().is_empty()) {
        problems.push(format!("nation \"{nation}\": its flag doesn't say where it's attested (source)"));
    }
    arms_problems(nation, flag, problems);
}

fn arms_problems(nation: &str, arms: &au::Arms, problems: &mut Vec<String>) {
    let mut problem = |what: String| problems.push(format!("nation \"{nation}\": its flag's {what}"));
    let tincture = |t: &str, fur: bool| TINCTURES.contains(&t) || (fur && t == "ermine") || rgb(t).is_some();
    match (&arms.field, &arms.parts) {
        (None, None) => problem("arms have neither a field nor parts".into()),
        (Some(field), _) if !tincture(field, true) => problem(format!("field \"{field}\" isn't a tincture")),
        _ => {}
    }
    if let Some(d) = &arms.division {
        if !tincture(&d.tincture, true) {
            problem(format!("division's \"{}\" isn't a tincture", d.tincture));
        }
        let pieces = matches!(
            d.kind,
            au::DivisionKind::Barry
                | au::DivisionKind::Paly
                | au::DivisionKind::Bendy
                | au::DivisionKind::BendySinister
                | au::DivisionKind::Chequy
                | au::DivisionKind::Lozengy
        );
        if pieces != d.count.is_some() || d.count.is_some_and(|c| !(2..=16).contains(&c)) {
            problem(format!("division {:?} takes a count of 2 to 16 pieces only if it's of pieces", d.kind));
        }
    }
    for o in &arms.ordinaries {
        if !tincture(&o.tincture, true) {
            problem(format!("ordinary's \"{}\" isn't a tincture", o.tincture));
        }
    }
    for c in &arms.charges {
        if !is_id(&c.charge) {
            problem(format!("charge \"{}\" isn't a figure's id", c.charge));
        }
        if !(tincture(&c.tincture, false) || c.tincture == "proper") {
            problem(format!("charge {}'s \"{}\" isn't a tincture or proper", c.charge, c.tincture));
        }
        let count = c.count.unwrap_or(1);
        match c.arrangement.as_deref().map(|a| ARRANGEMENTS.iter().find(|(name, _)| *name == a)) {
            Some(None) => problem(format!("charge {}'s arrangement isn't one of the known", c.charge)),
            Some(Some((name, wants))) if *wants != 0 && *wants != count => {
                problem(format!("charge {} is set {name}, which takes {wants}, not {count}", c.charge))
            }
            None if count > 1 && c.at != Some(au::Place::Bordure) => {
                problem(format!("charge {} has {count} but no arrangement", c.charge))
            }
            _ => {}
        }
        if c.size.is_some_and(|s| !(0.1..=2.0).contains(&s)) || count == 0 {
            problem(format!("charge {} has a size outside 0.1 to 2 or a count of 0", c.charge));
        }
    }
    if let Some(parts) = &arms.parts {
        let fits = match parts.kind {
            au::PartsKind::PerPale => (2..=3).contains(&parts.arms.len()),
            au::PartsKind::PerFess => parts.arms.len() == 2,
            au::PartsKind::Quarterly => parts.arms.len() == 4,
        };
        if !fits {
            problem(format!("parts {:?} can't hold {} arms", parts.kind, parts.arms.len()));
        }
        for a in &parts.arms {
            arms_problems(nation, a, problems);
        }
    }
    if let Some(a) = &arms.inescutcheon {
        arms_problems(nation, a, problems);
    }
}

/// Millionths of a degree.
fn micro(degrees: f64) -> i32 {
    (degrees * 1e6).round() as i32
}

fn build(c: &Parsed) -> sim::Content {
    fn index<T>(items: Vec<T>, id: impl Fn(&T) -> &str) -> (Vec<T>, BTreeMap<String, usize>) {
        let mut items = items;
        items.sort_by(|a, b| id(a).cmp(id(b)));
        let map = items.iter().enumerate().map(|(i, x)| (id(x).to_owned(), i)).collect();
        (items, map)
    }
    let (resources, resource_ix) = index(c.resources.iter().collect(), |r| &r.id);
    let (buildings, building_ix) = index(c.buildings.iter().collect(), |b| &b.id);
    let (units, _) = index(c.units.iter().collect(), |u| &u.id);
    let (nations, nation_ix) = index(c.nations.iter().collect(), |n| &n.id);
    let (religions, religion_ix) = index(c.religions.iter().collect(), |r| &r.id);
    let (cultures, culture_ix) = index(c.cultures.iter().collect(), |r| &r.id);
    let (provinces, province_ix) = index(c.provinces.iter().collect(), |p| &p.id);
    let (counties, county_ix) = index(
        provinces.iter().flat_map(|p| p.counties.iter().map(move |county| (*p, county))).collect(),
        |(_, county)| &county.id,
    );
    let (landmarks, landmark_ix) = index(
        counties.iter().flat_map(|(_, county)| county.landmarks.iter().map(move |l| (*county, l))).collect(),
        |(_, l)| &l.id,
    );

    let resource = |id: &str| ResourceId::new(resource_ix[id]);
    let nation = |id: &str| NationId::new(nation_ix[id]);
    let county = |id: &str| CountyId::new(county_ix[id]);
    let era = |e: au::Era| match e {
        au::Era::Renaissance => sim::Era::Renaissance,
        au::Era::EarlyModern => sim::Era::EarlyModern,
        au::Era::Industrial => sim::Era::Industrial,
        au::Era::Modern => sim::Era::Modern,
        au::Era::Information => sim::Era::Information,
        au::Era::Future => sim::Era::Future,
        au::Era::Stellar => sim::Era::Stellar,
    };
    let color = |c: &str| rgb(c).expect("checked");
    // Each county's links both ways, in the order of the counties they lead to.
    let mut links: Vec<Vec<sim::Link>> = vec![Vec::new(); counties.len()];
    for link in &c.links.links {
        let (a, b, km, strait) = link.ends();
        links[county_ix[a]].push(sim::Link { to: county(b), km, strait });
        links[county_ix[b]].push(sim::Link { to: county(a), km, strait });
    }
    for list in &mut links {
        list.sort_by_key(|l| l.to);
    }

    // knowledge.json: each nation's sphere, and each sphere's counties (its regions' nations, provinces and counties).
    let nation_counties: Vec<Vec<CountyId>> = {
        let mut out: Vec<Vec<CountyId>> = vec![Vec::new(); nation_ix.len()];
        for province in &c.provinces {
            if let Some(holder) = &province.holder
                && let Some(&h) = nation_ix.get(holder.as_str())
            {
                for part in &province.counties {
                    out[h].push(county(&part.id));
                }
            }
        }
        for list in &mut out {
            list.sort_unstable();
            list.dedup();
        }
        out
    };
    let mut sphere_counties: Vec<Vec<CountyId>> = Vec::with_capacity(c.knowledge.spheres.len());
    for sphere in &c.knowledge.spheres {
        let mut set = BTreeSet::new();
        for region in &sphere.regions {
            for n in &region.nations {
                if let Some(&h) = nation_ix.get(n.as_str()) {
                    set.extend(nation_counties[h].iter().copied());
                }
            }
            for c in &region.counties {
                set.insert(county(c));
            }
        }
        sphere_counties.push(set.into_iter().collect());
    }
    let nation_sphere: Vec<u16> = nations
        .iter()
        .map(|n| {
            let sphere = c.knowledge.nations.get(n.id.as_str()).expect("checked");
            c.knowledge.spheres.iter().position(|s| &s.id == sphere).expect("checked") as u16
        })
        .collect();

    sim::Content {
        rules: sim::Rules {
            starting_treasury_months: c.rules.starting_treasury_months,
            starting_stock: c.rules.starting_stock.iter().map(|(r, n)| (resource(r), *n)).collect(),
            tax_per_1000_pop: c.rules.tax_per_1000_pop,
            food_per_slot: c.rules.food_per_slot,
            cancel_refund_pct: c.rules.cancel_refund_pct,
            starting_buildings: c.rules.starting_buildings,
            tribute_pct: c.rules.tribute_pct,
            manpower_bp: c.rules.manpower_bp,
            manpower_refill_months: c.rules.manpower_refill_months,
            regiment_men: c.rules.regiment_men,
            starting_army_pct: c.rules.starting_army_pct,
            march_km_per_day: c.rules.march_km_per_day,
            strait_days: c.rules.strait_days,
            siege_days: c.rules.siege_days,
            truce_years: c.rules.truce_years,
            growth_bp: c.rules.growth_bp,
            building_growth_bp: c.rules.building_growth_bp,
            siege_loss_bp: c.rules.siege_loss_bp,
            occupation_loss_bp: c.rules.occupation_loss_bp,
            hunger_loss_bp: c.rules.hunger_loss_bp,
            pop_per_slot: c.rules.pop_per_slot,
            max_new_slots: c.rules.max_new_slots,
            garrison_per_wall: c.rules.garrison_per_wall,
            garrison_pop_bp: c.rules.garrison_pop_bp,
            wall_siege_pct: c.rules.wall_siege_pct,
            stock_months: c.rules.stock_months,
        },
        resources: resources
            .iter()
            .map(|r| sim::Resource {
                id: r.id.clone(),
                name: r.name.clone(),
                kind: match r.kind {
                    au::ResourceKind::Need => sim::ResourceKind::Need,
                    au::ResourceKind::Coin => sim::ResourceKind::Coin,
                    au::ResourceKind::Trade => sim::ResourceKind::Trade,
                },
                food: r.food,
                era: era(r.era),
                value: r.value,
                icon: r.icon.clone(),
            })
            .collect(),
        units: units
            .iter()
            .map(|u| sim::Unit {
                id: u.id.clone(),
                name: u.name.clone(),
                arm: match u.arm {
                    au::Arm::Foot => sim::Arm::Foot,
                    au::Arm::Horse => sim::Arm::Horse,
                    au::Arm::Guns => sim::Arm::Guns,
                },
                icon: u.icon.clone(),
                cost: u.cost,
                upkeep: u.upkeep,
                train_days: u.train_days,
                fire: u.fire,
                shock: u.shock,
                defence: u.defence,
                siege: u.siege,
                speed_pct: u.speed_pct,
                anti_horse: u.anti_horse,
                building: u.building.as_ref().map(|b| BuildingId::new(building_ix[b.as_str()])),
                materials: u.materials.iter().map(|m| (resource(&m.id), m.amount)).collect(),
                local_names: {
                    let mut names: Vec<(NationId, String)> = u
                        .local_names
                        .iter()
                        .flat_map(|l| l.nations.iter().map(|n| (nation(n), l.name.clone())))
                        .collect();
                    names.sort();
                    names
                },
            })
            .collect(),
        buildings: buildings
            .iter()
            .map(|b| sim::Building {
                id: b.id.clone(),
                name: b.name.clone(),
                icon: b.icon.clone(),
                scope: match b.scope {
                    Scope::County => sim::BuildingScope::County,
                    Scope::Province => sim::BuildingScope::Province,
                },
                port: b.port,
                era: era(b.era),
                cost: b.cost,
                materials: b.materials.iter().map(|m| (resource(&m.id), m.amount)).collect(),
                build_days: b.build_days,
                upkeep: b.upkeep,
                income: b.income,
                produces: b.produces.as_ref().map(|p| (resource(&p.resource), p.per_richness)),
                boosts: b
                    .boosts
                    .as_ref()
                    .map(|x| sim::Boost { resources: x.resources.iter().map(|r| resource(r)).collect(), pct: x.pct }),
                tax_pct: b.tax_pct,
                manpower_pct: b.manpower_pct,
                fort: b.fort,
                needs: b.needs.as_ref().map(|n| BuildingId::new(building_ix[n.as_str()])),
                start: b.start.as_ref().map(|s| sim::StartRule {
                    rank: s.rank,
                    pop: s.pop,
                    capital: s.capital.map(|c| match c {
                        au::Capital::Nation => sim::Capital::Nation,
                        au::Capital::Province => sim::Capital::Province,
                    }),
                    richness: s.richness,
                }),
            })
            .collect(),
        nations: nations
            .iter()
            .map(|n| sim::Nation {
                id: n.id.clone(),
                name: n.name.clone(),
                color: color(&n.color),
                capital: county(&n.capital),
                overlord: n.overlord.as_deref().map(nation),
                playable: n.playable,
                government: match n.government.form {
                    au::GovernmentForm::Monarchy => sim::GovernmentForm::Monarchy,
                    au::GovernmentForm::Republic => sim::GovernmentForm::Republic,
                    au::GovernmentForm::Theocracy => sim::GovernmentForm::Theocracy,
                    au::GovernmentForm::Tribal => sim::GovernmentForm::Tribal,
                },
                title: n.government.title.clone(),
                house: n.house.clone(),
                religion: religion_ix[&n.religion] as u16,
                culture: culture_ix[&n.culture] as u16,
                template: {
                    let army = &c.armies.nations[&n.id];
                    let shares = &c.armies.templates[&army.template];
                    units.iter().map(|u| shares.get(&u.id).copied().unwrap_or(0)).collect()
                },
                forces: {
                    let army = &c.armies.nations[&n.id];
                    (!army.forces.is_empty())
                        .then(|| units.iter().map(|u| army.forces.get(&u.id).copied().unwrap_or(0)).collect())
                },
            })
            .collect(),
        provinces: provinces
            .iter()
            .map(|p| sim::Province {
                id: p.id.clone(),
                name: p.name.clone(),
                holder: p.holder.as_deref().map(nation),
                capital: county(&p.capital),
                counties: p.counties.iter().map(|x| county(&x.id)).collect(),
            })
            .collect(),
        counties: counties
            .iter()
            .map(|(p, x)| {
                let at = |[lon, lat]: [f64; 2]| [micro(lon), micro(lat)];
                sim::County {
                    id: x.id.clone(),
                    name: x.name.clone(),
                    province: ProvinceId::new(province_ix[&p.id]),
                    terrain: match x.terrain {
                        au::Terrain::Plains => sim::Terrain::Plains,
                        au::Terrain::Hills => sim::Terrain::Hills,
                        au::Terrain::Mountains => sim::Terrain::Mountains,
                        au::Terrain::Plateau => sim::Terrain::Plateau,
                        au::Terrain::Steppe => sim::Terrain::Steppe,
                        au::Terrain::Desert => sim::Terrain::Desert,
                        au::Terrain::Forest => sim::Terrain::Forest,
                        au::Terrain::Jungle => sim::Terrain::Jungle,
                        au::Terrain::Marsh => sim::Terrain::Marsh,
                        au::Terrain::Tundra => sim::Terrain::Tundra,
                    },
                    seat: at(x.seat),
                    port: x.port.map(at),
                    pop: x.pop,
                    slots: x.slots,
                    walls: x.walls,
                    resources: x.resources.iter().map(|r| (resource(&r.id), r.richness)).collect(),
                    landmarks: x.landmarks.iter().map(|l| LandmarkId::new(landmark_ix[&l.id])).collect(),
                    people: x.people.clone(),
                    links: std::mem::take(&mut links[county_ix[&x.id]]),
                }
            })
            .collect(),
        landmarks: landmarks
            .iter()
            .map(|(x, l)| sim::Landmark {
                id: l.id.clone(),
                name: l.name.clone(),
                county: county(&x.id),
                built: l.kind == au::LandmarkKind::Built,
                lon_lat: [micro(l.lon_lat[0]), micro(l.lon_lat[1])],
                note: l.note.clone(),
            })
            .collect(),
        religions: religions
            .iter()
            .map(|r| sim::Religion {
                id: r.id.clone(),
                name: r.name.clone(),
                group: r.group.clone(),
                icon: r.icon.clone(),
                color: color(&r.color),
            })
            .collect(),
        cultures: cultures
            .iter()
            .map(|x| sim::Culture { id: x.id.clone(), name: x.name.clone(), group: x.group.clone() })
            .collect(),
        buildable: Vec::new(),
        knowledge: sim::Knowledge {
            link_depth: c.knowledge.link_depth,
            spheres: c
                .knowledge
                .spheres
                .iter()
                .map(|s| sim::Sphere {
                    id: s.id.clone(),
                    name: s.name.clone(),
                    note: s.note.clone(),
                    source: s.source.clone(),
                })
                .collect(),
            nation_sphere,
            sphere_counties,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiny() -> Files {
        let file = |s: &str| s.as_bytes().to_vec();
        Files::from([
            (
                "rules.json".into(),
                file(
                    r#"{"startingTreasuryMonths": 12, "taxPer1000Pop": 7, "foodPerSlot": 1, "cancelRefundPct": 50,
                        "tributePct": 20, "manpowerBp": 150, "manpowerRefillMonths": 60, "regimentMen": 1000,
                        "startingArmyPct": 60, "marchKmPerDay": 25,
                        "straitDays": 3, "siegeDays": 30, "truceYears": 5, "growthBp": 1, "buildingGrowthBp": 1, "siegeLossBp": 100, "occupationLossBp": 30, "hungerLossBp": 20, "popPerSlot": 20000, "maxNewSlots": 4, "garrisonPerWall": 500, "garrisonPopBp": 50, "wallSiegePct": 75, "stockMonths": 12}"#,
                ),
            ),
            (
                "links.json".into(),
                file(r#"{"note": "", "links": [["alba-a", "brem-a", 120], ["brem-a", "brem-b", 80, "Strait"]]}"#),
            ),
            (
                "resources.json".into(),
                file(
                    r#"[{"id": "grain", "name": "Grain", "kind": "need", "food": true, "value": 20, "icon": "wheat"}]"#,
                ),
            ),
            (
                "buildings.json".into(),
                file(
                    r#"[{"id": "farm", "name": "Farm", "cost": 1, "buildDays": 1, "upkeep": 1, "produces": {"resource": "grain", "perRichness": 2}}]"#,
                ),
            ),
            (
                "units.json".into(),
                file(
                    r#"[{"id": "levy", "name": "Levy", "arm": "foot", "icon": "spears", "cost": 1, "upkeep": 1, "trainDays": 30,
                        "fire": 0, "shock": 2, "defence": 2, "siege": 0, "speedPct": 100,
                        "localNames": [{"name": "Fyrd", "nations": ["alba"]}]}]"#,
                ),
            ),
            (
                "religions.json".into(),
                file(
                    r##"[{"id": "faith", "name": "Faith", "group": "Faiths", "icon": "church", "color": "#c9a227"}]"##,
                ),
            ),
            ("cultures.json".into(), file(r#"[{"id": "folk", "name": "Folk", "group": "Folks"}]"#)),
            (
                "knowledge.json".into(),
                file(
                    r#"{"note": "", "linkDepth": 1,
                        "spheres": [{"id": "local", "name": "Local", "note": "", "source": "devised", "regions": []}],
                        "nations": {"alba": "local", "brem": "local"}}"#,
                ),
            ),
            (
                "armies.json".into(),
                file(
                    r#"{"note": "", "templates": {"all": {"levy": 100}},
                        "nations": {"alba": {"template": "all"}, "brem": {"template": "all", "forces": {"levy": 3}}}}"#,
                ),
            ),
            (
                "nations/brem.json".into(),
                file(
                    r##"{"id": "brem", "name": "Brem", "color": "#336699", "capital": "brem-b", "playable": true,
                        "government": {"form": "republic", "title": "Republic"}, "religion": "faith", "culture": "folk",
                        "flag": {"field": "azure", "source": "devised"}}"##,
                ),
            ),
            (
                "nations/alba.json".into(),
                file(
                    r##"{"id": "alba", "name": "Alba", "color": "#993333", "capital": "alba-a", "overlord": "brem",
                        "government": {"form": "monarchy", "title": "Kingdom"}, "house": "Alban", "religion": "faith",
                        "culture": "folk", "flag": {"field": "gules", "charges": [{"charge": "lion-rampant", "tincture": "or"}], "source": "devised"}}"##,
                ),
            ),
            (
                "provinces/x/brem.json".into(),
                file(
                    r#"{"id": "brem", "name": "Brem", "holder": "brem", "capital": "brem-b", "counties": [
                        {"id": "brem-b", "name": "B", "terrain": "hills", "seat": [1.5, 2.25], "pop": 20, "slots": 2,
                            "walls": 2, "wallsSource": "test", "port": [1, 2], "resources": [{"id": "grain", "richness": 3}]},
                        {"id": "brem-a", "name": "A", "terrain": "plains", "seat": [1, 2], "pop": 10, "slots": 2,
                            "walls": 0, "wallsSource": "test"}]}"#,
                ),
            ),
            (
                "provinces/x/alba.json".into(),
                file(
                    r#"{"id": "alba", "name": "Alba", "holder": "alba", "capital": "alba-a", "counties": [
                        {"id": "alba-a", "name": "A", "terrain": "plains", "seat": [-1, -2], "pop": 10, "slots": 2,
                            "walls": 1, "wallsSource": "test"}]}"#,
                ),
            ),
        ])
    }

    fn problems(files: &Files) -> Vec<String> {
        compile(files).err().unwrap_or_default()
    }

    #[test]
    fn compiles_sorted_by_id_with_references_as_indices() {
        let c = compile(&tiny()).unwrap();
        assert_eq!(c.nations.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(), ["alba", "brem"]);
        assert_eq!(c.nations[0].overlord, Some(NationId(1)));
        assert_eq!(c.nations[0].color, [0x99, 0x33, 0x33]);
        assert_eq!(c.counties.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), ["alba-a", "brem-a", "brem-b"]);
        let brem_b = &c.counties[2];
        assert_eq!(c.provinces[1].capital, CountyId(2));
        assert_eq!(c.provinces[1].counties, [CountyId(2), CountyId(1)]);
        assert_eq!((brem_b.seat, brem_b.port), ([1_500_000, 2_250_000], Some([1_000_000, 2_000_000])));
        assert_eq!(brem_b.resources, [(ResourceId(0), 3)]);
        // Links both ways, a county's in the order of where they lead.
        let link = |to: u32, km: u32, strait: bool| sim::Link { to: CountyId(to), km, strait };
        assert_eq!(c.counties[1].links, [link(0, 120, false), link(2, 80, true)]);
        assert_eq!(c.counties[2].pop, 20);
    }

    #[test]
    fn reports_bad_files_and_references() {
        let mut files = tiny();
        files.insert(
            "nations/cora.json".into(),
            br##"{"id": "cora", "name": "C", "colour": "#000000", "capital": "x"}"##.to_vec(),
        );
        assert!(problems(&files)[0].starts_with("nations/cora.json: unknown field `colour`"), "{:?}", problems(&files));

        let mut files = tiny();
        let brem = String::from_utf8(files["nations/brem.json"].clone())
            .unwrap()
            .replace("\"playable\": true", "\"overlord\": \"alba\"");
        files.insert("nations/brem.json".into(), brem.into_bytes());
        assert!(problems(&files).contains(&"nation \"alba\": its overlords go round in a circle".to_owned()));

        let mut files = tiny();
        let alba = String::from_utf8(files["provinces/x/alba.json"].clone()).unwrap();
        files.insert(
            "provinces/x/alba.json".into(),
            alba.replace(r#""holder": "alba""#, r#""holder": "zeta""#).into_bytes(),
        );
        assert_eq!(
            problems(&files),
            [
                "province \"alba\" is held by unknown nation \"zeta\"",
                "nation \"alba\": capital county \"alba-a\" is held by zeta",
            ]
        );

        let mut files = tiny();
        files.insert(
            "links.json".into(),
            br#"{"note": "", "links": [["brem-a", "alba-a", 1], ["alba-a", "zz", 1]]}"#.to_vec(),
        );
        assert_eq!(
            problems(&files),
            [
                "links.json: [brem-a, alba-a] is out of order or repeated",
                "links.json: unknown county \"zz\"; run npm run map:export",
            ]
        );

        let mut files = tiny();
        let alba = String::from_utf8(files["provinces/x/alba.json"].clone()).unwrap();
        files.insert(
            "provinces/x/alba.json".into(),
            alba.replace(r#""walls": 1, "wallsSource": "test""#, r#""walls": 4, "wallsSource": "   ""#).into_bytes(),
        );
        assert_eq!(
            problems(&files),
            ["county \"alba-a\" has walls 4; walls are 0 to 3", "county \"alba-a\" has no wallsSource",]
        );
    }

    #[test]
    fn checks_only_the_given_provinces_with_the_nations_they_hold() {
        let only = only_provinces(&tiny(), &["provinces/x/alba.json".into()]).unwrap();
        // Brem's capital isn't among them, so Brem is left out, and Alba answers to no one.
        let c = compile(&only).unwrap();
        assert_eq!(c.nations.len(), 1);
        assert_eq!(c.nations[0].overlord, None);
        // Only links between the counties kept.
        assert!(c.counties[0].links.is_empty());
        assert!(only_provinces(&tiny(), &["provinces/x/nope.json".into()]).is_err());
    }
}
