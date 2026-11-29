// The shadows of what stands in a port city, on the ground: city.gdshader's mesh again, each vertex carried along
// the sun's rays down to the ground it stands over. One coat a pixel, and never on what stands (both through the
// stencil, which city.gdshader marks); the ground never hides them, as it never hides a border.
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled, depth_test_disabled, blend_mix;
stencil_mode read, write, compare_not_equal, 2;

#include "res://map/terrain.gdshaderinc"
#include "res://map/behind.gdshaderinc"

// 128 + 8 x the signed distance to the shore in map pixels, positive on land: a shadow falls on the ground it stands
// on, not on the water, so it fades out over the sea and the lakes.
uniform sampler2D coast_map : filter_linear_mipmap, repeat_enable;

uniform float fade = 1.0;
uniform vec3 dark : source_color = vec3(0.06, 0.07, 0.11);
uniform float strength = 0.4;

varying float made_of;
varying vec2 map_xz;

const vec3 SUN = vec3(-0.55, 0.68, -0.48);

void vertex() {
	vec3 sun = normalize(SUN);
	float height = max(VERTEX.y, 0.0) * fade;
	VERTEX.xz -= sun.xz * (height / sun.y);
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
