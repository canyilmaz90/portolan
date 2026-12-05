// The ground in the terrain mode (the political and resources modes are flat maps: world_map.gd). Heights from the
// height map. The land's colors from space (Blue Marble), graded toward a painted palette: warmer and less green. Land
// cover on top: the open country in soft drifting colors with the grain of meadow and earth up close, rock on steep
// slopes, sand where the land is bare, and snow above a snowline that falls with latitude. Lit softly from the
// north-west, with valleys in shadow and ridges catching the light (ambient occlusion from the heights' mips). Water by
// depth, with waves and foam at the shore; a beach along low coasts. Haze with distance when the camera tilts. Each
// pattern fades into its average once it's finer than a few screen pixels (footprint: map pixels a screen pixel).
// Occupied land is striped in its occupier's color. Each instance is one square chunk of a unit grid mesh
// (terrain.gd); its skirt vertices (y = -1) hang below the edge to hide cracks between chunks of different detail.
shader_type spatial;
render_mode unshaded, world_vertex_coords, cull_disabled;

#include "res://map/terrain.gdshaderinc"
#include "res://map/map.gdshaderinc"
#include "res://map/land_color.gdshaderinc"
#include "res://map/coast.gdshaderinc"
#include "res://map/biome.gdshaderinc"

// 255 x sqrt(metres / 6000).
uniform sampler2D depth_map : filter_linear_mipmap, repeat_enable;
// The woods' canopy seen from above (godot/map/art/forest, scripts/forest/build_canopy.mjs): its albedo with the
// broadleaves' height in alpha; its normal (rg), the shade in its hollows (b) and the conifers' height (a).
// (Not anisotropic: at a low tilt each of its four reads would cost many; the canopy, a mottle, loses nothing seen.)
uniform sampler2D canopy_albedo : source_color, filter_linear_mipmap, repeat_enable;
uniform sampler2D canopy_data : filter_linear_mipmap, repeat_enable;
// Where the trees stand up close (forest.gd, forest_place.gdshaderinc): the canopy under them is their shade.
global uniform vec4 forest_near;
global uniform float forest_fade;
// The same for the built region's own lattice, and the region (forest_place.gdshaderinc's): within it the trees, and
// the canopy's crowns, are as large as they stood in life, K times over (P-62), FINE_TREES of the rest's.
global uniform vec4 forest_fine_near;
global uniform float forest_fine_fade;
global uniform sampler2D built_region : filter_linear, repeat_disable;
global uniform vec4 built_rect;
const float FINE_TREES = 0.33;
const float FINE_LOD = 0.6;
// What no tree of the lattice stands on (forest.gd's mask, as forest_place.gdshaderinc reads it): a town's ground,
// its fields and claimed copses, its roads.
global uniform sampler2D forest_mask : filter_linear, repeat_disable;
global uniform vec4 forest_mask_rect;
uniform float lat_top = 84.0;
uniform vec3 rock_dark : source_color = vec3(0.33, 0.31, 0.28);
uniform vec3 rock_light : source_color = vec3(0.58, 0.55, 0.5);
uniform vec3 sand : source_color = vec3(0.78, 0.68, 0.5);
uniform vec3 snow : source_color = vec3(0.88, 0.9, 0.94);
// A lake's class (P-37): one value for the whole lake, from scripts/terrain/export.ts: a mountain lake's water or the
// plain's silty one. The pipeline carries it a little onto the land around the lake, so a lake only a pixel or two wide
// (Maggiore) still reads its own class through the filter. The water's colour is water.gdshaderinc's, shared with the
// rivers, so a river entering a lake is the lake's own water at its mouth.
uniform sampler2D lake_class_map : filter_linear, repeat_enable;
#include "res://map/water.gdshaderinc"

varying vec2 map_xz;
// The ground's height as raised (world units), for the canopy's texture laid along the slopes.
varying float world_y;
// The raised ground's slope (world units a map pixel), from the heights at the vertices: smooth across the mesh's
// triangles, where a slope from the screen's derivatives would be one per triangle and show its edges.
varying vec2 relief_slope;

const vec3 SUN = vec3(-0.55, 0.68, -0.48);
const mat2 ROT37 = mat2(vec2(0.7986, 0.6018), vec2(-0.6018, 0.7986));

void vertex() {
	// A chunk's grid spacing in map pixels picks the heights' mip level, so far chunks don't alias.
	float spacing = length(MODEL_MATRIX[0].xyz) / 32.0;
	float lod = max(0.0, log2(spacing));
	bool skirt = VERTEX.y < -0.5;
	VERTEX.y = ground_height(VERTEX.xz, lod) - (skirt ? spacing * 2.0 : 0.0);
	// (Over two of the relief's cells, so its own cells' edges, where its slope turns, don't show either.)
	float ds = max(spacing, relief_cell);
	relief_slope = vec2(ground_height(VERTEX.xz + vec2(ds, 0.0), lod) - ground_height(VERTEX.xz - vec2(ds, 0.0), lod),
		ground_height(VERTEX.xz + vec2(0.0, ds), lod) - ground_height(VERTEX.xz - vec2(0.0, ds), lod)) / (2.0 * ds);
	map_xz = VERTEX.xz;
	world_y = VERTEX.y;
}

// 0 to 1 for a cell of a grid (integer coordinates, any size: an integer hash keeps far cells as random as near ones).
float hash(vec2 cell) {
	uvec2 q = uvec2(ivec2(floor(cell))) * uvec2(1597334673u, 3812015801u);
	uint n = (q.x ^ q.y) * 1597334673u;
	return float(n >> 8u) / 16777216.0;
}

vec2 hash2(vec2 cell) {
	return vec2(hash(cell), hash(cell + vec2(1031.0, 2617.0)));
}

float latitude(float z) {
	float y_top = 1.25 * log(tan(PI / 4.0 + 0.4 * radians(lat_top)));
	float y = y_top - z / (map_size.x / TAU);
	return degrees(2.5 * atan(exp(0.8 * y)) - 0.625 * PI);
}

// Erosion's pattern, after Clay John's eroded terrain noise: in each cell of a jittered grid, waves whose crests run
// along `down` (the slope's direction), blended over the nine nearest cells: (height -1 to 1, its gradient).
vec3 gullies(vec2 p, vec2 down) {
	vec2 cell = floor(p);
	vec2 f = fract(p);
	vec2 across = vec2(-down.y, down.x);
	vec3 sum = vec3(0.0);
	float weights = 0.0;
	for (int j = -1; j <= 1; j++) {
		for (int i = -1; i <= 1; i++) {
			vec2 o = vec2(float(i), float(j));
			vec2 r = f - o - hash2(cell + o);
			float w = exp(-2.0 * dot(r, r));
			float phase = dot(r, across) * TAU;
			sum += w * vec3(cos(phase), -sin(phase) * across * TAU);
			weights += w;
		}
	}
	return sum / weights;
}

void fragment() {
	vec2 uv = map_uv(map_xz);
	float footprint = length(fwidth(map_xz));
	vec2 cg;
	float d = coast_signed(map_xz, map_size, footprint, cg);
	float edge = max(fwidth(d), 1e-4);
	float land = smoothstep(-edge, edge, d);

	// Light: a normal from the heights, exaggerated for shading; a little finer relief from noise where the land is
	// rough; valleys darker than the ground around them, ridges lighter.
	float e = max(height_cell, footprint);
	float lod = log2(e / height_cell);
	float hx = ground_metres(map_xz + vec2(e, 0.0), lod) - ground_metres(map_xz - vec2(e, 0.0), lod);
	float hz = ground_metres(map_xz + vec2(0.0, e), lod) - ground_metres(map_xz - vec2(0.0, e), lod);
	float metres = ground_metres(map_xz, lod);
	vec4 fine = noise4(map_xz, 24.0);
	vec4 c = texture(cover, uv);
	vec4 broad = noise4(map_xz, 1.5);
	// Rock and gullies belong on truly steep, high, open mountains — never on flats, ordinary rolling hills,
	// farmland (crops c.b), or wooded hills (c.r). The true slope is in metres of rise per metre of ground
	// (Miller's east/south pixel scale); because the heights are smoothed over ~5 km, high alpine ridges
	// already show steep relief from a 5 km grade of 0.025..0.07, while low hills (< 550 m) need cliff-steep
	// grades (>= 0.15).
	float lat = abs(latitude(map_xz.y));
	float px_east = max(4892.0 * cos(radians(lat)), 489.0);
	float px_south = max(4892.0 * cos(radians(0.8 * lat)), 489.0);
	float true_grade = length(vec2(hx / px_east, hz / px_south)) / (2.0 * e);
	float open_land = 1.0 - smoothstep(0.22, 0.52, c.r + 2.2 * c.b + 0.08 * (broad.a - 0.5));
	float alpine = smoothstep(550.0, 1250.0, metres);
	float min_grade = mix(0.15, 0.025, alpine);
	float full_grade = mix(0.24, 0.070, alpine);
	float mountain = smoothstep(min_grade, full_grade, true_grade) * open_land;
	// Gullies finer than the heights, running downhill as water cuts them, in two octaves; each also tells how deep
	// in a gully the point lies (snow lingers there, rock shows on the ridges between).
	float fine_shown = 1.0 - smoothstep(0.035, 0.14, footprint);
	float gully = 0.0;
	float steep = mountain * (0.5 + fine.b);
	if (fine_shown * steep > 0.01) {
		vec2 slope = vec2(hx, hz) / (2.0 * e);
		for (int o = 0; o < 2; o++) {
			float scale = o == 0 ? 1.4 : 3.7;
			vec3 g = gullies(map_xz * scale + float(o) * 17.3, normalize(slope + 1e-4));
			float amount = (o == 0 ? 55.0 : 45.0) * steep * fine_shown;
			slope += g.yz * amount * scale;
			gully += g.x * (o == 0 ? 0.65 : 0.35);
		}
		hx = slope.x * 2.0 * e;
		hz = slope.y * 2.0 * e;
		gully *= steep * fine_shown;
	}
	vec3 n = normalize(vec3(-hx * shade_relief, 2.0 * e, -hz * shade_relief));
	float sun = clamp((dot(n, normalize(SUN)) + 0.2) / 1.2, 0.0, 1.0);
	// The ground around, as far off however fine the heights.
	float wide = log2(1.0 / height_cell);
	float around = 0.5 * (ground_metres(map_xz, lod + wide + 3.0) + ground_metres(map_xz, lod + wide + 5.0));
	float occlusion = clamp(1.0 + (metres - around) / 1600.0, 0.66, 1.06);
	float light = (0.38 + 0.66 * sun) * occlusion;

	// The colors from space, graded, and the open country's own colors from a little way off (land_color.gdshaderinc,
	// shared with the towns' ground); its grain up close.
	vec3 base = land_color(map_xz, footprint);
	float grey = land_grey(uv);
	float bare = 1.0 - c.a;
	float grain_shown = 1.0 - smoothstep(0.012, 0.035, footprint);
	// (Kept: the woods' floor has the same grain.)
	vec3 grain_mul = vec3(1.0);
	if (grain_shown > 0.0) {
		grain_mul = mix(vec3(1.0), grain(map_xz, clamp(0.3 * bare + 0.4 * (fine.a - 0.3), 0.0, 1.0)), 0.6 * grain_shown);
		base *= grain_mul;
	}
	// Sand ripples where the land is bare, up close.
	base *= 1.0 + 0.08 * bare * (noise4(map_xz * vec2(1.0, 3.0), 30.0).r - 0.5) * (1.0 - smoothstep(0.03, 0.08, footprint));

	// How fast the raw heights rise a few km inland (metres per km, as haven_of tells rocky coasts from low ones).
	// The heights ease up from the water over two map pixels, so sample 0.5 to 1.5 map pixels inland.
	float shore_detail = 1.0 - smoothstep(0.03, 0.12, footprint);
	float rise_per_km = 0.0;
	if (d > -0.05 && d < 0.4 && shore_detail > 0.0) {
		float cl = length(cg);
		if (cl > 1e-5) {
			vec2 inland = cg / cl;
			float h0 = ground_metres(map_xz, 0.0);
			float r1 = (ground_metres(map_xz + inland * 0.5, 0.0) - h0) / 0.5;
			float r2 = (ground_metres(map_xz + inland * 1.0, 0.0) - h0) / 1.0;
			float r3 = (ground_metres(map_xz + inland * 1.5, 0.0) - h0) / 1.5;
			float km_per_px = max(4.892 * cos(radians(lat)), 1.0);
			rise_per_km = max(r1, max(r2, r3)) / km_per_px;
		}
	}
	float shore_w = d + 0.08 * (broad.g - 0.5) + 0.05 * (fine.g - 0.5);
	float shore_rock = (1.0 - smoothstep(0.04, 0.22, shore_w)) * smoothstep(9.0, 25.0, rise_per_km) * shore_detail;

	// Rock on steep, high, open mountain slopes, in strata; scree a little below; coastal rock where steep ground
	// meets the sea. Gated by `mountain` so ordinary hills, woods and farmland never turn grey.
	float slope = 1.0 - n.y;
	float rocky = max(
		smoothstep(0.32, 0.62, slope + 0.2 * (fine.r - 0.5) + 0.25 * gully) * mountain,
		shore_rock * (0.45 + 0.55 * fine.r)
	);
	vec3 rock = mix(rock_dark, rock_light, 0.25 + 0.6 * fine.r * fine.g);
	base = mix(base, rock * mix(vec3(1.0), base / max(grey, 0.05), 0.15), rocky * 0.75);

	// Snow above the snowline (about 4,800 m at the equator, sea level at 70°), first on faces away from the sun.
	// It stands lower in winter and spring (land_color.gdshaderinc: the Alps' about 900 m in January, 2,780 m in July).
	float snowline = 4800.0 * (1.0 - smoothstep(25.0, 72.0, lat)) + 300.0 * step(lat, 25.0) - season_snow_drop(lat);
	float shaded_face = 300.0 * clamp(-dot(n.xz, normalize(SUN.xz)) * 4.0, -1.0, 1.0);
	float snowy = smoothstep(snowline - 250.0, snowline + 250.0, metres + shaded_face + 500.0 * (fine.g - 0.5) - 500.0 * gully);
	snowy *= 1.0 - smoothstep(0.55, 0.8, slope);

	// A beach where low land meets the sea (where heights rise gently inland).
	float beach = (1.0 - smoothstep(0.06, 0.28, shore_w)) * (1.0 - smoothstep(5.5, 9.5, rise_per_km)) * (1.0 - rocky);
	base = mix(base, sand * (0.9 + 0.2 * fine.r), beach * 0.7 * shore_detail);

	vec3 land_color = base * light;
	float snow_cover = snowy * 0.92;

	// The raised ground's slope here (world units a map pixel), smooth across the triangles (the vertices').
	vec2 slope_xz = relief_slope;

	// The woods (P-18): the canopy seen from above, everywhere the land cover has trees, from the world view in; up
	// close the trees stand on it (forest.gd), and it is the shade between their crowns.
	// Among the trees, how much of what shows is their floor, and the crowns' shade on it (laid after the snow).
	float floor_w = 0.0;
	float floor_shade = 1.0;
	float open_w = 0.0;
	if (c.r > 0.005 && land > 0.001) {
		// How much the trees stand here (forest.gd's fade with the camera's height and distance): where they stand
		// thick, the canopy is only the shade between them, and drawn cheaply.
		// (How many pixels a tree spans here from the camera's distance, as the lattice reckons it: not from the
		// screen's derivatives, which jump at the mesh's triangles' edges on a slope and drew their straight lines.)
		// (Within the built region, its own lattice's: its edge wandering with the broad noise. Its trees are small, so
		// its woods' closing second layer (forest_place.gdshaderinc's l1, from 16.5 pixels) is gone over much of the
		// view: the canopy is drawn whole under them until that layer stands.)
		vec2 built_uv = (map_xz - built_rect.xy) / built_rect.zw;
		float built = any(lessThan(built_uv, vec2(0.0))) || any(greaterThan(built_uv, vec2(1.0))) ? 0.0
			: textureLod(built_region, built_uv, 0.0).r;
		bool fine_trees = built > 0.5 + 0.3 * (broad.b - 0.5);
		float crowns = fine_trees ? FINE_TREES : 1.0;
		vec4 lattice_near = fine_trees ? forest_fine_near : forest_near;
		float tree_px = 0.055 * (fine_trees ? FINE_LOD : 1.0) * abs(PROJECTION_MATRIX[1][1]) * VIEWPORT_SIZE.y * 0.5
			/ max(length(CAMERA_POSITION_WORLD - vec3(map_xz.x, world_y, map_xz.y)), 0.01);
		float trees_here = (fine_trees ? forest_fine_fade : forest_fade)
			* (1.0 - smoothstep(lattice_near.z, lattice_near.w, length(map_xz - lattice_near.xy)))
			* (fine_trees ? smoothstep(16.0, 28.0, tree_px) : smoothstep(6.0, 12.0, tree_px));
		// (tree_px as the lattices reckon their level of detail: forest_place.gdshaderinc's FINE_LOD.)
		bool among_trees = trees_here > 0.97;
		// The cover warped a little, so its texels' squares never show and the woods' edges wander. From afar, four
		// lookups a map pixel apart, turned: their mean has rounded, wandering edges where one lookup's would show the
		// land cover's squares (its data is coarser than its texels in places); up close one is enough.
		bool close = footprint < 0.02 || among_trees;
		vec4 mid_noise = close ? vec4(0.5) : noise4(map_xz, 6.0);
		vec2 cover_warp = (broad.rg - 0.5) * 0.4 + (mid_noise.rg - 0.5) * 0.5 + (fine.rg - 0.5) * 0.12;
		vec2 cw = map_xz + cover_warp;
		vec4 cov_w;
		if (close) {
			cov_w = texture(cover, map_uv(cw));
		} else {
			cov_w = 0.25 * (texture(cover, map_uv(cw + vec2(0.62, 0.21))) + texture(cover, map_uv(cw + vec2(-0.21, 0.62)))
				+ texture(cover, map_uv(cw + vec2(-0.62, -0.21))) + texture(cover, map_uv(cw + vec2(0.21, -0.62))));
		}
		vec2 sun_xz = normalize(SUN.xz);
		// The woods' edge casts its shade on the open land beside it, away from the sun (among the trees, their own
		// shadows do).
		if (!among_trees) {
			float sun_cov = texture(cover, map_uv(map_xz + cover_warp + sun_xz * 0.13)).r;
			float edge_cast = clamp((sun_cov - cov_w.r - 0.05) * 2.1, 0.0, 1.0) * smoothstep(0.08, 0.35, sun_cov);
			land_color *= 1.0 - 0.34 * edge_cast * land;
		}

		if (cov_w.r > 0.06) {
			// The wood's biome (biome.gdshaderinc), and its leaf by its own latitude's season.
			float wlat = latitude(map_xz.y);
			vec3 ground_rgb = textureLod(ground, uv, 4.0).rgb;
			int biome = biome_at(wlat, map_xz.x / map_size.x * 360.0 - 180.0, metres, ground_rgb, cov_w, (fine.a - 0.5) * 2.0);
			float foliage = foliage_at(wlat);
			vec3 leaf_mul = pow(clamp(leaf_at(wlat), vec3(0.42), vec3(1.75)), vec3(1.9));
			// Stands of one kind or another drifting slowly over the hills (oak and chestnut, beech, conifers).
			vec4 stand = noise4(map_xz, 0.48);
			float conif = clamp(cov_w.g * 1.40 + (stand.r - 0.5) * 0.34, 0.0, 1.0);
			float far_fade = smoothstep(0.04, 0.22, footprint);
			float near_fade = 1.0 - smoothstep(0.008, 0.045, footprint);

			// On a steep slope the canopy laid straight down from above would be drawn out into streaks down it: there
			// it is laid from the side as well (along the slope's face, x or z against the height), and the two blend
			// as the slope steepens.
			// (The raised relief's own slope, not the shading normal's: the relief is the heights smoothed, its slopes
			// gentler than they are shaded.)
			// Only up close, where a streak would show.
			vec3 face = normalize(vec3(-slope_xz.x, 1.0, -slope_xz.y));
			float side_w = smoothstep(0.85, 0.5, face.y) * (1.0 - smoothstep(0.03, 0.06, footprint));
			// (Along x or z by which the slope faces more, eased between the two where it faces both alike: a hard
			// switch drew a straight seam down a hillside's woods.)
			float side_turn = smoothstep(-0.12, 0.12, abs(face.x) - abs(face.z));
			vec2 side_xz = vec2(side_turn > 0.5 ? map_xz.y : map_xz.x, -world_y);
			vec2 side_xz2 = vec2(side_turn > 0.5 ? map_xz.x : map_xz.y, -world_y);
			float side_mix = 0.5 - abs(side_turn - 0.5);
			vec2 canopy_xz = map_xz;

			vec3 canopy_albedo_c = vec3(0.18, 0.24, 0.10);
			float canopy_h = 0.5;
			float canopy_ao = 0.7;
			float canopy_sun = sun;

			{
				// Two lookups of the canopy at two scales, one turned, with a step of parallax up close. Where the trees
				// stand thick, only its shade shows between them: one lookup each (the lower crowns between theirs) is enough.
				bool under = trees_here > 0.97 && side_w < 0.05;
				vec2 uv_a = canopy_xz / (0.62 * crowns);
				vec4 alb_a;
				vec4 dat_a;
				vec4 alb_b;
				vec4 dat_b;
				if (under) {
					alb_a = texture(canopy_albedo, uv_a);
					dat_a = texture(canopy_data, uv_a);
					alb_b = alb_a;
					dat_b = dat_a;
					side_w = 0.0;
				} else {
					alb_a = texture(canopy_albedo, uv_a);
					dat_a = texture(canopy_data, uv_a);
					// Cheap 1-step parallax offset along the view ray from tap A's height (some depth when tilted).
					vec3 to_cam = normalize(CAMERA_POSITION_WORLD - vec3(map_xz.x, world_y, map_xz.y));
					vec2 par_off = -to_cam.xz / max(to_cam.y, 0.45) * (alb_a.a - 0.35) * 0.023 * crowns * near_fade;
					vec2 uv_b = (ROT37 * (canopy_xz + par_off)) / (1.04 * crowns) + vec2(0.37, 0.61);
					alb_b = texture(canopy_albedo, uv_b);
					dat_b = texture(canopy_data, uv_b);
				}

				// Noise-driven anti-tiling blend so zero repeating pattern ever appears at any zoom.
				float tile_w = smoothstep(0.24, 0.76, broad.r * 0.65 + stand.g * 0.35);
				vec3 raw_alb = mix(alb_a.rgb, alb_b.rgb, tile_w);
				float bh = mix(alb_a.a, alb_b.a, tile_w);
				float ch = mix(dat_a.a, dat_b.a, tile_w);
				float bao = mix(dat_a.b, dat_b.b, tile_w);
				vec2 side_n = vec2(0.0);
				if (side_w > 0.0) {
					vec4 alb_s = texture(canopy_albedo, side_xz / (0.62 * crowns));
					vec4 dat_s = texture(canopy_data, side_xz / (0.62 * crowns));
					if (side_mix > 0.001) {
						alb_s = mix(alb_s, texture(canopy_albedo, side_xz2 / (0.62 * crowns)), side_mix);
						dat_s = mix(dat_s, texture(canopy_data, side_xz2 / (0.62 * crowns)), side_mix);
					}
					raw_alb = mix(raw_alb, alb_s.rgb, side_w);
					bh = mix(bh, alb_s.a, side_w);
					ch = mix(ch, dat_s.a, side_w);
					bao = mix(bao, dat_s.b, side_w);
					side_n = dat_s.rg * 2.0 - 1.0;
				}

				// Rotate tap B's tangent normal back into map space before blending with tap A's normal.
				vec2 n_a = dat_a.rg * 2.0 - 1.0;
				vec2 n_b_rot = dat_b.rg * 2.0 - 1.0;
				vec2 n_b = transpose(ROT37) * n_b_rot;
				vec2 cn_xy = mix(mix(n_a, n_b, tile_w), side_n, side_w);

				// Conifer stands use the sharper starry conifer heightfield & deeper crevice contrast.
				canopy_h = mix(bh, ch, conif * 0.74);
				float conif_ao = smoothstep(0.05, 0.70, ch);
				// Deepen crevice contrast to match real aerial & EU5 shaded canopy density.
				canopy_ao = pow(clamp(mix(bao, min(bao, conif_ao * 0.85 + 0.10), conif * 0.68), 0.08, 1.0), 1.45);

				// Combine terrain normal with canopy normal (crisp one-sided NW lit / SE shaded crowns).
				float n_strength = mix(1.18, 0.52, far_fade) * (1.0 + 0.32 * conif);
				vec3 cn = normalize(vec3(n.x + cn_xy.x * n_strength, max(n.y, 0.42), n.z + cn_xy.y * n_strength));
				canopy_sun = clamp((dot(cn, normalize(SUN)) + 0.10) / 1.10, 0.0, 1.0);

				// Calibrate to real aerial woodland reflectance (deeper, richer, less pastel than open pasture!).
				vec3 broad_col = pow(raw_alb, vec3(1.18)) * vec3(0.46, 0.52, 0.40) * leaf_mul;
				// In winter, bare broadleaf canopy shifts toward rich dark russet-grey twig lace over leaf litter.
				vec3 bare_wood = mix(vec3(0.06, 0.05, 0.04), vec3(0.15, 0.12, 0.09), canopy_h) * (0.85 + 0.3 * fine.r);
				broad_col = mix(bare_wood, broad_col, smoothstep(0.05, 0.45, foliage));
				vec3 conif_col = mix(vec3(0.034, 0.072, 0.05), vec3(0.11, 0.18, 0.115), ch) * (0.85 + 0.30 * stand.b);
				canopy_albedo_c = mix(broad_col, conif_col, conif);
				// Large-scale stand mosaic (warm chestnut/oak ridges vs deeper cool beech & holm oak pockets).
				canopy_albedo_c *= mix(vec3(0.82, 0.94, 0.82), vec3(1.16, 1.02, 0.82), stand.g) * (0.84 + 0.30 * broad.b);
				// The wood's stands as they read from mid height: patches of a map pixel or so, each its own tone and
				// cast (one species' crowns are all of a green: a beech stand fresh, an oak one olive, a pine one dark,
				// a chestnut one bronze in its season), with soft edges where they meet.
				vec4 st_n = noise4(map_xz + (broad.ba - 0.5) * 0.6, 38.0);
				float patch = smoothstep(0.42, 0.58, st_n.r);
				vec3 cast_a = mix(vec3(0.74, 0.86, 0.82), vec3(1.22, 1.12, 0.78), smoothstep(0.3, 0.7, st_n.g));
				vec3 cast_b = mix(vec3(0.96, 1.22, 0.9), vec3(0.62, 0.72, 0.72), smoothstep(0.3, 0.7, st_n.b));
				// (Only a hint over the canopy's own colour: the crowns carry their stand's tone themselves.)
				canopy_albedo_c *= mix(vec3(1.0), mix(cast_a, cast_b, patch), 0.3);
				// The biome's own cast: the rainforest's fresher, deeper greens; the dry lands' dull olive.
				if (biome == RAINFOREST) {
					canopy_albedo_c *= vec3(0.8, 0.98, 0.9);
				} else if (biome == MEDITERRANEAN || biome == SAVANNA) {
					canopy_albedo_c *= vec3(1.04, 1.0, 0.92);
				}
			}

			// Organic ragged forest edge: canopy breaks into uneven bough lobes and scrubby ecotone against open fields.
			float edge_break = 0.15 * (broad.a - 0.5) + 0.14 * (canopy_h - 0.44) + 0.06 * (fine.a - 0.5);
			float crop_push = smoothstep(0.22, 0.62, cov_w.b) * 0.22;
			float eff_cov = cov_w.r - crop_push + edge_break;
			float wood_mask = smoothstep(0.18, 0.48, eff_cov) * land;
			// Where the trees stand, their shade lies where they stand thick, as the trees' own lattice has the wood
			// (forest_place.gdshaderinc): an open wood's ground is its grass between them.
			float wood_l = 0.0;
			if (trees_here > 0.0) {
				vec4 clump = textureLod(noise_map, map_xz * 2.2 / NOISE_PX, 0.0);
				float eff_l = cov_w.r - smoothstep(0.22, 0.62, cov_w.b) * 0.22 + (clump.b - 0.5) * 0.2;
				wood_l = smoothstep(0.2, 0.46, eff_l);
				wood_mask = mix(wood_mask, wood_l * land, trees_here);
			}
			float scrub_mask = smoothstep(0.08, 0.24, eff_cov) * (1.0 - wood_mask) * land;

			// Warm NW sunlight + cool shaded crevices + terrain valley occlusion.
			vec3 sun_tint = mix(vec3(0.70, 0.80, 0.94), vec3(1.08, 0.99, 0.86), canopy_sun);
			float c_light = (0.20 + 0.92 * canopy_sun) * mix(0.22, 1.15, canopy_ao) * occlusion;
			vec3 forest_col = canopy_albedo_c * sun_tint * c_light;

			// Where the trees stand, the canopy gives way to the wood's floor between their crowns: the ground's own
			// colour, by biome (biome.gdshaderinc's forest_floor: tan soil and grass, leaf litter, needles, red earth),
			// lit as the ground is and in the crowns' shade the closer the wood. (Less on a steep slope, which the
			// trees cover less of as the camera sees it: there the canopy's own crowns fill in between theirs.)
			if (trees_here > 0.0) {
				// The floor's own ground (its grain as the open ground's), mottled with its undergrowth: maquis and
				// brambles, ferns, blueberry and moss, the rainforest's palms and saplings, in patches a tree or two
				// across, of the wood's own green.
				vec3 floor_col = forest_floor(biome, conif, foliage, base / max(grain_mul, vec3(0.05)), fine.b) * grain_mul;
				float under_amt = biome == RAINFOREST ? 0.75 : (biome == SAVANNA ? 0.15 : (biome == MEDITERRANEAN ? 0.4 : 0.35 + 0.2 * foliage));
				float undergrowth = smoothstep(0.4, 0.62, fine.g + 0.25 * (fine.a - 0.5)) * under_amt;
				floor_col = mix(floor_col, canopy_albedo_c * vec3(1.25, 1.35, 1.1) * (0.8 + 0.4 * fine.r), undergrowth);
				// How much sun reaches it (photographs from above: between the crowns of a closed wood the floor lies in
				// their shade, nearly black but for its glades and the sun's flecks; an open wood's floor, or a wood in
				// winter's bare boughs, in the sun). The shade keeps the ground's own colour, greened a little by the
				// light through the leaves: never one grey.
				// Where the lattice's trees keep off a town's land (its grazed copses and wood pastures, where its own
				// trees stand), the floor is the open ground's grass in the sun, as in a glade.
				vec2 mask_uv = (map_xz - forest_mask_rect.xy) * forest_mask_rect.w;
				float town_land = (mask_uv.x > 0.0 && mask_uv.y > 0.0 && mask_uv.x < 1.0 && mask_uv.y < 1.0)
					? textureLod(forest_mask, mask_uv, 0.0).r : 0.0;
				float glade = max(wood_glade(map_xz, fine.g), smoothstep(0.2, 0.8, town_land));
				// A glade's floor is the open ground's own: its grass in the sun.
				floor_col = mix(floor_col, base, glade);
				float fleck = smoothstep(0.5, 0.9, fine.b * 0.6 + fine.a * 0.4);
				// (In leaf all year: the conifers, and most of a Mediterranean wood, its holm oaks and pines.)
				float evergreen = max(conif, biome == MEDITERRANEAN ? 0.75 : (biome == EAST_ASIA ? 0.5 : 0.0));
				float leafy = mix(foliage, 1.0, evergreen);
				// Bare boughs still shade the floor, in a lace of twigs: the winter wood's floor is grey-brown and
				// broken, never a pale flat field.
				float twigs = mix(0.42 + 0.4 * fine.r, 1.0, leafy);
				// (A dry land's pine wood is open: its floor lies in the sun but for the crowns' own shadows.)
				float open_pines = (biome == MEDITERRANEAN || biome == SAVANNA) ? 0.45 * conif : 0.0;
				// How much of what shows between the trees is the floor: where the wood is thin, in its glades, in a dry
				// pine wood, and under bare boughs in winter. Elsewhere, in a closed wood in leaf, what shows between
				// the lattice's crowns is more crowns of the same stand, a little lower, lit as theirs (the canopy's
				// own texture): a closed wood reads as one roof of green, as photographs from above show it.
				// (Under bare boughs the floor shows through their lace, the more so under snow; the lace itself is the
				// canopy's winter twigs.)
				open_w = max(max(glade, 1.0 - wood_l), max(0.8 * open_pines, (0.55 + 0.35 * snowy) * (1.0 - leafy)));
				vec3 through = mix(vec3(1.0), vec3(0.85, 1.0, 0.8), wood_l * leafy * (1.0 - glade));
				floor_col *= light * through;
				float side_k = trees_here * (1.0 - 0.45 * side_w);
				vec3 lower = mix(vec3(dot(forest_col, vec3(0.2126, 0.7152, 0.0722))), forest_col, 0.92) * 0.5;
				forest_col = mix(forest_col, mix(lower, floor_col, open_w), side_k);
				floor_w = side_k * open_w;
				// The crowns' shade over the floor, laid after its snow (below), so snow between the trees lies in it:
				// in leaf a soft shade with the sun's flecks, bare a lace of twigs.
				float shade_amt = wood_l * (1.0 - glade) * (1.0 - open_pines);
				floor_shade = mix(1.0, mix(0.6 + 0.4 * fleck, twigs, 1.0 - leafy), shade_amt);
			}

			// Scrub ecotone: mottled dark heather/bramble/bush tufts transitioning gently into open meadows.
			vec3 scrub_col = mix(base * light * 0.82, forest_col * 0.96, 0.55 * smoothstep(0.22, 0.72, canopy_h));
			land_color = mix(land_color, scrub_col, scrub_mask * 0.78);
			land_color = mix(land_color, forest_col, wood_mask);

			// Winter snow over woodland: dusts sunlit upper crowns while dark crevices & conifers stay readable.
			float canopy_snow = smoothstep(0.26, 0.78, canopy_h) * smoothstep(0.28, 0.76, canopy_ao) * mix(0.88, 0.62, conif);
			// From afar the snow in a bare broadleaf wood shows between its trees and on them, so the wood reads
			// grey-white over the snowfield, the conifers' darker: not a dark hole in it.
			canopy_snow = mix(canopy_snow, mix(0.8, 0.5, conif), far_fade);
			// Among the trees up close, the floor between them lies under its snow as the open ground does; the lower
			// crowns hold it on their tops.
			canopy_snow = mix(canopy_snow, mix(canopy_snow, 0.95, open_w), trees_here);
			snow_cover = mix(snow_cover, snowy * canopy_snow, wood_mask);
			floor_w *= wood_mask;
		}
	}

	// Snow on ground (and crown tops in wooded areas).
	land_color = mix(land_color, snow * (0.5 + 0.42 * sun) * mix(1.0, occlusion, 0.5), snow_cover);
	// The crowns' shade on the wood's floor and its snow: snow between the trees shows grey in their shade, white
	// only in the gaps the sun reaches.
	// (On snow the shade is light and blue, lit by the sky: the snow between a winter wood's trees reads white.)
	vec3 shade_rgb = mix(vec3(floor_shade), mix(vec3(1.0), vec3(0.84, 0.9, 1.0), clamp((1.0 - floor_shade) * 1.6, 0.0, 1.0)), snow_cover);
	land_color *= mix(vec3(1.0), shade_rgb, floor_w);
	// Occupied land's stripes, what's picked and where an army can't march (land_color.gdshaderinc).
	land_color = dress_land(map_xz, land_color, sun, footprint);

	// Water (P-37 part 4): the sea's own colour by depth, bed and region, a lake's whole-lake palette, and at the shore
	// the waves and foam — all from water.gdshaderinc, the same water a river takes at its mouth.
	Water w = map_water(uv, map_xz, d, footprint, metres, lat, 1.0);
	vec3 water = w.color;
	vec2 drift = clock * vec2(0.004, 0.0025);
	vec4 w1 = texture(noise_map, map_xz * 6.0 / NOISE_PX + drift);
	vec4 w2 = texture(noise_map, map_xz * 15.0 / NOISE_PX - drift * 1.7);
	float waves_shown = 1.0 - smoothstep(0.04, 0.2, footprint);
	vec3 wn = normalize(vec3((w1.r - 0.5) + 0.5 * (w2.g - 0.5), 3.0, (w1.b - 0.5) + 0.5 * (w2.a - 0.5)));
	water *= 0.95 + 0.12 * dot(wn.xz, vec2(0.7, 0.7)) * waves_shown;
	float foam = (1.0 - smoothstep(0.0, 0.12 + footprint, -d)) * (1.0 - smoothstep(0.1, 0.4, footprint)) * (0.6 + 0.4 * w2.r);
	// Lake shores take the sea's foam more gently: no surf, only a little at the waterline.
	water = mix(water, vec3(0.78, 0.83, 0.8), foam * 0.18 * smoothstep(0.35, 0.65, w2.r + 0.3 * w1.g) * mix(1.0, 0.45, w.lake));

	vec3 color = mix(water, land_color, land);
	// Haze with distance, once the camera tilts enough to see far.
	float far = length(VERTEX) / max(CAMERA_POSITION_WORLD.y, 1.0);
	color = mix(color, haze, smoothstep(1.4, 4.0, far) * 0.55);
	ALBEDO = color;
}
