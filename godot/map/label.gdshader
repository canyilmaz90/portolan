// Names painted on the land: glyph quads from an MSDF font's atlas (names.gd), laid over the terrain's ground, in ink
// with a pale halo. A name shows only while its letters are between min_px and max_px high on screen, so realms'
// names give way to provinces' and counties' as the camera comes down. CUSTOM0.x is the letters' height in map pixels, CUSTOM0.y 1
// for a name in red.
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled, depth_test_disabled, blend_mix;

#include "res://map/terrain.gdshaderinc"

uniform sampler2D atlas : filter_linear_mipmap;
uniform sampler2D visible_labels : filter_nearest;
uniform float pixel_range = 8.0;
uniform float clamp_px = 0.0;
uniform vec3 ink : source_color = vec3(0.16, 0.11, 0.07);
// For names marked red (CUSTOM0.y), as the charts wrote their great ports.
uniform vec3 red_ink : source_color = vec3(0.62, 0.16, 0.1);
uniform vec3 halo : source_color = vec3(0.96, 0.92, 0.82);
uniform float halo_alpha = 0.45;
// The halo's reach beyond the letters, in screen pixels.
uniform float halo_px = 1.6;
uniform float min_px = 9.0;
uniform float max_px = 90.0;
uniform float opacity = 0.85;

varying vec2 map_xz;
varying float letters;
varying float red;
varying flat float label_slot;

void vertex() {
	map_xz = VERTEX.xz;
	letters = CUSTOM0.x;
	red = CUSTOM0.y;
	label_slot = CUSTOM0.z;
	if (clamp_px > 0.0) {
		float oy = ground_height(UV2, log2(max(4.0 * letters, 1.0))) + 0.02;
		vec4 seen = MODELVIEW_MATRIX * vec4(UV2.x, oy, UV2.y, 1.0);
		float map_px = max(-seen.z, 1e-3) * 2.0 / (abs(PROJECTION_MATRIX[1][1]) * VIEWPORT_SIZE.y);
		float screen_h = letters / map_px;
		if (screen_h > clamp_px) {
			float s = clamp_px / screen_h;
			map_xz = mix(UV2, map_xz, s);
			VERTEX.xz = map_xz;
			letters *= s;
		}
	}
	// Over the ground's broad swell (its mip a few letters wide), not draped over every ridge and valley: a name
	// keeps its shape on the mountains, drawn over them.
	VERTEX.y = ground_height(VERTEX.xz, log2(max(4.0 * letters, 1.0))) + 0.02;
}

float median(vec3 v) {
	return max(min(v.r, v.g), min(max(v.r, v.g), v.b));
}

void fragment() {
	int slot = int(label_slot + 0.5);
	if (texelFetch(visible_labels, ivec2(slot % 128, slot / 128), 0).r < 0.5) {
		discard;
	}
	// The letters' height on screen, from how many map pixels a screen pixel spans here.
	vec2 span = fwidth(map_xz);
	float screen = letters / max(0.5 * (span.x + span.y), 1e-5);
	float shown = smoothstep(min_px, min_px * 1.3, screen) * (1.0 - smoothstep(max_px * 0.85, max_px, screen));
	if (shown <= 0.001) {
		discard;
	}
	vec4 m = texture(atlas, UV);
	vec2 size = vec2(textureSize(atlas, 0));
	// Screen pixels a unit of the field's distance spans here.
	float scale = max(0.5 * dot(vec2(pixel_range) / size, 1.0 / max(fwidth(UV), vec2(1e-6))), 1.0);
	float body = clamp((median(m.rgb) - 0.5) * scale + 0.5, 0.0, 1.0);
	// The halo from the same distance as the letters (the atlas's alpha isn't a distance, and would fill the quad),
	// reaching no further than the field does: half its range, scale / 2 screen pixels; gone on tiny letters.
	float reach = min(halo_px, 0.3 * scale);
	float glow = clamp((median(m.rgb) - 0.5) * scale + 0.5 + reach, 0.0, 1.0) * smoothstep(2.0, 4.0, scale);
	ALBEDO = mix(halo, mix(ink, red_ink, red), body);
	ALPHA = max(body, glow * halo_alpha) * shown * opacity;
}
