// Where the trees stand and what they are (P-18), shared by the trees (forest_impostor.gdshader) and their shadows
// (forest_shadow.gdshader), so every tree and its shadow agree. Two kinds of trees:
//
// - The woods and the trees of the open land, everywhere on the map: a lattice of cells SPACING map pixels apart
//   around the camera (forest.gd: blocks of BLOCK x BLOCK cells, each its origin cell in `block_cell`), each cell
//   at most one tree, set by the cell's own hash (so a tree never moves as the lattice follows the camera). What
//   each cell holds is worked out once, as the lattice moves, into `forest_trees` (forest_bake.gdshader calls
//   lattice_cell for every cell); the trees' vertices only read it (lattice_tree). A cell's
//   tree stands where the land cover (`cover`: the land's share under trees, the conifers' share, crops, bare) says
//   the woods are, closer and bigger the deeper in, thinning to stragglers and scrub at the edges; now and then in
//   the open land, in clumps and loose lines like the hedgerows' (more in pasture, fewer in the plough, none in the
//   desert or above the treeline). A second layer, half a cell off, fills in on steep slopes, so the woods keep
//   their density over the ground's real surface, not over the map's grid. Never on what the towns, their fields
//   and roads, the rivers and the houses cover (`forest_mask`, drawn from above by forest.gd), nor on the water.
// - The trees the towns place (`placed`: crates/mapmesh's city, through settlements.gd): in their fields and along
//   their borders, round their villas and farms, by their waters; each its place, size, species and tone given.
//
// Species by place (lat, lon, height, the conifers' share): oak and chestnut in the hills, beech higher up, spruce
// and fir in the mountains, holm oak and pine by the Mediterranean, birch and pine in the north; in the open, field
// oaks and walnuts, poplars and pollard willows in the wet lowlands, olives and cypresses in Tuscany and the south.

#include "res://map/land_color.gdshaderinc"
#include "res://map/coast.gdshaderinc"
#include "res://map/biome.gdshaderinc"

// What no tree of the lattice stands on, drawn from above about the camera (forest.gd's mask: red), over
// forest_mask_rect (x, z of its corner, its side in map pixels, 1 / side).
global uniform sampler2D forest_mask : filter_linear, repeat_disable;
global uniform vec4 forest_mask_rect;
// About the camera (x, z) the trees stand out to r0 and are gone by r1 (map pixels); and how much of them shows as
// the camera rises (1 low, 0 high: the canopy's texture alone draws the woods from afar).
global uniform vec4 forest_near;
global uniform float forest_fade;
// The same for the built region's own lattice (`fine`).
global uniform vec4 forest_fine_near;
global uniform float forest_fine_fade;
// The built region (Italy: crates/mapmesh's built.rs, settlements.gd's ITALY), where everything on the land stands at
// one scale, K times its size in life (P-62): how much it holds (0 to 1, soft at its edge) over built_rect (x, z of
// its corner, its size in map pixels).
global uniform sampler2D built_region : filter_linear, repeat_disable;
global uniform vec4 built_rect;
// The ground's height (world units) under the camera's focus: how far a tree is from the camera, before its own
// ground is read.
global uniform float forest_ground;

uniform float lat_top = 84.0;
// Map pixels between the lattice's cells.
uniform float spacing = 0.040;
// Scale of the lattice's trees relative to P-18's original sizes (P-59: believable beside P-58's smaller houses).
const float LATTICE_SCALE = 0.45;
// Reference size (world units) of a lattice tree for screen-pixel fade & LOD (shared with forest.gd & terrain.gdshader).
const float LATTICE_REF = 0.055;
// The built region's lattice (P-62, forest.gd's FINE): its trees each as large as the species stands in life, K times
// over (crates/mapmesh's city::K and crown_metres), on cells as much finer as its trees are smaller (FINE_SCALE), so
// that the woods close as they did and the open land's trees cover as much of it; only within the built region, as
// the rest of the lattice only outside it.
uniform bool fine = false;
const float K = 5.0;
const float FINE_SCALE = 0.33;
// How large a tree of the built region's lattice is reckoned for its level of detail (forest.gd's FINE_LOD): larger
// than it is, so its woods keep their closing trees as far as a few pixels a tree.
const float FINE_LOD = 0.6;
// The trees the towns place (each instance its own), rather than the lattice's.
uniform bool placed = false;
// What each cell of the lattice holds (forest_bake.gdshader, lattice_cell's), from its first cell (forest_lattice.xy)
// on, its side forest_lattice.z cells; the second layer's below the first's.
// (Not in the bake itself, which draws it: FOREST_BAKE.)
#ifndef FOREST_BAKE
global uniform sampler2D forest_trees : filter_nearest, repeat_disable;
global uniform sampler2D forest_fine_trees : filter_nearest, repeat_disable;
#endif
global uniform vec4 forest_lattice;
global uniform vec4 forest_fine_lattice;

const int BLOCK = 32;
const int HALF_BLOCK = BLOCK / 2;
const int QUARTER_BLOCK = HALF_BLOCK * HALF_BLOCK;

// The species (the atlas's order: scripts/forest/build_impostors.mjs).
const float OAK = 0.0;
const float BEECH = 1.0;
const float HOLM_OAK = 2.0;
const float SPRUCE = 3.0;
const float CYPRESS = 4.0;
const float POPLAR = 5.0;
const float OLIVE = 6.0;
const float POLLARD = 7.0;
const float PINE = 8.0;
const float BIRCH = 9.0;
const float WALNUT = 10.0;
const float SHRUB = 11.0;
const float LARCH = 12.0;
const float TROPICAL = 13.0;
const float EMERGENT = 14.0;
const float ACACIA = 15.0;
const float BAOBAB = 16.0;
const float PALM = 17.0;
const float BAMBOO = 18.0;
const float ALEPPO = 19.0;
// forest_trees' code: the species, and this added when deep in a closed wood.
const float INTERIOR = 32.0;

struct Tree {
	vec2 xz;
	// World units across its picture (0: none).
	float size;
	float species;
	float yaw;
	float tint;
	// Deep in a closed wood: its trunk hidden by the crowns about it.
	float interior;
	// How the sun falls on the ground under it (0 to 1), and the ground's height in metres.
	float sun;
	float metres;
};

bool deciduous(float species) {
	return species == OAK || species == BEECH || species == POPLAR || species == POLLARD || species == BIRCH
		|| species == WALNUT || species == SHRUB || species == LARCH;
}

float place_latitude(float z) {
	float y_top = 1.25 * log(tan(PI / 4.0 + 0.4 * radians(lat_top)));
	float y = y_top - z / (map_size.x / TAU);
	return degrees(2.5 * atan(exp(0.8 * y)) - 0.625 * PI);
}

// Four numbers from 0 to 1 for a cell and a salt.
vec4 cell_hash(ivec2 c, uint salt) {
	uvec2 q = uvec2(c) * uvec2(1597334673u, 3812015801u) + uvec2(salt * 2654435769u, salt * 40503u);
	uint n = (q.x ^ (q.y >> 3u) ^ q.y) * 1597334673u;
	uvec4 v = uvec4(n, n * 747796405u + 2891336453u, n * 277803737u + 1013904223u, n * 1664525u + 22695477u);
	v = (v ^ (v >> 16u)) * 2246822519u;
	v ^= v >> 13u;
	return vec4(v >> 8u) / 16777216.0;
}

// About the camera, where this lattice's trees stand (forest_near's, or forest_fine_near's).
vec4 lattice_near() {
	return fine ? forest_fine_near : forest_near;
}

// How much of the trees show at a point: about the camera, as it is low.
float trees_shown(vec2 xz) {
	vec4 near = lattice_near();
	return (fine ? forest_fine_fade : forest_fade) * (1.0 - smoothstep(near.z, near.w, length(xz - near.xy)));
}

// How much the built region holds at a point (0 to 1).
float built_share(vec2 xz) {
	vec2 uv = (xz - built_rect.xy) / built_rect.zw;
	if (any(lessThan(uv, vec2(0.0))) || any(greaterThan(uv, vec2(1.0)))) {
		return 0.0;
	}
	return textureLod(built_region, uv, 0.0).r;
}

// A tree's picture across in life (metres; crates/mapmesh's crown_metres): the crown across, or a narrow tree's height.
float crown_metres(float species) {
	if (species == OAK || species == BEECH) return 13.0;
	if (species == WALNUT || species == PINE || species == LARCH) return 12.0;
	if (species == HOLM_OAK || species == BIRCH || species == SPRUCE || species == ALEPPO) return 10.0;
	if (species == OLIVE) return 6.5;
	if (species == POLLARD) return 7.5;
	if (species == CYPRESS) return 15.0;
	if (species == POPLAR) return 17.0;
	if (species == SHRUB) return 3.5;
	return 12.0;
}

// How many screen pixels a tree `ref_size` world units across would span at a point, seen from `eye` (`pixels`: the
// projection's pixels for a unit at a unit's distance). Smaller than a few, the canopy's texture draws the woods alone.
float tree_pixels(vec2 xz, vec3 eye, float pixels, float ref_size) {
	return ref_size * pixels / max(length(vec3(xz.x - eye.x, forest_ground - eye.y, xz.y - eye.z)), 0.01);
}

// Whether what the towns, rivers and houses cover lies under a point (1), from the mask (a tree's crown may lean
// over a lane's verge or a field's edge, as they do; its foot stands clear).
float masked(vec2 xz) {
	vec2 uv = (xz - forest_mask_rect.xy) * forest_mask_rect.w;
	if (uv.x < 0.0 || uv.y < 0.0 || uv.x > 1.0 || uv.y > 1.0) {
		return 1.0;
	}
	return textureLod(forest_mask, uv, 0.0).r;
}

// The relief's height (world units, as raised; the towns' level ground aside: it is never wooded) at a point.
float relief_height(vec2 xz) {
	return max(textureLod(relief_map, map_uv(xz), 0.0).r, 0.0) * height_scale;
}

#ifndef FOREST_BAKE
// Exact height on the terrain's LEAF (0.5 map-pixel) triangle mesh (terrain.gd: diagonal from (1,0) to (0,1)),
// so smaller trees stand on the drawn triangle surface and never sink beneath concave chords on steep slopes or
// town_flats edges.
float terrain_mesh_height(vec2 xz) {
	vec2 p = xz * 2.0;
	vec2 cell = floor(p);
	vec2 f = p - cell;
	vec2 base = cell * 0.5;
	float h10 = ground_height(base + vec2(0.5, 0.0), 0.0);
	float h01 = ground_height(base + vec2(0.0, 0.5), 0.0);
	if (f.x + f.y <= 1.0) {
		float h00 = ground_height(base, 0.0);
		return h00 * (1.0 - f.x - f.y) + h10 * f.x + h01 * f.y;
	}
	float h11 = ground_height(base + vec2(0.5, 0.5), 0.0);
	return h10 * (1.0 - f.y) + h01 * (1.0 - f.x) + h11 * (f.x + f.y - 1.0);
}
#endif

// The trees' line: the highest a tree grows (metres) at a latitude (the Alps' about 2,100 m at 46 N, Scandinavia's
// about 900 m at 61 N, higher toward the tropics).
float treeline(float lat) {
	return lat < 46.0 ? 2100.0 + (46.0 - lat) * 55.0 : 2100.0 - (lat - 46.0) * 80.0;
}

// A stand's species in a biome, `u` its own number (0 to 1), at a site: its latitude and longitude, its height, the
// conifers' share there (from the cover and the site), whether it lies on a slope facing south (1) or north (-1), and
// near the sea.
float stand_species(int biome, float lat, float lon, float metres, float conif, float facing, bool coastal, float u) {
	float alat = abs(lat);
	if (biome == RAINFOREST) {
		bool asia = lon > 70.0 && lon < 150.0;
		if (coastal && u < 0.25) {
			return PALM;
		}
		return (asia && u > 0.9) ? BAMBOO : TROPICAL;
	}
	if (biome == SAVANNA) {
		bool baobab_land = (lon > -18.0 && lon < 52.0 && lat < 18.0) || (lon > 72.0 && lon < 82.0) || (lon > 120.0 && lon < 130.0 && lat < -14.0);
		if (coastal && u < 0.2) {
			return PALM;
		}
		return u < 0.55 ? ACACIA : (u < 0.8 ? TROPICAL : (baobab_land ? BAOBAB : ACACIA));
	}
	if (biome == BOREAL) {
		bool siberia = lon > 60.0 && lon < 150.0;
		if (u < conif + 0.25) {
			float v = fract(u * 7.13);
			return siberia ? (v < 0.55 ? LARCH : (v < 0.8 ? PINE : SPRUCE)) : (v < 0.5 ? SPRUCE : (v < 0.9 ? PINE : LARCH));
		}
		return BIRCH;
	}
	if (biome == EAST_ASIA) {
		if (lat > 35.0 && metres > 700.0) {
			return u < conif + 0.3 ? SPRUCE : BEECH;
		}
		return u < 0.22 ? BAMBOO : (u < 0.45 + 0.3 * conif ? ALEPPO : (u < 0.8 ? TROPICAL : OAK));
	}
	if (biome == MEDITERRANEAN) {
		// Pines on the dry south slopes and by the sea (maritime and stone pines), Aleppo and black pines inland and
		// up the hills; holm oak on the dry slopes; deciduous oak and chestnut on the cooler north slopes and in the
		// valleys; beech and black pine high up.
		float pines = clamp(conif * 0.9 + 0.1 * facing + (coastal ? 0.2 : 0.0), 0.03, 0.8);
		if (u < pines) {
			return coastal ? PINE : (metres > 800.0 ? ALEPPO : (fract(u * 5.7) < 0.6 ? ALEPPO : PINE));
		}
		if (metres > 900.0) {
			return BEECH;
		}
		float holm = clamp(0.45 + 0.35 * facing - smoothstep(500.0, 900.0, metres) * 0.3, 0.1, 0.85);
		return fract(u * 3.31) < holm ? HOLM_OAK : OAK;
	}
	// The temperate woods: conifers on the cooler, higher and north-facing ground, larch at the treeline, pines on
	// the dry and sandy lowland; beech up the hills, oak below, birch to the north and on poor ground.
	float montane = 750.0 + 300.0 * clamp((46.0 - alat) / 6.0, 0.0, 1.0);
	float pc = clamp(conif + 0.15 * (-facing) + clamp((metres - montane) / 900.0, 0.0, 0.5), 0.0, 0.95);
	if (u < pc) {
		float v = fract(u * 7.13);
		if (metres > montane + 700.0) {
			return v < 0.35 ? LARCH : SPRUCE;
		}
		// (Spruce and fir in the mountains and the north; on the lowland south of them the conifers are pines.)
		bool americas = lon < -50.0;
		bool spruce_land = metres > montane - 250.0 || alat > 50.0;
		return (!spruce_land || v < (americas ? 0.6 : 0.4)) && metres < montane ? PINE : SPRUCE;
	}
	float v = fract(u * 3.31);
	if (metres > montane) {
		return v < 0.8 ? BEECH : (alat > 48.0 ? BIRCH : OAK);
	}
	if (alat > 52.0) {
		return v < 0.4 ? BIRCH : (v < 0.85 ? OAK : BEECH);
	}
	return v < 0.6 ? OAK : (v < 0.88 ? BEECH : BIRCH);
}

// The wood's stands at a point: stands of a map pixel or so (some hundred trees), their outlines wandering; the
// stand's own number (x), its neighbour's across the nearest edge (y), how near that edge is (z: 1 on it, 0 a
// pixel or so in) and the stand's own tone (w).
vec4 stands_at(vec2 xz) {
	vec4 warp = textureLod(noise_map, xz * 1.3 / NOISE_PX, 0.0);
	vec2 p = (xz + (warp.rg - 0.5) * 1.1) / 1.15;
	ivec2 c = ivec2(floor(p));
	float d1 = 1e9;
	float d2 = 1e9;
	vec4 h1 = vec4(0.0);
	vec4 h2 = vec4(0.0);
	for (int j = -1; j <= 1; j++) {
		for (int i = -1; i <= 1; i++) {
			ivec2 k = c + ivec2(i, j);
			vec4 h = cell_hash(k, 77u);
			float d = length(vec2(k) + 0.15 + 0.7 * h.xy - p);
			if (d < d1) {
				d2 = d1;
				h2 = h1;
				d1 = d;
				h1 = h;
			} else if (d < d2) {
				d2 = d;
				h2 = h;
			}
		}
	}
	return vec4(h1.z, h2.z, 1.0 - smoothstep(0.0, 0.75, d2 - d1), h1.w);
}

// The species of a tree standing in the open land at a point.
float open_species(int biome, float lat, float lon, float metres, float edge, vec4 r, float wet, bool coastal) {
	if (biome == RAINFOREST || biome == SAVANNA) {
		return (coastal && r.y < 0.5) ? PALM : stand_species(biome, lat, lon, metres, 0.0, 0.0, false, r.y);
	}
	if (biome == EAST_ASIA) {
		return r.y < 0.3 ? BAMBOO : (r.y < 0.6 ? ALEPPO : OAK);
	}
	if (biome == BOREAL) {
		return r.y < 0.6 ? BIRCH : PINE;
	}
	if (r.x < 0.18 + 0.3 * edge) {
		return SHRUB;
	}
	bool med = (lat < 44.3 && metres < 600.0) || (lat < 41.5 && metres < 900.0);
	bool tuscany = lat > 42.3 && lat < 44.4 && lon > 9.6 && lon < 12.8;
	if (med) {
		if (tuscany && r.y < 0.12) {
			return CYPRESS;
		}
		return r.y < 0.42 ? OLIVE : (r.y < 0.62 ? HOLM_OAK : (r.y < 0.9 ? OAK : PINE));
	}
	if (wet > 0.5 && r.y < 0.45) {
		return r.y < 0.22 ? POPLAR : POLLARD;
	}
	if (lat > 52.5) {
		return r.y < 0.35 ? BIRCH : (r.y < 0.8 ? OAK : PINE);
	}
	return r.y < 0.5 ? WALNUT : (r.y < 0.82 ? OAK : (r.y < 0.92 ? POLLARD : BIRCH));
}

// Where cell `cell` of lattice layer `layer` puts its tree, and its own numbers.
vec2 cell_place(ivec2 cell, int layer) {
	vec4 r = cell_hash(cell, uint(layer) + 1u);
	return (vec2(cell) + 0.5 * float(layer) + 0.12 + 0.76 * r.xy) * spacing;
}

// How the sun falls (0 to 1) on ground of slope `grad` (world units a map pixel).
float ground_sun(vec2 grad) {
	vec3 gn = normalize(vec3(-grad.x, 1.0, -grad.y));
	return clamp((dot(gn, normalize(vec3(-0.55, 0.68, -0.48))) + 0.2) / 1.2, 0.0, 1.0);
}

// What cell `cell` of lattice layer `layer` holds, as forest_trees keeps it: its tree's size before the camera has
// its say (0: none), its species + INTERIOR if deep in a closed wood + 0.98 x the sun on its ground, its ground in
// metres, and its tone (its stand's, a little its own).
vec4 lattice_cell(ivec2 cell, int layer) {
	vec4 none = vec4(0.0, 0.0, 0.0, 1.0);
	vec4 r = cell_hash(cell, uint(layer) + 1u);
	vec4 r2 = cell_hash(cell, uint(layer) + 11u);
	vec2 xz = cell_place(cell, layer);
	// Within the built region its own lattice's, without the rest's: across its edge, a cell's own number picks.
	float built = built_share(xz);
	float pick = cell_hash(cell, uint(layer) + 21u).x;
	if (fine ? built <= pick : built > pick) {
		return none;
	}
	// The ground's slope as the relief stands it (world units a map pixel): how much more surface a cell holds.
	float e = 0.35;
	float h0 = relief_height(xz);
	vec2 grad = vec2(relief_height(xz + vec2(e, 0.0)) - h0, relief_height(xz + vec2(0.0, e)) - h0) / e;
	float area = sqrt(1.0 + dot(grad, grad));
	vec4 clump = textureLod(noise_map, xz * 2.2 / NOISE_PX, 0.0);
	vec4 cov = textureLod(cover, map_uv(xz + (clump.rg - 0.5) * 0.18), 0.0);
	// Woods, or land where a tree may stand alone (not bare, not the desert's).
	if (cov.r < 0.04 && (layer == 1 || cov.a < 0.55)) {
		return none;
	}
	// The woods: deeper in, closer and bigger; at the edges a broken line of stragglers.
	// (As the canopy's texture under them has it, terrain.gdshader: where it draws a closed wood, a tree in every cell.)
	float field_push = smoothstep(0.22, 0.62, cov.b) * 0.22;
	float eff = cov.r - field_push + (clump.b - 0.5) * 0.2;
	float wood = clamp((eff - 0.2) / 0.26, 0.0, 1.0);
	// Glades, where the wood opens (a few stragglers in them).
	wood *= 1.0 - 0.9 * wood_glade(xz, textureLod(noise_map, xz * 24.0 / NOISE_PX, 0.0).g);
	// The second layer, staggered half a cell diagonally off the first, closes the canopy inside closed woods (80-95%
	// crown cover at the same tree size) and on steep wooded slopes, while leaving open woodland, wood pasture, edges
	// and glades completely untouched.
	float open_land = 0.0;
	float edge = 0.0;
	if (layer == 1) {
		float closed = smoothstep(0.32, 0.75, wood);
		float p1 = max(closed, clamp((area - 1.0) * 1.8, 0.0, 1.0) * wood);
		if (r.w > p1) {
			return none;
		}
	}
	vec4 group = textureLod(noise_map, xz * 14.0 / NOISE_PX, 0.0);
	if (layer == 0) {
		// The open land: trees stand in clumps of a few with wide gaps between (field trees, a copse at a corner), and
		// in loose wandering lines like hedgerows; more in pasture. Never evenly sown.
		// Scaled by (0.040 / 0.044)^2 = 0.826 so tightening the lattice keeps open-land density identical.
		vec4 field_noise = textureLod(noise_map, xz * 0.9 / NOISE_PX, 0.0);
		float line = 1.0 - smoothstep(0.0, 0.03, abs(field_noise.g - 0.5));
		float pasture = smoothstep(0.55, 0.85, cov.a) * (1.0 - 0.6 * clamp(cov.b * 1.6, 0.0, 1.0));
		float clumps = smoothstep(0.66, 0.8, group.r) * (0.25 + 0.75 * pow(clump.a, 2.0));
		open_land = pasture * (0.001 + 0.5 * clumps + 0.3 * line * smoothstep(0.3, 0.6, clump.r)) * 0.826;
		// Stragglers out from the edge of the woods, themselves in groups.
		edge = smoothstep(0.06, 0.22, eff) * (1.0 - wood);
		open_land += edge * (0.025 + 0.5 * smoothstep(0.55, 0.75, group.g)) * 0.826;
		float p = max(wood, open_land);
		if (r.z > p) {
			return none;
		}
	}
	float metres = ground_metres(xz, 0.0);
	float lat = place_latitude(xz.y);
	if (metres > treeline(abs(lat)) + 150.0 * (clump.b - 0.5)) {
		return none;
	}
	if (coast_linear_lod0(xz, map_size) < 0.12) {
		return none;
	}
	if (masked(xz) > 0.5) {
		return none;
	}
	float lon = xz.x / map_size.x * 360.0 - 180.0;
	vec4 st = stands_at(xz);
	// (The biome's edge by whole stands, a few trees astray.)
	int biome = biome_at(lat, lon, metres, textureLod(ground, map_uv(xz), 4.0).rgb, cov, (st.w - 0.5) * 1.5 + (r2.w - 0.5) * 0.5);
	bool coastal = coast_linear_lod0(xz, map_size) < 1.5;
	// The slope's facing: 1 toward the south (the sun's side, dry), -1 toward the north (cool), by the relief.
	float facing = clamp(grad.y * 3.0, -1.0, 1.0) * (lat < 0.0 ? -1.0 : 1.0);
	float species;
	float size;
	float interior = 0.0;
	float tint = mix(st.w, r2.w, 0.35);
	if (layer == 1 || wood >= open_land) {
		vec4 stand = textureLod(noise_map, xz * 0.55 / NOISE_PX, 0.0);
		float conif = clamp(cov.g * 1.45 + (stand.r - 0.5) * 0.2, 0.0, 0.95);
		// Most trees are their stand's; toward its edge more of the neighbour's mix in; a few of any kind.
		// (Over a wide band, so one stand fades into the next, a bare winter oak wood into the spruce beside it.)
		float own = mix(0.88, 0.45, st.z);
		float u = r2.x < own ? st.x : (r2.x < own + 0.75 * (1.0 - own) ? st.y : r2.y);
		species = stand_species(biome, lat, lon, metres, conif, facing, coastal, u);
		// A temperate wood mostly of conifers (the Black Forest's, the Alps' fir and spruce) is not cut into stands of
		// beech and of fir: its beech and oak stand among the fir in small groups and as single trees, most on the
		// lower slopes and the faces to the sun.
		if (biome == TEMPERATE && conif > 0.4) {
			float montane = 750.0 + 300.0 * clamp((46.0 - abs(lat)) / 6.0, 0.0, 1.0);
			float low = 1.0 - clamp((metres - montane) / 700.0, 0.0, 1.0);
			float groups = smoothstep(0.68, 0.82, group.b + 0.1 * facing + 0.08 * low);
			bool broad = r.x < groups * 0.85 || r.y < (0.03 + 0.03 * facing) * low;
			species = broad ? (metres > montane - 150.0 ? BEECH : OAK) : stand_species(biome, lat, lon, metres, conif, facing, coastal, st.x * max(conif - 0.16, 0.01));
		}
		// The rainforest's emergents rise here and there over its canopy.
		if (biome == RAINFOREST && r2.z < 0.1) {
			species = EMERGENT;
		}
		interior = step(0.75, wood);
		// Deep in, the crowns close over: each a little broader than its cell.
		size = (0.09 + 0.07 * r2.y * r2.y) * mix(0.7, 1.1, wood) * (1.0 + 0.22 * interior) * LATTICE_SCALE;
	} else {
		float wet = smoothstep(150.0, 40.0, metres) * step(abs(lat), 54.0);
		species = open_species(biome, lat, lon, metres, edge, r2, wet, coastal);
		size = (0.065 + 0.05 * r2.y) * LATTICE_SCALE;
	}
	if (fine) {
		// As large as its species stands in life, K times over, a little more or less as the old sizes went (their
		// mean some 0.125 in a wood, 0.09 in the open: LATTICE_SCALE's units).
		float metres_a_px = 40075000.0 / map_size.x * cos(radians(lat));
		size *= crown_metres(species) * K / metres_a_px / (LATTICE_SCALE * (layer == 1 || wood >= open_land ? 0.125 : 0.09));
	} else if (species == SHRUB) {
		size *= 0.7;
	} else if (species == OLIVE) {
		size *= 0.78;
	}
	if (species == PINE || species == ALEPPO) {
		// (Their pictures' crowns are open and small in their frames: drawn a little larger, so a pine wood closes
		// as a pine wood does.)
		// (Deep in, a pine wood's crowns close a little more, as stone and maritime pines' umbrellas do from above.)
		size *= mix(1.0, 1.15, wood);
	}
	// Steeper than two cells' worth of surface: the crowns spread wider over the rest, as a slope's trees lean out
	// over the fall of the ground.
	size *= clamp(sqrt(area / 1.6), 1.0, 1.25);
	return vec4(size, species + INTERIOR * interior + 0.98 * ground_sun(grad), metres, tint);
}

#ifndef FOREST_BAKE
// The lattice's tree in instance `id` of the block from `block_cell` (none: size 0), as forest_trees holds it, seen
// from `eye` (`pixels`: tree_pixels'): gone where a tree would be fewer than `least` pixels across, fading in over as
// many again, and as the camera rises or the tree lies far from its focus.
Tree lattice_tree(int id, vec2 block_cell, vec3 eye, float pixels, float least) {
	Tree t;
	t.size = 0.0;
	t.interior = 0.0;
	t.sun = 0.5;
	t.metres = 0.0;
	int layer = id / (BLOCK * BLOCK);
	int k = id - layer * BLOCK * BLOCK;
	// Four interleaved 2x2 sub-grids (checkerboard first: (0,0), (1,1), then (1,0), (0,1)) so far blocks can halve
	// their visible_instance_count uniformly with no gaps or popping.
	int sub = k / QUARTER_BLOCK;
	int idx = k - sub * QUARTER_BLOCK;
	ivec2 off = ivec2((sub == 1 || sub == 2) ? 1 : 0, (sub == 1 || sub == 3) ? 1 : 0);
	ivec2 cell = ivec2(block_cell) + ivec2((idx % HALF_BLOCK) * 2, (idx / HALF_BLOCK) * 2) + off;
	vec4 lattice = fine ? forest_fine_lattice : forest_lattice;
	int side = int(lattice.z);
	ivec2 at = cell - ivec2(lattice.xy) + ivec2(0, layer * side);
	if (at.x < 0 || at.y < 0 || at.x >= side || at.y >= 2 * side) {
		return t;
	}
	vec4 d = fine ? texelFetch(forest_fine_trees, at, 0) : texelFetch(forest_trees, at, 0);
	if (d.r <= 0.0) {
		return t;
	}
	t.xz = cell_place(cell, layer);
	vec4 r2 = cell_hash(cell, uint(layer) + 11u);
	t.yaw = r2.z * TAU;
	t.tint = d.a;
	float px = tree_pixels(t.xz, eye, pixels, fine ? LATTICE_REF * FINE_LOD : LATTICE_REF);
	float f1 = smoothstep(7.0, 9.5, px);
	float f2 = smoothstep(9.0, 11.8, px);
	float f3 = smoothstep(11.5, 14.5, px);
	float l1_0 = smoothstep(16.5, 20.0, px);
	float l1_1 = smoothstep(19.0, 22.5, px);
	float l1_2 = smoothstep(21.5, 25.0, px);
	float l1_3 = smoothstep(24.0, 28.0, px);
	float lod = 1.0;
	if (layer == 1) {
		lod = (sub == 0) ? l1_0 : ((sub == 1) ? l1_1 : ((sub == 2) ? l1_2 : l1_3));
	} else if (sub == 3) {
		lod = f3;
	} else if (sub == 2) {
		lod = f2;
	} else if (sub == 1) {
		lod = f1;
	}
	float shown = trees_shown(t.xz) * smoothstep(least, 2.0 * least, px) * lod;
	if (shown < 0.02) {
		return t;
	}
	float code = floor(d.g);
	t.interior = step(INTERIOR - 0.5, code);
	t.species = code - INTERIOR * t.interior;
	t.sun = fract(d.g) / 0.98;
	t.metres = d.b;
	// 8-step interleaved sub-grid LOD: as upper sub-grids fade out at mid/far distance, surviving trees swell gently
	// (capped at 1.52 so mid-distance crowns stay fine and proportional) while keeping closed woods seamless.
	float dens0 = 0.25 + 0.25 * (f1 + f2 + f3);
	float dens1 = 0.25 * (l1_0 + l1_1 + l1_2 + l1_3);
	float swell_open = min(inversesqrt(dens0), 1.35);
	float swell_wood = min(inversesqrt(0.5 * (dens0 + dens1)), 1.52);
	float swell = mix(swell_open, swell_wood, t.interior);
	t.size = d.r * shown * swell;
	return t;
}
#endif

// A tree the towns placed: INSTANCE_CUSTOM is (size, species, tone, flags), its place the instance's; seen from `eye`
// as lattice_tree's (gone where it would be fewer than `least` pixels across).
Tree placed_tree(vec2 xz, vec4 custom, vec3 eye, float pixels, float least) {
	Tree t;
	t.xz = xz;
	t.species = custom.y;
	t.tint = custom.z;
	t.yaw = fract(custom.z * 7.31 + xz.x * 3.17 + xz.y * 1.93) * TAU;
	t.interior = 0.0;
	float px = tree_pixels(xz, eye, pixels, custom.x);
	t.size = custom.x * trees_shown(xz) * smoothstep(least, 2.0 * least, px);
	t.sun = 0.5;
	t.metres = 0.0;
	if (t.size > 0.004) {
		float e = 0.35;
		float h0 = relief_height(xz);
		t.sun = ground_sun(vec2(relief_height(xz + vec2(e, 0.0)) - h0, relief_height(xz + vec2(0.0, e)) - h0) / e);
		t.metres = ground_metres(xz, 0.0);
	}
	return t;
}
