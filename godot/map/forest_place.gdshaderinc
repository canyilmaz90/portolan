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

// What no tree of the lattice stands on, drawn from above about the camera (forest.gd's mask: red), over
// forest_mask_rect (x, z of its corner, its side in map pixels, 1 / side).
global uniform sampler2D forest_mask : filter_linear, repeat_disable;
global uniform vec4 forest_mask_rect;
// About the camera (x, z) the trees stand out to r0 and are gone by r1 (map pixels); and how much of them shows as
// the camera rises (1 low, 0 high: the canopy's texture alone draws the woods from afar).
global uniform vec4 forest_near;
global uniform float forest_fade;
// The ground's height (world units) under the camera's focus: how far a tree is from the camera, before its own
// ground is read.
global uniform float forest_ground;

uniform float lat_top = 84.0;
// Map pixels between the lattice's cells.
uniform float spacing = 0.08;
// The trees the towns place (each instance its own), rather than the lattice's.
uniform bool placed = false;
// What each cell of the lattice holds (forest_bake.gdshader, lattice_cell's), from its first cell (forest_lattice.xy)
// on, its side forest_lattice.z cells; the second layer's below the first's.
// (Not in the bake itself, which draws it: FOREST_BAKE.)
#ifndef FOREST_BAKE
global uniform sampler2D forest_trees : filter_nearest, repeat_disable;
#endif
global uniform vec4 forest_lattice;

const int BLOCK = 32;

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
		|| species == WALNUT || species == SHRUB;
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

// How much of the trees show at a point: about the camera, as it is low.
float trees_shown(vec2 xz) {
	return forest_fade * (1.0 - smoothstep(forest_near.z, forest_near.w, length(xz - forest_near.xy)));
}

// How many screen pixels a tree some 0.12 across would span at a point, seen from `eye` (`pixels`: the projection's
// pixels for a unit at a unit's distance). Smaller than a few, the canopy's texture draws the woods there alone.
float tree_pixels(vec2 xz, vec3 eye, float pixels) {
	return 0.12 * pixels / max(length(vec3(xz.x - eye.x, forest_ground - eye.y, xz.y - eye.z)), 0.01);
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

// The trees' line: the highest a tree grows (metres) at a latitude (the Alps' about 2,100 m at 46 N, Scandinavia's
// about 900 m at 61 N, higher toward the tropics).
float treeline(float lat) {
	return lat < 46.0 ? 2100.0 + (46.0 - lat) * 55.0 : 2100.0 - (lat - 46.0) * 80.0;
}

// The species of a wood's tree at a point.
float wood_species(float lat, float lon, float metres, float conif, vec4 r, vec4 stand) {
	bool med = (lat < 44.3 && metres < 700.0) || (lat < 41.5 && metres < 1000.0) || (lat < 45.5 && lon > 12.5 && lon < 24.0 && metres < 400.0 && lat < 44.0);
	bool north = lat > 52.5;
	if (r.x < conif) {
		if (med) {
			return PINE;
		}
		if (north && metres < 700.0) {
			return r.y < 0.62 ? PINE : SPRUCE;
		}
		return (metres < 600.0 && r.y < 0.25) ? PINE : SPRUCE;
	}
	float montane = 750.0 + 300.0 * clamp((46.0 - lat) / 6.0, 0.0, 1.0);
	if (med) {
		return r.y < 0.45 ? HOLM_OAK : (r.y < 0.96 ? OAK : PINE);
	}
	if (metres > montane || stand.g > 0.62) {
		return r.y < 0.78 ? BEECH : (lat > 50.0 && r.y < 0.9 ? BIRCH : OAK);
	}
	if (north) {
		return r.y < 0.35 ? BIRCH : (r.y < 0.8 ? OAK : BEECH);
	}
	return r.y < 0.62 ? OAK : (r.y < 0.86 ? BEECH : (lat > 47.0 ? BIRCH : HOLM_OAK));
}

// The species of a tree standing in the open land at a point.
float open_species(float lat, float lon, float metres, float edge, vec4 r, float wet) {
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
	return (vec2(cell) + 0.5 * float(layer) + 0.1 + 0.8 * r.xy) * spacing;
}

// How the sun falls (0 to 1) on ground of slope `grad` (world units a map pixel).
float ground_sun(vec2 grad) {
	vec3 gn = normalize(vec3(-grad.x, 1.0, -grad.y));
	return clamp((dot(gn, normalize(vec3(-0.55, 0.68, -0.48))) + 0.2) / 1.2, 0.0, 1.0);
}

// What cell `cell` of lattice layer `layer` holds, as forest_trees keeps it: its tree's size before the camera has
// its say (0: none), its species + 12 if deep in a closed wood + 0.98 x the sun on its ground, its ground in metres.
vec4 lattice_cell(ivec2 cell, int layer) {
	vec4 none = vec4(0.0, 0.0, 0.0, 1.0);
	vec4 r = cell_hash(cell, uint(layer) + 1u);
	vec4 r2 = cell_hash(cell, uint(layer) + 11u);
	vec2 xz = cell_place(cell, layer);
	// The ground's slope as the relief stands it (world units a map pixel): how much more surface a cell holds.
	float e = 0.35;
	float h0 = relief_height(xz);
	vec2 grad = vec2(relief_height(xz + vec2(e, 0.0)) - h0, relief_height(xz + vec2(0.0, e)) - h0) / e;
	float area = sqrt(1.0 + dot(grad, grad));
	// The second layer, half a cell off, only where the ground's surface is more than the map's grid holds (and a
	// slope turned to the camera shows more of it than that: some 1.7 times a level cell's at the lowest tilt).
	if (layer == 1 && r.w > (area - 1.0) * 1.8) {
		return none;
	}
	vec4 clump = textureLod(noise_map, xz * 2.2 / NOISE_PX, 0.0);
	vec4 cov = textureLod(cover, map_uv(xz + (clump.rg - 0.5) * 0.18), 0.0);
	// Woods, or land where a tree may stand alone (not bare, not the desert's).
	if (cov.r < 0.04 && cov.a < 0.55) {
		return none;
	}
	// The woods: deeper in, closer and bigger; at the edges a broken line of stragglers.
	// (As the canopy's texture under them has it, terrain.gdshader: where it draws a closed wood, a tree in every cell.)
	float field_push = smoothstep(0.22, 0.62, cov.b) * 0.22;
	float eff = cov.r - field_push + (clump.b - 0.5) * 0.2;
	float wood = clamp((eff - 0.2) / 0.26, 0.0, 1.0);
	// The open land: trees stand in clumps of a few with wide gaps between (field trees, a copse at a corner), and
	// in loose wandering lines like hedgerows; more in pasture. Never evenly sown.
	vec4 field_noise = textureLod(noise_map, xz * 0.9 / NOISE_PX, 0.0);
	vec4 group = textureLod(noise_map, xz * 14.0 / NOISE_PX, 0.0);
	float line = 1.0 - smoothstep(0.0, 0.03, abs(field_noise.g - 0.5));
	float pasture = smoothstep(0.55, 0.85, cov.a) * (1.0 - 0.6 * clamp(cov.b * 1.6, 0.0, 1.0));
	float clumps = smoothstep(0.66, 0.8, group.r) * (0.25 + 0.75 * pow(clump.a, 2.0));
	float open_land = pasture * (0.003 + 0.5 * clumps + 0.3 * line * smoothstep(0.3, 0.6, clump.r));
	// Stragglers out from the edge of the woods, themselves in groups.
	float edge = smoothstep(0.06, 0.22, eff) * (1.0 - wood);
	open_land += edge * (0.04 + 0.5 * smoothstep(0.55, 0.75, group.g));
	float p = max(wood, open_land);
	if (r.z > p) {
		return none;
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
	float species;
	float size;
	float interior = 0.0;
	if (wood >= open_land) {
		vec4 stand = textureLod(noise_map, xz * 0.55 / NOISE_PX, 0.0);
		float conif = clamp(cov.g * 1.45 + (stand.r - 0.5) * 0.34 + clamp((metres - 900.0) / 900.0, 0.0, 0.35), 0.0, 0.95);
		species = wood_species(abs(lat), lon, metres, conif, r2, stand);
		interior = step(0.825, wood) * step(r2.x, 0.85);
		// Deep in, the crowns close over: each a little broader than its cell.
		size = (0.09 + 0.07 * r2.y * r2.y) * mix(0.7, 1.1, wood) * (1.0 + 0.15 * interior);
	} else {
		float wet = smoothstep(150.0, 40.0, metres) * step(abs(lat), 54.0);
		species = open_species(abs(lat), lon, metres, edge, r2, wet);
		size = 0.065 + 0.05 * r2.y;
	}
	if (species == SHRUB) {
		size *= 0.7;
	} else if (species == OLIVE) {
		size *= 0.78;
	}
	// Steeper than two cells' worth of surface: the crowns spread wider over the rest, as a slope's trees lean out
	// over the fall of the ground.
	size *= clamp(sqrt(area / 2.0), 1.0, 1.3);
	return vec4(size, species + 12.0 * interior + 0.98 * ground_sun(grad), metres, 1.0);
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
	ivec2 cell = ivec2(block_cell) + ivec2(k % BLOCK, k / BLOCK);
	int side = int(forest_lattice.z);
	ivec2 at = cell - ivec2(forest_lattice.xy) + ivec2(0, layer * side);
	if (at.x < 0 || at.y < 0 || at.x >= side || at.y >= 2 * side) {
		return t;
	}
	vec4 d = texelFetch(forest_trees, at, 0);
	if (d.r <= 0.0) {
		return t;
	}
	t.xz = cell_place(cell, layer);
	vec4 r2 = cell_hash(cell, uint(layer) + 11u);
	t.yaw = r2.z * TAU;
	t.tint = r2.w;
	float shown = trees_shown(t.xz) * smoothstep(least, 2.0 * least, tree_pixels(t.xz, eye, pixels));
	if (shown < 0.02) {
		return t;
	}
	float code = floor(d.g);
	t.interior = step(11.5, code);
	t.species = code - 12.0 * t.interior;
	t.sun = fract(d.g) / 0.98;
	t.metres = d.b;
	t.size = d.r * shown;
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
	float px = tree_pixels(xz, eye, pixels) * custom.x / 0.12;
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
