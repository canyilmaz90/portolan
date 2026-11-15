// The ground a port city has made (settlements.gd, from crates/mapmesh's city): its streets' cobbles from the water
// to the walls, its paved squares, its courtyards' grass, and beyond the walls its plots and roads. Each face has
// its color and, in the color's alpha, what it is: cobbles, paving, a plot (furrows along UV.x), grass or a road.
// Laid on the terrain's ground and lit as it is; the ground never hides it, and what stands keeps it off through the
// stencil.
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled, depth_test_disabled, blend_mix;
stencil_mode read, compare_not_equal, 2;

#include "res://map/terrain.gdshaderinc"

// 128 + 8 x the signed distance to the shore in map pixels, positive on land: the ground stays on the land.
uniform sampler2D coast_map : filter_linear_mipmap, repeat_enable;
uniform sampler2D noise_map : filter_linear_mipmap, repeat_enable;
uniform float shade_relief = 0.0042;
uniform float fade = 1.0;

varying vec2 map_xz;
varying vec3 base;
varying float made_of;

const vec3 SUN = vec3(-0.55, 0.68, -0.48);

void vertex() {
	map_xz = VERTEX.xz;
	base = COLOR.rgb;
	made_of = COLOR.a;
	VERTEX.y = ground_height(VERTEX.xz, 0.0);
}

void fragment() {
	int material = int(made_of * 5.0 + 0.5);
	vec2 span = fwidth(UV);
	float shown = 1.0 - smoothstep(0.3, 0.8, max(span.x, span.y));
	vec4 fine = texture(noise_map, map_xz * 2.3);
	vec4 broad = texture(noise_map, map_xz / 3.0);
	vec3 color = base;
	float alpha = 0.96;
	if (material == 0) {
		// Cobbles and trodden earth.
		color *= 0.86 + 0.2 * fine.r + 0.12 * (broad.g - 0.5);
	} else if (material == 1) {
		// Paving: slabs.
		vec2 slab = fract(UV * 0.8);
		color *= 1.0 - 0.08 * shown * step(0.9, max(slab.x, slab.y));
		color *= 0.93 + 0.12 * fine.g;
	} else if (material == 2) {
		// A plot: furrows.
		color *= mix(1.0, 0.86 + 0.24 * smoothstep(0.2, 0.8, abs(fract(UV.x) - 0.5) * 2.0), shown);
		color *= 0.92 + 0.16 * broad.b;
		alpha = 0.9;
	} else if (material == 3) {
		color *= 0.85 + 0.3 * fine.b;
	} else {
		color *= 0.9 + 0.2 * fine.r;
	}
	// Lit as the terrain is.
	float e = max(1.0, length(fwidth(map_xz)));
	float lod = log2(e);
	float hx = ground_metres(map_xz + vec2(e, 0.0), lod) - ground_metres(map_xz - vec2(e, 0.0), lod);
	float hz = ground_metres(map_xz + vec2(0.0, e), lod) - ground_metres(map_xz - vec2(0.0, e), lod);
	vec3 n = normalize(vec3(-hx * shade_relief, 2.0 * e, -hz * shade_relief));
	float sun = clamp((dot(n, normalize(SUN)) + 0.2) / 1.2, 0.0, 1.0);
	color *= 0.5 + 0.62 * sun;
	float shore = (texture(coast_map, map_uv(map_xz)).r * 255.0 - 128.0) / 8.0;
	alpha *= smoothstep(-0.5, 0.5, shore / max(fwidth(shore), 1e-4));
	ALBEDO = color;
	ALPHA = alpha * fade;
}
