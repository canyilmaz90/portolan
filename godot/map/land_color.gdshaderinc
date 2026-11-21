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
