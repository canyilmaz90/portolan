// Rivers, lying on the ground: strips (crates/mapmesh/src/rivers.rs, smoothed into curves, drawn on the borders they
// run along) about as wide as a river truly is, a little wider for a small one (CUSTOM0.z, the stroke weight, growing
// downstream and eased where rivers join), never thinner than three screen pixels; how soon a river shows as the
// camera comes in goes by its weight, so brooks appear only up close. It meanders: its course swings from side to
// side, bends some fifteen of its widths apart, each its own (CUSTOM1.zw: the meanders' phase along it and how far
// they swing, none where rivers meet or along a border), shown once they're wide enough on screen; on that its course
// wanders a little and each bank is uneven on its own (noise along it). CUSTOM1.xy: how far along it is from either
// end, in map pixels, with JOINED added at an end that joins another river and MOUTH at one on the sea or a lake. A
// spring thins to nothing and fades into the ground.
// A river and the water it runs into are one water: a river's is the map's own water as it is by a shore, lighter
// toward the land (here, its banks), so at a mouth river and lake are the same color; the river opens toward its
// mouth and runs on past it into the water (where CUSTOM1's distance is negative), wider still, with no banks there,
// fading out where the water around is the same; over the mouth it hides the shore the map draws across it, so its
// banks run on into the shores either side.
// At a tight bend no vertex is pushed further in than the bend allows (CUSTOM0.w), so the strip never folds.
// On the terrain, the water has the terrain's waves, its foam at the banks and a sandy bank, as a lake has; on the
// flat maps, the flat sea's water with the coasts' brown shore line, as the lakes have there.
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled, depth_test_disabled, blend_mix;
// What stands on the ground (towns' houses and bridges, soldiers) marks its pixels in the stencil: the water keeps off
// them, so a bridge stands over its river.
stencil_mode read, compare_not_equal, 2;

#include "res://map/terrain.gdshaderinc"
#include "res://map/behind.gdshaderinc"

// 128 + 8 x the signed distance to the shore in map pixels, positive on land.
uniform sampler2D coast_map : filter_linear_mipmap, repeat_enable;
// The terrain's tiling noise, NOISE_PX map pixels across.
uniform sampler2D noise_map : filter_linear_mipmap, repeat_enable;
// 255 x sqrt(metres / 6000): the water's depth.
uniform sampler2D depth_map : filter_linear_mipmap, repeat_enable;
// The terrain's water (terrain.gdshader): its shallows, its water along the coast, its deep, its foam, its beach.
uniform vec3 shallow_water : source_color = vec3(0.18, 0.41, 0.47);
uniform vec3 coastal_water : source_color = vec3(0.32, 0.6, 0.58);
uniform vec3 deep_water : source_color = vec3(0.05, 0.16, 0.28);
uniform vec3 foam_color : source_color = vec3(0.78, 0.83, 0.8);
uniform vec3 sand : source_color = vec3(0.78, 0.68, 0.5);
// The flat maps' water (sea.gdshader) and their coasts' line (line.gdshader).
uniform vec3 flat_coastal : source_color = vec3(0.5, 0.68, 0.71);
uniform vec3 flat_shelf : source_color = vec3(0.43, 0.6, 0.66);
uniform vec3 flat_deep : source_color = vec3(0.27, 0.42, 0.53);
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
// toward its mouth, how much wider it is there, and how much wider again where it ends in the water.
uniform float spring_length = 3.0;
uniform float mouth_length = 6.0;
uniform float mouth_opening = 1.0;
uniform float mouth_funnel = 3.0;
// How dark the land's shadow falls on the flat maps' water (sea.gdshader's).
uniform float land_shadow = 0.18;
// How far the course wanders from the curve, and each bank from the course, at most, in half widths.
uniform float wander = 0.3;
uniform float unevenness = 0.2;

const float NOISE_PX = 48.0;
// As rivers.rs: added to the distance from an end that joins another river, or that is a mouth; and how far a mouth
// runs on into its water, in map pixels.
const float JOINED = 1.0e4;
const float MOUTH = 2.0e4;
const float RUN_IN = 1.2;
const vec3 SUN = vec3(-0.55, 0.68, -0.48);

// Screen pixels from the curve (positive on the side the even vertices are pushed to), and the half width there; map
// pixels along the river, for the noise along it; map pixels a screen pixel; map pixels to its mouth (negative past
// it, in the water; huge with no mouth); how much shows (thin rivers far off and springs fade); the meanders' phase,
// and their swing in screen pixels.
varying float across;
varying float half_width;
varying float along_river;
varying float map_px;
varying float mouth;
varying float shown;
varying float phase;
varying float swing;

void vertex() {
	vec2 course = VERTEX.xz;
	VERTEX.y = ground_height(course, 0.0) + 0.01;
	// Map pixels per screen pixel at this depth (the projection's y is flipped on Vulkan, hence abs).
	float depth = -(MODELVIEW_MATRIX * vec4(VERTEX, 1.0)).z;
	map_px = 2.0 * depth / (abs(PROJECTION_MATRIX[1][1]) * VIEWPORT_SIZE.y);
	shown = smoothstep(0.3, 1.0, width_scale * CUSTOM0.z / map_px);
	float half_w = 0.5 * max((least_width + width_per_weight * CUSTOM0.z) / map_px, 3.0);

	// Each end: a mouth, joined to another river, or a spring.
	float from_start = CUSTOM1.x;
	float from_end = CUSTOM1.y;
	bool mouth_start = from_start > 0.75 * MOUTH;
	bool mouth_end = from_end > 0.75 * MOUTH;
	from_start -= mouth_start ? MOUTH : 0.0;
	from_end -= mouth_end ? MOUTH : 0.0;
	along_river = from_start;
	mouth = min(mouth_start ? from_start : JOINED, mouth_end ? from_end : JOINED);
	// Opening toward the mouth over its last widths, and on into the water.
	float opening = mouth_length * 2.0 * half_w * map_px;
	float toward = 1.0 - clamp(mouth / opening, 0.0, 1.0);
	half_w *= 1.0 + mouth_opening * toward * toward + mouth_funnel * clamp(-mouth / RUN_IN, 0.0, 1.0);
	// Thinning to a spring (or to the end of a river lost in the land).
	float spring = max(spring_length, 30.0 * map_px);
	float thin_start = mouth_start ? 1.0 : sqrt(smoothstep(0.0, spring, from_start));
	float thin_end = mouth_end ? 1.0 : sqrt(smoothstep(0.0, spring, from_end));
	half_w *= thin_start * thin_end;
	shown *= (mouth_start ? 1.0 : smoothstep(0.0, 0.3 * spring, from_start)) * (mouth_end ? 1.0 : smoothstep(0.0, 0.3 * spring, from_end));
	half_width = half_w;

	// The meanders, straightening as the river nears its mouth (so it meets the shore where it should), and shown
	// only once they swing some pixels on screen.
	phase = CUSTOM1.z;
	swing = CUSTOM1.w / map_px;
	swing *= smoothstep(0.0, 1.5, mouth);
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
	if (behind_ground(SCREEN_UV, VERTEX, INV_PROJECTION_MATRIX)) {
		discard;
	}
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
	vec2 here = (INV_VIEW_MATRIX * vec4(VERTEX, 1.0)).xz;
	vec2 uv = map_uv(here);
	float footprint = length(fwidth(here));
	// How far the shore is (map pixels, positive on land), and whether this is land.
	float d = (texture(coast_map, uv).r * 255.0 - 128.0) / 8.0;
	float waterline = max(fwidth(d), 1e-4);
	float land = smoothstep(-waterline, waterline, d);
	// How far the land is, in map pixels, as the map's water has it by a shore: the river's bank; past a mouth, in the
	// water, the shore there or the opening river's edge, whichever is further.
	float from_land = max(max(edge - off, 0.0) * map_px, -d);
	// Banks are for the land: past its mouth a river has none.
	float banked = land * smoothstep(-0.05, 0.1, mouth);

	vec3 color;
	float alpha;
	if (map_mode == MODE_TERRAIN) {
		// The terrain's water by a shore (terrain.gdshader), with its waves and its foam.
		float depth_lod = log2(max(footprint / 4.0, 1.0)) + 1.0;
		float depth = max(pow(textureLod(depth_map, uv, depth_lod).r, 2.0) * 6000.0, from_land * 25.0);
		color = mix(shallow_water, deep_water, pow(smoothstep(0.0, 4000.0, depth), 0.6));
		color = mix(color, coastal_water, (1.0 - smoothstep(0.0, 1.2, from_land)) * 0.45 * (1.0 - smoothstep(20.0, 200.0, depth)));
		vec2 drift = clock * vec2(0.004, 0.0025);
		vec4 w1 = texture(noise_map, here * 6.0 / NOISE_PX + drift);
		vec4 w2 = texture(noise_map, here * 15.0 / NOISE_PX - drift * 1.7);
		vec3 wn = normalize(vec3((w1.r - 0.5) + 0.5 * (w2.g - 0.5), 3.0, (w1.b - 0.5) + 0.5 * (w2.a - 0.5)));
		color *= 0.95 + 0.12 * dot(wn.xz, vec2(0.7, 0.7)) * (1.0 - smoothstep(0.04, 0.2, footprint));
		float foam = (1.0 - smoothstep(0.0, 0.12 + footprint, from_land)) * (1.0 - smoothstep(0.1, 0.4, footprint)) * (0.6 + 0.4 * w2.r);
		color = mix(color, foam_color, foam * 0.18 * smoothstep(0.35, 0.65, w2.r + 0.3 * w1.g));
		// A sandy bank outside the water, as a beach along a low coast.
		float bank_width = max(1.2, 0.3 * half_width);
		float bank = (1.0 - smoothstep(edge + 0.4 * bank_width, edge + bank_width, off)) * banked;
		color = mix(sand * (0.88 + 0.12 * w1.g), color, mix(1.0, water, banked));
		alpha = max(water, bank * 0.6 * smoothstep(2.0, 5.0, edge));
	} else {
		// The flat maps' water by a shore (sea.gdshader): coastal water, the earth going under it at the waterline,
		// less in a lake and inland (land all around: the coast field's average over some 32 pixels around is on land).
		float depth = pow(texture(depth_map, uv).r, 2.0) * 6000.0;
		color = mix(flat_shelf, flat_deep, smoothstep(150.0, 2500.0, depth));
		color = mix(color, flat_coastal, exp(-2.0 * from_land / max(1.5, 10.0 * footprint)));
		vec2 o = 8.0 / map_size;
		float wide = 0.25 * (textureLod(coast_map, uv + vec2(o.x, o.y), 4.0).r + textureLod(coast_map, uv + vec2(-o.x, o.y), 4.0).r
			+ textureLod(coast_map, uv + vec2(o.x, -o.y), 4.0).r + textureLod(coast_map, uv - o, 4.0).r);
		float lake = smoothstep(1.0, 4.0, (wide * 255.0 - 128.0) / 8.0);
		color = mix(color, flat_shallows, flat_shallow_tint * (1.0 - 0.7 * lake) * exp(-2.5 * from_land / max(0.4, 4.0 * footprint)));
		// In the water, the land's shadow on it, as the flat sea has it.
		float reach = max(0.25, 2.5 * footprint);
		vec2 sunward = here + normalize(SUN.xz) * reach;
		float land_there = smoothstep(0.0, 0.3, (texture(coast_map, map_uv(sunward)).r * 255.0 - 128.0) / 8.0);
		color *= 1.0 - (1.0 - land) * land_shadow * land_there * exp(-1.5 * max(-d, 0.0) / reach) * (1.0 - smoothstep(2.0, 4.0, footprint));
		// The coasts' brown line along the banks.
		float shore_line = 0.55 * (1.0 - smoothstep(0.45, 1.1, abs(off - edge))) * smoothstep(2.0, 4.0, edge) * banked;
		alpha = shore_line + water * (1.0 - shore_line);
		color = (coast_color * shore_line + color * water * (1.0 - shore_line)) / max(alpha, 1e-4);
	}
	ALBEDO = color;
	// On land only, as sharp as the map's waterline; but over its mouth whatever is drawn there (the shore across it),
	// and past it over the water only, fading out toward the end of its run.
	float over = mix(land, 1.0, 1.0 - smoothstep(0.3, 0.6, mouth));
	over *= mix(1.0, 1.0 - land, smoothstep(0.3, 0.5, -mouth));
	over *= 1.0 - smoothstep(0.3 * RUN_IN, RUN_IN, -mouth);
	ALPHA = alpha * shown * over;
}
