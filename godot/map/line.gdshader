// Lines along borders, coasts and lake shores, lying on the terrain's ground, styled by the map's mode. Each line is a
// strip of vertex pairs (crates/mapmesh/src/lines.rs: round outside a turn, mitered inside, joined to the next line at
// a junction); CUSTOM0 holds the direction to push each vertex out (xy) and the counties either side (zw: the one the
// push points into, then the one behind; 0 for water), CUSTOM1.x how far it may be pushed, in map pixels, before the
// strip folds over itself in a tight bend (it's held there, and its band is narrower). At a line's end, a vertex is
// pushed to meet the next line around the junction on its side only if that line carries a band on that side too
// (the county past it, CUSTOM1.w, is another holder's); otherwise straight out (at the angle CUSTOM1.z, as far as
// CUSTOM1.y allows), so a band runs on to where its border meets a coast or a border inside a realm. What a line is (a realm's
// border, a holder's, a province's, a county's, a coast) and its bands are decided here from county_data, so a
// conquest redraws borders with no new geometry. Each side of a border can carry two bands, an outer one at the line
// and an inner one past it:
// - terrain: each holder's side a band in its color as the political map shows it (washed over the vellum), solid,
//   with a rim of its full color along the border; a subject's side its overlord's color outside its own (only its
//   own where it meets its overlord, whose band lies across the line). The bands are laid on the ground at a width in
//   map pixels, so they shrink with the land as the camera draws back (never under a pixel or so);
// - resources: as the terrain, over the flat map's resource colors;
// - political: a subject's side a band in its overlord's color.
// Lines themselves are a few screen pixels wide at any zoom. Coasts are drawn on the flat maps; on the terrain its own
// shore shows, on the same line (the shapes are cut to it). In every mode the selected nation's edge is gold; inside
// the selected province its counties' borders show clearly (what's picked is lit on the land itself: the fills, the
// terrain). The rivers are drawn over the lines (a river on a border hides its line).
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled, depth_test_disabled, blend_mix;
// Each pixel is drawn once a frame: where a strip folds over itself at a sharp turn, or lines cross, a second coat
// of a soft edge would darken it.
stencil_mode read, write, compare_not_equal, 1;

#include "res://map/map.gdshaderinc"
#include "res://map/terrain.gdshaderinc"

// 128 + 8 x the signed distance to the shore in map pixels, positive on land: the bands stay on the land.
uniform sampler2D coast_map : filter_linear_mipmap, repeat_enable;
uniform vec3 border_color : source_color = vec3(0.16, 0.12, 0.09);
uniform vec3 coast_color : source_color = vec3(0.3, 0.22, 0.14);
uniform vec3 gold : source_color = vec3(0.95, 0.66, 0.2);
uniform vec3 light : source_color = vec3(1.0, 0.96, 0.86);
// The political map's vellum and how strongly a holder's color is washed over it (fill.gdshader's).
uniform vec3 vellum : source_color = vec3(0.92, 0.86, 0.72);
uniform float wash = 0.6;
// Widths in screen pixels.
uniform float realm_width = 2.0;
uniform float holder_width = 1.5;
uniform float province_width = 1.1;
uniform float county_width = 0.9;
uniform float coast_width = 1.3;
uniform float band_width = 4.5;
uniform float selected_band_width = 7.0;
// The terrain's bands: map pixels each (a map pixel is some 5 km), and never under band_least screen pixels; the
// share of a band its rim takes, and how dark the rim is.
uniform float band_map = 0.5;
uniform float band_least = 1.5;
uniform float rim_share = 0.22;
uniform float rim_dark = 0.2;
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
// The terrain's rims (rgb, alpha; alpha 0 for none) and their width in screen pixels.
varying flat vec4 plus_rim;
varying flat vec4 minus_rim;
varying flat float rim_width;

// A holder's color as the political map shows it: washed over the vellum, a subject's paler.
vec3 political(int holder) {
	vec3 color = color_of(holder);
	if (overlord_of(holder) != 0) {
		color = mix(color, vec3(0.93, 0.91, 0.86), 0.42);
	}
	return mix(vellum, color, wash);
}

// A holder's full color, darkened a little: the terrain's rim along its border.
vec3 rim_of(int holder) {
	return mix(color_of(holder), border_color, rim_dark);
}

// The bands on a county's side of a line with `other` (0 for water), `unit` screen pixels being a band's width, and
// the rim at the line.
void bands(int county, int other, float unit, out vec4 outer, out vec4 inner, out vec2 ends, out vec4 rim) {
	outer = vec4(0.0);
	inner = vec4(0.0);
	ends = vec2(0.0);
	rim = vec4(0.0);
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
		vec3 own = political(holder);
		inner = vec4(lit ? mix(own, light, 0.35) : own, 1.0);
		if (overlord != 0 && other_holder != overlord) {
			outer = vec4(political(overlord), 1.0);
			ends = vec2(unit, 2.0 * unit);
			rim = vec4(rim_of(overlord), 1.0);
		} else {
			ends = vec2(0.0, unit);
			rim = vec4(rim_of(holder), 1.0);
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
		// On the terrain, a fine seam between the two holders' bands.
		width = terrain ? 1.0 : (realms ? realm_width : holder_width);
		line_color = vec4(dark, terrain ? 0.3 : (realms ? 0.9 : 0.75));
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

	// A band's width on screen: its width on the ground.
	float unit = max(band_map / map_px, band_least);
	// Varyings can't be out parameters.
	vec4 outer;
	vec4 inner;
	vec2 ends;
	vec4 rim;
	bands(plus, minus, unit, outer, inner, ends, rim);
	plus_outer = outer;
	plus_inner = inner;
	plus_ends = ends;
	plus_rim = rim;
	bands(minus, plus, unit, outer, inner, ends, rim);
	minus_outer = outer;
	minus_inner = inner;
	minus_ends = ends;
	minus_rim = rim;
	rim_width = max(rim_share * unit, 1.0);
	half_width = 0.5 * width;
	// This vertex's side: even vertices are pushed to the plus side, with room past the line or bands for their soft
	// edge, but never so far that the strip folds; it stands on the ground where it's pushed to. Its push keeps it that
	// far from the line on both stretches it joins, so `across` is how far it is from the line.
	bool plus_side = VERTEX_ID % 2 == 0;
	vec2 push = CUSTOM0.xy;
	float most = CUSTOM1.x;
	if (CUSTOM1.w > -0.5) {
		int own = plus_side ? plus : minus;
		int past = int(CUSTOM1.w + 0.5);
		if (own == 0 || past == 0 || holder_of(past) == holder_of(own)) {
			push = vec2(cos(CUSTOM1.z), sin(CUSTOM1.z));
			most = CUSTOM1.y;
		}
	}
	float reach = max(half_width, plus_side ? plus_ends.y : minus_ends.y) + 1.0;
	reach = min(reach, most / map_px);
	VERTEX.xz += push * reach * map_px;
	VERTEX.y = ground_height(VERTEX.xz, 0.0);
	across = (plus_side ? 1.0 : -1.0) * reach;
}

void fragment() {
	float off = abs(across);
	float on_line = 1.0 - smoothstep(half_width - 0.6, half_width + 0.6, off);
	vec4 outer = across > 0.0 ? plus_outer : minus_outer;
	vec4 inner = across > 0.0 ? plus_inner : minus_inner;
	vec2 ends = across > 0.0 ? plus_ends : minus_ends;
	vec4 band = vec4(0.0);
	if (ends.y > 0.0) {
		// Soft only where each band ends; the political band fades inward, as a wash does, the terrain's are solid.
		float in_outer = ends.x > 0.0 ? 1.0 - smoothstep(ends.x - 0.6, ends.x + 0.6, off) : 0.0;
		float in_bands = 1.0 - smoothstep(ends.y - 0.8, ends.y + 0.4, off);
		bool terrain = map_mode == MODE_TERRAIN || map_mode == MODE_RESOURCES;
		float fading = terrain ? 1.0 : mix(1.0, 0.2, clamp(off / ends.y, 0.0, 1.0));
		band = mix(inner.a > 0.0 ? inner : vec4(outer.rgb, 0.0), outer, in_outer);
		band.a *= in_bands * fading;
		// The terrain's rim along the border.
		vec4 rim = across > 0.0 ? plus_rim : minus_rim;
		float in_rim = 1.0 - smoothstep(rim_width - 0.5, rim_width + 0.5, off);
		band.rgb = mix(band.rgb, rim.rgb, rim.a * in_rim);
		// On the land only, where a border meets the water.
		vec2 here = (INV_VIEW_MATRIX * vec4(VERTEX, 1.0)).xz;
		float shore = (texture(coast_map, map_uv(here)).r * 255.0 - 128.0) / 8.0;
		band.a *= smoothstep(-0.5, 0.5, shore / max(fwidth(shore), 1e-4));
	}
	// The line over its bands.
	float a = on_line * line_color.a;
	float alpha = a + band.a * (1.0 - a);
	// Nothing here: leave the pixel free for another line.
	if (alpha < 0.004) {
		discard;
	}
	ALBEDO = (line_color.rgb * a + band.rgb * band.a * (1.0 - a)) / alpha;
	ALPHA = alpha;
}
