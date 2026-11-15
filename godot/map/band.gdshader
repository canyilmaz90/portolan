// The bands along the borders between holders, on the ground: on each side of a border, the land within some distance
// of it in its holder's color, so realms show on the terrain as on a painted map. The geometry (crates/mapmesh/src/
// bands.rs) is a trapezoid on each side of every stretch of border, fans around corners, and a fan across each
// county's corner where borders meet; VERTEX.y tells a vertex's place across the band (1 pushed to the plus side, -1
// to the minus, 0 on the border), CUSTOM0 the way it's pushed (xy) and the counties on the plus and minus sides (zw).
// How far each side reaches is decided here from county_data, so a conquest redraws the bands with no new geometry;
// a border with the same holder on both sides has none (its vertices stay on it).
//
// Who gets which band:
// - a realm's outer border (the other side answers to another head, or to no one): on its side the realm's band, in
//   the head's color, band_width wide, with a rim of its full color along the border; where the land there is a
//   subject's, the subject's own band inside it, subject_share as wide;
// - a border inside a realm (between a subject and its overlord, or two subjects of one): on a subject's side only
//   its own band, subject_share as wide, with its rim; nothing on the overlord's own land;
// - the flat political map colors the land itself: only a subject's land along the realm's outer border gets a band,
//   in the head's color, fading inward.
// In every mode the selected nation's side of its edge is lit.
//
// The pieces overlap (inside a sharp turn, around a junction, across a narrow neck of land), and one side's piece can
// lie over the other side's land. Each pixel keeps the piece nearest its border: DEPTH is set from the distance to
// the border alone, the realm's band always in front of a subject's own. A side with no band is still drawn, unseen,
// to keep its land from the other side's pieces. So the ground never hides a band, however it rises between the
// bands' vertices and the terrain's (as it never hides a line or a river); what stands on the ground (houses,
// soldiers) marks its pixels in the stencil, and the bands keep off them.
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled, depth_draw_always, blend_mix;
stencil_mode read, compare_not_equal, 2;

#include "res://map/map.gdshaderinc"
#include "res://map/terrain.gdshaderinc"

// 128 + 8 x the signed distance to the shore in map pixels, positive on land: the bands stay on the land.
uniform sampler2D coast_map : filter_linear_mipmap, repeat_enable;
uniform vec3 border_color : source_color = vec3(0.16, 0.12, 0.09);
uniform vec3 gold : source_color = vec3(0.95, 0.66, 0.2);
uniform vec3 light : source_color = vec3(1.0, 0.96, 0.86);
// The political map's vellum and how strongly a holder's color is washed over it (fill.gdshader's).
uniform vec3 vellum : source_color = vec3(0.92, 0.86, 0.72);
uniform float wash = 0.6;
// A realm's band in map pixels (a map pixel is some 5 km), never under band_least screen pixels; a subject's own, as
// a share of it; the share of a band its rim takes, and how dark the rim is.
uniform float band_width = 0.35;
uniform float band_least = 2.0;
uniform float subject_share = 0.5;
uniform float rim_share = 0.2;
uniform float rim_dark = 0.15;
// The flat political map's bands, in screen pixels.
uniform float political_band = 4.5;
uniform float selected_band = 7.0;
// On the terrain a band is laid over the ground, which shows through it (the user, 15 November: "make the bands kind
// of an overlay, paler, so we can see what's beneath it"): how much of a band's color and of its rim's covers it.
uniform float overlay = 0.4;
uniform float rim_overlay = 0.85;
// The bands are drawn twice: first only where each piece lies (its depth, nothing seen), so that each pixel knows the
// piece nearest its border; then in color, each pixel only by that piece. Drawn once, a see-through piece would be
// blended over another wherever they overlap, darker there.
uniform bool depth_only = false;

// Map pixels from the border, positive on the plus side; map pixels a screen pixel; the width all bands here are
// measured in (map pixels).
varying float across;
varying float map_px;
varying float unit;
// Each side's bands: the outer one (at the border) and the inner one past it (rgb, alpha; alpha 0 for none), the rim
// (rgb, and its width in map pixels), and where they end, in map pixels from the border: the outer band, both, the
// side's reach (a side with no band reaches too, unseen), and how far behind a realm's band this side's are kept.
varying flat vec4 plus_outer;
varying flat vec4 plus_inner;
varying flat vec4 plus_rim;
varying vec4 plus_ends;
varying flat vec4 minus_outer;
varying flat vec4 minus_inner;
varying flat vec4 minus_rim;
varying vec4 minus_ends;

// A holder's color as the political map shows it: washed over the vellum, a subject's paler.
vec3 political(int holder, bool lit) {
	vec3 color = color_of(holder);
	if (overlord_of(holder) != 0) {
		color = mix(color, vec3(0.93, 0.91, 0.86), 0.42);
	}
	color = mix(vellum, color, wash);
	return lit ? mix(color, light, 0.35) : color;
}

// A holder's full color, darkened a little: the rim along its border.
vec3 rim_of(int holder) {
	return mix(color_of(holder), border_color, rim_dark);
}

// A county's side of its border with `other`: its bands, its rim, and where they end; `px` is map pixels a screen
// pixel, `width` what a realm's band measures there (map pixels).
void side(int county, int other, float px, float width, out vec4 outer, out vec4 inner, out vec4 rim, out vec4 ends) {
	outer = vec4(0.0);
	inner = vec4(0.0);
	rim = vec4(0.0);
	ends = vec4(0.0);
	if (county == 0 || other == 0) {
		return;
	}
	int holder = holder_of(county);
	int other_holder = holder_of(other);
	if (holder == other_holder) {
		return;
	}
	int realm = realm_of(holder);
	// The realm's outer border: the other side answers to another head (or to no one, or this side does).
	bool outside = realm != realm_of(other_holder) || holder == 0 || other_holder == 0;
	bool lit = selected_nation != 0 && under(holder, selected_nation) && !under(other_holder, selected_nation);
	bool subject = holder != 0 && holder != realm;
	if (!outside) {
		// Inside a realm: behind the realm's own band wherever both reach.
		ends = vec4(0.0, 0.0, subject_share * width, width);
	} else {
		ends = vec4(0.0, 0.0, width, 0.0);
	}
	if (map_mode == MODE_TERRAIN || map_mode == MODE_RESOURCES) {
		float rim_width = max(rim_share * width, px);
		if (holder == 0) {
			return;
		}
		if (outside) {
			outer = vec4(political(realm, lit), 1.0);
			rim = vec4(rim_of(realm), rim_width);
			ends.xy = vec2(width);
			if (subject) {
				inner = vec4(political(holder, lit), 1.0);
				ends.yz = vec2(width * (1.0 + subject_share));
			}
		} else if (subject) {
			outer = vec4(political(holder, lit), 1.0);
			rim = vec4(rim_of(holder), max(subject_share * rim_width, px));
			ends.xy = vec2(subject_share * width);
		}
	} else if (lit) {
		outer = vec4(gold, 0.55);
		ends.xyz = vec3(selected_band * px);
	} else if (outside && subject) {
		outer = vec4(color_of(realm), 0.9);
		ends.xy = vec2(ends.z);
	}
}

void vertex() {
	float place = VERTEX.y;
	int plus = int(CUSTOM0.z + 0.5);
	int minus = int(CUSTOM0.w + 0.5);
	VERTEX.y = ground_height(VERTEX.xz, 0.0);
	// Map pixels per screen pixel at this depth (the projection's y is flipped on Vulkan, hence abs).
	float depth = -(MODELVIEW_MATRIX * vec4(VERTEX, 1.0)).z;
	map_px = 2.0 * depth / (abs(PROJECTION_MATRIX[1][1]) * VIEWPORT_SIZE.y);
	bool terrain = map_mode == MODE_TERRAIN || map_mode == MODE_RESOURCES;
	float width = terrain ? max(band_width, band_least * map_px) : political_band * map_px;
	unit = terrain ? width : selected_band * map_px;
	// Varyings can't be out parameters.
	vec4 outer;
	vec4 inner;
	vec4 rim;
	vec4 ends;
	side(plus, minus, map_px, width, outer, inner, rim, ends);
	plus_outer = outer;
	plus_inner = inner;
	plus_rim = rim;
	plus_ends = ends;
	side(minus, plus, map_px, width, outer, inner, rim, ends);
	minus_outer = outer;
	minus_inner = inner;
	minus_rim = rim;
	minus_ends = ends;
	// Out to where this vertex's side ends, with a screen pixel for its soft edge; it stands on the ground there.
	float reach = place > 0.5 ? plus_ends.z : (place < -0.5 ? minus_ends.z : 0.0);
	reach += reach > 0.0 ? map_px : 0.0;
	VERTEX.xz += CUSTOM0.xy * reach;
	VERTEX.y = ground_height(VERTEX.xz, 0.0);
	across = sign(place) * reach;
}

void fragment() {
	float off = abs(across);
	bool on_plus = across > 0.0;
	vec4 ends = on_plus ? plus_ends : minus_ends;
	if (ends.z <= 0.0) {
		discard;
	}
	vec4 outer = on_plus ? plus_outer : minus_outer;
	vec4 inner = on_plus ? plus_inner : minus_inner;
	vec4 rim = on_plus ? plus_rim : minus_rim;
	// Soft over a screen pixel where each band ends.
	float soft = 0.6 * map_px;
	float in_outer = ends.x > 0.0 ? 1.0 - smoothstep(ends.x - soft, ends.x + soft, off) : 0.0;
	float in_bands = ends.y > 0.0 ? 1.0 - smoothstep(ends.y - soft, ends.y + soft, off) : 0.0;
	vec4 band = mix(inner.a > 0.0 ? inner : vec4(outer.rgb, 0.0), outer, in_outer);
	band.a *= in_bands;
	float on_rim = rim.a > 0.0 ? 1.0 - smoothstep(rim.a - soft, rim.a + soft, off) : 0.0;
	band.rgb = mix(band.rgb, rim.rgb, on_rim);
	if (map_mode == MODE_POLITICAL) {
		// As a wash, fading inward.
		band.a *= mix(1.0, 0.2, clamp(off / max(ends.y, 1e-5), 0.0, 1.0));
	} else {
		band.a *= mix(overlay, rim_overlay, on_rim);
	}
	// On the land only, where a border meets the water.
	vec2 here = (INV_VIEW_MATRIX * vec4(VERTEX, 1.0)).xz;
	float shore = (texture(coast_map, map_uv(here)).r * 255.0 - 128.0) / 8.0;
	band.a *= smoothstep(-0.5, 0.5, shore / max(fwidth(shore), 1e-4));
	ALBEDO = band.rgb;
	ALPHA = depth_only ? 0.0 : band.a;
	// Nearest its border in front; a realm's band (from 0) in front of the bands inside it (from ends.w). The depths
	// are the bands' own, nearer than anything on the map (1 is the near plane, and the ground lies far beyond 0.5).
	// The color's a hair nearer than the depth drawn first, so the piece that drew it passes, and no other.
	DEPTH = 0.5 + 0.4 * (1.0 - 0.4 * clamp((ends.w + off) / max(unit, 1e-5), 0.0, 2.5)) + (depth_only ? 0.0 : 2e-6);
}
