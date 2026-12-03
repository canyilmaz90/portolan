// The skirt of contact shade round the feet of what stands in a port city, as the painters of the time grounded
// a house (Jacopo de' Barbari's Venice of 1500 gives every wall a dark line of shade at its foot): the footprint of
// city.gdshader's mesh, widened where a wall stands, lying over the ground with the sun left out, and not over what
// stands (the stencil, which city.gdshader marks). Several of these, each wider and fainter, are laid one over
// another (they don't write the stencil), so the darkening is soft, deepest at the foot.
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled, depth_test_disabled, blend_mix;
stencil_mode read, compare_greater, 2;

#include "res://map/terrain.gdshaderinc"
#include "res://map/behind.gdshaderinc"
#include "res://map/coast.gdshaderinc"

uniform float fade = 1.0;
uniform vec3 dark : source_color = vec3(0.06, 0.07, 0.11);
uniform float strength = 0.12;
uniform float skirt = 0.3;

varying float made_of;
varying vec2 map_xz;
varying float hide_flat;

void vertex() {
	// No sun: a strip along the foot of each wall, `skirt` (map pixels) wide, out from it: its foot's corners carried
	// out, its top's laid down on its foot. Several of these, each wider and fainter, lie over one another (no stencil
	// write) and make the darkening soft, deepest at the foot. What is not a wall standing on the ground (a roof, a
	// top, a wall higher up) lies under what stands and is left out, so it costs nothing.
	bool wall = abs(NORMAL.y) < 0.1;
	if (VERTEX.y < 1e-6) {
		VERTEX.xz += normalize(NORMAL.xz + vec2(0.0001)) * skirt;
	}
	VERTEX.y = ground_height(VERTEX.xz, 0.0);
	map_xz = VERTEX.xz;
	made_of = COLOR.a;
	hide_flat = (CUSTOM0.w > 1.5 || CUSTOM0.w < -0.5) ? 1.0 : 0.0;
	// Godot takes POSITION as written once a shader writes it anywhere: written for every vertex.
	POSITION = PROJECTION_MATRIX * (MODELVIEW_MATRIX * vec4(VERTEX, 1.0));
	if (!wall) {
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
	ALPHA = strength * (flat_map ? 0.75 : 1.0) * fade * smoothstep(0.1, 0.9, shore);
}
