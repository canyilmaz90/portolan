// The land's own colour, shared by the terrain and by the ground a town lays over it (city_ground), so a field is
// the plain's colour tinted by its crop and melts into the land around it instead of lying on it as a patch of its
// own colours. land_color() is the colors from space (the `ground` texture) graded toward a painted palette (gain,
// lift, saturation, warm_saturation, warmth), drifting a little by a broad noise, and, from a little way off, the open
// country's own colors (country()) where the `cover` texture says the land is farmed. Not the grain up close, the
// rock, the forests or the light: those the terrain adds. Whoever includes this gives it the same ground, cover and
// noise_map textures and grade (settlements.gd copies them from the terrain's material).

#include "res://map/terrain.gdshaderinc"
#include "res://map/map.gdshaderinc"

uniform sampler2D ground : source_color, filter_linear_mipmap, repeat_enable;
// Red: the land's share under trees; green: the conifers' share of the trees; blue: under crops; alpha: the share
// that isn't bare.
uniform sampler2D cover : filter_linear_mipmap, repeat_enable;
// Four independent tiling noises, one a channel (MapMeshes.noise), NOISE_PX map pixels across.
uniform sampler2D noise_map : filter_linear_mipmap, repeat_enable;
// The grade of the colors from space: dark land lifted more than light (gain x color^lift), less saturated, warmer.
// Photographs of meadow and of bare earth (the city's surfaces: godot/map/art/city), each around 0.5, for the ground's
// grain up close.
uniform sampler2D meadow : source_color, filter_linear_mipmap_anisotropic, repeat_enable;
uniform sampler2D soil : source_color, filter_linear_mipmap_anisotropic, repeat_enable;
// Height exaggeration for shading only, so relief shows before the ground rises.
uniform float shade_relief = 0.0042;
uniform vec3 haze : source_color = vec3(0.7, 0.76, 0.82);
// The grade of the colors from space (see land_color).
uniform float lift = 0.75;
uniform float gain = 1.28;
// Greens lose more saturation than warm colors, so deserts and dry plains keep theirs.
uniform float saturation = 0.68;
uniform float warm_saturation = 0.85;
uniform vec3 warmth = vec3(1.08, 1.0, 0.88);

// The season (the user's audit, 21 November: the land was drawn in high summer on 1 January). main.gd sets the day of
// the year, 0 on 1 January, as a global; every colour that follows the calendar reads it here. The tables hold one
// value a month, at the middle of the month, and the day eases between them (cyclic, smoothly), so nothing jumps.
// What they rest on: the Tres Riches Heures' months (the Limbourgs, about 1410 to 1416: February's snow over the
// farmyard and the bare fields, March's ploughing and pruned vines, June's hay, July's reaping, October's sowing in
// brown earth); Bruegel's months of 1565 for the north (bare brown-grey woods in the Hunters in the Snow, the gold of
// the Harvesters, the russet of the Gloomy Day); Ambrogio Lorenzetti's Good Government (Siena, about 1338: ploughed
// brown, green and gold fields side by side); the Italian husbandry of the age (Pietro de' Crescenzi, about 1305:
// winter wheat sown October and November, green shoots through the winter, reaped June and July, the stubble burnt
// and the land ploughed in September and October); and the Alps' snowline, seasonal (Swiss and Italian surveys: the
// snow of the winter lies down to some 800 to 1,000 m in January, retreats to 1,500 m in April and to the summit
// snowline of 2,800 m at 46 N by July and August, first snow back on the heights in October).
global uniform float season_day;

// Days of the year at the middle of each month, the table's index (0 on 1 January).
float season_month_pos(float day) {
	return mod((day - 15.0) / 30.4167 + 12.0, 12.0);
}

// The two months a day lies between, `a` and `b`, and how far between them, eased.
float season_blend(float day, out int a, out int b) {
	float pos = season_month_pos(day);
	a = int(floor(pos)) % 12;
	b = (a + 1) % 12;
	float f = fract(pos);
	return f * f * (3.0 - 2.0 * f);
}

// The snowline's fall in metres below the summer's at 46 N (the lower the farther from it as seen at the heights).
const float SNOW_DROP[12] = float[12](1900.0, 1950.0, 1800.0, 1300.0, 700.0, 250.0, 0.0, 0.0, 150.0, 700.0, 1300.0, 1750.0);
// The land's tint by month, over the colours from space (which are of the summer): the winter's grey brown, the
// spring's green, the dry gold of high summer in its place, the russet of the autumn.
const vec3 LAND_TINT[12] = vec3[12](
	vec3(0.86, 0.86, 0.84), vec3(0.87, 0.87, 0.84), vec3(0.92, 0.95, 0.86), vec3(0.93, 1.07, 0.84),
	vec3(0.94, 1.08, 0.86), vec3(0.98, 1.0, 0.9), vec3(1.02, 0.97, 0.86), vec3(1.03, 0.95, 0.85),
	vec3(1.0, 0.93, 0.84), vec3(0.98, 0.9, 0.8), vec3(0.92, 0.86, 0.8), vec3(0.87, 0.86, 0.83));
// The broadleaved woods' colour by month: bare brown-grey from December to March, the fresh green of April, the
// deep green of summer (the terrain's `broadleaf`), the russet and brown of October and November.
const vec3 LEAF_COLOR[12] = vec3[12](
	vec3(0.31, 0.27, 0.22), vec3(0.31, 0.27, 0.22), vec3(0.32, 0.28, 0.2), vec3(0.34, 0.4, 0.17),
	vec3(0.3, 0.37, 0.14), vec3(0.29, 0.34, 0.15), vec3(0.29, 0.33, 0.15), vec3(0.29, 0.32, 0.15),
	vec3(0.32, 0.31, 0.14), vec3(0.42, 0.3, 0.12), vec3(0.34, 0.26, 0.17), vec3(0.31, 0.26, 0.21));
// The fields' colours by crop and month (as the palette of crates/mapmesh's country looks, June's the palette's own):
// 0 winter corn (sown October, green shoots all winter, gold in June and July, stubble, the plough), 1 spring corn
// (bare earth till April, green in May and June, gold in August, stubble), 2 ploughland and stubble (wet and dark
// in winter, pale and dry in August), 3 meadow and pasture (dormant in winter, lush in May, hay and dry grass in
// July and August), 4 fallow and dry grass (green in the winter rains, tawny in the summer).
const vec3 CROP_COLOR[60] = vec3[60](
	// 0 winter corn
	vec3(0.3, 0.38, 0.22), vec3(0.3, 0.39, 0.22), vec3(0.27, 0.38, 0.19), vec3(0.22, 0.35, 0.16), vec3(0.24, 0.35, 0.17), vec3(0.706, 0.591, 0.376),
	vec3(0.7, 0.58, 0.39), vec3(0.708, 0.585, 0.434), vec3(0.58, 0.46, 0.35), vec3(0.41, 0.34, 0.27), vec3(0.38, 0.36, 0.25), vec3(0.33, 0.38, 0.23),
	// 1 spring corn
	vec3(0.4, 0.31, 0.24), vec3(0.4, 0.31, 0.24), vec3(0.42, 0.33, 0.25), vec3(0.37, 0.34, 0.22), vec3(0.2, 0.33, 0.15), vec3(0.184, 0.285, 0.164),
	vec3(0.26, 0.34, 0.17), vec3(0.62, 0.52, 0.3), vec3(0.66, 0.55, 0.38), vec3(0.44, 0.37, 0.28), vec3(0.39, 0.33, 0.26), vec3(0.38, 0.32, 0.25),
	// 2 ploughland and stubble
	vec3(0.37, 0.29, 0.22), vec3(0.38, 0.3, 0.23), vec3(0.42, 0.33, 0.25), vec3(0.45, 0.36, 0.27), vec3(0.5, 0.41, 0.3), vec3(0.62, 0.5, 0.38),
	vec3(0.64, 0.52, 0.39), vec3(0.66, 0.54, 0.4), vec3(0.53, 0.45, 0.35), vec3(0.39, 0.33, 0.26), vec3(0.36, 0.31, 0.25), vec3(0.36, 0.3, 0.24),
	// 3 meadow and pasture
	vec3(0.27, 0.33, 0.21), vec3(0.27, 0.34, 0.21), vec3(0.28, 0.38, 0.21), vec3(0.27, 0.42, 0.2), vec3(0.28, 0.43, 0.21), vec3(0.297, 0.405, 0.243),
	vec3(0.42, 0.42, 0.26), vec3(0.48, 0.44, 0.28), vec3(0.4, 0.39, 0.25), vec3(0.31, 0.37, 0.22), vec3(0.28, 0.34, 0.21), vec3(0.27, 0.32, 0.2),
	// 4 fallow and dry grass
	vec3(0.38, 0.4, 0.26), vec3(0.38, 0.41, 0.26), vec3(0.36, 0.42, 0.24), vec3(0.38, 0.45, 0.25), vec3(0.5, 0.5, 0.3), vec3(0.55, 0.5, 0.375),
	vec3(0.58, 0.52, 0.38), vec3(0.58, 0.52, 0.38), vec3(0.55, 0.5, 0.37), vec3(0.46, 0.45, 0.3), vec3(0.4, 0.4, 0.27), vec3(0.38, 0.38, 0.26));
// The month the fields' palette was measured in (June, the table's index 5).
const int CROP_REFERENCE = 5;

// How the snowline stands today against its summer line: metres to take off it at this latitude.
float season_snow_drop(float lat) {
	int a;
	int b;
	float w = season_blend(season_day, a, b);
	return mix(SNOW_DROP[a], SNOW_DROP[b], w) * smoothstep(28.0, 40.0, lat);
}

// The land's tint today, to multiply the colours from space by.
vec3 season_land_tint() {
	int a;
	int b;
	float w = season_blend(season_day, a, b);
	return mix(LAND_TINT[a], LAND_TINT[b], w);
}

// How much of its leaves a vine or a deciduous tree carries today, 0 bare to 1 in full leaf (budding in April, yellowing
// and falling in October and November).
const float FOLIAGE[12] = float[12](0.03, 0.03, 0.12, 0.7, 1.0, 1.0, 1.0, 1.0, 0.95, 0.65, 0.2, 0.05);
float season_foliage() {
	int a;
	int b;
	float w = season_blend(season_day, a, b);
	return mix(FOLIAGE[a], FOLIAGE[b], w);
}

// What the woods' broadleaf colour is today against its summer's, by channel.
vec3 season_leaf() {
	int a;
	int b;
	float w = season_blend(season_day, a, b);
	return mix(LEAF_COLOR[a], LEAF_COLOR[b], w) / LEAF_COLOR[6];
}

// A field's colour today: `color` as it is in June (linear), `crop` (0 to 4, above) and the field's own number
// (0 to 1), which sets its sowing and reaping some days before or after its neighbour's.
vec3 season_crop(vec3 color, int crop, float own) {
	int a;
	int b;
	float w = season_blend(season_day + (own - 0.5) * 24.0, a, b);
	vec3 now = mix(CROP_COLOR[crop * 12 + a], CROP_COLOR[crop * 12 + b], w);
	vec3 then = CROP_COLOR[crop * 12 + CROP_REFERENCE];
	return color * pow(clamp(now / then, vec3(0.2), vec3(5.0)), vec3(2.2));
}


const float NOISE_PX = 48.0;

// The four noises at a point, `scale` times finer than the tile.
vec4 noise4(vec2 xz, float scale) {
	return texture(noise_map, xz * scale / NOISE_PX);
}

// The open country, up close (the user, 20 November, of the fields drawn here as rows of bricks: "Can we make the
// ground consists of natural continuous colors?"): no pattern, the land's own colors drifting softly, as a
// countryside does seen from a height, between the green of grass and meadow, the ochre of stubble and dry grass and
// the brown of ploughed earth, over a few kilometres and over a few hundred metres. A tone to multiply the ground by,
// `farmed` (0 to 1) as much as the land is farmed.
vec3 country(vec2 xz, float farmed) {
	vec4 wide = noise4(xz, 3.0);
	vec4 mid = noise4(xz, 9.0);
	vec4 near = noise4(xz, 23.0);
	float dry = 0.5 * wide.g + 0.32 * mid.r + 0.18 * near.b;
	float ploughed = 0.55 * mid.a + 0.45 * near.g;
	vec3 tone = mix(vec3(0.86, 1.05, 0.8), vec3(1.17, 1.05, 0.76), smoothstep(0.34, 0.66, dry));
	tone = mix(tone, vec3(1.0, 0.86, 0.72), 0.6 * smoothstep(0.55, 0.78, ploughed));
	// Farmed land a little warmer on the whole than the wild: as much stubble and plough as green.
	tone *= mix(vec3(1.0), vec3(1.08, 1.02, 0.86), farmed);
	return mix(vec3(1.0), tone, 0.45 + 0.4 * farmed);
}


// The brightness of the colors from space before they are desaturated (the terrain's rock keeps a little of it).
float land_grey(vec2 uv) {
	return dot(gain * pow(texture(ground, uv).rgb, vec3(lift)), vec3(0.2126, 0.7152, 0.0722));
}

// The land's colour at a point: `footprint` is map pixels a screen pixel (length(fwidth(xz))), which fades the
// country's drifting colors out, as in the terrain, once they are finer than the eye.
vec3 land_color(vec2 xz, float footprint) {
	vec2 uv = map_uv(xz);
	vec3 base = gain * pow(texture(ground, uv).rgb, vec3(lift));
	float grey = dot(base, vec3(0.2126, 0.7152, 0.0722));
	base = mix(vec3(grey), base, mix(warm_saturation, saturation, smoothstep(-0.02, 0.04, base.g - base.r))) * warmth;
	base *= pow(season_land_tint(), vec3(2.2));
	vec4 c = texture(cover, uv);
	vec4 broad = noise4(xz, 1.5);
	base *= 0.9 + 0.2 * broad.b;
	float country_shown = 1.0 - smoothstep(0.08, 0.3, footprint);
	if (country_shown > 0.0) {
		float farmed = smoothstep(0.1, 0.45, c.b + 0.3 * (broad.a - 0.5));
		base *= mix(vec3(1.0), country(xz, farmed), country_shown);
	}
	return base;
}

// The ground's grain from photographs of meadow and of bare earth (the city's surfaces), around 1: sampled twice,
// at two sizes and turned, and the two blended by a noise, so no tile repeats; more earth where the land is `bare`.
vec3 grain(vec2 xz, float bare) {
	vec2 a = xz / 0.31;
	vec2 b = mat2(vec2(0.8, 0.6), vec2(-0.6, 0.8)) * xz / 0.53;
	float which = smoothstep(0.3, 0.7, noise4(xz, 14.0).r);
	vec3 sward = mix(texture(meadow, a).rgb, texture(meadow, b).rgb, which);
	vec3 earth = mix(texture(soil, a * 1.4).rgb, texture(soil, b * 1.4).rgb, which);
	vec3 g = 2.0 * mix(sward, earth, bare);
	return mix(vec3(dot(g, vec3(0.3, 0.59, 0.11))), g, 0.45);
}


// The ground's colour as the terrain draws it on open, level land, before its light: the land's colour with its
// grain (as the terrain mixes it in from a few screen pixels' distance).
vec3 land_ground(vec2 xz, float footprint) {
	vec2 uv = map_uv(xz);
	vec3 base = land_color(xz, footprint);
	float bare = 1.0 - texture(cover, uv).a;
	float grain_shown = 1.0 - smoothstep(0.012, 0.035, footprint);
	if (grain_shown > 0.0) {
		vec4 fine = noise4(xz, 24.0);
		base *= mix(vec3(1.0), grain(xz, clamp(0.3 * bare + 0.4 * (fine.a - 0.3), 0.0, 1.0)), 0.6 * grain_shown);
	}
	return base;
}

// The terrain's light on the ground at a point (its sun from the north-west on the heights, valleys darker and
// ridges lighter), without the gullies and rock of steep slopes.
float land_light(vec2 xz, float footprint, out float sun) {
	float e = max(height_cell, footprint);
	float lod = log2(e / height_cell);
	float hx = ground_metres(xz + vec2(e, 0.0), lod) - ground_metres(xz - vec2(e, 0.0), lod);
	float hz = ground_metres(xz + vec2(0.0, e), lod) - ground_metres(xz - vec2(0.0, e), lod);
	float metres = ground_metres(xz, lod);
	vec3 n = normalize(vec3(-hx * shade_relief, 2.0 * e, -hz * shade_relief));
	sun = clamp((dot(n, normalize(vec3(-0.55, 0.68, -0.48))) + 0.2) / 1.2, 0.0, 1.0);
	float wide = log2(1.0 / height_cell);
	float around = 0.5 * (ground_metres(xz, lod + wide + 3.0) + ground_metres(xz, lod + wide + 5.0));
	float occlusion = clamp(1.0 + (metres - around) / 1600.0, 0.66, 1.06);
	return (0.38 + 0.66 * sun) * occlusion;
}

// Haze with distance as the terrain draws it, once the camera tilts enough to see far: `view` is the fragment's
// view-space position.
vec3 land_haze(vec3 color, vec3 view, float camera_height) {
	float far = length(view) / max(camera_height, 1.0);
	return mix(color, haze, smoothstep(1.4, 4.0, far) * 0.55);
}

// The county image, a county's number a pixel (low byte, high byte), for occupied land's stripes.
uniform sampler2D county_ids : filter_nearest, repeat_enable;
// The spacing of the stripes on occupied land, in map pixels (set as the camera moves).
uniform float stripe_period = 4.0;

// What the county the land lies in does to its colour: occupied land striped in its occupier's colour, what's picked
// lit (or the rest of the world darkened), and land an army selected can't reach greyed. The terrain applies it to its
// ground; the towns' ground applies it to its fields so a field is never lit differently from the plain beside it.
// `sun` is the terrain's light from the north-west at the point.
vec3 dress_land(vec2 xz, vec3 land_color, float sun, float footprint) {
	// Occupied land: stripes of the occupier's color, about ten screen pixels apart where the camera looks.
	ivec2 size = textureSize(county_ids, 0);
	ivec2 here = ivec2(floor(xz));
	here = ivec2((here.x % size.x + size.x) % size.x, clamp(here.y, 0, size.y - 1));
	int county = pair(texelFetch(county_ids, here, 0).rg);
	int occupier = county == 0 ? 0 : occupier_of(county);
	if (occupier != 0) {
		float band = abs(fract((xz.x + xz.y) / stripe_period) - 0.5);
		float aa = clamp(footprint / stripe_period, 0.01, 0.5);
		// Where the stripes would shimmer (far off in a tilted view), their average.
		float stripe = mix(1.0 - smoothstep(0.22 - aa, 0.22 + aa, band), 0.44, smoothstep(0.15, 0.4, aa));
		vec3 ink = color_of(occupier) * (0.58 + 0.42 * sun);
		land_color = mix(land_color, ink, stripe * 0.6);
	}
	// What's picked, lit on the land itself: blended between the four nearest pixels of the county image, so its edge
	// is soft, not stepped (water takes the light of the land beside it).
	if (selected_nation != 0 || selected_province != 0 || hovered_province != 0) {
		float own = county == 0 ? 1.0 : picked_light(county);
		vec2 at = xz - 0.5;
		ivec2 corner = ivec2(floor(at));
		vec2 f = smoothstep(0.0, 1.0, fract(at));
		vec4 lights;
		for (int i = 0; i < 4; i++) {
			ivec2 p = corner + ivec2(i % 2, i / 2);
			p = ivec2((p.x % size.x + size.x) % size.x, clamp(p.y, 0, size.y - 1));
			int c = pair(texelFetch(county_ids, p, 0).rg);
			lights[i] = c == 0 ? own : picked_light(c);
		}
		float lit = mix(mix(lights.x, lights.y, f.x), mix(lights.z, lights.w, f.x), f.y);
		land_color = land_color * lit + (lit - 1.0) * 0.1;
	}
	// Where the selected army can't march, the land is dimmed and greyed.
	if (county != 0 && reach_of(county) >= 2) {
		float grey = dot(land_color, vec3(0.3, 0.59, 0.11));
		land_color = mix(land_color, vec3(grey) * 0.5, 0.65);
	}
	return land_color;
}
