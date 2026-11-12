// Rivers, lying on the terrain's ground: strips (crates/mapmesh/src/rivers.rs, smoothed into curves) as wide as their
// stroke weight says (CUSTOM0.z, growing downstream and eased where rivers join), wider than true as maps draw them,
// and never thinner than three screen pixels; a river shows once it's wide enough on screen, so brooks appear only up
// close. It meanders: its course swings from side to side, bends some fifteen of its widths apart, each its own (CUSTOM1.zw:
// the meanders' phase along it and how far they swing, none where rivers meet), and they show once they're wide
// enough on screen. On them its course wanders a little and each bank is uneven on its own (noise along the river).
// A spring thins to nothing and fades into the ground; a mouth on the sea or a lake widens a little over its last
// widths, its water nearer the coast's, and stops at the waterline the terrain draws, cutting through the beach
// (CUSTOM1.xy: how far from either end, an end joined to another river far away). Water as it looks from above: darker
// down the middle, lighter toward the banks, with a thin bank of wet earth.
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled, depth_test_disabled, blend_mix;

#include "res://map/terrain.gdshaderinc"

// 128 + 8 x the signed distance to the shore in map pixels, positive on land.
uniform sampler2D coast_map : filter_linear_mipmap, repeat_enable;
// The terrain's tiling noise, NOISE_PX map pixels across.
uniform sampler2D noise_map : filter_linear_mipmap, repeat_enable;
uniform vec3 deep_water : source_color = vec3(0.13, 0.3, 0.35);
uniform vec3 shallow_water : source_color = vec3(0.22, 0.42, 0.44);
// The terrain's water by the coast.
uniform vec3 mouth_water : source_color = vec3(0.24, 0.48, 0.5);
uniform vec3 bank : source_color = vec3(0.3, 0.31, 0.22);
// Map pixels of width per unit of stroke weight: about six times a great river's true width.
uniform float width_scale = 0.65;
// Map pixels over which a river grows from its spring (at least some screen pixels); the widths over which it opens
// into its mouth, and how much wider it is there.
uniform float spring_length = 3.0;
uniform float mouth_length = 5.0;
uniform float mouth_opening = 0.7;
// How far the course wanders from the curve, and each bank from the course, at most, in half widths.
uniform float wander = 0.35;
uniform float unevenness = 0.25;

const float NOISE_PX = 48.0;

// Screen pixels from the curve (positive on the side the even vertices are pushed to), and the half width there.
varying float across;
varying float half_width;
// The point of the curve, in map pixels, for the noise along the river; map pixels a screen pixel; how much of the
// mouth this is; how much shows (thin rivers far off and springs fade); the meanders' phase, and their swing in
// screen pixels.
varying vec2 course;
varying float map_px;
varying float mouth;
varying float shown;
varying float phase;
varying float swing;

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
	// Opening a little toward the water over its last widths, more the nearer it is (by the shore, not its end: Natural
	// Earth's rivers often split into pieces by the sea).
	float opening = mouth_length * 2.0 * half_w * map_px;
	mouth = 1.0 - clamp(shore / opening, 0.0, 1.0);
	half_w *= 1.0 + mouth_opening * mouth;
	// Thinning to a spring (or to the end of a river lost in the land).
	float spring = max(spring_length, 30.0 * map_px);
	float thin_start = mix(sqrt(smoothstep(0.0, spring, from_start)), 1.0, wet_start);
	float thin_end = mix(sqrt(smoothstep(0.0, spring, from_end)), 1.0, wet_end);
	half_w *= thin_start * thin_end;
	shown *= mix(smoothstep(0.0, 0.3 * spring, from_start), 1.0, wet_start) * mix(smoothstep(0.0, 0.3 * spring, from_end), 1.0, wet_end);
	// Past its end, a river runs on only toward the water: a spring's run-on, heading inland, is hidden.
	float run = max(-from_start, 0.0) + max(-from_end, 0.0);
	shown *= run > 0.0 ? 1.0 - smoothstep(1.5, 2.5, shore + 0.5 * run) : 1.0;
	half_width = half_w;

	// The meanders, straightening as the river nears the water (so it meets the coast where it should), and shown only
	// once they swing some pixels on screen.
	phase = CUSTOM1.z;
	swing = CUSTOM1.w / map_px;
	swing *= smoothstep(0.0, 1.5, shore);
	swing *= smoothstep(2.0, 6.0, swing);

	// Room for the meanders, the wandering and the banks, and a pixel for the soft edge.
	float reach = half_w * (1.0 + wander + unevenness) + 1.25 * swing + 1.5;
	VERTEX.xz += CUSTOM0.xy * reach * map_px;
	across = (VERTEX_ID % 2 == 0 ? 1.0 : -1.0) * reach;
}

// A number from 0 to 1 for each integer.
float hash(int i) {
	uint h = uint(i) * 747796405u + 2891336453u;
	h = ((h >> ((h >> 28u) + 4u)) ^ h) * 277803737u;
	return float((h >> 22u) ^ h) / 4294967295.0;
}

// Smooth noise from -1 to 1, a value at each integer.
float noise1(float x) {
	float i = floor(x);
	float f = x - i;
	return 2.0 * mix(hash(int(i)), hash(int(i) + 1), f * f * f * (f * (f * 6.0 - 15.0) + 10.0)) - 1.0;
}

// Where the meanders put the course at phase `p`, in swings (up to about 1.2 to either side): a bend each half phase,
// each swinging its own way, coming a little early or late and leaning downstream; trains of them, and between them
// reaches that run nearly straight.
float meander(float p) {
	float size = smoothstep(-0.55, 0.45, noise1(p * 0.21 + 11.0)) * (0.75 + 0.35 * noise1(p * 0.9 + 5.0));
	float turn = 6.2831853 * (fract(p) + 0.3 * noise1(p * 0.5));
	return size * (sin(turn) + 0.22 * sin(2.0 * turn + 1.2));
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
	// Screen pixels from the course as it meanders and wanders: across, less where it is, over how fast that changes
	// on screen (so where it swings at a slant, it's as wide as anywhere).
	float g = across - swing * meander(phase) - shift;
	float x = g / clamp(length(vec2(dFdx(g), dFdy(g))), 1.0, 3.0);
	float edge = max(half_width + (x > 0.0 ? bank_plus : bank_minus), 0.5);
	float off = abs(x);
	float inside = 1.0 - smoothstep(edge - 0.6, edge + 0.6, off);
	// Across the river, 0 in the middle and 1 at the bank.
	float t = clamp(off / edge, 0.0, 1.0);
	// A thin river is one color; a wide one deep in the middle and shallow at the banks.
	vec3 color = mix(mix(deep_water, shallow_water, 0.35), mix(deep_water, shallow_water, smoothstep(0.1, 0.95, t)), smoothstep(2.0, 5.0, edge));
	color = mix(color, mouth_water, 0.4 * mouth);
	// The bank: the last pixel or so, where the river is wide enough to have one.
	float rim = smoothstep(max(edge - 1.2, edge * 0.75), edge, off) * smoothstep(2.0, 5.0, edge) * (1.0 - mouth);
	ALBEDO = mix(color, bank, rim * 0.4);
	// Only on land: it stops where the terrain draws the sea's or a lake's waterline, as sharp as the terrain's.
	vec2 here = (INV_VIEW_MATRIX * vec4(VERTEX, 1.0)).xz;
	float d = (texture(coast_map, map_uv(here)).r * 255.0 - 128.0) / 8.0;
	float waterline = max(fwidth(d), 1e-4);
	ALPHA = inside * 0.95 * shown * smoothstep(-waterline, waterline, d);
}
