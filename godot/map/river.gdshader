// Rivers, lying on the ground: strips (crates/mapmesh/src/rivers.rs, smoothed into curves with rounded corners, drawn
// on the borders they run along) about as wide as a river truly is, a little wider for a small one (CUSTOM0.z, the
// stroke weight, growing downstream and eased where rivers join), never thinner than three screen pixels; how soon a
// river shows as the camera comes in goes by its weight, so brooks appear only up close. It meanders: its course
// swings from side to side, bends some fifteen of its widths apart, each its own (CUSTOM1.zw: the meanders' phase
// along it and how far they swing, none where rivers meet or along a border), shown once they're wide enough on screen;
// on that its course wanders a little and each bank is uneven on its own (noise along it). CUSTOM1.xy: how far along it
// is from either end, in map pixels, with JOINED added at an end that joins another river and MOUTH at one on the sea
// or a lake. A spring thins to nothing and fades into the ground.
//
// What the ground makes of it (CUSTOM2, from how steeply it falls: rivers.rs's `beds`), as rivers that keep their
// natural course look from above (aerial photographs of the Tagliamento, the last of the Alps' great gravel rivers
// left braided, Tockner et al. 2003, Gurnell et al. 2001; the Piave's and the Brenta's beds on the Austrian survey
// of 1805, Comiti et al. 2011, Surian and Rinaldi 2003; the Po's islands and the Arno's renai on Leonardo's maps of
// the Arno valley, c. 1503, and Magini's Italia, 1620; Leopold & Wolman 1960 on point bars and outer-bend pools):
// - its width swells and narrows along it (x), widening slightly at bends, never a ruled canal;
// - where it comes out of the mountains onto the plain its gravel bed (y: how many times wider than its water) is
//   wide and irregular, its water running in threads that part and join round cobble and shingle bars, the higher
//   bars grown over with seasonal willow scrub; it runs straight down its bed, not in meanders;
// - lower down, where it falls less, it wanders among streamlined islands (z), wooded in the middle with a sand rim;
// - on the plain it meanders, and on the inside of bends (w: how sharply its course bends, toward the first side,
//   with its meanders' own bend) lies a crescent point bar of sand and gravel, the deep thalweg against the outer bank;
// - its water is the colour of what it carries: the plain's rivers olive-brown-green with silt, the Alpine rivers
//   clear grey-blue over their gravel, darker where deep, shoaling over submerged earth near banks and bars, with
//   flowing current ripples up close;
// - its banks are no uniform stroke: a soft, irregular margin of damp bank earth whose colour and grain come directly
//   from the ground around it (land_color.gdshaderinc), and outside walled town cores (town_flats) broken galleries of
//   willow and poplar rendered as lit, seasonal tree crowns with south-east shade matching terrain.gdshader.
// A river and the water it runs into are one water: at its mouth its water turns to the map's own water by a shore,
// so river and lake are the same colour there; the river opens toward its mouth and runs on past it into the water
// (where CUSTOM1's distance is negative), wider still, with no banks there, fading out where the water around is the
// same; over the mouth it hides the shore the map draws across it, so its banks run on into the shores either side.
// At a tight bend no vertex is pushed further in than the bend allows (CUSTOM0.w), so the strip never folds.
// On the flat maps, the flat sea's water with the coasts' brown shore line, as the lakes have there, its width
// swelling as on the terrain but with no gravel bed.
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled, depth_draw_always, blend_mix;
// What stands on the ground (towns' houses and bridges, soldiers) marks its pixels in the stencil: the water keeps off
// them, so a bridge stands over its river.
stencil_mode read, compare_not_equal, 2;

#include "res://map/land_color.gdshaderinc"
#include "res://map/behind.gdshaderinc"
#include "res://map/coast.gdshaderinc"

// 255 x sqrt(metres / 6000): the water's depth.
uniform sampler2D depth_map : filter_linear_mipmap, repeat_enable;
// The terrain's water (terrain.gdshader): its shallows, its water along the coast, its deep, its foam.
uniform vec3 shallow_water : source_color = vec3(0.18, 0.41, 0.47);
uniform vec3 coastal_water : source_color = vec3(0.32, 0.6, 0.58);
uniform vec3 deep_water : source_color = vec3(0.05, 0.16, 0.28);
uniform vec3 foam_color : source_color = vec3(0.78, 0.83, 0.8);
// A river's own water: clear over gravel (the Alpine rivers, glacial blue-grey), and olive-grey-green with the silt
// the plain's rivers carry (the Po, the Arno, the Tiber); darker where deep.
uniform vec3 clear_river : source_color = vec3(0.27, 0.43, 0.45);
uniform vec3 silty_river : source_color = vec3(0.33, 0.41, 0.34);
uniform float river_depth_shade = 0.26;
// The pale limestone and dolomite gravel of the Alpine beds; the sand/shingle of a point bar; the summer colour of
// willow scrub on the bars and of willow, alder and poplar galleries along the banks (tinted by season_leaf()).
uniform vec3 gravel : source_color = vec3(0.76, 0.73, 0.65);
uniform vec3 bar_sand : source_color = vec3(0.76, 0.70, 0.56);
uniform vec3 scrub : source_color = vec3(0.36, 0.40, 0.23);
uniform vec3 bank_wood : source_color = vec3(0.29, 0.34, 0.17);
uniform vec3 understory : source_color = vec3(0.09, 0.10, 0.06);
// How much of the ground's own colour the gravel, the sand and the woods take.
uniform float ground_share = 0.34;
// The flat maps' water (sea.gdshader) and their coasts' line (line.gdshader).
uniform vec3 flat_coastal : source_color = vec3(0.5, 0.68, 0.71);
uniform vec3 flat_shelf : source_color = vec3(0.43, 0.6, 0.66);
uniform vec3 flat_deep : source_color = vec3(0.27, 0.42, 0.53);
uniform vec3 flat_shallows : source_color = vec3(0.68, 0.66, 0.53);
uniform float flat_shallow_tint = 0.6;
uniform vec3 coast_color : source_color = vec3(0.3, 0.22, 0.14);
// A river's width in map pixels (a map pixel is some 5 km): least_width, and width_per_weight more per unit of stroke
// weight (a great river of weight 2 about 1.7 km, a brook some 650 m), as rivers.rs has it.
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
uniform float unevenness = 0.22;
// The screen pixels across over which a gravel bed opens out of the river's water as the camera comes in.
uniform vec2 bed_shown_px = vec2(12.0, 28.0);
// Two-pass closest-to-course resolution (as band.gdshader): first depth alone so overlapping bend rectangles and
// confluences resolve to the single nearest piece without doubling translucent alpha, then color.
uniform bool depth_only = false;

// As rivers.rs: added to the distance from an end that joins another river, or that is a mouth; how far a mouth
// runs on into its water, in map pixels; how much wider than its water a fully braided bed is.
const float JOINED = 1.0e4;
const float MOUTH = 2.0e4;
const float RUN_IN = 1.2;
const float BED = 2.2;
// The woods' clumps along the banks, in map pixels (some 350 metres).
const float WOOD_CLUMP = 0.11;
const vec3 SUN = vec3(-0.55, 0.68, -0.48);

// Packed into 4 vec4 varyings (staying well within Vulkan's varying location limit):
// v_geom:    (across, strip_reach, half_width, water_half)
// v_course:  (along_river, map_px, mouth, shown)
// v_meander: (phase, swing, bend, beds)
// v_bed:     (braid, stony, isles, per_map_px)
varying vec4 v_geom;
varying vec4 v_course;
varying vec4 v_meander;
varying vec4 v_bed;

void vertex() {
	float place = VERTEX.y;
	vec2 course = VERTEX.xz;
	float center_y = ground_height(course, 0.0);
	VERTEX.y = center_y + 0.01;
	// Map pixels per screen pixel at this depth (the projection's y is flipped on Vulkan, hence abs).
	// Floor depth by camera height above ground so vertices just behind the near plane on tilted close views never
	// get negative/tiny map_px (which would flip reach backwards into a bowtie wedge).
	float cam_h = max(CAMERA_POSITION_WORLD.y - VERTEX.y, 0.5);
	float depth = max(-(MODELVIEW_MATRIX * vec4(VERTEX, 1.0)).z, 0.5 * cam_h);
	float map_px = 2.0 * depth / (abs(PROJECTION_MATRIX[1][1]) * VIEWPORT_SIZE.y);
	float shown = smoothstep(0.3, 1.0, width_scale * CUSTOM0.z / map_px);
	// Its water as wide as its weight and its swelling make it; its gravel bed wider, shown once it is some pixels
	// across (far off, a braided river is a thread of water like any other), and on the terrain only.
	float water_px = (least_width + width_per_weight * CUSTOM0.z) * CUSTOM2.x / map_px;
	float bed_px = water_px * CUSTOM2.y;
	float bed_shown = map_mode == MODE_TERRAIN ? smoothstep(bed_shown_px.x, bed_shown_px.y, bed_px) : 0.0;
	float half_w = 0.5 * max(mix(water_px, bed_px, bed_shown), 3.0);
	float water_w = 0.5 * max(water_px, 3.0);
	float stony = CUSTOM3.y;
	float braid = clamp((CUSTOM2.y - 1.0) / BED, 0.0, 1.0) * bed_shown;
	float isles = CUSTOM2.z;
	float beds = CUSTOM3.x;
	float bend = CUSTOM2.w;
	// Exact meander phase rate per map pixel (1 / min(MEANDER * weight, MOST_MEANDER)), avoiding screen derivatives.
	float per_map_px = 1.0 / max(min(10.0 * CUSTOM0.z, 4.0), 0.1);

	// Each end: a mouth, joined to another river, or a spring.
	float from_start = CUSTOM1.x;
	float from_end = CUSTOM1.y;
	bool mouth_start = from_start > 0.75 * MOUTH;
	bool mouth_end = from_end > 0.75 * MOUTH;
	bool joined_start = !mouth_start && from_start > 0.75 * JOINED;
	from_start -= mouth_start ? MOUTH : 0.0;
	from_end -= mouth_end ? MOUTH : 0.0;
	// Strip JOINED (10000) too so along_river stays small with full float32 precision at closest zoom.
	float along_river = from_start - (joined_start ? JOINED : 0.0);
	float mouth = min(mouth_start ? from_start : JOINED, mouth_end ? from_end : JOINED);
	// Opening toward the mouth over its last widths, and on into the water.
	float opening = mouth_length * 2.0 * half_w * map_px;
	float toward = 1.0 - clamp(mouth / opening, 0.0, 1.0);
	float open = 1.0 + mouth_opening * toward * toward + mouth_funnel * clamp(-mouth / RUN_IN, 0.0, 1.0);
	// Thinning to a spring (or to the end of a river lost in the land).
	float spring = max(spring_length, 30.0 * map_px);
	float thin_start = mouth_start ? 1.0 : sqrt(smoothstep(0.0, spring, from_start));
	float thin_end = mouth_end ? 1.0 : sqrt(smoothstep(0.0, spring, from_end));
	half_w *= open * thin_start * thin_end;
	water_w *= open * thin_start * thin_end;
	shown *= (mouth_start ? 1.0 : smoothstep(0.0, 0.3 * spring, from_start)) * (mouth_end ? 1.0 : smoothstep(0.0, 0.3 * spring, from_end));

	// The meanders, straightening as the river nears its mouth (so it meets the shore where it should), and shown
	// only once they swing some pixels on screen.
	float phase = CUSTOM1.z;
	float swing = CUSTOM1.w / map_px;
	swing *= smoothstep(0.0, 1.5, mouth);
	swing *= smoothstep(2.0, 6.0, swing);

	// Room for the meanders, the wandering, the banks and their woods, and soft edges; shared miters stay inside
	// CUSTOM0.w (only active at far zoom; tight bends split into non-folding rectangles + fans with UNFOLDED).
	float wood_pad = max(5.5, (1.05 + 0.55 * braid) * half_w) * step(3.5, half_w);
	float reach = half_w * (1.0 + wander + unevenness + 0.24 * braid) + 1.4 * swing + wood_pad + 2.0;
	reach = min(reach, CUSTOM0.w / map_px);
	VERTEX.xz += CUSTOM0.xy * reach * map_px;
	// Keep wide braided quads from dipping below a convex alluvial fan or town-flat step into behind_ground().
	VERTEX.y = max(ground_height(VERTEX.xz, 0.0), center_y) + 0.01;
	float across = place * reach;

	v_geom = vec4(across, reach, half_w, water_w);
	v_course = vec4(along_river, map_px, mouth, shown);
	v_meander = vec4(phase, swing, bend, beds);
	v_bed = vec4(braid, stony, isles, per_map_px);
}

// A number from 0 to 1 for each integer.
float hash(int i) {
	uint h = uint(i) * 747796405u + 2891336453u;
	h = ((h >> ((h >> 28u) + 4u)) ^ h) * 277803737u;
	return float((h >> 22u) ^ h) / 4294967295.0;
}

// 0 to 1 for a cell of a 2D integer grid (coordinate-safe at any map position, as terrain.gdshader's hash).
float hash2d(vec2 cell) {
	uvec2 q = uvec2(ivec2(floor(cell))) * uvec2(1597334673u, 3812015801u);
	uint n = (q.x ^ q.y) * 1597334673u;
	return float(n >> 8u) / 16777216.0;
}

vec2 hash2v(vec2 cell) {
	return vec2(hash2d(cell), hash2d(cell + vec2(1031.0, 2617.0)));
}

// Smooth noise from -1 to 1, a value at each integer.
float noise1(float x) {
	float i = floor(x);
	float f = x - i;
	return 2.0 * mix(hash(int(i)), hash(int(i) + 1), f * f * f * (f * (f * 6.0 - 15.0) + 10.0)) - 1.0;
}

// Smooth noise from 0 to 1 over the plane, a value at each whole point.
float noise2(vec2 p) {
	vec2 i = floor(p);
	vec2 f = p - i;
	vec2 u = f * f * (3.0 - 2.0 * f);
	float h00 = hash2d(i);
	float h10 = hash2d(i + vec2(1.0, 0.0));
	float h01 = hash2d(i + vec2(0.0, 1.0));
	float h11 = hash2d(i + vec2(1.0, 1.0));
	return mix(mix(h00, h10, u.x), mix(h01, h11, u.x), u.y);
}

// Gradient noise over the plane, about -0.7 to 0.7, 0 at each whole point: its zero lines wind and part and join as
// the threads of a braided river do.
vec2 slant(vec2 c) {
	float a = 6.2831853 * hash2d(c);
	return vec2(cos(a), sin(a));
}
float gnoise(vec2 p) {
	vec2 i = floor(p);
	vec2 f = p - i;
	vec2 u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
	float a = dot(slant(i), f);
	float b = dot(slant(i + vec2(1.0, 0.0)), f - vec2(1.0, 0.0));
	float c = dot(slant(i + vec2(0.0, 1.0)), f - vec2(0.0, 1.0));
	float d = dot(slant(i + vec2(1.0, 1.0)), f - vec2(1.0, 1.0));
	return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

// Tree crowns on a jittered grid (after terrain.gdshader's crowns), `per_px` a map pixel, each kept with chance
// `mass`: returns (cover, how lit from the north-west, south-east shade cast on what lies below).
vec3 river_crowns(vec2 xz, float per_px, float mass, float size) {
	vec2 p = xz * per_px;
	vec2 base = floor(p - 0.5);
	float top = -1.0;
	vec3 found = vec3(0.0, 0.5, 0.0);
	vec3 sun_dir = normalize(SUN);
	for (int j = 0; j < 2; j++) {
		for (int i = 0; i < 2; i++) {
			vec2 cell = base + vec2(float(i), float(j));
			if (hash2d(cell + vec2(91.0, 7.0)) >= mass * 1.15) {
				continue;
			}
			float r = size * (0.78 + 0.44 * hash2d(cell + vec2(37.0, 3.0)));
			vec2 d = (p - cell - 0.2 - 0.6 * hash2v(cell)) / r;
			float d2 = dot(d, d);
			vec2 s = d - vec2(0.45, 0.4);
			found.z = max(found.z, 1.0 - smoothstep(0.55, 1.0, length(s)));
			if (d2 < 1.0) {
				float h = sqrt(1.0 - d2) + 0.4 * hash2d(cell + vec2(5.0, 11.0));
				if (h > top) {
					top = h;
					vec3 normal = normalize(vec3(d.x, sqrt(1.0 - d2) * 0.8, d.y));
					found.x = 1.0 - smoothstep(0.72, 1.0, sqrt(d2));
					found.y = clamp(dot(normal, sun_dir) * 0.85 + 0.15 * hash2d(cell + vec2(3.0, 17.0)), 0.0, 1.0);
				}
			}
		}
	}
	return found;
}

// Shaded seasonal riparian tree canopy at `xz` for a given `mass` (0 to 1), matching terrain.gdshader's forest look:
// returns vec4(rgb, cover) and writes south-east cast shadow into `cast_shade`.
vec4 canopy_at(vec2 xz, float mass, vec3 base_leaf, float light, float footprint, out float cast_shade) {
	cast_shade = 0.0;
	if (mass <= 0.005) {
		return vec4(base_leaf * light, 0.0);
	}
	float clumps_shown = 1.0 - smoothstep(0.04, 0.11, footprint);
	float crowns_shown = 1.0 - smoothstep(0.012, 0.032, footprint);
	float forest_light = mix(light, 1.0, clumps_shown * 0.2);
	vec3 canopy = base_leaf * (0.68 + 0.24 * noise2(xz * 12.0));
	float cov = smoothstep(0.15, 0.55, mass) * 0.85;
	if (clumps_shown > 0.0) {
		vec3 clump = river_crowns(xz, 14.0, mass, 0.78);
		vec3 lit = base_leaf * (0.48 + 0.78 * clump.y);
		vec3 clumped = mix(understory * (1.0 - 0.3 * clump.z), lit, clump.x);
		float clump_cov = clamp(clump.x * 0.95 + 0.35 * smoothstep(0.45, 0.9, mass), 0.0, 1.0);
		cast_shade = clump.z * clumps_shown * (1.0 - clump.x);
		if (crowns_shown > 0.0) {
			vec3 crown = river_crowns(xz + 0.37, 38.0, mass, 0.72);
			vec3 hue = mix(vec3(1.0), vec3(1.10, 1.06, 0.84), step(0.65, hash2d(floor(xz * 38.0))));
			vec3 fine_lit = base_leaf * hue * (0.50 + 0.78 * crown.y);
			vec3 fine_canopy = mix(clumped * (1.0 - 0.35 * crown.z), fine_lit, crown.x * clump.x + 0.75 * crown.x * (1.0 - clump.x));
			clumped = mix(clumped, fine_canopy, crowns_shown);
			clump_cov = mix(clump_cov, clamp(max(crown.x, clump.x * 0.85), 0.0, 1.0), crowns_shown);
			cast_shade = mix(cast_shade, max(clump.z * 0.65, crown.z) * (1.0 - max(crown.x, clump.x * 0.7)), crowns_shown);
		}
		canopy = mix(canopy, clumped, clumps_shown);
		cov = mix(cov, clump_cov, clumps_shown);
	}
	return vec4(canopy * forest_light, cov);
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
float along(float along_river, float map_px, float cells, float seed) {
	return smoothstep(5.0, 14.0, cells / map_px) * noise1(along_river / cells + seed);
}

void fragment() {
	if (behind_ground(SCREEN_UV, VERTEX, INV_PROJECTION_MATRIX)) {
		discard;
	}
	float across = v_geom.x;
	float strip_reach = v_geom.y;
	float half_width = v_geom.z;
	float water_half = v_geom.w;
	float along_river = v_course.x;
	float map_px = v_course.y;
	float mouth = v_course.z;
	float shown = v_course.w;
	float phase = v_meander.x;
	float swing = v_meander.y;
	float bend = v_meander.z;
	float beds = v_meander.w;
	float braid = v_bed.x;
	float stony = v_bed.y;
	float isles = v_bed.z;
	float per_map_px = v_bed.w;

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
		shift += min(wander * water_half, 0.12 * wave) * along(along_river, map_px, cells, o) * (i == 0 ? 1.0 : 0.5);
		bank_plus += min(unevenness * half_width, 0.08 * wave) * along(along_river, map_px, cells * 0.7, o + 31.1);
		bank_minus += min(unevenness * half_width, 0.08 * wave) * along(along_river, map_px, cells * 0.7, o + 57.9);
		cells *= 0.3;
	}
	// Screen pixels from the course as it meanders and wanders: across, less where it is, shortened where the course
	// swings at a slant (so it's as wide there as anywhere). Uses analytical per_map_px (no dFdx quantization).
	float swung = meander(phase);
	float slope = swing * (meander(phase + 0.01) - meander(phase - 0.01)) * 50.0 * per_map_px * map_px;
	float x = (across - swing * swung - shift) / sqrt(1.0 + min(slope * slope, 4.0));
	// Extra organic edge irregularity in braided gravel beds so shingle lobes never read as a ruled ribbon.
	float braid_jag = braid > 0.01
		? half_width * 0.16 * braid * (gnoise(vec2(beds * 1.15, sign(x) * 1.3 + 5.0)) + 0.45 * gnoise(vec2(beds * 2.8, sign(x) * 2.7 + 19.0)))
		: 0.0;
	float edge = max(half_width + (x > 0.0 ? bank_plus : bank_minus) + braid_jag, 0.5);
	float off = abs(x);
	float in_bed = 1.0 - smoothstep(edge - 0.7, edge + 0.7, off);
	vec2 here = (INV_VIEW_MATRIX * vec4(VERTEX, 1.0)).xz;
	vec2 here_rel = (mat3(INV_VIEW_MATRIX) * VERTEX).xz;
	vec2 uv = map_uv(here);
	float footprint = max(length(fwidth(here_rel)), map_px * 0.5);
	// How far the shore is (map pixels, positive on land), and whether this is land.
	float d = coast_dist(here, map_size, footprint);
	float waterline = max(fwidth(d), 1e-4);
	float land = smoothstep(-waterline, waterline, d);
	// On land only, as sharp as the map's waterline; but over its mouth whatever is drawn there (the shore across it),
	// and past it over the water only, fading out toward the end of its run.
	float over = mix(land, 1.0, 1.0 - smoothstep(0.3, 0.6, mouth));
	over *= mix(1.0, 1.0 - land, smoothstep(0.3, 0.5, -mouth));
	over *= 1.0 - smoothstep(0.3 * RUN_IN, RUN_IN, -mouth);
	if (over <= 0.001) {
		discard;
	}
	// How far the land is, in map pixels, as the map's water has it by a shore: the river's bank; past a mouth, in the
	// water, the shore there or the opening river's edge, whichever is further.
	float from_land = max(max(edge - off, 0.0) * map_px, -d);
	// Banks are for the land: past its mouth a river has none.
	float banked = land * smoothstep(-0.05, 0.1, mouth);
	// Across the bed, from -1 to 1.
	float xn = clamp(x / edge, -1.5, 1.5);

	vec3 color = vec3(0.0);
	float alpha = 0.0;
	if (map_mode == MODE_TERRAIN) {
		// Discard empty outer margin and resolve overlapping bend/confluence pieces to the single piece closest to its
		// river course (in [0.91, 0.99], in front of both the terrain and the border bands' 0.5..0.9).
		float max_off = edge + 0.8;
		if (half_width > 3.5 && banked > 0.01) {
			float max_bank = max(1.6, edge * 0.28);
			float max_wood = max(3.5, (0.72 + 0.35 * braid) * edge) * 1.15;
			max_off = edge + max(max_bank, max_wood);
		}
		if (off > max_off) {
			discard;
		}
		float norm_dist = clamp(off / max(edge, 1.0), 0.0, 4.0);
		DEPTH = 0.91 + 0.08 * (1.0 - 0.25 * norm_dist) + (depth_only ? 0.0 : 2e-6);
		if (!depth_only) {
			// The water: the river's own toward its middle, darker where deep (the deep thalweg runs along the outside of
			// a bend); the terrain's water by a shore at and past its mouth, with waves and close-up current ripples.
		float depth_lod = log2(max(footprint / 4.0, 1.0)) + 1.0;
		float sea_depth = max(pow(textureLod(depth_map, uv, depth_lod).r, 2.0) * 6000.0, from_land * 25.0);
		vec3 sea = mix(shallow_water, deep_water, pow(smoothstep(0.0, 4000.0, sea_depth), 0.6));
		sea = mix(sea, coastal_water, (1.0 - smoothstep(0.0, 1.2, from_land)) * 0.45 * (1.0 - smoothstep(20.0, 200.0, sea_depth)));
		float k = bend - swing * map_px * pow(6.2831853 * per_map_px, 2.0) * swung;
		float tight = abs(k) * edge * map_px;
		float deep_at = -0.45 * sign(k) * smoothstep(0.012, 0.09, tight);
		float deep = clamp(1.0 - pow(xn - deep_at, 2.0), 0.0, 1.0) * (1.0 - braid);
		vec3 own = mix(silty_river, clear_river, max(stony, 0.45 * isles));
		own *= 1.0 - river_depth_shade * deep;
		vec3 water_color = mix(sea, own, smoothstep(0.3, 2.5, mouth) * banked);
		vec2 drift = clock * vec2(0.004, 0.0025);
		vec4 w1 = texture(noise_map, here * 6.0 / NOISE_PX + drift);
		vec4 w2 = texture(noise_map, here * 15.0 / NOISE_PX - drift * 1.7);
		vec3 wn = normalize(vec3((w1.r - 0.5) + 0.5 * (w2.g - 0.5), 3.0, (w1.b - 0.5) + 0.5 * (w2.a - 0.5)));
		water_color *= 0.95 + 0.12 * dot(wn.xz, vec2(0.7, 0.7)) * (1.0 - smoothstep(0.04, 0.2, footprint));
		// Fine flow-aligned current ripples up close so rivers read as living flowing water rather than flat teal.
		float ripple_shown = (1.0 - smoothstep(0.015, 0.045, footprint)) * banked;
		if (ripple_shown > 0.01) {
			float r1 = gnoise(vec2(beds * 3.8 - clock * 0.25, xn * 8.5 + 2.3));
			float r2 = gnoise(vec2(beds * 8.5 - clock * 0.45, xn * 17.0 + 13.7)) * smoothstep(16.0, 40.0, edge);
			float current = 0.65 * r1 + 0.35 * r2;
			water_color *= 1.0 + 0.095 * current * ripple_shown;
		}
		float foam = (1.0 - smoothstep(0.0, 0.12 + footprint, from_land)) * (1.0 - smoothstep(0.1, 0.4, footprint)) * (0.6 + 0.4 * w2.r);
		water_color = mix(water_color, foam_color, foam * 0.18 * smoothstep(0.35, 0.65, w2.r + 0.3 * w1.g) * (1.0 - banked));

		// Thin on screen, a river is its water alone: the ground, its bed, its bars and its woods only once it is some
		// pixels across (far off, they would cost and not show).
		vec3 bed_color = water_color;
		float bed_alpha = 1.0;
		vec3 bank_c = water_color;
		float bank_a = 0.0;
		vec3 woods_c = water_color;
		float woods_a = 0.0;
		float tree_shade = 0.0;
		if (half_width > 3.5) {
			// Whether this point lies inside a town's built-up flat (quays, streets, walls): keep riverside woodland
			// galleries off urban cobbles and reduce bar intrusion under bridges.
			float urban = 0.0;
			vec2 tf = (here - town_flats_rect.xy) / town_flats_rect.zw;
			if (tf.x > 0.0 && tf.y > 0.0 && tf.x < 1.0 && tf.y < 1.0) {
				urban = textureLod(town_flats, tf, 0.0).g;
			}
			// The ground about it: its colour, photo grain and light, for banks, bars and gravel to take from the soil.
			float sun;
			float light = land_light(here, footprint, sun);
			vec3 ground_here = land_ground(here, footprint);
			vec3 soil_grain = grain(here, 0.88);
			vec3 leaf_season = pow(season_leaf(), vec3(2.2));
			// Gravel, sand and seasonal riparian foliage grounded in the land's own colour.
			vec3 grit = mix(gravel, ground_here, ground_share) * mix(vec3(1.0), soil_grain, 0.55) * light;
			vec3 sand_c = mix(bar_sand, ground_here, 0.32) * mix(vec3(1.0), soil_grain, 0.5) * light;
			vec3 scrub_leaf = mix(ground_here * 0.90, scrub * leaf_season, 0.62);
			vec3 wood_leaf = mix(ground_here * 0.88, bank_wood * leaf_season, 0.62);
			float fine_shown = 1.0 - smoothstep(0.004, 0.015, footprint);
			float grain2 = noise2(here * 85.0);
			float mottle = gnoise(here * 9.0) + 0.5 * gnoise(here * 23.0 + 3.0);

			// What in the bed is land (gravel, sand, islands) rather than water, and its colour.
			float dry = 0.0;
			vec3 dry_c = grit;
			float shoal = 0.0;
			vec3 shoal_c = sand_c;
			// A braided bed (greto): threads of water parting and joining round cobble/shingle bars, the main thread
			// wandering from side to side; higher bars grown over with seasonal willow scrub; gravel darker and wet
			// beside the threads, weathered toward the local soil toward the outer margins.
			// Eased gently from 0.02 to 0.55 so braided beds taper smoothly into single channels without a V-pinch.
			float braided = smoothstep(0.02, 0.55, braid);
			if (braided > 0.0) {
				vec2 q = vec2(beds / 2.6, xn * 1.5);
				// World-space organic warp softens bend-bisector kinks in wide braided beds up close.
				q += 0.16 * vec2(gnoise(here * 5.5 + 3.1), gnoise(here * 5.5 + 19.7));
				q.y += 0.35 * gnoise(q * vec2(1.7, 0.8) + 40.0);
				float n = gnoise(q + vec2(0.0, 3.7)) + 0.32 * gnoise(q * vec2(2.3, 2.0) + 11.1);
				float n_w = clamp(fwidth(n), 1e-4, 0.25);
				float thread_w = 0.068 * braided;
				float thread = 1.0 - smoothstep(thread_w - n_w, thread_w + n_w, abs(n));
				thread = mix(0.18 * braided, thread, smoothstep(0.4, 1.2, thread_w / n_w));
				thread *= 1.0 - smoothstep(0.68, 0.90, abs(xn));
				// Secondary finer anastomosing runnels.
				float n2 = gnoise(q * vec2(1.9, 2.4) + vec2(13.0, 29.0));
				float n2_w = clamp(fwidth(n2), 1e-4, 0.25);
				float runnel_w = 0.032 * braided;
				float runnel = (1.0 - smoothstep(runnel_w - n2_w, runnel_w + n2_w, abs(n2)))
					* smoothstep(0.4, 1.2, runnel_w / n2_w)
					* (1.0 - smoothstep(0.55, 0.85, abs(xn))) * 0.8;
				float main_at = 0.46 * noise1(beds / 3.0 + 3.0) * braided * braided;
				float main_half = mix(1.35, 0.155 * (0.75 + 0.5 * noise1(beds / 1.2 + 8.0)), smoothstep(0.0, 0.85, braided));
				float x_w = clamp(fwidth(xn), 1e-4, 0.15);
				float main = 1.0 - smoothstep(main_half - x_w, main_half + x_w, abs(xn - main_at));
				float wet = max(main, max(thread, runnel));
				// Submerged shallow water beside gravel bars.
				float thread_dist = min(abs(n) - thread_w, abs(xn - main_at) - main_half);
				shoal = (1.0 - smoothstep(-0.10, 0.0, thread_dist)) * wet * 0.45 * braided;
				shoal_c = grit * 0.82;
				// Higher bars grown over with seasonal willow scrub (real lit crowns, not flat ovals).
				float m = gnoise(vec2(beds / 1.3, xn * 2.1) + 17.0) + 0.4 * gnoise(vec2(beds / 0.5, xn * 4.2) + 5.0);
				float scrub_mass = smoothstep(0.20, 0.42, m) * (1.0 - smoothstep(0.72, 0.94, abs(xn))) * (1.0 - wet) * smoothstep(0.25, 0.65, braided);
				float scrub_shade = 0.0;
				vec4 scrub_can = canopy_at(here, scrub_mass, scrub_leaf, light, footprint, scrub_shade);
				// Wet dark shingle along the water threads, dry washed pale shingle on active crowns, soil-weathered
				// older gravel toward the outer margin of the bed.
				float damp = 1.0 - smoothstep(0.0, 0.16, max(thread_dist, 0.0));
				vec3 outer_grit = mix(grit, ground_here * light * 0.95, 0.52 * smoothstep(0.55, 0.95, abs(xn)));
				vec3 bar = outer_grit * (1.0 - 0.24 * damp) * (1.0 + 0.12 * fine_shown * (grain2 - 0.5));
				bar = mix(bar, mix(grit, ground_here * light, 0.55) * 0.90, 0.42 * smoothstep(-0.05, 0.48, mottle));
				bar *= 1.0 - 0.28 * scrub_shade;
				bar = mix(bar, scrub_can.rgb, scrub_can.a);
				dry = (1.0 - wet) * smoothstep(0.05, 0.45, braided);
				dry_c = bar;
			}
			// One channel: on the inside of bends a crescent sand/gravel point bar, water deep against the outer bank;
			// and on wandering or great rivers outside urban bridges, streamlined mid-stream islands.
			float single = (1.0 - braided) * smoothstep(3.5, 8.0, edge);
			if (single > 0.01) {
				// Curvature-driven point bar on the inside of bends, plus subtle alternating bars on wandering reaches.
				float bend_strength = smoothstep(0.005, 0.045, tight);
				float alt_side = gnoise(vec2(beds / 3.2, 4.7));
				float alt_bar = (0.14 + 0.22 * isles) * smoothstep(0.22, 0.68, alt_side * sign(x));
				float bar_noise = 0.68 + 0.32 * noise1(beds / 2.2 + 21.0) + 0.18 * gnoise(vec2(beds * 1.5, xn * 2.4));
				float urban_bar = mix(1.0, 0.40, smoothstep(0.2, 0.65, urban));
				float inside = step(0.0, x * k);
				float bar = clamp((inside * bend_strength + alt_bar) * bar_noise * urban_bar, 0.0, 0.85);
				float bar_edge = 1.0 - 0.62 * bar;
				float x_w = max(fwidth(xn), 1e-4);
				float point_bar = smoothstep(bar_edge - x_w, bar_edge + x_w, abs(xn)) * step(0.04, bar);
				// Translucent shallow shoal fringe extending into the water off the bar's edge.
				float bar_shoal = (1.0 - smoothstep(0.0, 0.26, bar_edge - abs(xn))) * (1.0 - point_bar) * step(0.04, bar) * 0.58;
				float bar_damp = 1.0 - smoothstep(bar_edge, bar_edge + 0.18, abs(xn));
				vec3 point_c = sand_c * (1.0 - 0.24 * bar_damp) * (1.0 + 0.11 * fine_shown * (grain2 - 0.5));
				// Pioneer willow scrub on the higher rural back of wide point bars.
				float back_bar = smoothstep(bar_edge + 0.20, 0.96, abs(xn)) * smoothstep(0.32, 0.65, bar) * (1.0 - smoothstep(0.15, 0.5, urban));
				if (back_bar > 0.02) {
					float pb_shade = 0.0;
					vec4 pb_can = canopy_at(here, back_bar * 0.85, scrub_leaf, light, footprint, pb_shade);
					point_c *= 1.0 - 0.22 * pb_shade;
					point_c = mix(point_c, pb_can.rgb, pb_can.a * 0.85);
				}

				// Streamlined mid-stream islands only on wide, open stretches away from tight urban bridges.
				float great = smoothstep(0.11, 0.18, edge * map_px);
				float isle_amount = max(isles, 0.55 * great) * smoothstep(10.0, 18.0, edge) * (1.0 - smoothstep(0.2, 0.6, urban));
				float island = 0.0;
				vec3 island_c = sand_c;
				if (isle_amount > 0.02) {
					vec2 iq = vec2(beds / 4.2, xn * 1.15);
					float n = gnoise(iq + 29.0) + 0.35 * gnoise(iq * 2.1 + 5.0);
					float at = 0.52 - 0.14 * isle_amount;
					float n_w = max(fwidth(n), 1e-4);
					island = smoothstep(at - n_w, at + n_w, n) * (1.0 - smoothstep(0.36, 0.62, abs(xn)));
					float isle_shoal = (1.0 - smoothstep(0.0, 0.10, at - n)) * (1.0 - island) * (1.0 - smoothstep(0.42, 0.72, abs(xn))) * 0.45;
					bar_shoal = max(bar_shoal, isle_shoal);
					float isle_damp = 1.0 - smoothstep(at, at + 0.07, n);
					island_c = sand_c * (1.0 - 0.22 * isle_damp);
					float isle_wood = smoothstep(at + 0.05, at + 0.16, n);
					float isle_shade = 0.0;
					vec4 isle_can = canopy_at(here, isle_wood, wood_leaf, light, footprint, isle_shade);
					island_c *= 1.0 - 0.25 * isle_shade;
					island_c = mix(island_c, isle_can.rgb, isle_can.a);
				}

				float sandy = max(point_bar, island);
				vec3 single_c = mix(point_c, island_c, island);
				dry = mix(dry, sandy, single);
				dry_c = mix(dry_c, single_c, single * sandy);
				shoal = max(shoal, bar_shoal * single);
				shoal_c = mix(shoal_c, sand_c * 0.84, single);
			}

			// Shallow translucent water margin along the banks (tinted by local soil) + soft damp edge right at the
			// waterline, so water sits in its earthen bed rather than lying flat over the terrain.
			float bank_shoal = (1.0 - smoothstep(0.0, max(2.2, 0.18 * edge), edge - off)) * banked * (1.0 - braided) * (1.0 - dry);
			vec3 bank_soil = ground_here * mix(vec3(1.0), soil_grain, 0.45) * vec3(0.95, 0.90, 0.80) * light;
			water_color = mix(water_color, mix(water_color, bank_soil * 0.72, 0.45), bank_shoal * 0.52);
			water_color = mix(water_color, shoal_c * 0.85, shoal * 0.58);
			float wet_edge = (1.0 - smoothstep(0.0, max(1.4, 0.08 * edge), edge - off)) * banked;
			water_color *= 1.0 - 0.16 * wet_edge;
			bed_color = mix(water_color, dry_c, dry);
			// A gravel bed feathers organically into the ground at its sides (shingle lobes, never a ruled strip).
			float edge_feather = smoothstep(0.68, 1.0, abs(xn));
			bed_alpha = mix(1.0, 1.0 - 0.72 * edge_feather, braided * dry);

			// Soil-derived earthen bank margin just outside the waterline on single-channel rivers: uneven width,
			// damp dark soil near the water fading softly into the surrounding terrain (no beige stroke!).
			if (banked > 0.01 && braided < 0.95) {
				float beyond_px = off - edge;
				float bank_var = 0.6 + 0.4 * gnoise(vec2(beds * 1.4, sign(x) * 3.1 + 9.0));
				float bank_w = max(1.6, edge * (0.15 + 0.10 * bank_var)) * mix(1.0, 0.42, smoothstep(0.2, 0.65, urban));
				float on_bank = (1.0 - smoothstep(0.0, bank_w, beyond_px)) * smoothstep(-1.0, 0.4, beyond_px) * (1.0 - braided) * banked;
				float damp_soil = 1.0 - smoothstep(0.0, 0.55 * bank_w, max(beyond_px, 0.0));
				bank_c = bank_soil * mix(0.94, 0.68, damp_soil);
				bank_a = on_bank * mix(0.62, 0.82, damp_soil) * smoothstep(3.5, 8.0, edge);
			}

			// Along the banks outside walled town cores, broken galleries of willow and poplar rendered as lit,
			// seasonal tree crowns with south-east shade; meadows reach the water between the clumps.
			float beyond = (off - edge) * map_px;
			float wood_reach = max(3.5, (0.72 + 0.35 * braid) * edge) * map_px;
			float g = gnoise(here / WOOD_CLUMP) + 0.35 * gnoise(here / (0.45 * WOOD_CLUMP) + 3.0);
			// Fade cleanly to 0 before the strip's outer boundary so clumps never clip in a straight line.
			float strip_fade = 1.0 - smoothstep(0.75, 0.96, abs(across) / max(strip_reach, 1.0));
			float rural = 1.0 - smoothstep(0.12, 0.48, urban);
			float wood_band = smoothstep(-1.2, 0.8, off - edge) * (1.0 - smoothstep(0.35, 1.08, beyond / max(wood_reach, 1e-4)));
			float wood_mass = smoothstep(-0.10, 0.22, g + 0.26 - 0.72 * max(beyond, 0.0) / max(wood_reach, 1e-4))
				* wood_band * banked * rural * strip_fade * smoothstep(3.5, 8.5, edge);
			vec4 wood_can = canopy_at(here, wood_mass, wood_leaf, light, footprint, tree_shade);
			woods_c = wood_can.rgb;
			woods_a = wood_can.a * 0.92;
			tree_shade *= rural * strip_fade * banked * smoothstep(3.5, 8.5, edge);
		}

		// Layer order: river bed (water / gravel / bars) -> earthen soil bank -> cast tree shade -> willow/poplar crowns.
		float bed_a = in_bed * bed_alpha;
		vec3 under_c = bed_color * bed_a + bank_c * bank_a * (1.0 - bed_a);
		float under_a = bed_a + bank_a * (1.0 - bed_a);
		if (under_a > 1e-4) {
			under_c /= under_a;
		}
		under_c *= 1.0 - 0.30 * tree_shade;
		// Tree shadow outside the bed/bank gently darkens the ground too.
		float shade_only = tree_shade * 0.28 * (1.0 - under_a);
		vec3 ground_shadow_c = vec3(0.05, 0.06, 0.04);
		vec3 base_c = under_c * under_a + ground_shadow_c * shade_only;
		float base_a = under_a + shade_only;
		alpha = woods_a + base_a * (1.0 - woods_a);
		color = (woods_c * woods_a + base_c * (1.0 - woods_a)) / max(alpha, 1e-4);
		color = land_haze(color, VERTEX, CAMERA_POSITION_WORLD.y);
		}
	} else {
		// The flat maps' water by a shore (sea.gdshader): coastal water, the earth going under it at the waterline,
		// less in a lake and inland (land all around: the coast field's average over some 32 pixels around is on land).
		// No gravel bed: the river at its water's width.
		float w_edge = max(water_half + (x > 0.0 ? bank_plus : bank_minus), 0.5);
		if (off > w_edge + 1.2) {
			discard;
		}
		float norm_dist = clamp(off / max(w_edge, 1.0), 0.0, 4.0);
		DEPTH = 0.91 + 0.08 * (1.0 - 0.25 * norm_dist) + (depth_only ? 0.0 : 2e-6);
		if (!depth_only) {
			float water = 1.0 - smoothstep(w_edge - 0.6, w_edge + 0.6, off);
			float depth = pow(texture(depth_map, uv).r, 2.0) * 6000.0;
			color = mix(flat_shelf, flat_deep, smoothstep(150.0, 2500.0, depth));
			color = mix(color, flat_coastal, exp(-2.0 * from_land / max(1.5, 10.0 * footprint)));
			float lake = smoothstep(1.0, 4.0, coast_wide(uv, map_size));
			color = mix(color, flat_shallows, flat_shallow_tint * (1.0 - 0.7 * lake) * exp(-2.5 * from_land / max(0.4, 4.0 * footprint)));
			// In the water, the land's shadow on it, as the flat sea has it.
			float reach = max(0.25, 2.5 * footprint);
			vec2 sunward = here + normalize(SUN.xz) * reach;
			float land_there = smoothstep(0.0, 0.3, coast_dist(sunward, map_size, footprint));
			color *= 1.0 - (1.0 - land) * land_shadow * land_there * exp(-1.5 * max(-d, 0.0) / reach) * (1.0 - smoothstep(2.0, 4.0, footprint));
			// The coasts' brown line along the banks.
			float shore_line = 0.55 * (1.0 - smoothstep(0.45, 1.1, abs(off - w_edge))) * smoothstep(2.0, 4.0, w_edge) * banked;
			alpha = shore_line + water * (1.0 - shore_line);
			color = (coast_color * shore_line + color * water * (1.0 - shore_line)) / max(alpha, 1e-4);
		}
	}
	ALBEDO = color;
	ALPHA = depth_only ? 0.0 : alpha * shown * over;
}
