// The skirt of contact shade round the feet of what stands in a port city, as the painters of the time grounded
// a house (Jacopo de' Barbari's Venice of 1500 gives every wall a dark line of shade at its foot): the footprint of
// city.gdshader's mesh, widened where a wall stands, lying over the ground with the sun left out, and not over what
// stands (the stencil, which city.gdshader marks). Several of these, each wider and fainter, are laid one over
// another (they don't write the stencil), so the darkening is soft, deepest at the foot.
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled, depth_test_disabled, blend_mix;
stencil_mode read, compare_not_equal, 2;

#include "res://map/terrain.gdshaderinc"
#include "res://map/behind.gdshaderinc"

// 128 + 8 x the signed distance to the shore in map pixels, positive on land: a shadow falls on the ground it stands
// on, not on the water, so it fades out over the sea and the lakes.
uniform sampler2D coast_map : filter_linear_mipmap, repeat_enable;

uniform float fade = 1.0;
uniform vec3 dark : source_color = vec3(0.06, 0.07, 0.11);
uniform float strength = 0.12;
uniform float skirt = 0.3;

varying float made_of;
varying vec2 map_xz;

void vertex() {
	// No sun: the footprint alone, widened by `skirt` where a wall stands. Several of these, each wider and fainter,
	// lie over one another (no stencil write) and make the darkening soft, deepest at the foot.
	VERTEX.xz += normalize(NORMAL.xz + vec2(0.0001)) * skirt * step(0.5, length(NORMAL.xz));
	VERTEX.y = ground_height(VERTEX.xz, 0.0);
	map_xz = VERTEX.xz;
	made_of = COLOR.a;
}

void fragment() {
	if (behind_ground(SCREEN_UV, VERTEX, INV_PROJECTION_MATRIX)) {
		discard;
	}
	// A battlement's gaps let the light through.
	if (int(made_of * 10.0 + 0.5) == 3 && UV.y > 1.0 && fract(UV.x) < 0.5) {
		discard;
	}
	ALBEDO = dark;
	float shore = (texture(coast_map, map_uv(map_xz)).r * 255.0 - 128.0) / 8.0;
	ALPHA = strength * fade * smoothstep(0.1, 0.9, shore);
}
