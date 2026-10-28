// Lines along borders, coasts and lake shores, a fixed number of screen pixels wide, lying on the terrain's ground.
// Each line is a strip of vertex pairs; CUSTOM0 holds the direction to push each vertex out (xy) and the counties
// either side (zw: the one the push points into, then the one behind; 0 for water, both 0 for a lake shore). What a
// line is (a realm's border, a holder's, a province's, a county's, a coast) and its bands are decided here from
// county_data, so a conquest redraws borders with no new geometry:
// - a subject's side of its border carries a band in its overlord's color;
// - the selected nation's side of its edge (with its subjects) carries a band of gold, and the edge is gold;
// - the selected province's edge and the hovered province's are drawn light.
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled, depth_test_disabled, blend_mix;

#include "res://map/map.gdshaderinc"
#include "res://map/terrain.gdshaderinc"

uniform vec3 border_color : source_color = vec3(0.12, 0.1, 0.09);
uniform vec3 coast_color : source_color = vec3(0.09, 0.15, 0.22);
// On the chart (chart: 1 far out, 0 on the terrain), coasts are inked.
uniform vec3 coast_ink : source_color = vec3(0.24, 0.18, 0.12);
uniform float chart = 1.0;
uniform vec3 gold : source_color = vec3(1.0, 0.82, 0.4);
uniform vec3 light : source_color = vec3(1.0, 0.96, 0.86);
// Widths in screen pixels.
uniform float realm_width = 2.0;
uniform float holder_width = 1.5;
uniform float province_width = 1.1;
uniform float county_width = 0.9;
uniform float coast_width = 1.3;
uniform float band_width = 4.5;
uniform float selected_band_width = 7.0;

// Distance from the line's middle in screen pixels (positive on the plus side), its half width and color, and the
// band on each side (rgb, alpha; alpha 0 for none) with its width.
varying float across;
varying flat float half_width;
varying flat vec4 line_color;
varying flat vec4 plus_band;
varying flat vec4 minus_band;
varying flat vec2 band_widths;

// The band on a county's side of a border with `other` (0 for water).
vec4 band(int county, int other, out float width) {
	width = 0.0;
	if (county == 0) {
		return vec4(0.0);
	}
	int holder = holder_of(county);
	int other_holder = other == 0 ? -1 : holder_of(other);
	if (selected_nation != 0 && under(holder, selected_nation) && !(other != 0 && under(other_holder, selected_nation))) {
		width = selected_band_width;
		return vec4(gold, 0.55);
	}
	int overlord = overlord_of(holder);
	if (overlord != 0 && other_holder != holder) {
		width = band_width;
		return vec4(color_of(overlord), 0.9);
	}
	return vec4(0.0);
}

void vertex() {
	int plus = int(CUSTOM0.z + 0.5);
	int minus = int(CUSTOM0.w + 0.5);
	VERTEX.y = ground_height(VERTEX.xz, 0.0);
	// Map pixels per screen pixel at this depth.
	float depth = -(MODELVIEW_MATRIX * vec4(VERTEX, 1.0)).z;
	float map_px = 2.0 * depth / (PROJECTION_MATRIX[1][1] * VIEWPORT_SIZE.y);
	// County and province borders fade out as they shrink on screen.
	float county_fade = 1.0 - smoothstep(0.35, 0.7, map_px);
	float province_fade = 1.0 - smoothstep(1.2, 2.5, map_px);

	int hp = plus == 0 ? 0 : holder_of(plus);
	int hm = minus == 0 ? 0 : holder_of(minus);
	int pp = plus == 0 ? 0 : province_of(plus);
	int pm = minus == 0 ? 0 : province_of(minus);
	float width;
	vec3 coast = mix(coast_color, coast_ink, chart);
	if (plus == 0 && minus == 0) {
		width = coast_width * 0.8;
		line_color = vec4(coast, 0.8);
	} else if (plus == 0 || minus == 0) {
		width = coast_width;
		line_color = vec4(coast, 0.9);
	} else if (hp != hm) {
		bool realms = realm_of(hp) != realm_of(hm);
		width = realms ? realm_width : holder_width;
		line_color = vec4(border_color, realms ? 0.9 : 0.75);
	} else if (pp != pm) {
		width = province_width;
		line_color = vec4(border_color, 0.6 * province_fade);
	} else {
		width = county_width;
		line_color = vec4(border_color, 0.4 * county_fade);
	}
	// The selected nation's edge in gold; the selected and hovered provinces' edges light.
	bool lit_plus = selected_nation != 0 && plus != 0 && under(hp, selected_nation);
	bool lit_minus = selected_nation != 0 && minus != 0 && under(hm, selected_nation);
	if (lit_plus != lit_minus) {
		width = realm_width + 0.5;
		line_color = vec4(gold, 1.0);
	}
	if (pp != pm && (pp == selected_province || pm == selected_province) && selected_province != 0) {
		width = max(width, 2.2);
		line_color = vec4(light, 1.0);
	} else if (pp != pm && (pp == hovered_province || pm == hovered_province) && hovered_province != 0) {
		width = max(width, 1.6);
		line_color = vec4(light, 0.85);
	}

	plus_band = band(plus, minus, band_widths.x);
	minus_band = band(minus, plus, band_widths.y);
	half_width = 0.5 * width;
	// This vertex's side: even vertices are pushed to the plus side. One more pixel past the line or band for a soft
	// edge.
	bool plus_side = VERTEX_ID % 2 == 0;
	float reach = max(half_width, plus_side ? band_widths.x : band_widths.y) + 1.0;
	VERTEX.xz += CUSTOM0.xy * reach * map_px;
	across = (plus_side ? 1.0 : -1.0) * reach;
}

void fragment() {
	float off = abs(across);
	float on_line = 1.0 - smoothstep(half_width - 0.5, half_width + 0.5, off);
	vec4 b = across > 0.0 ? plus_band : minus_band;
	float bw = across > 0.0 ? band_widths.x : band_widths.y;
	// The band fades from the line inward.
	float in_band = bw > 0.0 ? (1.0 - smoothstep(bw - 1.0, bw, off)) * mix(1.0, 0.45, clamp(off / bw, 0.0, 1.0)) : 0.0;
	vec4 color = vec4(b.rgb, b.a * in_band);
	color = mix(color, vec4(line_color.rgb, line_color.a), on_line);
	ALBEDO = color.rgb;
	ALPHA = color.a;
}
