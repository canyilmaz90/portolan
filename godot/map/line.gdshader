// Lines along borders, coasts and lake shores, lying on the terrain's ground, styled by the map's mode. Each line is a
// strip of vertex pairs; CUSTOM0 holds the direction to push each vertex out (xy) and the counties either side (zw:
// the one the push points into, then the one behind; 0 for water). What a line is (a realm's
// border, a holder's, a province's, a county's, a coast) and its bands are decided here from county_data, so a
// conquest redraws borders with no new geometry. Each side of a border can carry two bands, an outer one at the line
// and an inner one past it:
// - terrain: each holder's side a thick band in its color; a subject's side its overlord's color outside its own
//   (only its own where it meets its overlord, whose band lies across the line);
// - resources: as the terrain, over the flat map's resource colors;
// - political: a subject's side a band in its overlord's color.
// Coasts are drawn on the flat maps; on the terrain its own shore shows, on the same line (the shapes are cut to it).
// In every mode the selected nation's edge is gold; inside the selected province its counties' borders show clearly
// (what's picked is lit on the land itself: the fills, the terrain). Every line is ink soaked into the ground under it,
// not laid over it: multiplied in, so the ground's grain, relief and light show through, with ragged edges and the ink
// uneven along it, at a few screen pixels' scale at any zoom.
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled, depth_test_disabled, blend_mul;
// Each pixel takes ink once a frame: where a strip folds over itself at a sharp turn, or lines cross, a second coat
// would darken it.
stencil_mode read, write, compare_not_equal, 1;

#include "res://map/map.gdshaderinc"
#include "res://map/terrain.gdshaderinc"

uniform vec3 border_color : source_color = vec3(0.16, 0.12, 0.09);
uniform vec3 coast_color : source_color = vec3(0.3, 0.22, 0.14);
uniform vec3 gold : source_color = vec3(0.95, 0.66, 0.2);
uniform vec3 light : source_color = vec3(1.0, 0.96, 0.86);
// The terrain's tiling noise, NOISE_PX map pixels across.
uniform sampler2D noise_map : filter_linear_mipmap, repeat_enable;
// The ink's grain, in screen pixels across, and how far its edges stray, in screen pixels.
uniform float grain_px = 7.0;
uniform float ragged = 0.45;
// Widths in screen pixels.
uniform float realm_width = 2.0;
uniform float holder_width = 1.5;
uniform float province_width = 1.1;
uniform float county_width = 0.9;
uniform float coast_width = 1.3;
uniform float band_width = 4.5;
uniform float selected_band_width = 7.0;
// The terrain's bands: band_scale / sqrt(map pixels a screen pixel), kept between band_min and band_max.
uniform float band_scale = 6.0;
uniform float band_min = 5.0;
uniform float band_max = 14.0;
// Distance from the line's middle in screen pixels (positive on the plus side), its half width and color, and the
// bands on each side: outer and inner (rgb, alpha; alpha 0 for none) and where each ends (screen pixels from the
// line).
varying float across;
varying flat float half_width;
varying flat vec4 line_color;
varying flat vec4 plus_outer;
varying flat vec4 plus_inner;
varying flat vec4 minus_outer;
varying flat vec4 minus_inner;
varying flat vec2 plus_ends;
varying flat vec2 minus_ends;
varying vec2 map_xz;

const float NOISE_PX = 48.0;

// A holder's color, deeper, to read on the ground.
vec3 deepen(vec3 c) {
	float grey = dot(c, vec3(0.299, 0.587, 0.114));
	return clamp(mix(vec3(grey), c, 1.25) * 0.9, 0.0, 1.0);
}

// The bands on a county's side of a line with `other` (0 for water), `unit` screen pixels being a band's width.
void bands(int county, int other, float unit, out vec4 outer, out vec4 inner, out vec2 ends) {
	outer = vec4(0.0);
	inner = vec4(0.0);
	ends = vec2(0.0);
	if (county == 0) {
		return;
	}
	int holder = holder_of(county);
	int other_holder = other == 0 ? -1 : holder_of(other);
	if (holder == 0 || holder == other_holder) {
		return;
	}
	int overlord = overlord_of(holder);
	bool lit = selected_nation != 0 && under(holder, selected_nation) && !(other != 0 && under(other_holder, selected_nation));
	if (map_mode == MODE_TERRAIN || map_mode == MODE_RESOURCES) {
		if (other == 0) {
			return;
		}
		vec3 own = deepen(color_of(holder));
		inner = vec4(lit ? mix(own, light, 0.35) : own, 0.95);
		if (overlord != 0 && other_holder != overlord) {
			outer = vec4(deepen(color_of(overlord)), 0.95);
			ends = vec2(unit, 2.0 * unit);
		} else {
			ends = vec2(0.0, unit);
		}
	} else if (lit) {
		outer = vec4(gold, 0.55);
		ends = vec2(selected_band_width);
	} else if (overlord != 0) {
		outer = vec4(color_of(overlord), 0.9);
		ends = vec2(band_width);
	}
}

void vertex() {
	int plus = int(CUSTOM0.z + 0.5);
	int minus = int(CUSTOM0.w + 0.5);
	VERTEX.y = ground_height(VERTEX.xz, 0.0);
	// Map pixels per screen pixel at this depth (the projection's y is flipped on Vulkan, hence abs).
	float depth = -(MODELVIEW_MATRIX * vec4(VERTEX, 1.0)).z;
	float map_px = 2.0 * depth / (abs(PROJECTION_MATRIX[1][1]) * VIEWPORT_SIZE.y);
	// County and province borders fade out as they shrink on screen.
	float county_fade = 1.0 - smoothstep(0.35, 0.7, map_px);
	float province_fade = 1.0 - smoothstep(1.2, 2.5, map_px);

	int hp = plus == 0 ? 0 : holder_of(plus);
	int hm = minus == 0 ? 0 : holder_of(minus);
	int pp = plus == 0 ? 0 : province_of(plus);
	int pm = minus == 0 ? 0 : province_of(minus);
	// The terrain's way of banding borders (the resources map's too), and whether the map is flat.
	bool terrain = map_mode == MODE_TERRAIN || map_mode == MODE_RESOURCES;
	bool flat_map = map_mode != MODE_TERRAIN;
	vec3 dark = border_color;
	float width;
	if (plus == 0 || minus == 0) {
		// Coasts and lake shores: drawn on the flat maps, the ground's own shore on the terrain.
		width = coast_width;
		line_color = vec4(coast_color, flat_map ? 0.55 : 0.0);
	} else if (hp != hm) {
		bool realms = realm_of(hp) != realm_of(hm);
		width = terrain ? 1.0 : (realms ? realm_width : holder_width);
		line_color = vec4(dark, terrain ? 0.7 : (realms ? 0.9 : 0.75));
	} else if (pp != pm) {
		width = terrain ? 1.0 : province_width;
		line_color = vec4(dark, (terrain ? 0.4 : 0.6) * province_fade);
	} else {
		width = county_width;
		line_color = vec4(dark, (terrain ? 0.32 : 0.45) * county_fade);
		if (pp == selected_province && selected_province != 0) {
			// The selected province's counties, from further out than the rest.
			width = 1.2;
			line_color = vec4(dark, 0.8 * (1.0 - smoothstep(1.0, 2.0, map_px)));
		}
	}
	// The selected nation's edge in gold.
	bool lit_plus = selected_nation != 0 && plus != 0 && under(hp, selected_nation);
	bool lit_minus = selected_nation != 0 && minus != 0 && under(hm, selected_nation);
	if (lit_plus != lit_minus) {
		width = realm_width + (terrain ? 1.0 : 0.5);
		line_color = vec4(gold, 1.0);
	}

	float unit = clamp(band_scale * inversesqrt(map_px), band_min, band_max);
	// Varyings can't be out parameters.
	vec4 outer;
	vec4 inner;
	vec2 ends;
	bands(plus, minus, unit, outer, inner, ends);
	plus_outer = outer;
	plus_inner = inner;
	plus_ends = ends;
	bands(minus, plus, unit, outer, inner, ends);
	minus_outer = outer;
	minus_inner = inner;
	minus_ends = ends;
	half_width = 0.5 * width;
	// This vertex's side: even vertices are pushed to the plus side. Room past the line or bands for their ragged,
	// soft edge.
	bool plus_side = VERTEX_ID % 2 == 0;
	float reach = max(half_width, plus_side ? plus_ends.y : minus_ends.y) + 1.0 + ragged;
	VERTEX.xz += CUSTOM0.xy * reach * map_px;
	map_xz = VERTEX.xz;
	across = (plus_side ? 1.0 : -1.0) * reach;
}

// A color as a dye soaked into the ground: multiplied in, it tints what's under it without darkening it to mud; purer
// from afar, where a band is a few pixels across a whole country's ground.
vec3 dye(vec3 c, float footprint) {
	return mix(vec3(1.0), c / max(max(c.r, c.g), max(c.b, 1e-3)), mix(0.88, 1.0, smoothstep(0.5, 2.0, footprint)));
}

// The tiling noise at `scale` times its size, in screen terms about grain_px across whatever the zoom: the two
// octaves of the noise either side of it, blended.
vec4 ink_noise(float footprint, float scale) {
	float level = log2(6.0 / (grain_px * footprint * scale));
	float k = exp2(floor(level));
	vec4 a = texture(noise_map, map_xz * k * scale / NOISE_PX);
	vec4 b = texture(noise_map, map_xz * 2.0 * k * scale / NOISE_PX + 0.37);
	return mix(a, b, fract(level));
}

void fragment() {
	float footprint = max(length(fwidth(map_xz)), 1e-6);
	vec4 n = ink_noise(footprint, 1.0);
	vec4 fine = ink_noise(footprint, 3.0);
	// Edges straying in and out, each side its own way; the ink thicker and thinner along the line, and speckled.
	float off = abs(across) + ragged * 2.0 * ((across > 0.0 ? n.r : n.g) - 0.5) + 0.3 * ragged * (fine.r - 0.5);
	float ink = clamp(0.82 + 0.6 * (n.b - 0.5) + 0.3 * (fine.g - 0.5), 0.45, 1.0);
	float on_line = 1.0 - smoothstep(half_width - 0.7, half_width + 0.7, off);
	vec4 outer = across > 0.0 ? plus_outer : minus_outer;
	vec4 inner = across > 0.0 ? plus_inner : minus_inner;
	vec2 ends = across > 0.0 ? plus_ends : minus_ends;
	vec4 band = vec4(0.0);
	if (ends.y > 0.0) {
		// Soft where each band ends; each fades inward, the political band most, as a wash does.
		float in_outer = ends.x > 0.0 ? 1.0 - smoothstep(ends.x - 0.75, ends.x + 0.75, off) : 0.0;
		float in_bands = 1.0 - smoothstep(ends.y - 1.25, ends.y + 0.5, off);
		bool terrain = map_mode == MODE_TERRAIN || map_mode == MODE_RESOURCES;
		// From afar, where a band is a few pixels, it fades less, so it still reads.
		float faded = terrain ? mix(0.55, 0.85, smoothstep(0.5, 2.0, footprint)) : 0.2;
		float fading = mix(1.0, faded, clamp(off / ends.y, 0.0, 1.0));
		band = mix(inner.a > 0.0 ? inner : vec4(outer.rgb, 0.0), outer, in_outer);
		band.rgb = dye(band.rgb, footprint);
		band.a *= in_bands * fading * mix(1.0, ink, 0.6);
	}
	// The line over its bands, then multiplied into the ground: white leaves it as it is.
	float a = on_line * line_color.a * ink;
	float alpha = a + band.a * (1.0 - a);
	vec3 color = alpha > 0.0 ? (line_color.rgb * a + band.rgb * band.a * (1.0 - a)) / alpha : vec3(1.0);
	// No ink here: leave the pixel free for another line.
	if (alpha < 0.004) {
		discard;
	}
	ALBEDO = mix(vec3(1.0), color, alpha);
#if CURRENT_RENDERER == RENDERER_MOBILE
	// The Mobile renderer keeps light at half its value, the color a pass multiplies by too.
	ALBEDO *= 2.0;
#endif
}
