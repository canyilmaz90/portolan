// The shadows of what stands in a port city, on the ground: city.gdshader's mesh again, each vertex carried along
// the sun's rays down to the ground it stands over. One coat a pixel, and never on what stands (both through the
// stencil, which city.gdshader marks); the ground never hides them, as it never hides a border.
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled, depth_test_disabled, blend_mix;
stencil_mode read, write, compare_greater, 2;

#include "res://map/terrain.gdshaderinc"
#include "res://map/behind.gdshaderinc"
#include "res://map/coast.gdshaderinc"

uniform float fade = 1.0;
uniform vec3 dark : source_color = vec3(0.06, 0.07, 0.11);
uniform float strength = 0.4;
// Only its faces toward the sun cast (for closed solids, as a town's houses: their shadow is the same, at half the
// faces to draw).
uniform bool sunward_only = false;

varying float made_of;
varying vec2 map_xz;
varying float hide_flat;

const vec3 SUN = vec3(-0.55, 0.68, -0.48);

void vertex() {
	vec3 sun = normalize(SUN);
	float height = max(VERTEX.y, 0.0) * fade;
	VERTEX.xz -= sun.xz * (height / sun.y);
	VERTEX.y = ground_height(VERTEX.xz, 0.0);
	map_xz = VERTEX.xz;
	made_of = COLOR.a;
	hide_flat = (CUSTOM0.w > 1.5 || CUSTOM0.w < -0.5) ? 1.0 : 0.0;
	// Godot takes POSITION as written once a shader writes it anywhere: written for every vertex.
	POSITION = PROJECTION_MATRIX * (MODELVIEW_MATRIX * vec4(VERTEX, 1.0));
	if (sunward_only && dot(NORMAL, sun) < 0.0) {
		// Outside the view: a face of these is not drawn at all.
		POSITION = vec4(2.0, 2.0, 2.0, 1.0);
	}
}

void fragment() {
	bool flat_map = map_mode != MODE_TERRAIN;
	if ((flat_map && hide_flat > 0.5) || behind_ground(SCREEN_UV, VERTEX, INV_PROJECTION_MATRIX)) {
		discard;
	}
	// A battlement's gaps let the light through.
	if (int(made_of * 10.0 + 0.5) == 3 && UV.y > 1.0 && fract(UV.x) < 0.5) {
		discard;
	}
	ALBEDO = flat_map ? vec3(0.16, 0.11, 0.08) : dark;
	float shore = coast_dist(map_xz, map_size, length(fwidth(map_xz)));
	ALPHA = strength * (flat_map ? 0.65 : 1.0) * fade * smoothstep(0.1, 0.9, shore);
}
