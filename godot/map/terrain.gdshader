// The ground in the terrain mode (the political and resources modes are flat maps: world_map.gd). Heights from the
// height map. The land's colors from space (Blue Marble), graded toward a painted palette: warmer and less green. Land
// cover on top: forests as a standing 3D raymarched canopy of varied broadleaf domes and conifer spires with species
// variation, canopy gaps, self-shadowing, and a scrub/pioneer ecotone up close and at mid zoom, transitioning to
// domain-warped smoothed cover with relief edge shading at far zoom; the open country in soft drifting colors with the
// grain of meadow and earth up close, rock on steep slopes, sand where the land is bare, and snow above a snowline
// that falls with latitude. Lit softly from the north-west, with valleys in shadow and ridges catching the light
// (ambient occlusion from the heights' mips). Water by depth, with waves and foam at the shore; a beach along low
// coasts. Haze with distance when the camera tilts. Each pattern fades into its average once it's finer than a few
// screen pixels (footprint: map pixels a screen pixel). Occupied land is striped in its occupier's color. Each instance
// is one square chunk of a unit grid mesh (terrain.gd); its skirt vertices (y = -1) hang below the edge to hide cracks
// between chunks of different detail.
shader_type spatial;
render_mode unshaded, world_vertex_coords, cull_disabled;

#include "res://map/terrain.gdshaderinc"
#include "res://map/map.gdshaderinc"
#include "res://map/land_color.gdshaderinc"
#include "res://map/coast.gdshaderinc"

// 255 x sqrt(metres / 6000).
uniform sampler2D depth_map : filter_linear_mipmap, repeat_enable;
uniform float lat_top = 84.0;
uniform vec3 broadleaf : source_color = vec3(0.29, 0.33, 0.15);
uniform vec3 needleleaf : source_color = vec3(0.17, 0.25, 0.17);
uniform vec3 understory : source_color = vec3(0.08, 0.09, 0.05);
uniform vec3 rock_dark : source_color = vec3(0.33, 0.31, 0.28);
uniform vec3 rock_light : source_color = vec3(0.58, 0.55, 0.5);
uniform vec3 sand : source_color = vec3(0.78, 0.68, 0.5);
uniform vec3 snow : source_color = vec3(0.88, 0.9, 0.94);
uniform vec3 shallow_water : source_color = vec3(0.18, 0.41, 0.47);
uniform vec3 coastal_water : source_color = vec3(0.32, 0.6, 0.58);
uniform vec3 deep_water : source_color = vec3(0.05, 0.16, 0.28);

varying vec2 map_xz;
varying vec3 world_pos;

const vec3 SUN = vec3(-0.55, 0.68, -0.48);
const mat2 ROT_A = mat2(vec2(0.9455, 0.3256), vec2(-0.3256, 0.9455)); // ~19 deg
const mat2 ROT_B = mat2(vec2(0.4848, 0.8746), vec2(-0.8746, 0.4848)); // ~61 deg
const mat2 ROT_C = mat2(vec2(-0.2924, 0.9563), vec2(-0.9563, -0.2924)); // ~107 deg

void vertex() {
	// A chunk's grid spacing in map pixels picks the heights' mip level, so far chunks don't alias.
	float spacing = length(MODEL_MATRIX[0].xyz) / 32.0;
	float lod = max(0.0, log2(spacing));
	bool skirt = VERTEX.y < -0.5;
	VERTEX.y = ground_height(VERTEX.xz, lod) - (skirt ? spacing * 2.0 : 0.0);
	map_xz = VERTEX.xz;
	world_pos = VERTEX;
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

// Domain-warped, smoothed land-cover sample: vec2(trees, conifers).
// Warping at low + mid frequencies and a rotated 5-tap filter remove square cover texel steps at far and mid zoom
// while keeping the real woodland outlines intact.
vec2 warped_cover_fast(vec2 xz, float footprint) {
	vec4 wn_mid = noise4(xz, 2.2);
	vec4 wn_far = noise4(xz, 0.55);
	float warp_far = clamp(footprint * 0.6, 0.0, 0.55);
	vec2 warp = (wn_mid.rg - 0.5) * 0.28 + (wn_far.ba - 0.5) * (0.20 + warp_far);
	return texture(cover, map_uv(xz + warp)).rg;
}

vec2 warped_cover_smooth(vec2 xz, float footprint) {
	vec4 wn_mid = noise4(xz, 2.2);
	vec4 wn_far = noise4(xz, 0.55);
	float warp_far = clamp(footprint * 0.65, 0.0, 0.6);
	vec2 warp = (wn_mid.rg - 0.5) * 0.28 + (wn_far.ba - 0.5) * (0.22 + warp_far);
	vec2 p = xz + warp;
	float r = max(0.34, footprint * 0.65);
	vec2 o1 = vec2(0.9239, 0.3827) * r;
	vec2 o2 = vec2(-0.3827, 0.9239) * r;
	vec2 c0 = texture(cover, map_uv(p)).rg;
	vec2 c1 = texture(cover, map_uv(p + o1)).rg;
	vec2 c2 = texture(cover, map_uv(p - o1)).rg;
	vec2 c3 = texture(cover, map_uv(p + o2)).rg;
	vec2 c4 = texture(cover, map_uv(p - o2)).rg;
	return c0 * 0.36 + (c1 + c2 + c3 + c4) * 0.16;
}

// Continuous woodland density (0 open -> 0.14..0.38 scrub & pioneers -> 0.38..0.58 margin -> 0.58..1.0 dense canopy)
// with multi-scale organic edge breakup and natural interior canopy gaps (light-wells).
float forest_density_from(float trees_raw, vec2 xz, float footprint, float land_ok) {
	vec4 n_low = noise4(xz, 0.85);
	vec4 n_med = noise4(xz, 3.6);
	vec4 n_hi = noise4(xz, 13.0);
	float breakup = 0.22 * (n_low.r - 0.5) + 0.24 * (n_med.g - 0.5) + 0.18 * (n_hi.b - 0.5);
	// Natural canopy gaps / small glades inside dense woodland (stronger up close and mid zoom).
	float gap_n = 0.55 * n_med.a + 0.45 * n_hi.r;
	float gap_fade = 1.0 - smoothstep(0.14, 0.42, footprint);
	float clearing = smoothstep(0.62, 0.86, gap_n) * 0.38 * gap_fade;
	return clamp((trees_raw + breakup - clearing) * land_ok, 0.0, 1.0);
}

// Fast scalar height [0, 0.98] of one rotated, softly-warped layer of varied-size tree crowns (broadleaf domes and
// conical conifer spires, thinning to low scrub bushes in the outer ecotone).
// Jitter stays in [0.16, 0.84] and max radius <= 0.66, so 2x2 search never clips crowns at cell borders.
float crown_layer_h(vec2 xz, mat2 rot, float freq, float density, float conifer_share, vec2 warp_n, float lobe_n, float tall_scale) {
	vec2 p = (rot * xz) * freq + (warp_n - 0.5) * 0.42;
	vec2 base = floor(p - 0.5);
	float best_h = 0.0;
	float keep = smoothstep(0.12, 0.56, density);
	if (keep <= 0.001) {
		return 0.0;
	}
	float edge_h = mix(0.42, 1.0, smoothstep(0.16, 0.62, density));
	for (int j = 0; j < 2; j++) {
		for (int i = 0; i < 2; i++) {
			vec2 cell = base + vec2(float(i), float(j));
			float h_keep = hash(cell + vec2(91.0, 7.0));
			if (h_keep >= keep * 1.04) {
				continue;
			}
			float h_size = hash(cell + vec2(37.0, 3.0));
			float h_tall = hash(cell + vec2(5.0, 11.0));
			float h_sp = hash(cell + vec2(53.0, 29.0));
			bool is_conifer = h_sp < conifer_share;
			bool is_scrub = h_keep > keep * 0.74 && density < 0.44;
			float r = mix(0.30, 0.66, pow(h_size, 0.85));
			if (is_conifer) {
				r *= 0.80;
			}
			if (is_scrub) {
				r *= 0.72;
			}
			vec2 center = cell + 0.16 + 0.68 * hash2(cell + vec2(13.0, 41.0));
			vec2 rel = (p - center) / r;
			float d2 = dot(rel, rel);
			if (d2 >= 1.25) {
				continue;
			}
			float ang_lobe = ((rel.x * rel.x - rel.y * rel.y) * (h_tall - 0.5) + 2.0 * rel.x * rel.y * (h_size - 0.5)) * 0.14;
			float dn = sqrt(d2) + (lobe_n - 0.5) * (is_conifer ? 0.26 : 0.20) + ang_lobe;
			if (dn < 1.0) {
				float shape = is_conifer
					? pow(max(1.0 - dn, 0.0), 0.78)
					: pow(max(1.0 - dn * dn, 0.0), 0.48);
				float tree_h = (is_scrub ? 0.28 : mix(0.48, 1.0, h_tall)) * edge_h * tall_scale * (is_conifer ? 1.14 : 1.0);
				float h = tree_h * shape * (0.85 + 0.15 * lobe_n);
				best_h = max(best_h, h);
			}
		}
	}
	return best_h;
}

// Same crown layer evaluated once at the raymarch hit point to recover the winning tree's species & tone hash.
// Returns vec4(height, species_hash, tone_hash, is_conifer_flag).
vec4 crown_layer_info(vec2 xz, mat2 rot, float freq, float density, float conifer_share, vec2 warp_n, float lobe_n, float tall_scale) {
	vec2 p = (rot * xz) * freq + (warp_n - 0.5) * 0.42;
	vec2 base = floor(p - 0.5);
	vec4 best = vec4(0.0, 0.5, 0.5, 0.0);
	float keep = smoothstep(0.12, 0.56, density);
	if (keep <= 0.001) {
		return best;
	}
	float edge_h = mix(0.42, 1.0, smoothstep(0.16, 0.62, density));
	for (int j = 0; j < 2; j++) {
		for (int i = 0; i < 2; i++) {
			vec2 cell = base + vec2(float(i), float(j));
			float h_keep = hash(cell + vec2(91.0, 7.0));
			if (h_keep >= keep * 1.04) {
				continue;
			}
			float h_size = hash(cell + vec2(37.0, 3.0));
			float h_tall = hash(cell + vec2(5.0, 11.0));
			float h_sp = hash(cell + vec2(53.0, 29.0));
			bool is_conifer = h_sp < conifer_share;
			bool is_scrub = h_keep > keep * 0.74 && density < 0.44;
			float r = mix(0.30, 0.66, pow(h_size, 0.85));
			if (is_conifer) {
				r *= 0.80;
			}
			if (is_scrub) {
				r *= 0.72;
			}
			vec2 center = cell + 0.16 + 0.68 * hash2(cell + vec2(13.0, 41.0));
			vec2 rel = (p - center) / r;
			float d2 = dot(rel, rel);
			if (d2 >= 1.25) {
				continue;
			}
			float ang_lobe = ((rel.x * rel.x - rel.y * rel.y) * (h_tall - 0.5) + 2.0 * rel.x * rel.y * (h_size - 0.5)) * 0.14;
			float dn = sqrt(d2) + (lobe_n - 0.5) * (is_conifer ? 0.26 : 0.20) + ang_lobe;
			if (dn < 1.0) {
				float shape = is_conifer
					? pow(max(1.0 - dn, 0.0), 0.78)
					: pow(max(1.0 - dn * dn, 0.0), 0.48);
				float tree_h = (is_scrub ? 0.28 : mix(0.48, 1.0, h_tall)) * edge_h * tall_scale * (is_conifer ? 1.14 : 1.0);
				float h = tree_h * shape * (0.85 + 0.15 * lobe_n);
				if (h > best.x) {
					float h_tone = hash(cell + vec2(71.0, 19.0));
					best = vec4(h, h_sp, h_tone, is_conifer ? 1.0 : (is_scrub ? -1.0 : 0.0));
				}
			}
		}
	}
	return best;
}

// Multi-scale 3D canopy height [0, 0.98] at world `xz`, smoothly band-limited by `footprint` so crowns never alias
// into streaks at mid zoom. Uses two incommensurate rotated layers per active scale (~2.15x octaves) for wide crown
// size variety and smooth zoom transitions.
float canopy_height_at(vec2 xz, vec2 cov, float footprint, float land_ok, float t_fc, float t_cg) {
	float density = forest_density_from(cov.r, xz, footprint, land_ok);
	if (density <= 0.12) {
		return 0.0;
	}
	vec4 stand_n = noise4(xz, 2.8);
	vec4 mid_n = noise4(xz, 9.0);
	vec4 fine_n = noise4(xz, 28.0);
	float local_con = clamp(cov.g + 0.28 * (stand_n.r - 0.5) + 0.16 * (mid_n.g - 0.5), 0.0, 1.0);
	// Broad rolling canopy swell so dense woodland undulates like real stands rather than a flat ceiling.
	float swell = 0.78 + 0.22 * (0.6 * stand_n.b + 0.4 * mid_n.a);
	float h_fine = 0.0;
	if (t_fc < 0.99) {
		float fa = crown_layer_h(xz, ROT_A, 18.0, density, local_con, mid_n.rg, fine_n.r, 0.96);
		float fb = crown_layer_h(xz + vec2(1.73, -0.91), ROT_B, 26.2, density, local_con, mid_n.ba, fine_n.g, 0.76);
		h_fine = max(fa, fb);
	}
	float h_clump = 0.0;
	if (t_fc > 0.01 && t_cg < 0.99) {
		float ca = crown_layer_h(xz + vec2(-0.53, 1.19), ROT_B, 8.2, density, local_con, stand_n.rg, mid_n.r, 0.94);
		float cb = crown_layer_h(xz + vec2(2.41, 0.37), ROT_C, 12.0, density, local_con, stand_n.ba, mid_n.g, 0.76);
		h_clump = max(ca, cb);
	}
	float h_grove = 0.0;
	if (t_cg > 0.01) {
		vec4 low_n = noise4(xz, 1.1);
		float ga = crown_layer_h(xz + vec2(0.83, -1.47), ROT_C, 3.5, density, local_con, low_n.rg, stand_n.r, 0.92);
		float gb = crown_layer_h(xz + vec2(-1.91, 0.61), ROT_A, 5.1, density, local_con, low_n.ba, stand_n.g, 0.76);
		h_grove = max(ga, gb);
	}
	float h = mix(mix(h_fine, h_clump, t_fc), h_grove, t_cg) * swell;
	return min(h, 0.98);
}

// Winning crown metadata at the raymarched hit point (evaluated once per forested pixel).
vec4 canopy_info_at(vec2 xz, vec2 cov, float footprint, float land_ok, float t_fc, float t_cg) {
	float density = forest_density_from(cov.r, xz, footprint, land_ok);
	vec4 stand_n = noise4(xz, 2.8);
	vec4 mid_n = noise4(xz, 9.0);
	vec4 fine_n = noise4(xz, 28.0);
	float local_con = clamp(cov.g + 0.28 * (stand_n.r - 0.5) + 0.16 * (mid_n.g - 0.5), 0.0, 1.0);
	vec4 info_fine = vec4(0.0, 0.5, 0.5, 0.0);
	if (t_fc < 0.99) {
		vec4 fa = crown_layer_info(xz, ROT_A, 18.0, density, local_con, mid_n.rg, fine_n.r, 0.96);
		vec4 fb = crown_layer_info(xz + vec2(1.73, -0.91), ROT_B, 26.2, density, local_con, mid_n.ba, fine_n.g, 0.76);
		info_fine = fa.x >= fb.x ? fa : fb;
	}
	vec4 info_clump = vec4(0.0, 0.5, 0.5, 0.0);
	if (t_fc > 0.01 && t_cg < 0.99) {
		vec4 ca = crown_layer_info(xz + vec2(-0.53, 1.19), ROT_B, 8.2, density, local_con, stand_n.rg, mid_n.r, 0.94);
		vec4 cb = crown_layer_info(xz + vec2(2.41, 0.37), ROT_C, 12.0, density, local_con, stand_n.ba, mid_n.g, 0.76);
		info_clump = ca.x >= cb.x ? ca : cb;
	}
	vec4 info_grove = vec4(0.0, 0.5, 0.5, 0.0);
	if (t_cg > 0.01) {
		vec4 low_n = noise4(xz, 1.1);
		vec4 ga = crown_layer_info(xz + vec2(0.83, -1.47), ROT_C, 3.5, density, local_con, low_n.rg, stand_n.r, 0.92);
		vec4 gb = crown_layer_info(xz + vec2(-1.91, 0.61), ROT_A, 5.1, density, local_con, low_n.ba, stand_n.g, 0.76);
		info_grove = ga.x >= gb.x ? ga : gb;
	}
	if (t_cg >= 0.5) {
		return info_grove;
	}
	return t_fc < 0.5 ? info_fine : info_clump;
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
	if (grain_shown > 0.0) {
		base *= mix(vec3(1.0), grain(map_xz, clamp(0.3 * bare + 0.4 * (fine.a - 0.3), 0.0, 1.0)), 0.6 * grain_shown);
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

	// Forests: standing 3D raymarched canopy up close and at mid zoom (varied crown sizes, broadleaf domes and
	// conifer spires, species mosaic, natural canopy gaps, scrub & pioneer ecotone, self-shadowing and cast shadows);
	// domain-warped, smoothed cover with macro relief shading at far zoom so texel steps never appear.
	float land_ok = smoothstep(0.03, 0.14, d) * (1.0 - beach * 0.85) * (1.0 - rocky * 0.6);
	vec2 cov_smooth = warped_cover_smooth(map_xz, footprint);
	float macro_density = forest_density_from(cov_smooth.r, map_xz, footprint, land_ok);
	float conifers = cov_smooth.g;

	// Seasonal broadleaf tint (bare russet-grey in winter, fresh green in April, deep green in summer, russet in autumn)
	// plus Mediterranean evergreens (holm oak, maritime pine, macchia) that keep their green south of the Apennines.
	vec3 season_tint = pow(season_leaf(), vec3(2.2));
	vec3 dec_leaf = broadleaf * season_tint;
	vec3 evg_leaf = broadleaf * vec3(0.76, 0.88, 0.72);
	float med_evergreen = 0.48 * (1.0 - smoothstep(40.5, 44.5, lat));
	vec3 sun_dir = normalize(SUN);

	// Macro (far-zoom) woodland look: stand-level species patches, NW sunlit rim and SE cast shadow, no square steps.
	vec4 stand_far = noise4(map_xz, 1.3);
	vec4 stand_mid = noise4(map_xz, 4.2);
	float stand_mix = clamp(0.55 * stand_far.r + 0.45 * stand_mid.g, 0.0, 1.0);
	float macro_con = clamp(conifers + 0.24 * (stand_far.g - 0.5), 0.0, 1.0);
	vec3 macro_broad = mix(dec_leaf, evg_leaf, med_evergreen) * mix(vec3(0.84, 0.90, 0.80), vec3(1.16, 1.14, 0.88), stand_mix);
	vec3 macro_con_col = needleleaf * mix(vec3(0.74, 0.88, 0.84), vec3(1.12, 1.08, 0.86), stand_far.b);
	vec3 macro_tree = mix(mix(base, macro_broad, 0.65), macro_con_col, clamp(macro_con * 0.85, 0.0, 0.92));
	// Subtle 3D thickness at far zoom: NW woodland border catches warm sun, SE ground receives a grounded cast shadow.
	float far_step = max(0.20, footprint * 0.8);
	vec2 cov_sun = warped_cover_fast(map_xz + sun_dir.xz * far_step, footprint);
	float dens_sun = forest_density_from(cov_sun.r, map_xz + sun_dir.xz * far_step, footprint, land_ok);
	float macro_mass = smoothstep(0.20, 0.58, macro_density);
	float macro_mass_sun = smoothstep(0.20, 0.58, dens_sun);
	float macro_rim = clamp((macro_mass - macro_mass_sun) * 1.6, -0.35, 0.35);
	float macro_cast = clamp(macro_mass_sun - macro_mass, 0.0, 1.0);
	vec3 macro_ground = base * light * (1.0 - 0.22 * macro_cast);
	vec3 macro_canopy = macro_tree * (0.64 + 0.24 * stand_mid.r + 0.28 * macro_rim) * light;
	// Scrub transition tint at far zoom around woodland margins.
	float macro_scrub = smoothstep(0.10, 0.28, macro_density) * (1.0 - macro_mass);
	macro_ground = mix(macro_ground, mix(base, macro_tree, 0.35) * light * 0.90, macro_scrub * 0.65);
	vec3 macro_land = mix(macro_ground, macro_canopy, macro_mass);

	// Close & mid-zoom true 3D raymarched canopy.
	float detail_on = 1.0 - smoothstep(0.10, 0.24, footprint);
	vec3 land_color = macro_land;
	float canopy_hit_h = 0.0;
	if (detail_on > 0.005 && land_ok > 0.01) {
		float t_fc = smoothstep(0.010, 0.028, footprint);
		float t_cg = smoothstep(0.038, 0.095, footprint);
		// Keep crown height proportional to active crown scale (~0.86 height-to-diameter) across every zoom so
		// broadleaf crowns read as plump, sculptural 3D domes (and conifers as tall spires) without bristliness.
		float active_freq = mix(mix(20.0, 9.2, t_fc), 4.0, t_cg);
		float canopy_H = clamp(0.86 / active_freq, 0.043, 0.165);
		float parallax_on = 1.0 - smoothstep(0.09, 0.22, footprint);

		// Upward view ray toward camera, corrected for local raised relief slope so trees stand vertically (+Y).
		vec3 to_eye = normalize(CAMERA_POSITION_WORLD - world_pos);
		float re = max(relief_cell, 0.5);
		float rx = (ground_height(map_xz + vec2(re, 0.0), 0.0) - ground_height(map_xz - vec2(re, 0.0), 0.0)) / (2.0 * re);
		float rz = (ground_height(map_xz + vec2(0.0, re), 0.0) - ground_height(map_xz - vec2(0.0, re), 0.0)) / (2.0 * re);
		float slope_denom = max(to_eye.y - dot(vec2(rx, rz), to_eye.xz), 0.42);
		vec2 ray_span = (to_eye.xz / slope_denom) * canopy_H * parallax_on;
		float span_len = length(ray_span);
		if (span_len > canopy_H * 1.65) {
			ray_span *= (canopy_H * 1.65) / span_len;
		}
		vec2 sun_span = (sun_dir.xz / sun_dir.y) * canopy_H;

		// Conservative early-out + endpoints for linear cover interpolation during the raymarch.
		vec2 cov_ahead = warped_cover_fast(map_xz + ray_span, footprint);
		vec2 cov_toward_sun = warped_cover_fast(map_xz + sun_span * 0.75, footprint);
		float env = max(cov_smooth.r, max(cov_ahead.r, cov_toward_sun.r));

		if (env > 0.04) {
			bool hit = false;
			float hit_t = 0.0;
			float lo = 0.0;
			float hi = 1.0;
			if (parallax_on > 0.01) {
				const int STEPS = 10;
				float prev_t = 1.0;
				for (int s = 1; s <= STEPS; s++) {
					float t = 1.0 - float(s) / float(STEPS);
					vec2 cov_t = mix(cov_smooth, cov_ahead, t);
					float h = canopy_height_at(map_xz + ray_span * t, cov_t, footprint, land_ok, t_fc, t_cg);
					if (h > max(t, 0.02)) {
						lo = t;
						hi = prev_t;
						hit = true;
						break;
					}
					prev_t = t;
				}
				if (hit) {
					for (int b = 0; b < 3; b++) {
						float mid = 0.5 * (lo + hi);
						vec2 cov_m = mix(cov_smooth, cov_ahead, mid);
						float hm = canopy_height_at(map_xz + ray_span * mid, cov_m, footprint, land_ok, t_fc, t_cg);
						if (hm > max(mid, 0.02)) {
							lo = mid;
						} else {
							hi = mid;
						}
					}
					hit_t = 0.5 * (lo + hi);
				}
			} else {
				float h0 = canopy_height_at(map_xz, cov_smooth, footprint, land_ok, t_fc, t_cg);
				if (h0 > 0.02) {
					hit = true;
					hit_t = h0;
				}
			}

			// Compute shadowed ground/understory whenever no crown is hit, or on grazing low bush rims for soft AA.
			float crown_alpha = hit ? smoothstep(0.02, 0.09, hit_t) : 0.0;
			vec3 ground_col = vec3(0.0);
			if (crown_alpha < 0.99) {
				vec2 cov_g1 = mix(cov_smooth, cov_toward_sun, 0.37);
				float g_sun1 = canopy_height_at(map_xz + sun_span * 0.28, cov_g1, footprint, land_ok, t_fc, t_cg);
				float g_sun2 = canopy_height_at(map_xz + sun_span * 0.68, cov_toward_sun, footprint, land_ok, t_fc, t_cg);
				float g_occ = max(smoothstep(0.08, 0.34, g_sun1) * 0.64, smoothstep(0.26, 0.62, g_sun2) * 0.48);
				float in_woods = smoothstep(0.34, 0.62, macro_density);
				vec4 scrub_n = noise4(map_xz, 18.0);
				float scrub_patch = smoothstep(0.10, 0.36, macro_density) * (1.0 - in_woods)
					* smoothstep(0.34, 0.72, 0.6 * scrub_n.r + 0.4 * broad.g);
				vec3 scrub_col = mix(base, mix(base * 0.76, understory * 1.9, 0.45), scrub_patch * 0.75);
				vec3 floor_col = mix(scrub_col, mix(base * 0.48, understory * 1.2, 0.65), in_woods);
				vec3 cast_tint = mix(vec3(1.0), vec3(0.46, 0.52, 0.58), g_occ);
				ground_col = floor_col * light * cast_tint * (1.0 - 0.26 * in_woods);
			}

			vec3 near_land = ground_col;
			if (hit) {
				canopy_hit_h = hit_t * crown_alpha;
				vec2 hit_xz = map_xz + ray_span * hit_t;
				vec2 cov_hit = mix(cov_smooth, cov_ahead, hit_t);
				vec4 info = canopy_info_at(hit_xz, cov_hit, footprint, land_ok, t_fc, t_cg);
				// Crisp 3D canopy normal via 2-tap forward difference from hit_t + fine leafy foliage micro-relief.
				float dn_eps = 0.14 / active_freq;
				float h_center = canopy_height_at(hit_xz, cov_hit, footprint, land_ok, t_fc, t_cg);
				float hx_c = canopy_height_at(hit_xz + vec2(dn_eps, 0.0), cov_hit, footprint, land_ok, t_fc, t_cg) - h_center;
				float hz_c = canopy_height_at(hit_xz + vec2(0.0, dn_eps), cov_hit, footprint, land_ok, t_fc, t_cg) - h_center;
				vec3 crown_n = normalize(vec3(-hx_c * canopy_H * 1.55, dn_eps, -hz_c * canopy_H * 1.55));
				vec4 leaf_bump = noise4(hit_xz, 44.0);
				float micro_fade = 1.0 - smoothstep(0.015, 0.06, footprint);
				crown_n = normalize(crown_n + vec3(leaf_bump.r - 0.5, 0.0, leaf_bump.g - 0.5) * 0.52 * micro_fade);

				// 2-tap sun self-shadowing: taller emergent crowns cast cool shadows across shorter neighbors.
				vec2 cov_s1 = mix(cov_hit, cov_toward_sun, 0.4);
				float h_sun1 = canopy_height_at(hit_xz + sun_span * 0.30, cov_s1, footprint, land_ok, t_fc, t_cg);
				float h_sun2 = canopy_height_at(hit_xz + sun_span * 0.68, cov_toward_sun, footprint, land_ok, t_fc, t_cg);
				float occ1 = smoothstep(0.0, 0.22, h_sun1 - (hit_t + 0.22));
				float occ2 = smoothstep(0.0, 0.28, h_sun2 - (hit_t + 0.54));
				float self_shadow = 1.0 - max(occ1 * 0.72, occ2 * 0.54);

				// Species & individual crown color (oak/chestnut, beech, birch/ash, spruce, fir, pine, scrub).
				vec4 sp_stand = noise4(hit_xz, 2.8);
				float sp_id = info.y;
				float tone_id = info.z;
				bool is_conifer = info.w > 0.5;
				bool is_scrub = info.w < -0.5;
				vec3 crown_albedo;
				if (is_conifer) {
					// Norway spruce (deep blue-green) -> silver fir -> warmer Scots/maritime pine.
					vec3 spruce = needleleaf * vec3(0.66, 0.86, 0.84);
					vec3 pine = needleleaf * vec3(1.20, 1.14, 0.82);
					crown_albedo = mix(spruce, pine, clamp(0.62 * tone_id + 0.38 * sp_stand.g, 0.0, 1.0));
				} else if (is_scrub) {
					// Low woody scrub / macchia / bramble: grounded olive-ochre blending into the local soil.
					vec3 brush = mix(dec_leaf, evg_leaf, max(med_evergreen, 0.45)) * vec3(0.95, 0.92, 0.78);
					crown_albedo = mix(base * 0.82, brush, 0.58 + 0.2 * tone_id);
				} else {
					bool is_evg = sp_id < med_evergreen;
					vec3 oak = (is_evg ? evg_leaf : dec_leaf) * vec3(0.76, 0.84, 0.74);
					vec3 beech = (is_evg ? evg_leaf : dec_leaf) * vec3(1.05, 1.12, 0.86);
					vec3 birch = (is_evg ? evg_leaf : dec_leaf) * vec3(1.30, 1.26, 0.88);
					vec3 sp_col = tone_id < 0.52
						? mix(oak, beech, tone_id / 0.52)
						: mix(beech, birch, (tone_id - 0.52) / 0.48);
					// Stand-level hue drift so whole woodland patches vary organically across hillsides.
					sp_col *= 0.83 + 0.34 * sp_stand.b;
					crown_albedo = mix(base, sp_col, 0.70);
				}
				// Leaf-cluster dappled micro-variation on each crown.
				crown_albedo *= 0.88 + 0.24 * leaf_bump.b;

				// Warm sunlight + cool sky fill + depth-in-canopy ambient occlusion (dark crevices, sunlit emergent tops).
				float ndl = clamp((dot(crown_n, sun_dir) + 0.24) / 1.24, 0.0, 1.0);
				float ao_floor = mix(0.32, 0.40, t_cg);
				float canopy_ao = mix(ao_floor, 1.08, pow(clamp(hit_t, 0.0, 1.0), 0.60));
				vec3 crown_light = (vec3(1.08, 0.98, 0.82) * ndl * self_shadow * 1.12
					+ vec3(0.35, 0.43, 0.53) * (0.45 + 0.55 * crown_n.y) * 0.80) * canopy_ao;
				// Keep most of the mountain's macro lighting so forested ridges and valleys stay clearly sculpted.
				float mtn_light = mix(light / 0.865, 1.0, 0.22);
				vec3 lit_crown = crown_albedo * crown_light * mtn_light;
				near_land = mix(ground_col, lit_crown, crown_alpha);
			}
			land_color = mix(macro_land, near_land, detail_on);
		}
	}

	// Snow on ground and dusted over winter forest crowns (tall dark crowns & shaded crevices peek through).
	float snow_cover = snowy * mix(0.92, 0.55 + 0.32 * smoothstep(0.25, 0.85, canopy_hit_h), step(0.01, canopy_hit_h));
	land_color = mix(land_color, snow * (0.5 + 0.42 * sun) * mix(1.0, occlusion, 0.5), snow_cover);
	// Occupied land's stripes, what's picked and where an army can't march (land_color.gdshaderinc).
	land_color = dress_land(map_xz, land_color, sun, footprint);

	// Water: lighter in the shallows and along the coast, waves, foam at the shore.
	// The depth a little blurred (its texels are four map pixels), so the shelf's edge is soft.
	float depth_lod = log2(max(footprint / 4.0, 1.0)) + 1.0;
	float depth = max(pow(textureLod(depth_map, uv, depth_lod).r, 2.0) * 6000.0, -d * 25.0);
	vec3 water = mix(shallow_water, deep_water, pow(smoothstep(0.0, 4000.0, depth), 0.6));
	water = mix(water, coastal_water, (1.0 - smoothstep(0.0, 1.2, -d)) * 0.45 * (1.0 - smoothstep(20.0, 200.0, depth)));
	vec2 drift = clock * vec2(0.004, 0.0025);
	vec4 w1 = texture(noise_map, map_xz * 6.0 / NOISE_PX + drift);
	vec4 w2 = texture(noise_map, map_xz * 15.0 / NOISE_PX - drift * 1.7);
	float waves_shown = 1.0 - smoothstep(0.04, 0.2, footprint);
	vec3 wn = normalize(vec3((w1.r - 0.5) + 0.5 * (w2.g - 0.5), 3.0, (w1.b - 0.5) + 0.5 * (w2.a - 0.5)));
	water *= 0.95 + 0.12 * dot(wn.xz, vec2(0.7, 0.7)) * waves_shown;
	float foam = (1.0 - smoothstep(0.0, 0.12 + footprint, -d)) * (1.0 - smoothstep(0.1, 0.4, footprint)) * (0.6 + 0.4 * w2.r);
	water = mix(water, vec3(0.78, 0.83, 0.8), foam * 0.18 * smoothstep(0.35, 0.65, w2.r + 0.3 * w1.g));

	vec3 color = mix(water, land_color, land);
	// Haze with distance, once the camera tilts enough to see far.
	float far = length(VERTEX) / max(CAMERA_POSITION_WORLD.y, 1.0);
	color = mix(color, haze, smoothstep(1.4, 4.0, far) * 0.55);
	ALBEDO = color;
}
