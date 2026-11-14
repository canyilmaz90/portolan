// The ground a town has cleared (settlements.gd, from crates/mapmesh's towns): trodden earth under its houses and
// between them, and its fields around, fading into the land; so a town in the forest stands in its clearing. Each
// vertex tells how much of a town the ground is there (UV.x: 1 under the houses, 0 at the fields' edge). Laid on the
// terrain's ground and lit as it is; the ground never hides it (as it never hides a border), houses and soldiers do
// (they mark their pixels in the stencil).
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled, depth_test_disabled, blend_mix;
stencil_mode read, compare_not_equal, 2;

#include "res://map/terrain.gdshaderinc"

// 128 + 8 x the signed distance to the shore in map pixels, positive on land: the ground stays on the land.
uniform sampler2D coast_map : filter_linear_mipmap, repeat_enable;
uniform sampler2D noise_map : filter_linear_mipmap, repeat_enable;
uniform vec3 earth : source_color = vec3(0.55, 0.47, 0.35);
uniform vec3 field : source_color = vec3(0.5, 0.49, 0.29);
uniform vec3 fallow : source_color = vec3(0.6, 0.53, 0.36);
// How strongly the heights shade it (the terrain's own).
uniform float shade_relief = 0.0042;
// 1 up close, 0 where the settlements have faded out.
uniform float fade = 1.0;

varying vec2 map_xz;
varying float share;

const vec3 SUN = vec3(-0.55, 0.68, -0.48);

float hash(vec2 cell) {
	uvec2 q = uvec2(ivec2(floor(cell))) * uvec2(1597334673u, 3812015801u);
	uint n = (q.x ^ q.y) * 1597334673u;
	return float(n >> 8u) / 16777216.0;
}

void vertex() {
	map_xz = VERTEX.xz;
	share = UV.x;
	VERTEX.y = ground_height(VERTEX.xz, 0.0);
}

void fragment() {
	vec4 broad = texture(noise_map, map_xz / 4.0);
	vec4 fine = texture(noise_map, map_xz * 1.7);
	// An uneven edge, to the town and to its fields.
	float s = share + (broad.r - 0.5) * 0.3;
	float town = smoothstep(0.8, 0.97, s);
	// The fields: a patchwork of plots, some sown and some fallow, each its own tone.
	vec2 plot = map_xz / 0.22 + (broad.gb - 0.5) * 1.6;
	float tone = hash(plot);
	vec3 fields = mix(field, fallow, step(0.6, hash(plot + 31.0))) * (0.86 + 0.28 * tone);
	vec2 in_plot = abs(fract(plot) - 0.5);
	fields *= 1.0 - 0.18 * smoothstep(0.42, 0.5, max(in_plot.x, in_plot.y));
	vec3 color = mix(fields, earth * (0.88 + 0.24 * fine.r), town);
	float alpha = mix(0.62 * smoothstep(0.02, 0.5, s), 0.93, town);
	// Lit as the terrain is.
	float e = max(1.0, length(fwidth(map_xz)));
	float lod = log2(e);
	float hx = ground_metres(map_xz + vec2(e, 0.0), lod) - ground_metres(map_xz - vec2(e, 0.0), lod);
	float hz = ground_metres(map_xz + vec2(0.0, e), lod) - ground_metres(map_xz - vec2(0.0, e), lod);
	vec3 n = normalize(vec3(-hx * shade_relief, 2.0 * e, -hz * shade_relief));
	float sun = clamp((dot(n, normalize(SUN)) + 0.2) / 1.2, 0.0, 1.0);
	color *= 0.5 + 0.62 * sun;
	// On the land only.
	float shore = (texture(coast_map, map_uv(map_xz)).r * 255.0 - 128.0) / 8.0;
	alpha *= smoothstep(-0.5, 0.5, shore / max(fwidth(shore), 1e-4));
	ALBEDO = color;
	ALPHA = alpha * fade;
}
