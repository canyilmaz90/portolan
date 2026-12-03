//! A tiny world for the sim's tests: three nations (Cora a subject of Alba), five provinces and eight counties of
//! 100,000 people each, and land no one holds. The counties lie in a ring, 100 km apart, with Brem's across a strait from
//! Alba's, and an island no land reaches:
//!
//!   alba-1 - alba-2 - alba-3 ~ brem-1 - brem-2 - wild-1 - cora-1 - alba-1        isle-1
//!
//! | province   | holder | counties       |
//! |------------|--------|----------------|
//! | alba-north | alba   | alba-1, alba-2 |
//! | alba-south | alba   | alba-3         |
//! | brem       | brem   | brem-1, brem-2 |
//! | cora       | cora   | cora-1         |
//! | wilds      | none   | wild-1, isle-1 |

use crate::content::*;
use crate::ids::*;

const PROVINCES: [(&str, Option<&str>, &[&str]); 5] = [
    ("alba-north", Some("alba"), &["alba-1", "alba-2"]),
    ("alba-south", Some("alba"), &["alba-3"]),
    ("brem", Some("brem"), &["brem-1", "brem-2"]),
    ("cora", Some("cora"), &["cora-1"]),
    ("wilds", None, &["wild-1", "isle-1"]),
];
const LINKS: [(&str, &str, bool); 7] = [
    ("alba-1", "alba-2", false),
    ("alba-2", "alba-3", false),
    ("alba-3", "brem-1", true),
    ("brem-1", "brem-2", false),
    ("brem-2", "wild-1", false),
    ("wild-1", "cora-1", false),
    ("cora-1", "alba-1", false),
];
const NATIONS: [(&str, &str, Option<&str>); 3] =
    [("alba", "alba-1", None), ("brem", "brem-1", None), ("cora", "cora-1", Some("alba"))];

/// "wild-1" becomes "Wild One", "alba-north" "Alba North".
fn name_of(id: &str) -> String {
    let words: Vec<String> = id
        .split('-')
        .map(|word| match word {
            "1" => "One".to_owned(),
            "2" => "Two".to_owned(),
            "3" => "Three".to_owned(),
            _ => word[..1].to_uppercase() + &word[1..],
        })
        .collect();
    words.join(" ")
}

pub fn tiny() -> World {
    let county_ids: Vec<&str> = {
        let mut ids: Vec<&str> = PROVINCES.iter().flat_map(|p| p.2.iter().copied()).collect();
        ids.sort();
        ids
    };
    let nation = |id: &str| NationId::new(NATIONS.iter().position(|n| n.0 == id).unwrap());
    let county = |id: &str| CountyId::new(county_ids.iter().position(|&c| c == id).unwrap());
    let province_of = |c: &str| ProvinceId::new(PROVINCES.iter().position(|p| p.2.contains(&c)).unwrap());
    let content = Content {
        rules: Rules {
            starting_treasury_months: 12,
            starting_stock: vec![(ResourceId(0), 100)],
            tax_per_1000_pop: 7,
            food_per_slot: 1,
            cancel_refund_pct: 50,
            starting_buildings: false,
            tribute_pct: 20,
            manpower_bp: 1_000,
            manpower_refill_months: 60,
            regiment_men: 1_000,
            starting_army_pct: 60,
            march_km_per_day: 25,
            strait_days: 3,
            siege_days: 30,
            truce_years: 5,
            growth_bp: 3,
            building_growth_bp: 1,
            siege_loss_bp: 100,
            occupation_loss_bp: 30,
            hunger_loss_bp: 20,
            pop_per_slot: 20_000,
            max_new_slots: 4,
            garrison_per_wall: 500,
            garrison_pop_bp: 50,
            wall_siege_pct: 75,
            stock_months: 12,
        },
        resources: vec![Resource {
            id: "grain".into(),
            name: "Grain".into(),
            kind: ResourceKind::Need,
            food: true,
            era: Era::Renaissance,
            value: 20,
            icon: "wheat".into(),
        }],
        buildings: vec![
            Building {
                id: "farm".into(),
                name: "Farm".into(),
                icon: None,
                scope: BuildingScope::County,
                port: false,
                era: Era::Renaissance,
                cost: 12_000,
                materials: vec![],
                build_days: 60,
                upkeep: 100,
                income: 0,
                produces: Some((ResourceId(0), 10)),
                boosts: None,
                tax_pct: 0,
                manpower_pct: 0,
                fort: 0,
                needs: None,
                start: None,
            },
            Building {
                id: "walls".into(),
                name: "Walls".into(),
                icon: Some("stone-wall".into()),
                scope: BuildingScope::County,
                port: false,
                era: Era::Renaissance,
                cost: 20_000,
                materials: vec![],
                build_days: 180,
                upkeep: 200,
                income: 0,
                produces: None,
                boosts: None,
                tax_pct: 0,
                manpower_pct: 0,
                fort: 1,
                needs: None,
                start: None,
            },
        ],
        units: vec![
            Unit {
                id: "horse".into(),
                name: "Horse".into(),
                arm: Arm::Horse,
                icon: "horse-head".into(),
                cost: 6_000,
                upkeep: 1_000,
                train_days: 90,
                fire: 0,
                shock: 5,
                defence: 3,
                siege: 0,
                speed_pct: 130,
                anti_horse: false,
                building: None,
                materials: vec![],
                local_names: vec![],
            },
            Unit {
                id: "levy".into(),
                name: "Levy".into(),
                arm: Arm::Foot,
                icon: "spears".into(),
                cost: 2_500,
                upkeep: 500,
                train_days: 30,
                fire: 0,
                shock: 2,
                defence: 2,
                siege: 0,
                speed_pct: 100,
                anti_horse: false,
                building: None,
                materials: vec![],
                local_names: vec![],
            },
        ],
        nations: NATIONS
            .iter()
            .map(|&(id, capital, overlord)| Nation {
                id: id.into(),
                name: name_of(id),
                color: [100, 50, 50],
                capital: county(capital),
                overlord: overlord.map(nation),
                playable: overlord.is_none(),
                government: GovernmentForm::Monarchy,
                title: "Kingdom".into(),
                house: None,
                religion: 0,
                culture: 0,
                template: vec![0, 100],
                forces: None,
            })
            .collect(),
        provinces: PROVINCES
            .iter()
            .map(|&(id, holder, counties)| Province {
                id: id.into(),
                name: name_of(id),
                holder: holder.map(nation),
                capital: county(counties[0]),
                counties: counties.iter().map(|c| county(c)).collect(),
            })
            .collect(),
        counties: county_ids
            .iter()
            .enumerate()
            .map(|(i, &id)| County {
                id: id.into(),
                name: name_of(id),
                province: province_of(id),
                terrain: Terrain::Plains,
                seat: [i as i32 * 1_000_000, 45_000_000],
                port: None,
                pop: 100_000,
                slots: 3,
                walls: 0,
                resources: vec![(ResourceId(0), 2)],
                landmarks: vec![],
                people: None,
                links: {
                    let mut links: Vec<Link> = LINKS
                        .iter()
                        .filter_map(|&(a, b, strait)| match (a == id, b == id) {
                            (true, _) => Some((b, strait)),
                            (_, true) => Some((a, strait)),
                            _ => None,
                        })
                        .map(|(to, strait)| Link { to: county(to), km: 100, strait })
                        .collect();
                    links.sort_by_key(|l| l.to);
                    links
                },
            })
            .collect(),
        landmarks: vec![],
        religions: vec![Religion {
            id: "faith".into(),
            name: "Faith".into(),
            group: "Faiths".into(),
            icon: "church".into(),
            color: [200, 160, 40],
        }],
        cultures: vec![Culture { id: "folk".into(), name: "Folk".into(), group: "Folks".into() }],
        buildable: Vec::new(),
        knowledge: Knowledge {
            link_depth: 1,
            spheres: vec![Sphere {
                id: "local".into(),
                name: "Local".into(),
                note: "The tiny world's one sphere.".into(),
                source: "devised".into(),
            }],
            nation_sphere: vec![0; NATIONS.len()],
            sphere_counties: vec![Vec::new()],
        },
    };
    Content::load(&content.to_bytes()).expect("the tiny world loads")
}

/// Ids in the tiny world by their names.
pub mod tiny_id {
    use super::*;

    pub fn nation(world: &World, id: &str) -> NationId {
        world.content.nation(id).unwrap()
    }

    pub fn province(world: &World, id: &str) -> ProvinceId {
        world.content.province(id).unwrap()
    }

    pub fn county(world: &World, id: &str) -> CountyId {
        world.content.county(id).unwrap()
    }
}
