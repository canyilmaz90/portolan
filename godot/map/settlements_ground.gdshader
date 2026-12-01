// Soft irregular ground-hug apron under compact town clusters (settlements.gd): darkens the terrain's own earth
// into alley/courtyard shade beneath packed roofs so clusters feel grounded rather than pasted on. Keeps off
// standing buildings (stencil 2) and water (coast_dist).
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled, depth_test_disabled, blend_mix;
stencil_mode read, compare_greater, 2;

#include "res://map/terrain.gdshaderinc"
#include "res://map/behind.gdshaderinc"
#include "res://map/coast.gdshaderinc"

uniform sampler2D built_fade : filter_nearest;
uniform vec3 haze : source_color = vec3(0.7, 0.76, 0.82);
uniform float fade = 1.0;
uniform float camera_height = 100.0;

varying vec2 map_xz;
varying float edge_alpha;
varying float v_vis;

void vertex() {
	VERTEX.y = ground_height(VERTEX.xz, 0.0);
	map_xz = VERTEX.xz;
	edge_alpha = COLOR.a;
	float cluster_vis = fade;
	if (CUSTOM0.z >= -0.5) {
		int slot = int(CUSTOM0.z + 0.5);
		float ready = texelFetch(built_fade, ivec2(slot % 128, slot / 128), 0).r;
		float dist = length(CAMERA_POSITION_WORLD - vec3(CUSTOM0.x, VERTEX.y, CUSTOM0.y));
		float handover = max(smoothstep(46.0, 58.0, camera_height), smoothstep(64.0, 80.0, dist));
		cluster_vis *= mix(1.0, smoothstep(0.0, 0.55, handover), ready);
	}
	v_vis = cluster_vis;
}

void fragment() {
	if (v_vis <= 0.005 || behind_ground(SCREEN_UV, VERTEX, INV_PROJECTION_MATRIX)) {
		discard;
	}
	bool flat_map = map_mode != MODE_TERRAIN;
	float shore = coast_dist(map_xz, map_size, length(fwidth(map_xz)));
	float on_land = smoothstep(0.04, 0.25, shore);
	vec3 col = flat_map ? vec3(0.18, 0.12, 0.08) : vec3(0.08, 0.06, 0.04);
	if (!flat_map) {
		float far = length(VERTEX) / max(camera_height, 1.0);
		col = mix(col, haze, smoothstep(1.4, 4.0, far) * 0.45);
	}
	ALBEDO = col;
	ALPHA = edge_alpha * (flat_map ? 0.28 : 0.42) * v_vis * on_land;
}
