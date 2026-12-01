// Trodden ground under compact town clusters (settlements.gd): uses the land's own colour and soil grain cleared
// into subtle warm beaten earth (paler cobble/earth in the central square), fading softly into the surrounding
// grass, fields, or forest canopy. Keeps off standing buildings (stencil 2) and water (coast_dist).
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled, depth_test_disabled, blend_mix;
stencil_mode read, compare_greater, 2;

#include "res://map/land_color.gdshaderinc"
#include "res://map/behind.gdshaderinc"
#include "res://map/coast.gdshaderinc"

uniform float fade = 1.0;
uniform float camera_height = 100.0;

varying vec2 map_xz;
varying float edge_alpha;
varying float v_square;
varying float v_vis;

void vertex() {
	VERTEX.y = ground_height(VERTEX.xz, 0.0);
	map_xz = VERTEX.xz;
	edge_alpha = COLOR.a;
	v_square = COLOR.r;
	float cluster_vis = fade;
	if (CUSTOM0.z > 0.5) {
		cluster_vis *= smoothstep(70.0, 84.0, camera_height);
	}
	v_vis = cluster_vis;
}

void fragment() {
	if (v_vis <= 0.005 || map_mode != MODE_TERRAIN || behind_ground(SCREEN_UV, VERTEX, INV_PROJECTION_MATRIX)) {
		discard;
	}
	float footprint = length(fwidth(map_xz));
	float shore = coast_dist(map_xz, map_size, footprint);
	float on_land = smoothstep(0.05, 0.28, shore);
	vec3 plain = land_color(map_xz, footprint);
	vec4 n_edge = noise4(map_xz, 64.0);
	vec4 n_fine = noise4(map_xz, 192.0);
	// Subtle trodden earth from the surrounding land's colour, with soil texture up close.
	vec3 earth = mix(plain * vec3(1.10, 0.98, 0.80), vec3(0.24, 0.19, 0.13), 0.36);
	if (footprint < 0.045) {
		float earth_tex = texture(soil, map_xz / 0.42).r;
		earth *= 0.86 + 0.28 * earth_tex;
	}
	vec3 square_col = mix(earth, vec3(0.38, 0.33, 0.26), 0.55);
	vec3 col = mix(earth, square_col, v_square) * (0.93 + 0.14 * n_fine.r) * 0.78;
	col = land_haze(col, VERTEX, CAMERA_POSITION_WORLD.y);
	// High-frequency irregular edge breakup so the trodden ground melts naturally into grass and trees.
	float breakup = 0.44 * (n_edge.g - 0.5) + 0.24 * (n_fine.b - 0.5);
	float soft = smoothstep(0.08, 0.74, edge_alpha + breakup * (1.0 - 0.40 * edge_alpha));
	ALBEDO = col;
	ALPHA = soft * 0.64 * v_vis * on_land;
}
