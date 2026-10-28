//! Content files into the sim's content: read, checked (each file's schema, then every reference between them) and
//! numbered, each kind sorted by id.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use portolan_sim::content as sim;
use portolan_sim::ids::{CountyId, LandmarkId, NationId, ProvinceId, ResourceId, TownId};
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
    nations: Vec<au::Nation>,
    provinces: Vec<au::Province>,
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
    let nations = under(files, "nations", &mut problems);
    let provinces = under(files, "provinces", &mut problems);
    match (rules, resources, buildings) {
        (Some(rules), Some(resources), Some(buildings)) if problems.is_empty() => {
            Ok(Parsed { rules, resources, buildings, nations, provinces })
        }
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
    ids("town", counties_of().flat_map(|(_, county)| county.towns.iter().map(|t| t.id.as_str())).collect());
    ids("landmark", counties_of().flat_map(|(_, county)| county.landmarks.iter().map(|l| l.id.as_str())).collect());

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
            if b.scope != Scope::Town {
                problems.push(format!("building \"{id}\" produces {}, so it belongs to a town", p.resource));
            }
        }
        if b.tax_pct > 0 && b.scope == Scope::Town {
            problems.push(format!("building \"{id}\" raises tax, which only a county's or province's building does"));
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
            if b.scope != Scope::Town {
                problems.push(format!("building \"{id}\" boosts its town's output, so it belongs to a town"));
            }
        }
        if b.produces.is_none() && b.icon.is_none() {
            problems.push(format!("building \"{id}\" needs an icon"));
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
        match p.counties.iter().find(|county| county.towns.iter().any(|t| t.id == p.capital)) {
            None => problems.push(format!("province \"{}\": capital \"{}\" is not one of its towns", p.id, p.capital)),
            Some(home) if home.capital != p.capital => problems.push(format!(
                "province \"{}\": its capital \"{}\" must also be the capital of its county \"{}\"",
                p.id, p.capital, home.id
            )),
            Some(_) => {}
        }
        if let Some(holder) = &p.holder
            && !nations.contains(holder)
        {
            problems.push(format!("province \"{}\" is held by unknown nation \"{holder}\"", p.id));
        }
        for county in &p.counties {
            if !county.towns.iter().any(|t| t.id == county.capital) {
                problems
                    .push(format!("county \"{}\": capital \"{}\" is not one of its towns", county.id, county.capital));
            }
            if !(1..=10).contains(&county.towns.len()) {
                problems.push(format!(
                    "county \"{}\" has {} towns; a county has 1 to 10",
                    county.id,
                    county.towns.len()
                ));
            }
            for t in &county.towns {
                if !(1..=12).contains(&t.slots) {
                    problems.push(format!("town \"{}\" has {} slots; a town has 1 to 12", t.id, t.slots));
                }
                for r in &t.resources {
                    if !resources.contains(&r.id) {
                        problems.push(format!("town \"{}\" has unknown resource \"{}\"", t.id, r.id));
                    }
                    if !(1..=5).contains(&r.richness) {
                        problems.push(format!(
                            "town \"{}\": its {} is of richness {}; richness is 1 to 5",
                            t.id, r.id, r.richness
                        ));
                    }
                }
            }
            let places = county
                .towns
                .iter()
                .map(|t| (&t.id, t.lon_lat))
                .chain(county.landmarks.iter().map(|l| (&l.id, l.lon_lat)));
            for (id, [lon, lat]) in places {
                if !(-180.0..=180.0).contains(&lon) || !(-90.0..=90.0).contains(&lat) {
                    problems.push(format!("\"{id}\" is at [{lon}, {lat}], off the globe"));
                }
            }
        }
    }
    for r in c.rules.starting_stock.keys().filter(|r| !resources.contains(*r)) {
        problems.push(format!("rules: starting stock of unknown resource \"{r}\""));
    }
    if c.rules.cancel_refund_pct > 100 || c.rules.starting_treasury < 0 || c.rules.tax_per_1000_pop < 0 {
        problems.push("rules: a refund is at most 100%, and money no less than nothing".into());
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
        if let Some(flag) = &n.flag {
            flag_problems(id, flag, problems);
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
}

fn flag_problems(nation: &str, flag: &au::Flag, problems: &mut Vec<String>) {
    let mut colors = vec![&flag.field];
    const PARTED: [&str; 4] = ["pale", "fess", "bend", "quarterly"];
    const ORDINARY: [&str; 8] = ["cross", "saltire", "pale", "fess", "bend", "chevron", "chief", "bordure"];
    if let Some(p) = &flag.parted {
        if !PARTED.contains(&p.kind.as_str()) {
            problems.push(format!("nation \"{nation}\": a flag is parted {}", PARTED.join(", ")));
        }
        colors.push(&p.color);
    }
    if let Some(o) = &flag.ordinary {
        if !ORDINARY.contains(&o.kind.as_str()) {
            problems.push(format!("nation \"{nation}\": a flag's ordinary is one of {}", ORDINARY.join(", ")));
        }
        colors.push(&o.color);
    }
    if let Some(charge) = &flag.charge {
        if !is_id(&charge.icon) {
            problems.push(format!("nation \"{nation}\": its flag's charge isn't a game-icons.net name"));
        }
        colors.push(&charge.color);
    }
    if let Some(image) = &flag.image {
        let ok = image
            .strip_prefix("flags/")
            .and_then(|f| f.rsplit_once('.'))
            .is_some_and(|(name, ext)| is_id(name) && (ext == "png" || ext == "svg"));
        if !ok {
            problems.push(format!("nation \"{nation}\": a flag's image is flags/<name>.png or .svg"));
        }
    }
    for color in colors.into_iter().filter(|c| rgb(c).is_none()) {
        problems.push(format!("nation \"{nation}\": flag color \"{color}\" isn't lowercase #rrggbb"));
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
    let (buildings, _) = index(c.buildings.iter().collect(), |b| &b.id);
    let (nations, nation_ix) = index(c.nations.iter().collect(), |n| &n.id);
    let (provinces, province_ix) = index(c.provinces.iter().collect(), |p| &p.id);
    let (counties, county_ix) = index(
        provinces.iter().flat_map(|p| p.counties.iter().map(move |county| (*p, county))).collect(),
        |(_, county)| &county.id,
    );
    let (towns, town_ix) = index(
        counties.iter().flat_map(|(_, county)| county.towns.iter().map(move |t| (*county, t))).collect(),
        |(_, t)| &t.id,
    );
    let (landmarks, landmark_ix) = index(
        counties.iter().flat_map(|(_, county)| county.landmarks.iter().map(move |l| (*county, l))).collect(),
        |(_, l)| &l.id,
    );

    let resource = |id: &str| ResourceId::new(resource_ix[id]);
    let nation = |id: &str| NationId::new(nation_ix[id]);
    let county = |id: &str| CountyId::new(county_ix[id]);
    let town = |id: &str| TownId::new(town_ix[id]);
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
    let band = |b: &au::Band| (b.kind.clone(), color(&b.color));

    sim::Content {
        rules: sim::Rules {
            starting_treasury: c.rules.starting_treasury,
            starting_stock: c.rules.starting_stock.iter().map(|(r, n)| (resource(r), *n)).collect(),
            tax_per_1000_pop: c.rules.tax_per_1000_pop,
            food_per_slot: c.rules.food_per_slot,
            cancel_refund_pct: c.rules.cancel_refund_pct,
            starting_buildings: c.rules.starting_buildings,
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
        buildings: buildings
            .iter()
            .map(|b| sim::Building {
                id: b.id.clone(),
                name: b.name.clone(),
                icon: b.icon.clone(),
                scope: match b.scope {
                    Scope::Town => sim::BuildingScope::Town,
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
                start: b.start.as_ref().map(|s| sim::StartRule {
                    rank: s.rank,
                    pop: s.pop,
                    capital: s.capital.map(|c| match c {
                        au::Capital::Province => sim::Capital::Province,
                        au::Capital::County => sim::Capital::County,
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
                flag: n.flag.as_ref().map(|f| sim::Flag {
                    field: color(&f.field),
                    image: f.image.clone(),
                    parted: f.parted.as_ref().map(band),
                    ordinary: f.ordinary.as_ref().map(band),
                    charge: f.charge.as_ref().map(|x| (x.icon.clone(), color(&x.color))),
                }),
                capital: county(&n.capital),
                overlord: n.overlord.as_deref().map(nation),
                playable: n.playable,
            })
            .collect(),
        provinces: provinces
            .iter()
            .map(|p| sim::Province {
                id: p.id.clone(),
                name: p.name.clone(),
                holder: p.holder.as_deref().map(nation),
                capital: county(&towns[town_ix[&p.capital]].0.id),
                counties: p.counties.iter().map(|x| county(&x.id)).collect(),
            })
            .collect(),
        counties: counties
            .iter()
            .map(|(p, x)| {
                // The capital first, then the rest in content order.
                let capital = town(&x.capital);
                let rest = x.towns.iter().map(|t| town(&t.id)).filter(|&t| t != capital);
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
                    capital,
                    towns: std::iter::once(capital).chain(rest).collect(),
                    landmarks: x.landmarks.iter().map(|l| LandmarkId::new(landmark_ix[&l.id])).collect(),
                    people: x.people.clone(),
                }
            })
            .collect(),
        towns: towns
            .iter()
            .map(|(x, t)| sim::Town {
                id: t.id.clone(),
                name: t.name.clone(),
                county: county(&x.id),
                lon_lat: [micro(t.lon_lat[0]), micro(t.lon_lat[1])],
                pop: t.pop,
                slots: t.slots,
                port: t.port,
                resources: t.resources.iter().map(|r| (resource(&r.id), r.richness)).collect(),
                note: t.note.clone(),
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
                file(r#"{"startingTreasury": 100, "taxPer1000Pop": 7, "foodPerSlot": 1, "cancelRefundPct": 50}"#),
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
                "nations/brem.json".into(),
                file(r##"{"id": "brem", "name": "Brem", "color": "#336699", "capital": "brem-b", "playable": true}"##),
            ),
            (
                "nations/alba.json".into(),
                file(
                    r##"{"id": "alba", "name": "Alba", "color": "#993333", "capital": "alba-a", "overlord": "brem"}"##,
                ),
            ),
            (
                "provinces/x/brem.json".into(),
                file(
                    r#"{"id": "brem", "name": "Brem", "holder": "brem", "capital": "two", "counties": [
                        {"id": "brem-b", "name": "B", "terrain": "hills", "capital": "two", "towns": [
                            {"id": "one", "name": "One", "lonLat": [1.5, 2.25], "pop": 10, "slots": 2},
                            {"id": "two", "name": "Two", "lonLat": [1, 2], "pop": 10, "slots": 2, "resources": [{"id": "grain", "richness": 3}]}]},
                        {"id": "brem-a", "name": "A", "terrain": "plains", "capital": "three", "towns": [
                            {"id": "three", "name": "Three", "lonLat": [1, 2], "pop": 10, "slots": 2}]}]}"#,
                ),
            ),
            (
                "provinces/x/alba.json".into(),
                file(
                    r#"{"id": "alba", "name": "Alba", "holder": "alba", "capital": "four", "counties": [
                        {"id": "alba-a", "name": "A", "terrain": "plains", "capital": "four", "towns": [
                            {"id": "four", "name": "Four", "lonLat": [-1, -2], "pop": 10, "slots": 2}]}]}"#,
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
        // The capital first.
        assert_eq!(brem_b.towns.iter().map(|t| c.towns[t.index()].id.as_str()).collect::<Vec<_>>(), ["two", "one"]);
        assert_eq!(c.provinces[1].capital, CountyId(2));
        assert_eq!(c.provinces[1].counties, [CountyId(2), CountyId(1)]);
        assert_eq!(c.towns[c.counties[2].towns[1].index()].lon_lat, [1_500_000, 2_250_000]);
        assert_eq!(c.towns[c.counties[2].capital.index()].resources, [(ResourceId(0), 3)]);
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
    }

    #[test]
    fn checks_only_the_given_provinces_with_the_nations_they_hold() {
        let only = only_provinces(&tiny(), &["provinces/x/alba.json".into()]).unwrap();
        // Brem's capital isn't among them, so Brem is left out, and Alba answers to no one.
        let c = compile(&only).unwrap();
        assert_eq!(c.nations.len(), 1);
        assert_eq!(c.nations[0].overlord, None);
        assert!(only_provinces(&tiny(), &["provinces/x/nope.json".into()]).is_err());
    }
}
