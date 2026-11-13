// Rivers, lying on the ground: strips (crates/mapmesh/src/rivers.rs, smoothed into curves, drawn on the borders they
// run along) about as wide as a river truly is, a little wider for a small one (CUSTOM0.z, the stroke weight, growing
// downstream and eased where rivers join), never thinner than three screen pixels; how soon a river shows as the
// camera comes in goes by its weight, so brooks appear only up close. It meanders: its course swings from side to
// side, bends some fifteen of its widths apart, each its own (CUSTOM1.zw: the meanders' phase along it and how far
// they swing, none where rivers meet or along a border), shown once they're wide enough on screen; on that its course
// wanders a little and each bank is uneven on its own (noise along it). A spring thins to nothing and fades into the
// ground; a mouth on the sea or a lake widens a little over its last widths and runs into the water there as one
// piece with it: its water turns to the water's own at the shore, its banks run on into the coast's (CUSTOM1.xy: how
// far from either end, an end joined to another river far away). Rivers are cut to the land as the map draws it and
// drawn on to the shores they stop short of (rivers.rs).
// At a tight bend no vertex is pushed further in than the bend allows (CUSTOM0.w), so the strip never folds.
// Its water is the map's own: on the terrain, the terrain's water by the shore, deeper down the middle, with its waves
// and its foam at the banks and a sandy bank, as a lake has; on the flat maps, the flat sea's coastal water with the
// coasts' brown shore line, as the lakes have there.
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled, depth_test_disabled, blend_mix;

#include "res://map/terrain.gdshaderinc"

// 128 + 8 x the signed distance to the shore in map pixels, positive on land.
uniform sampler2D coast_map : filter_linear_mipmap, repeat_enable;
// The terrain's tiling noise, NOISE_PX map pixels across.
uniform sampler2D noise_map : filter_linear_mipmap, repeat_enable;
// The terrain's water (terrain.gdshader): its shallows, its water along the coast, its foam, its beach.
uniform vec3 shallow_water : source_color = vec3(0.18, 0.41, 0.47);
uniform vec3 coastal_water : source_color = vec3(0.32, 0.6, 0.58);
uniform vec3 foam_color : source_color = vec3(0.78, 0.83, 0.8);
uniform vec3 sand : source_color = vec3(0.78, 0.68, 0.5);
// The flat maps' water (sea.gdshader) and their coasts' line (line.gdshader).
uniform vec3 flat_coastal : source_color = vec3(0.5, 0.68, 0.71);
uniform vec3 flat_shelf : source_color = vec3(0.43, 0.6, 0.66);
uniform vec3 flat_shallows : source_color = vec3(0.68, 0.66, 0.53);
uniform float flat_shallow_tint = 0.6;
uniform vec3 coast_color : source_color = vec3(0.3, 0.22, 0.14);
// A river's width in map pixels (a map pixel is some 5 km): least_width, and width_per_weight more per unit of stroke
// weight (a great river of weight 2 about 1.7 km, a brook some 650 m).
uniform float least_width = 0.1;
uniform float width_per_weight = 0.12;
// How soon a river shows: once width_scale map pixels a unit of weight are a screen pixel or so.
uniform float width_scale = 0.65;
// Map pixels over which a river grows from its spring (at least some screen pixels); the widths over which it opens
// into its mouth, and how much wider it is there.
uniform float spring_length = 3.0;
uniform float mouth_length = 5.0;
uniform float mouth_opening = 0.7;
// How far the course wanders from the curve, and each bank from the course, at most, in half widths.
uniform float wander = 0.3;
uniform float unevenness = 0.2;

const float NOISE_PX = 48.0;

// Screen pixels from the curve (positive on the side the even vertices are pushed to), and the half width there; map
// pixels along the river, for the noise along it; map pixels a screen pixel; how much of the mouth this is; how much
// shows (thin rivers far off and springs fade); the meanders' phase, and their swing in screen pixels.
varying float across;
varying float half_width;
varying float along_river;
varying float map_px;
varying float mouth;
varying float shown;
varying float phase;
varying float swing;

float shore_at(vec2 xz, float lod) {
	return (textureLod(coast_map, map_uv(xz), lod).r * 255.0 - 128.0) / 8.0;
}

void vertex() {
	vec2 course = VERTEX.xz;
	VERTEX.y = ground_height(course, 0.0) + 0.01;
	// Map pixels per screen pixel at this depth (the projection's y is flipped on Vulkan, hence abs).
	float depth = -(MODELVIEW_MATRIX * vec4(VERTEX, 1.0)).z;
	map_px = 2.0 * depth / (abs(PROJECTION_MATRIX[1][1]) * VIEWPORT_SIZE.y);
	shown = smoothstep(0.3, 1.0, width_scale * CUSTOM0.z / map_px);
	float half_w = 0.5 * max((least_width + width_per_weight * CUSTOM0.z) / map_px, 3.0);

	// An end at the water: this point about as near the shore as it is to the end (a spring or an inland end is far
	// nearer its end than the shore).
	float from_start = CUSTOM1.x;
	float from_end = CUSTOM1.y;
	along_river = from_start;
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

	// Room for the meanders, the wandering, the banks and their sand, and a pixel for the soft edge; never past what
	// the bend allows on its inside.
	float reach = half_w * (1.0 + wander + unevenness) + 1.25 * swing + max(1.2, 0.3 * half_w) + 1.5;
	reach = min(reach, CUSTOM0.w / map_px);
	VERTEX.xz += CUSTOM0.xy * reach * map_px;
	VERTEX.y = ground_height(VERTEX.xz, 0.0) + 0.01;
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

// Noise along the river at a wavelength of `cells` map pixels, from -1 to 1, its own for each `seed`; 0 where its
// waves would be finer than some screen pixels.
float along(float cells, float seed) {
	return smoothstep(5.0, 14.0, cells / map_px) * noise1(along_river / cells + seed);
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
		float o = float(i) * 7.3;
		shift += min(wander * half_width, 0.12 * wave) * along(cells, o) * (i == 0 ? 1.0 : 0.5);
		bank_plus += min(unevenness * half_width, 0.08 * wave) * along(cells * 0.7, o + 31.1);
		bank_minus += min(unevenness * half_width, 0.08 * wave) * along(cells * 0.7, o + 57.9);
		cells *= 0.3;
	}
	// Screen pixels from the course as it meanders and wanders: across, less where it is, shortened where the course
	// swings at a slant (so it's as wide there as anywhere). The meander's slope: its change per phase, the phase's per
	// map pixel along the river (the two change together, so their ratio holds however the strip is drawn), and map
	// pixels a screen pixel.
	float per_map_px = length(vec2(dFdx(phase), dFdy(phase))) / max(length(vec2(dFdx(along_river), dFdy(along_river))), 1e-6);
	float slope = swing * (meander(phase + 0.01) - meander(phase - 0.01)) * 50.0 * per_map_px * map_px;
	float x = (across - swing * meander(phase) - shift) / sqrt(1.0 + min(slope * slope, 4.0));
	float edge = max(half_width + (x > 0.0 ? bank_plus : bank_minus), 0.5);
	float off = abs(x);
	float water = 1.0 - smoothstep(edge - 0.6, edge + 0.6, off);
	// Across the river, 0 in the middle and 1 at the bank; a thin river is all bank water.
	float t = mix(0.6, clamp(off / edge, 0.0, 1.0), smoothstep(2.0, 6.0, edge));
	vec2 here = (INV_VIEW_MATRIX * vec4(VERTEX, 1.0)).xz;
	float footprint = length(fwidth(here));
	// How far the shore is (map pixels, positive on land), and how near the water's own color lies: at the waterline,
	// fading over the water's rim (as wide as the flat sea's earthy rim).
	float d = (texture(coast_map, map_uv(here)).r * 255.0 - 128.0) / 8.0;
	float at_shore = exp(-2.5 * max(d, 0.0) / max(0.4, 4.0 * footprint));

	vec3 color;
	float alpha;
	if (map_mode == MODE_TERRAIN) {
		// The terrain's water by the shore: its shallows down the middle, deeper the wider the river; lighter toward
		// the banks, as the coast's water is.
		vec3 middle = shallow_water * mix(1.0, 0.85, smoothstep(4.0, 30.0, edge));
		vec3 by_bank = mix(shallow_water, coastal_water, 0.45);
		color = mix(middle, by_bank, smoothstep(0.2, 1.0, t));
		// At the mouth, the water's own by the shore (as the terrain draws it there).
		color = mix(color, by_bank, mouth * at_shore);
		// Its waves, as the terrain's.
		vec2 drift = TIME * vec2(0.004, 0.0025);
		vec4 w1 = texture(noise_map, here * 6.0 / NOISE_PX + drift);
		vec4 w2 = texture(noise_map, here * 15.0 / NOISE_PX - drift * 1.7);
		vec3 wn = normalize(vec3((w1.r - 0.5) + 0.5 * (w2.g - 0.5), 3.0, (w1.b - 0.5) + 0.5 * (w2.a - 0.5)));
		color *= 0.95 + 0.12 * dot(wn.xz, vec2(0.7, 0.7)) * (1.0 - smoothstep(0.04, 0.2, footprint));
		// Foam along the banks where it's wide enough to show.
		float foam = smoothstep(0.8, 1.0, t) * smoothstep(3.0, 8.0, edge) * (0.6 + 0.4 * w2.r);
		color = mix(color, foam_color, foam * 0.18);
		// A sandy bank outside the water, as a beach along a low coast.
		float bank_width = max(1.2, 0.3 * half_width);
		float bank = 1.0 - smoothstep(edge + 0.4 * bank_width, edge + bank_width, off);
		color = mix(sand * (0.88 + 0.12 * w1.g), color, water);
		alpha = max(water, bank * 0.6 * smoothstep(2.0, 5.0, edge));
	} else {
		// The flat sea's coastal water, a little deeper down a wide river's middle, the earth barely under it at the
		// banks (as in a lake), and the coasts' brown line along them.
		color = mix(mix(flat_shelf, flat_coastal, 0.5), flat_coastal, smoothstep(0.3, 1.0, t));
		color = mix(color, flat_shallows, 0.18 * smoothstep(0.7, 1.0, t));
		// At the mouth, the flat water's own at the shore (sea.gdshader): the earth going under it, less in a lake (land
		// all around: the coast field's average over some 32 pixels around is on land).
		vec2 uv = map_uv(here);
		vec2 o = 8.0 / map_size;
		float wide = 0.25 * (textureLod(coast_map, uv + vec2(o.x, o.y), 4.0).r + textureLod(coast_map, uv + vec2(-o.x, o.y), 4.0).r
			+ textureLod(coast_map, uv + vec2(o.x, -o.y), 4.0).r + textureLod(coast_map, uv - o, 4.0).r);
		float lake = smoothstep(1.0, 4.0, (wide * 255.0 - 128.0) / 8.0);
		vec3 shore_water = mix(flat_coastal, flat_shallows, flat_shallow_tint * (1.0 - 0.7 * lake));
		color = mix(color, shore_water, mouth * at_shore);
		float shore_line = 0.55 * (1.0 - smoothstep(0.45, 1.1, abs(off - edge))) * smoothstep(2.0, 4.0, edge);
		alpha = shore_line + water * (1.0 - shore_line);
		color = (coast_color * shore_line + color * water * (1.0 - shore_line)) / max(alpha, 1e-4);
	}
	ALBEDO = color;
	// Only on land: it stops where the terrain draws the sea's or a lake's waterline, as sharp as the terrain's; on the
	// flat maps a screen pixel or two past it, over the coast's line, fading into the water.
	float waterline = max(fwidth(d), 1e-4);
	float past = map_mode == MODE_TERRAIN ? waterline : max(1.5 * footprint, waterline);
	ALPHA = alpha * shown * smoothstep(-past, map_mode == MODE_TERRAIN ? waterline : 0.0, d);
}
