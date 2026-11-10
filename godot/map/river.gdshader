// Rivers, lying on the terrain's ground: strips (crates/mapmesh/src/rivers.rs, smoothed into curves) as wide as their
// stroke weight says (CUSTOM0.z, growing downstream and eased where rivers join), wider than true as maps draw them,
// and never thinner than three screen pixels; a river shows once it's wide enough on screen, so brooks appear only up
// close. Its course wanders off the smooth curve and each bank is uneven on its own (noise along the river, a few
// scales of it, each only once it's wide enough on screen not to shimmer). A spring thins to nothing and fades into
// the ground; a mouth on the sea or a lake opens out and is cut at the water, so the river runs into it (CUSTOM1: how
// far from either end, an end joined to another river far away). Water as it looks from above: deeper and darker down
// the middle, shallow and lighter toward the banks, with a thin earthy edge, the colour of the coast's water at its
// mouth.
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled, depth_test_disabled, blend_mix;

#include "res://map/terrain.gdshaderinc"

// 128 + 8 x the signed distance to the shore in map pixels, positive on land.
uniform sampler2D coast_map : filter_linear_mipmap, repeat_enable;
// The terrain's tiling noise, NOISE_PX map pixels across.
uniform sampler2D noise_map : filter_linear_mipmap, repeat_enable;
uniform vec3 deep_water : source_color = vec3(0.24, 0.45, 0.57);
uniform vec3 shallow_water : source_color = vec3(0.46, 0.66, 0.68);
uniform vec3 mouth_water : source_color = vec3(0.42, 0.64, 0.66);
uniform vec3 bank : source_color = vec3(0.4, 0.38, 0.3);
// Map pixels of width per unit of stroke weight: about six times a great river's true width.
uniform float width_scale = 0.65;
// Map pixels over which a river grows from its spring (at least some screen pixels), and over which it opens into
// its mouth, and how many times its width it opens to.
uniform float spring_length = 3.0;
uniform float mouth_length = 1.5;
uniform float mouth_opening = 2.2;
// How far the course wanders from the curve, and each bank from the course, at most, in half widths.
uniform float wander = 0.35;
uniform float unevenness = 0.25;

const float NOISE_PX = 48.0;

// Screen pixels from the curve (positive on the side the even vertices are pushed to), and the half width there.
varying float across;
varying float half_width;
// The point of the curve, in map pixels, for the noise along the river; map pixels a screen pixel; how much of the
// mouth this is; how much shows (thin rivers far off and springs fade).
varying vec2 course;
varying float map_px;
varying float mouth;
varying float shown;

float shore_at(vec2 xz, float lod) {
	return (textureLod(coast_map, map_uv(xz), lod).r * 255.0 - 128.0) / 8.0;
}

void vertex() {
	course = VERTEX.xz;
	VERTEX.y = ground_height(VERTEX.xz, 0.0) + 0.01;
	// Map pixels per screen pixel at this depth (the projection's y is flipped on Vulkan, hence abs).
	float depth = -(MODELVIEW_MATRIX * vec4(VERTEX, 1.0)).z;
	map_px = 2.0 * depth / (abs(PROJECTION_MATRIX[1][1]) * VIEWPORT_SIZE.y);
	float wide = width_scale * CUSTOM0.z / map_px;
	shown = smoothstep(0.3, 1.0, wide);
	float half_w = 0.5 * max(wide, 3.0);

	// An end at the water: this point about as near the shore as it is to the end (a spring or an inland end is far
	// nearer its end than the shore).
	float from_start = CUSTOM1.x;
	float from_end = CUSTOM1.y;
	float shore = shore_at(course, 1.0);
	float wet_start = 1.0 - smoothstep(0.75, 2.5, shore - max(from_start, 0.0));
	float wet_end = 1.0 - smoothstep(0.75, 2.5, shore - max(from_end, 0.0));
	// Opening toward the water.
	mouth = max(wet_start * exp(-max(from_start, 0.0) / mouth_length), wet_end * exp(-max(from_end, 0.0) / mouth_length));
	half_w *= 1.0 + mouth_opening * mouth;
	// Thinning to a spring (or to the end of a river lost in the land).
	float spring = max(spring_length, 30.0 * map_px);
	float thin_start = mix(sqrt(smoothstep(0.0, spring, from_start)), 1.0, wet_start);
	float thin_end = mix(sqrt(smoothstep(0.0, spring, from_end)), 1.0, wet_end);
	half_w *= thin_start * thin_end;
	shown *= mix(smoothstep(0.0, 0.3 * spring, from_start), 1.0, wet_start) * mix(smoothstep(0.0, 0.3 * spring, from_end), 1.0, wet_end);
	half_width = half_w;

	// Room for the wandering and the banks, and a pixel for the soft edge.
	float reach = half_w * (1.0 + wander + unevenness) + 1.5;
	VERTEX.xz += CUSTOM0.xy * reach * map_px;
	across = (VERTEX_ID % 2 == 0 ? 1.0 : -1.0) * reach;
}

// Noise along the river at a wavelength of `cells` map pixels, from -1 to 1 (about), in channel `c`; 0 where its
// waves would be finer than some screen pixels.
float along(float cells, int c) {
	float shows = smoothstep(5.0, 14.0, cells / map_px);
	if (shows <= 0.0) {
		return 0.0;
	}
	vec4 n = texture(noise_map, course * (6.0 / cells) / NOISE_PX + float(c) * 0.31);
	return shows * 2.0 * (n[c] - 0.5);
}

void fragment() {
	if (shown <= 0.001) {
		discard;
	}
	// Each scale moves the course and banks at most a share of its own wavelength, so they never zigzag.
	float shift = 0.0;
	float bank_plus = 0.0;
	float bank_minus = 0.0;
	float cells = 4.0;
	for (int i = 0; i < 3; i++) {
		float wave = cells / map_px;
		shift += min(wander * half_width, 0.12 * wave) * along(cells, 0) * (i == 0 ? 1.0 : 0.5);
		bank_plus += min(unevenness * half_width, 0.08 * wave) * along(cells * 0.7, 1);
		bank_minus += min(unevenness * half_width, 0.08 * wave) * along(cells * 0.7, 2);
		cells *= 0.3;
	}
	float x = across - shift;
	float edge = max(half_width + (x > 0.0 ? bank_plus : bank_minus), 0.5);
	float off = abs(x);
	float inside = 1.0 - smoothstep(edge - 0.6, edge + 0.6, off);
	// Across the river, 0 in the middle and 1 at the bank.
	float t = clamp(off / edge, 0.0, 1.0);
	// A thin river is one color; a wide one deep in the middle and shallow at the banks.
	vec3 color = mix(mix(deep_water, shallow_water, 0.35), mix(deep_water, shallow_water, smoothstep(0.1, 0.95, t)), smoothstep(2.0, 5.0, edge));
	color = mix(color, mouth_water, 0.6 * mouth);
	// The bank: the last pixel or so, where the river is wide enough to have one.
	float rim = smoothstep(max(edge - 1.2, edge * 0.75), edge, off) * smoothstep(2.0, 5.0, edge) * (1.0 - mouth);
	ALBEDO = mix(color, bank, rim * 0.45);
	// Cut at the sea's or a lake's water, a little into it, so the river runs on into it.
	vec2 here = (INV_VIEW_MATRIX * vec4(VERTEX, 1.0)).xz;
	float wet = smoothstep(-0.5, 0.15, shore_at(here, 0.0));
	ALPHA = inside * 0.95 * shown * wet;
}
