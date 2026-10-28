// The sea of the chart drawn from afar, after the portolan charts of the 1400s: bare parchment, lines of ink along
// every coast (water lining), and rhumb lines fanning out from compass roses in the eight winds (black), the half
// winds (green) and the quarter winds (red). It lies over the terrain's water and fades out as the camera comes down
// (opacity); land is left to the fills. The quad spans the map three times over for the wrap.
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled, depth_test_disabled, blend_mix;

#include "res://map/paper.gdshaderinc"

// 128 + 8 x the signed distance to the shore in map pixels, positive on land.
uniform sampler2D coast_map : filter_linear_mipmap, repeat_enable;
// 255 x sqrt(metres / 6000).
uniform sampler2D depth_map : filter_linear_mipmap, repeat_enable;
uniform vec2 map_size = vec2(8192.0, 4096.0);
uniform float opacity = 1.0;
uniform vec3 vellum : source_color = vec3(0.85, 0.80, 0.68);
uniform vec3 deep_vellum : source_color = vec3(0.76, 0.73, 0.64);
uniform vec3 ink : source_color = vec3(0.24, 0.18, 0.12);
uniform vec3 green_ink : source_color = vec3(0.25, 0.42, 0.28);
uniform vec3 red_ink : source_color = vec3(0.62, 0.2, 0.14);
// Compass roses: x, y in map pixels, and how far their lines reach.
uniform vec3 roses[12];
uniform int rose_count = 0;
uniform float rose_radius = 55.0;

varying vec2 map_xz;

void vertex() {
	map_xz = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xz;
}

// How much a line `width` screen pixels wide covers a point `distance` map pixels from it.
float stroke(float distance, float width, float footprint) {
	return 1.0 - smoothstep(0.5 * width - 0.5, 0.5 * width + 0.5, distance / footprint);
}

void fragment() {
	vec2 uv = vec2(map_xz.x / map_size.x, clamp(map_xz.y / map_size.y, 0.0, 1.0));
	float d = (texture(coast_map, uv).r * 255.0 - 128.0) / 8.0;
	// Map pixels a screen pixel spans here.
	float footprint = max(length(fwidth(map_xz)) * 0.7071, 1e-4);
	float sea = 1.0 - smoothstep(-footprint, footprint, d);
	if (sea * opacity <= 0.001) {
		discard;
	}
	float depth = pow(texture(depth_map, uv).r, 2.0) * 6000.0;
	vec3 color = mix(vellum, deep_vellum, smoothstep(200.0, 4000.0, depth));
	color *= 0.9 + 0.2 * parchment(map_xz, footprint);

	// Water lining: rings of ink along the coast, at least four screen pixels apart, fading out to sea.
	float spacing = max(1.6, 4.0 * footprint);
	float ring = abs(fract(-d / spacing + 0.5) - 0.5) * spacing;
	float rings = stroke(ring, 1.0, footprint) * (1.0 - smoothstep(0.0, 5.0 * spacing, -d)) * step(0.5 * spacing, -d);
	color = mix(color, ink, rings * 0.55);

	// Rhumb lines and roses.
	for (int i = 0; i < 12; i++) {
		if (i >= rose_count) {
			break;
		}
		vec2 to = map_xz - roses[i].xy;
		// The nearer copy across the wrap.
		to.x -= map_size.x * round(to.x / map_size.x);
		float r = length(to);
		if (r > roses[i].z) {
			continue;
		}
		float angle = atan(to.y, to.x);
		float fade = 1.0 - smoothstep(0.6 * roses[i].z, roses[i].z, r);
		// Thirty-two winds: every fourth a principal wind, every second between them a half wind.
		float step_angle = TAU / 32.0;
		float k = round(angle / step_angle);
		float off = abs(angle - k * step_angle) * r;
		int wind = int(mod(k, 32.0));
		vec3 wind_ink = wind % 4 == 0 ? ink : (wind % 2 == 0 ? green_ink : red_ink);
		float line = stroke(off, wind % 4 == 0 ? 1.1 : 0.8, footprint) * fade * step(rose_radius * 0.9, r);
		color = mix(color, wind_ink, line * 0.6);
		// The rose: a sixteen-pointed star in ink and red, with a ring.
		if (r < rose_radius * 1.15) {
			float a = mod(angle, TAU / 8.0) / (TAU / 8.0);
			float point = abs(a - 0.5) * 2.0;
			float big = rose_radius * (1.0 - 0.82 * (1.0 - point));
			float a2 = mod(angle + TAU / 16.0, TAU / 8.0) / (TAU / 8.0);
			float small = rose_radius * 0.62 * (1.0 - 0.8 * (1.0 - abs(a2 - 0.5) * 2.0));
			float star = max(1.0 - smoothstep(big - footprint, big + footprint, r * (1.0 - 0.0)), 0.0);
			float star2 = 1.0 - smoothstep(small - footprint, small + footprint, r);
			// Each point's two halves, lit and shaded.
			float half_side = step(0.5, a);
			color = mix(color, mix(ink, vellum * 0.95, half_side * 0.75), star * 0.85);
			color = mix(color, mix(red_ink, vellum, half_side * 0.5), star2 * 0.9);
			float rim = stroke(abs(r - rose_radius * 1.05), 1.2, footprint);
			color = mix(color, ink, rim * 0.7);
		}
	}
	ALBEDO = color;
	ALPHA = sea * opacity;
}
