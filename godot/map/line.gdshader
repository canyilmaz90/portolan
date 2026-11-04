// Lines along borders, coasts and lake shores, lying on the terrain's ground, styled by the map's mode. Each line is a
// strip of vertex pairs; CUSTOM0 holds the direction to push each vertex out (xy) and the counties either side (zw:
// the one the push points into, then the one behind; 0 for water, both 0 for a lake shore). What a line is (a realm's
// border, a holder's, a province's, a county's, a coast) and its bands are decided here from county_data, so a
// conquest redraws borders with no new geometry. Each side of a border can carry two bands, an outer one at the line
// and an inner one past it:
// - terrain: each holder's side a thick band in its color; a subject's side its overlord's color outside its own
//   (only its own where it meets its overlord, whose band lies across the line);
// - political: a subject's side a band in its overlord's color;
// - portolan: ink lines, with a watercolor wash along the inside of each holder's edge and coast, a subject's edged
//   in its overlord's color.
// In every mode the selected nation's edge is gold, and the selected and hovered provinces' edges light; inside the
// selected province its counties' borders show clearly, and the picked county's edge is lit.
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled, depth_test_disabled, blend_mix;

#include "res://map/map.gdshaderinc"
#include "res://map/terrain.gdshaderinc"

uniform vec3 border_color : source_color = vec3(0.12, 0.1, 0.09);
uniform vec3 coast_color : source_color = vec3(0.09, 0.15, 0.22);
uniform vec3 ink : source_color = vec3(0.22, 0.16, 0.11);
uniform vec3 vellum : source_color = vec3(0.86, 0.8, 0.66);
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
// The terrain's bands: band_scale / sqrt(map pixels a screen pixel), kept between band_min and band_max.
uniform float band_scale = 2.2;
uniform float band_min = 2.0;
uniform float band_max = 5.0;
// The portolan's washes: wash_scale map pixels, kept between wash_min and wash_max screen pixels.
uniform float wash_scale = 5.0;
uniform float wash_min = 3.0;
uniform float wash_max = 18.0;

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

// A holder's color, deeper, to read on the ground.
vec3 deepen(vec3 c) {
	float grey = dot(c, vec3(0.299, 0.587, 0.114));
	return clamp(mix(vec3(grey), c, 1.25) * 0.9, 0.0, 1.0);
}

// A holder's color as a watercolor on vellum.
vec3 wash(vec3 c) {
	float grey = dot(c, vec3(0.299, 0.587, 0.114));
	return mix(mix(vec3(grey), c, 0.75), vellum, 0.25);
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
	} else if (map_mode == MODE_POLITICAL) {
		if (lit) {
			outer = vec4(gold, 0.55);
			ends = vec2(selected_band_width);
		} else if (overlord != 0) {
			outer = vec4(color_of(overlord), 0.9);
			ends = vec2(band_width);
		}
	} else {
		vec3 own = wash(color_of(holder));
		inner = vec4(lit ? mix(own, gold, 0.5) : own, 0.6);
		if (overlord != 0 && other_holder != overlord) {
			outer = vec4(wash(color_of(overlord)), 0.75);
			ends = vec2(0.3 * unit, unit);
		} else {
			ends = vec2(0.0, unit);
		}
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
	bool portolan = map_mode == MODE_PORTOLAN;
	bool terrain = map_mode == MODE_TERRAIN || map_mode == MODE_RESOURCES;
	vec3 dark = portolan ? ink : border_color;
	float width;
	if (plus == 0 || minus == 0) {
		// Coasts and lake shores: inked on the chart, left to the ground's own shore on the terrain.
		width = portolan ? 1.4 : coast_width;
		line_color = vec4(portolan ? ink : coast_color, terrain ? 0.0 : 0.85);
		if (plus == 0 && minus == 0) {
			width *= 0.8;
		}
	} else if (hp != hm) {
		bool realms = realm_of(hp) != realm_of(hm);
		width = terrain ? 1.0 : (realms ? realm_width : holder_width) * (portolan ? 0.6 : 1.0);
		line_color = vec4(dark, terrain ? 0.5 : (realms ? 0.9 : 0.75));
	} else if (pp != pm) {
		width = terrain ? 1.0 : province_width;
		line_color = vec4(dark, (terrain ? 0.4 : (portolan ? 0.3 : 0.6)) * province_fade);
	} else {
		width = county_width;
		line_color = vec4(dark, (terrain ? 0.32 : (portolan ? 0.0 : 0.45)) * county_fade);
		if (pp == selected_province && selected_province != 0) {
			// The selected province's counties, from further out than the rest.
			width = 1.2;
			line_color = vec4(dark, 0.8 * (1.0 - smoothstep(1.0, 2.0, map_px)));
		}
	}
	// The selected nation's edge in gold; the selected and hovered provinces' edges light.
	bool lit_plus = selected_nation != 0 && plus != 0 && under(hp, selected_nation);
	bool lit_minus = selected_nation != 0 && minus != 0 && under(hm, selected_nation);
	if (lit_plus != lit_minus) {
		width = realm_width + (terrain ? 1.0 : 0.5);
		line_color = vec4(gold, 1.0);
	}
	if (pp != pm && (pp == selected_province || pm == selected_province) && selected_province != 0) {
		width = max(width, 2.2);
		line_color = vec4(light, 1.0);
	} else if (pp != pm && (pp == hovered_province || pm == hovered_province) && hovered_province != 0) {
		width = max(width, 1.6);
		line_color = vec4(light, 0.85);
	} else if (plus != minus && (plus == selected_county || minus == selected_county) && selected_county != 0) {
		width = max(width, 1.8);
		line_color = vec4(gold, 0.9);
	}

	float unit = portolan ? clamp(wash_scale / map_px, wash_min, wash_max) : clamp(band_scale * inversesqrt(map_px), band_min, band_max);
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
	// This vertex's side: even vertices are pushed to the plus side. One more pixel past the line or bands for a soft
	// edge.
	bool plus_side = VERTEX_ID % 2 == 0;
	float reach = max(half_width, plus_side ? plus_ends.y : minus_ends.y) + 1.0;
	VERTEX.xz += CUSTOM0.xy * reach * map_px;
	across = (plus_side ? 1.0 : -1.0) * reach;
}

void fragment() {
	float off = abs(across);
	float on_line = 1.0 - smoothstep(half_width - 0.5, half_width + 0.5, off);
	vec4 outer = across > 0.0 ? plus_outer : minus_outer;
	vec4 inner = across > 0.0 ? plus_inner : minus_inner;
	vec2 ends = across > 0.0 ? plus_ends : minus_ends;
	vec4 band = vec4(0.0);
	if (ends.y > 0.0) {
		// Antialiased where each band ends; the political band and the portolan's wash fade inward.
		float in_outer = ends.x > 0.0 ? 1.0 - smoothstep(ends.x - 0.5, ends.x + 0.5, off) : 0.0;
		float in_bands = 1.0 - smoothstep(ends.y - 0.75, ends.y + 0.25, off);
		float fading = map_mode == MODE_TERRAIN || map_mode == MODE_RESOURCES ? 1.0 : mix(1.0, 0.25, clamp(off / ends.y, 0.0, 1.0));
		band = mix(inner.a > 0.0 ? inner : vec4(outer.rgb, 0.0), outer, in_outer);
		band.a *= in_bands * fading;
	}
	// The line over its bands.
	float a = on_line * line_color.a;
	float alpha = a + band.a * (1.0 - a);
	ALBEDO = alpha > 0.0 ? (line_color.rgb * a + band.rgb * band.a * (1.0 - a)) / alpha : band.rgb;
	ALPHA = alpha;
}
