// Names painted on the land: glyph quads from an MSDF font's atlas (names.gd), laid on the terrain's ground, in ink
// with a pale halo. A name shows only while its letters are between min_px and max_px high on screen, so realms'
// names give way to provinces' and counties' as the camera comes down. CUSTOM0.x is the letters' height in map pixels.
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled, depth_test_disabled, blend_mix;

#include "res://map/terrain.gdshaderinc"

uniform sampler2D atlas : filter_linear_mipmap;
uniform float pixel_range = 8.0;
uniform vec3 ink : source_color = vec3(0.16, 0.11, 0.07);
uniform vec3 halo : source_color = vec3(0.96, 0.92, 0.82);
uniform float halo_alpha = 0.45;
// The halo's reach beyond the letters, in screen pixels.
uniform float halo_px = 1.6;
uniform float min_px = 9.0;
uniform float max_px = 90.0;
uniform float opacity = 0.85;

varying vec2 map_xz;
varying float letters;

void vertex() {
	map_xz = VERTEX.xz;
	letters = CUSTOM0.x;
	VERTEX.y = ground_height(VERTEX.xz, 0.0) + 0.02;
}

float median(vec3 v) {
	return max(min(v.r, v.g), min(max(v.r, v.g), v.b));
}

void fragment() {
	// The letters' height on screen, from how many map pixels a screen pixel spans here.
	vec2 span = fwidth(map_xz);
	float screen = letters / max(0.5 * (span.x + span.y), 1e-5);
	float shown = smoothstep(min_px, min_px * 1.35, screen) * (1.0 - smoothstep(max_px * 0.75, max_px, screen));
	if (shown <= 0.001) {
		discard;
	}
	vec4 m = texture(atlas, UV);
	vec2 size = vec2(textureSize(atlas, 0));
	// Screen pixels a unit of the field's distance spans here.
	float scale = max(0.5 * dot(vec2(pixel_range) / size, 1.0 / max(fwidth(UV), vec2(1e-6))), 1.0);
	float body = clamp((median(m.rgb) - 0.5) * scale + 0.5, 0.0, 1.0);
	float glow = clamp((m.a - 0.5) * scale + 0.5 + halo_px, 0.0, 1.0);
	ALBEDO = mix(halo, ink, body);
	ALPHA = max(body, glow * halo_alpha) * shown * opacity;
}
