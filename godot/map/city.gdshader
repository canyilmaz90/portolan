// What stands in a port city (settlements.gd, from crates/mapmesh's city): its houses, churches, walls, quays and
// ships, one mesh. Each vertex carries its height above the ground its piece stands on (VERTEX.y), where that
// piece stands (CUSTOM0.xy, so a house stands level on a slope), its color, and in the color's alpha what its face
// is made of. Each stuff has its surface, a photograph of the real thing (plaster, masonry, tiles, planks, brick:
// `surfaces`, with which way each point of it faces in `reliefs`), tinted by the face's color and catching the sun
// by its own grain; and its pattern, drawn here by UV: windows by bay and storey on plaster, each with its
// surround, its glass or its shutters, doors at the street (or an arcade's arches); tall windows on striped marble
// and brick; merlons cut from a battlement's top. The sun is warm and the shade takes the sky's blue. Marked in the
// stencil, so that what is laid on the ground (bands, shadows, the city's own ground) keeps off it.
shader_type spatial;
render_mode unshaded, cull_disabled;
stencil_mode write, compare_always, 2;

#include "res://map/terrain.gdshaderinc"

uniform sampler2DArray surfaces : source_color, filter_linear_mipmap_anisotropic, repeat_enable;
uniform sampler2DArray reliefs : filter_linear_mipmap_anisotropic, repeat_enable;
uniform sampler2D noise_map : filter_linear_mipmap, repeat_enable;
// 1 up close, 0 where the settlements have faded out: the city rises from the ground as the camera comes down.
uniform float fade = 1.0;
// Map pixels to one of the city's own measure (the size it is drawn at).
uniform float unit = 1.7;
// The town's region (crates/mapmesh's Site::style), which photographs its walls, brick and plaster take: 1 Liguria's
// golden blocks, 2 the Po plain's old brick, 3 Tuscany's coursed sandstone (pietra forte), 4 Rome's brick (the
// Aurelian walls are brick-faced), 5 the south's rough yellow tuff, its houses whitewashed, 6 Venice's Istrian stone,
// its houses' plaster over brick.
instance uniform int style = 1;
// Closed solids only, their faces turned outward (an inland town's houses, crates/mapmesh's City::near and ::far): a
// face turned from the camera is left out before it is drawn (the mesh is drawn from both sides for what is not
// closed, a sail, an awning).
instance uniform float closed = 0.0;

// The layer (as settlements.gd's SURFACES count them) of the town's walls' stone.
float stone_layer() {
	return style == 2 || style == 4 ? 12.0 : (style == 3 ? 9.0 : (style == 5 ? 11.0 : (style == 6 ? 10.0 : 1.0)));
}

varying vec3 normal_w;
varying vec3 base;
varying float made_of;
varying vec3 at;
varying float above;
varying float hide_flat;
// 1 on a run of houses drawn as one from afar (crates/mapmesh's ROW), whose houses are told apart by their tints.
varying float one_by_one;

const vec3 SUN = vec3(-0.55, 0.68, -0.48);
const vec3 SUNLIGHT = vec3(1.0, 0.92, 0.78);
const vec3 SKYLIGHT = vec3(0.4, 0.48, 0.62);
const vec3 BOUNCE = vec3(0.36, 0.31, 0.25);

float hash(vec2 cell) {
	uvec2 q = uvec2(ivec2(floor(cell))) * uvec2(1597334673u, 3812015801u);
	uint n = (q.x ^ q.y) * 1597334673u;
	return float(n >> 8u) / 16777216.0;
}

// 1 inside low..high, soft over `soft` at each end.
float within(float x, float low, float high, float soft) {
	return smoothstep(low - soft, low + soft, x) * (1.0 - smoothstep(high - soft, high + soft, x));
}

void vertex() {
	// Level on the ground at its foot (the highest under it, crates/mapmesh's `finish`), its walls carried down to the
	// ground under their lower corners: a house on a hillside stands on a footing, not buried in the slope. Its
	// pattern runs on down with them (CUSTOM0.z: its rows a unit of height), and `above` is below 0 on the footing.
	// A garden wall follows the lie of the land instead (CUSTOM0.w).
	float level = ground_height(CUSTOM0.w > 0.5 ? VERTEX.xz : CUSTOM0.xy, 0.0);
	float standing_on = level;
	if (VERTEX.y <= 0.0) {
		standing_on = min(level, ground_height(VERTEX.xz, 0.0) - 0.002);
	}
	float drop = level - standing_on;
	above = VERTEX.y - drop;
	UV.y -= drop * CUSTOM0.z;
	VERTEX.y = standing_on + VERTEX.y * fade;
	at = VERTEX;
	normal_w = NORMAL;
	base = COLOR.rgb;
	made_of = COLOR.a;
	hide_flat = (CUSTOM0.w > 1.5 || CUSTOM0.w < -0.5) ? 1.0 : 0.0;
	one_by_one = abs(CUSTOM0.w - 0.25) < 0.1 ? 1.0 : 0.0;
	// Godot takes POSITION as written once a shader writes it anywhere: written for every vertex.
	POSITION = PROJECTION_MATRIX * (MODELVIEW_MATRIX * vec4(VERTEX, 1.0));
	// Whether the camera stands behind the plane of the face through its thing's foot (every corner of a face shares
	// its normal and its foot, so all of them agree, to the last bit: measured from each corner's own position, a face
	// seen nearly edge on had some corners left and some sent off, and drew a long streak across the screen to where
	// they went). The foot is a corner of the thing's base and the thing is convex (a house, a run of them, a tower),
	// so it lies on or behind every face's own plane: a face the camera is behind that plane of is turned from it.
	vec3 foot = vec3(CUSTOM0.x, level, CUSTOM0.y);
	if (closed > 0.5 && dot(NORMAL, INV_VIEW_MATRIX[3].xyz - foot) < 0.0) {
		POSITION = vec4(2.0, 2.0, 2.0, 1.0);
	}
}

// The normal `n` turned by a surface's own (`grain`, in the surface's frame, which runs with `uv`).
vec3 grained(vec3 n, vec2 uv, vec3 grain) {
	vec3 dp1 = dFdx(at);
	vec3 dp2 = dFdy(at);
	vec2 d1 = dFdx(uv);
	vec2 d2 = dFdy(uv);
	vec3 across = cross(dp2, n);
	vec3 along = cross(n, dp1);
	vec3 t = across * d1.x + along * d2.x;
	vec3 b = across * d1.y + along * d2.y;
	float longest = max(dot(t, t), dot(b, b));
	if (longest < 1e-20) {
		return n;
	}
	float scale = inversesqrt(longest);
	return normalize(t * scale * grain.x + b * scale * grain.y + n * grain.z);
}

void fragment() {
	bool flat_map = map_mode != MODE_TERRAIN;
	if (flat_map && hide_flat > 0.5) {
		discard;
	}
	int material = int(made_of * 10.0 + 0.5);
	vec2 uv = UV;
	vec2 span = fwidth(uv);
	// The patterns go as they shrink under a pixel.
	float shown = 1.0 - smoothstep(0.3, 0.8, max(span.x, span.y));
	vec3 n = normalize(normal_w);
	vec3 color = base;
	// The face's place on its surface: along a wall and up it, or as its pattern runs on a roof or a top.
	bool wall = abs(n.y) < 0.6 && material != 2;
	// Below the level it stands at, on a hillside's lower side: its footing, of the town's rough stone (or brick)
	// down to the ground, its own color dulled toward the stone's.
	if (wall && above < -0.0005 && material != 3 && material != 10) {
		material = 1;
		color = mix(base, vec3(0.42, 0.38, 0.33), 0.65) * 0.85;
	}
	// A run of houses drawn as one: each house's stretch of it (some three bays) its own plaster and tiles' tone.
	if (one_by_one > 0.5) {
		float house = hash(vec2(floor(uv.x / 3.0), floor(base.r * 251.0 + base.b * 37.0)));
		color *= 0.84 + 0.3 * house;
		color.r *= 0.96 + 0.08 * fract(house * 7.31);
	}
	vec2 run = normalize(vec2(-n.z, n.x) + vec2(1e-5, 0.0));
	vec2 on = wall ? vec2(dot(at.xz, run), above) / unit : uv * 0.034;
	float layer = -1.0;
	float size = 0.4;
	float grain = 1.0;
	float gloss = 0.0;
	if (material == 0 || material == 6) {
		// Plaster: a window in each bay of each storey, with its stone surround, its dark glass or its shutters
		// closed; at the street a door or a shop's opening, or an arcade's arches; a line under each floor. The south's is
		// whitewash.
		layer = style == 5 ? 13.0 : (style == 6 ? 17.0 : 0.0);
		size = 0.55;
		vec2 cell = floor(uv);
		vec2 f = fract(uv);
		float luck = hash(cell + base.rg * 91.0);
		bool street = uv.y < 1.0;
		vec3 dark = vec3(0.045, 0.05, 0.065) * (0.7 + 0.9 * f.y);
		if (street && material == 6) {
			float dx = f.x - 0.5;
			float arch = step(abs(dx), 0.37) * step(f.y, 0.46 + sqrt(max(0.1369 - dx * dx, 0.0)));
			color = mix(color, color * vec3(0.2, 0.17, 0.15), arch * mix(0.6, 1.0, shown));
		} else if (street) {
			float door = within(f.x, 0.28, 0.72, span.x) * (1.0 - smoothstep(0.66, 0.7, f.y));
			vec3 leaf = luck < 0.5 ? vec3(0.16, 0.1, 0.06) : dark;
			color = mix(color, leaf, door * shown * step(luck, 0.82));
		} else if (luck < 0.9) {
			float surround = within(f.x, 0.24, 0.76, span.x) * within(f.y, 0.24, 0.84, span.y);
			float pane = within(f.x, 0.31, 0.69, span.x) * within(f.y, 0.3, 0.78, span.y);
			color = mix(color, color * 1.18 + 0.03, surround * shown * 0.7);
			vec3 shutter = luck < 0.16 ? vec3(0.1, 0.2, 0.13) : (luck < 0.3 ? vec3(0.22, 0.13, 0.07) : dark);
			color = mix(color, shutter, pane * shown);
		}
		color *= 1.0 - 0.16 * shown * smoothstep(0.9, 0.98, f.y);
		// Weather: streaks down from the eaves, damp at the foot.
		color *= 0.9 + 0.2 * texture(noise_map, vec2(on.x * 2.3, on.y * 0.35)).r;
	} else if (material == 1) {
		layer = stone_layer();
		size = 0.36;
	} else if (material == 2) {
		// Tiles: the rows up the slope, each tile a little apart in tone.
		layer = 2.0;
		size = 0.34;
		vec2 tile = vec2(uv.x * 4.0, uv.y * 3.0);
		color *= mix(1.0, 0.84 + 0.26 * fract(tile.y), shown);
		color *= 1.0 + shown * 0.2 * (hash(floor(tile)) - 0.5);
		color *= 0.88 + 0.24 * texture(noise_map, uv * 0.05).b;
	} else if (material == 3) {
		// A battlement: the gaps between its merlons cut away above the walk.
		if (uv.y > 1.0 && fract(uv.x) < 0.5) {
			discard;
		}
		layer = stone_layer();
		size = 0.36;
		color *= 1.0 - 0.14 * smoothstep(0.93, 1.0, uv.y) * step(uv.y, 1.0);
		color *= 0.9 + 0.2 * texture(noise_map, vec2(on.x * 1.7, on.y * 0.3)).g;
	} else if (material == 5) {
		// Marble in light and dark bands, with tall windows: veined white marble (Carrara's).
		layer = 14.0;
		size = 0.8;
		grain = 0.5;
		float band = step(0.7, fract(uv.y * 1.7));
		color = mix(color, color * vec3(0.3, 0.36, 0.32), band * mix(0.45, 1.0, shown));
		vec2 f = fract(uv * vec2(0.5, 0.4));
		float window = within(f.x, 0.4, 0.6, span.x) * within(f.y, 0.3, 0.8, span.y) * step(0.6, uv.y);
		color = mix(color, vec3(0.04, 0.045, 0.06), window * shown);
	} else if (material == 7) {
		layer = 3.0;
		size = 0.3;
	} else if (material == 8) {
		// Brick, with tall narrow windows; the Po plain's old brick in its dark mortar.
		layer = style == 2 || style == 6 ? 12.0 : 4.0;
		size = 0.3;
		vec2 f = fract(uv * vec2(0.5, 0.36));
		float window = within(f.x, 0.42, 0.58, span.x) * within(f.y, 0.28, 0.82, span.y) * step(0.5, uv.y);
		color = mix(color, vec3(0.05, 0.05, 0.06), window * shown);
	} else if (material == 9) {
		// Lead or copper: smooth, and it shines.
		gloss = 0.5;
	}
	if (layer >= 0.0) {
		vec3 place = vec3(on / size, layer);
		vec3 stuff = texture(surfaces, place).rgb * 2.0;
		color *= mix(vec3(1.0), stuff, 0.85);
		vec3 facing = texture(reliefs, place).xyz * 2.0 - 1.0;
		facing.xy *= 1.6 * grain;
		n = grained(n, on / size, normalize(facing));
	}
	vec3 sun_way = normalize(SUN);
	float sun = max(dot(n, sun_way), 0.0);
	vec3 sky = flat_map ? vec3(0.54, 0.50, 0.43) : SKYLIGHT;
	vec3 bounce = flat_map ? vec3(0.44, 0.39, 0.31) : BOUNCE;
	vec3 light = SUNLIGHT * sun * (flat_map ? 0.88 : 1.02) + mix(bounce, sky, n.y * 0.5 + 0.5) * 0.92;
	vec3 lit = color * light;
	if (gloss > 0.0) {
		vec3 eye = normalize(CAMERA_POSITION_WORLD - at);
		lit += SUNLIGHT * gloss * pow(max(dot(n, normalize(sun_way + eye)), 0.0), 24.0);
	}
	if (flat_map) {
		// Soften photoreal contrast slightly toward hand-painted vellum vignette warmth.
		lit = mix(lit, vec3(0.78, 0.72, 0.60) * color, 0.14);
	}
	ALBEDO = lit;
}
