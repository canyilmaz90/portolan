// Compact regional town clusters (settlements.gd, crates/mapmesh/src/clusters.rs): tightly packed irregular
// buildings sized by county population, with regional roof silhouettes and colours. Stands level on ground_height
// at each building's center (CUSTOM0.xy) with wall footings carried down into slopes. Marked in stencil 2 so
// border bands and flat-map fills keep off them. Seats with a built town (CUSTOM0.z >= 0) hand over smoothly
// without a pop as the camera descends.
shader_type spatial;
render_mode unshaded, cull_back;
stencil_mode write, compare_always, 2;

#include "res://map/terrain.gdshaderinc"

uniform sampler2D built_fade : filter_nearest;
uniform sampler2D noise_map : filter_linear_mipmap, repeat_enable;
uniform vec3 haze : source_color = vec3(0.7, 0.76, 0.82);
uniform float fade = 1.0;
uniform float camera_height = 100.0;

varying vec3 tint;
varying vec3 world_normal;
varying vec2 map_xz;
varying float roof_kind;
varying float v_vis;

const vec3 SUN = vec3(-0.55, 0.68, -0.48);
const vec3 SUNLIGHT = vec3(1.0, 0.92, 0.78);
const vec3 SKYLIGHT = vec3(0.4, 0.48, 0.62);
const vec3 BOUNCE = vec3(0.36, 0.31, 0.25);

void vertex() {
	vec2 foot = CUSTOM0.xy;
	float level = ground_height(foot, 0.0);
	float standing_on = level;
	if (VERTEX.y <= 0.0) {
		standing_on = min(level, ground_height(VERTEX.xz, 0.0) - 0.002);
	}
	float cluster_vis = fade;
	if (CUSTOM0.z >= -0.5) {
		int slot = int(CUSTOM0.z + 0.5);
		float ready = texelFetch(built_fade, ivec2(slot % 128, slot / 128), 0).r;
		float dist = length(CAMERA_POSITION_WORLD - vec3(foot.x, level, foot.y));
		float handover = max(smoothstep(46.0, 58.0, camera_height), smoothstep(64.0, 80.0, dist));
		cluster_vis *= mix(1.0, smoothstep(0.0, 0.55, handover), ready);
	}
	v_vis = cluster_vis;
	VERTEX.y = standing_on + VERTEX.y * cluster_vis;
	tint = COLOR.rgb;
	roof_kind = COLOR.a;
	world_normal = normalize(NORMAL);
	map_xz = VERTEX.xz;
}

void fragment() {
	if (v_vis <= 0.005) {
		discard;
	}
	bool flat_map = map_mode != MODE_TERRAIN;
	vec3 n = normalize(world_normal);
	vec3 sun_way = normalize(SUN);
	float sun = max(dot(n, sun_way), 0.0);
	vec3 sky = flat_map ? vec3(0.54, 0.50, 0.43) : SKYLIGHT;
	vec3 bounce = flat_map ? vec3(0.44, 0.39, 0.31) : BOUNCE;
	vec3 light = SUNLIGHT * sun * (flat_map ? 0.88 : 1.02) + mix(bounce, sky, n.y * 0.5 + 0.5) * 0.92;
	float grain = 0.92 + 0.16 * texture(noise_map, map_xz * 1.8).r;
	vec3 lit = tint * mix(1.0, grain, roof_kind * 0.65) * light;
	if (flat_map) {
		lit = mix(lit, vec3(0.78, 0.72, 0.60) * tint, 0.14);
	} else {
		float far = length(VERTEX) / max(camera_height, 1.0);
		lit = mix(lit, haze, smoothstep(1.4, 4.0, far) * 0.55);
	}
	ALBEDO = lit;
}
