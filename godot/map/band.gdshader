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
#include "res://map/coast.gdshaderinc"

// The land's share under trees (land_color.gdshaderinc's cover) and where the trees stand up close (forest.gd): a band
// under a closed wood would show only in specks between the crowns, so there it gives way to the trees (P-18).
uniform sampler2D cover : filter_linear_mipmap, repeat_enable;
global uniform vec4 forest_near;
global uniform float forest_fade;

uniform vec3 border_color : source_color = vec3(0.16, 0.12, 0.09);
uniform vec3 gold : source_color = vec3(0.95, 0.66, 0.2);
uniform vec3 light : source_color = vec3(1.0, 0.96, 0.86);
// The political map's vellum and how strongly a holder's color is washed over it (fill.gdshader's).
uniform vec3 vellum : source_color = vec3(0.92, 0.86, 0.72);
uniform vec3 aged : source_color = vec3(0.84, 0.74, 0.56);
uniform float wash = 0.6;
// Tiling noise (same NOISE_PX as fill.gdshader) for paper tone and organic frontier feathering.
uniform sampler2D noise_map : filter_linear_mipmap, repeat_enable;
// A realm's band in map pixels (a map pixel is some 5 km), never under band_least screen pixels; a subject's own, as
// a share of it; the share of a band its rim takes, and how dark the rim is.
uniform float band_width = 0.35;
uniform float band_least = 2.0;
uniform float subject_share = 0.5;
uniform float rim_share = 0.2;
uniform float rim_dark = 0.15;
// Fading frontier (a realm bordering unheld land): wider, rimless wash fading inward and outward into the wild.
uniform float frontier_in = 2.8;
uniform float frontier_out = 1.8;
uniform float frontier_overlay = 0.52;
uniform float frontier_political_in = 0.45;
uniform float frontier_political_out = 1.55;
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

const float NOISE_PX = 48.0;

// Map pixels from the border, positive on the plus side; map pixels a screen pixel; the width all bands here are
// measured in (map pixels).
varying float across;
varying float map_px;
varying float unit;
// Each side's bands: the outer one (at the border) and the inner one past it (rgb, alpha; alpha 0 for none), the rim
// (rgb, and its width in map pixels), and where they end, in map pixels from the border: the outer band, both, the
// side's reach (a side with no band reaches too, unseen), and how far behind a realm's band this side's are kept.
// frontier: 0 normal border, 1 frontier held side, 2 frontier wild side.
varying flat vec4 plus_outer;
varying flat vec4 plus_inner;
varying flat vec4 plus_rim;
varying vec4 plus_ends;
varying flat int plus_frontier;
varying flat vec4 minus_outer;
varying flat vec4 minus_inner;
varying flat vec4 minus_rim;
varying vec4 minus_ends;
varying flat int minus_frontier;

// A holder's color as the political map shows it: washed over the vellum, a subject's paler.
vec3 political(int holder, bool lit) {
	vec3 color = color_of(holder);
	if (overlord_of(holder) != 0) {
		color = mix(color, vec3(0.93, 0.91, 0.86), 0.42);
	}
	color = mix(vellum, color, wash);
	return lit ? mix(color, light, 0.35) : color;
}

// A holder's raw tint before vellum wash (paler for subjects, matching fill.gdshader's county_color).
vec3 raw_tint(int holder) {
	vec3 color = color_of(holder);
	if (overlord_of(holder) != 0) {
		color = mix(color, vec3(0.93, 0.91, 0.86), 0.42);
	}
	return color;
}

// A holder's full color, darkened a little: the rim along its border.
vec3 rim_of(int holder) {
	return mix(color_of(holder), border_color, rim_dark);
}

// A county's side of its border with `other`: its bands, its rim, and where they end; `px` is map pixels a screen
// pixel, `width` what a realm's band measures there (map pixels).
void side(int county, int other, float px, float width, out vec4 outer, out vec4 inner, out vec4 rim, out vec4 ends, out int frontier) {
	outer = vec4(0.0);
	inner = vec4(0.0);
	rim = vec4(0.0);
	ends = vec4(0.0);
	frontier = 0;
	if (county == 0 || other == 0) {
		return;
	}
	int holder = holder_of(county);
	int other_holder = holder_of(other);
	if (holder == other_holder) {
		return;
	}
	int realm = realm_of(holder);
	bool is_frontier = (holder == 0) != (other_holder == 0);
	// The realm's outer border: the other side answers to another head (or to no one, or this side does).
	bool outside = realm != realm_of(other_holder) || is_frontier;
	bool lit = selected_nation != 0 && under(holder, selected_nation) && !under(other_holder, selected_nation);
	bool other_lit = selected_nation != 0 && under(other_holder, selected_nation) && !under(holder, selected_nation);
	bool subject = holder != 0 && holder != realm;
	if (is_frontier) {
		if (map_mode == MODE_TERRAIN || map_mode == MODE_RESOURCES) {
			if (holder != 0) {
				frontier = 1;
				float fin = frontier_in * width;
				vec3 col = mix(political(realm, lit), color_of(realm), 0.45);
				outer = vec4(col, lit ? 0.65 : frontier_overlay);
				ends = vec4(fin, fin, fin, 0.45 * width);
			} else {
				frontier = 2;
				int other_realm = realm_of(other_holder);
				float fout = frontier_out * width;
				vec3 col = mix(political(other_realm, other_lit), color_of(other_realm), 0.45);
				outer = vec4(col, other_lit ? 0.52 : frontier_overlay);
				ends = vec4(fout, fout, fout, 0.45 * width);
			}
		} else if (lit) {
			outer = vec4(gold, 0.55);
			ends = vec4(vec3(selected_band * px), 0.0);
		} else if (other_lit) {
			// Keep the wild side clean when the held realm is selected so its gold edge reads crisply.
			ends = vec4(0.0, 0.0, width, 0.0);
		} else if (holder != 0) {
			// Held side of an unselected frontier on the flat political map: ease its wash gently toward vellum at the edge.
			frontier = 1;
			float fin = frontier_political_in * width;
			outer = vec4(vellum, 0.3);
			ends = vec4(fin, fin, fin, 0.45 * width);
		} else {
			// Wild side of an unselected frontier on the flat political map: feather the neighbor's wash into vellum.
			frontier = 2;
			float fout = frontier_political_out * width;
			outer = vec4(raw_tint(other_holder), 0.7 * wash);
			ends = vec4(fout, fout, fout, 0.45 * width);
		}
		return;
	}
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
	int frontier;
	side(plus, minus, map_px, width, outer, inner, rim, ends, frontier);
	plus_outer = outer;
	plus_inner = inner;
	plus_rim = rim;
	plus_ends = ends;
	plus_frontier = frontier;
	side(minus, plus, map_px, width, outer, inner, rim, ends, frontier);
	minus_outer = outer;
	minus_inner = inner;
	minus_rim = rim;
	minus_ends = ends;
	minus_frontier = frontier;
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
	int frontier = on_plus ? plus_frontier : minus_frontier;
	vec2 here = (INV_VIEW_MATRIX * vec4(VERTEX, 1.0)).xz;
	vec4 band;
	if (frontier != 0) {
		// Fading frontier: soft, rimless watercolor wash dissolving organically across the border.
		float t = clamp(off / max(ends.x, 1e-5), 0.0, 1.0);
		float n = texture(noise_map, here * 0.25 / NOISE_PX).r * 0.6 + texture(noise_map, here * 1.05 / NOISE_PX + 0.17).g * 0.4;
		// Zero ruffle right at the border (t = 0) so the held and wild sides meet seamlessly, growing outward.
		float ruffle = (frontier == 2 ? 0.42 : 0.30) * smoothstep(0.0, 0.35, t);
		float tn = clamp(t + (n - 0.5) * ruffle, 0.0, 1.0);
		float fade = pow(1.0 - tn, frontier == 2 ? 1.85 : 1.6);
		if (map_mode == MODE_POLITICAL && frontier == 1) {
			// Match fill.gdshader's exact local vellum tone so the held edge dissolves smoothly into paper.
			float tone = texture(noise_map, here * 0.11 / NOISE_PX).b * 0.6 + texture(noise_map, here * 0.37 / NOISE_PX + 0.3).a * 0.4;
			vec3 paper = mix(vellum, aged, smoothstep(0.3, 0.8, tone) * 0.5);
			band = vec4(paper, outer.a * fade);
		} else {
			band = vec4(outer.rgb, outer.a * fade);
		}
	} else {
		// Soft over a screen pixel where each band ends.
		float soft = 0.6 * map_px;
		float in_outer = ends.x > 0.0 ? 1.0 - smoothstep(ends.x - soft, ends.x + soft, off) : 0.0;
		float in_bands = ends.y > 0.0 ? 1.0 - smoothstep(ends.y - soft, ends.y + soft, off) : 0.0;
		band = mix(inner.a > 0.0 ? inner : vec4(outer.rgb, 0.0), outer, in_outer);
		band.a *= in_bands;
		float on_rim = rim.a > 0.0 ? 1.0 - smoothstep(rim.a - soft, rim.a + soft, off) : 0.0;
		band.rgb = mix(band.rgb, rim.rgb, on_rim);
		if (map_mode == MODE_POLITICAL) {
			// As a wash, fading inward.
			band.a *= mix(1.0, 0.2, clamp(off / max(ends.y, 1e-5), 0.0, 1.0));
		} else {
			band.a *= mix(overlay, rim_overlay, on_rim);
		}
	}
	// Under the woods up close, the trees.
	if (map_mode == MODE_TERRAIN && forest_fade > 0.0) {
		float trees = forest_fade * (1.0 - smoothstep(forest_near.z, forest_near.w, length(here - forest_near.xy)));
		band.a *= 1.0 - trees * smoothstep(0.3, 0.55, texture(cover, map_uv(here)).r);
	}
	// On the land only, where a border meets the water.
	float shore = coast_dist(here, map_size, map_px);
	band.a *= smoothstep(-0.5, 0.5, shore / max(fwidth(shore), 1e-4));
	ALBEDO = band.rgb;
	ALPHA = depth_only ? 0.0 : band.a;
	// Nearest its border in front; a realm's band (from 0) in front of the bands inside it (from ends.w). The depths
	// are the bands' own, nearer than anything on the map (1 is the near plane, and the ground lies far beyond 0.5).
	// The color's a hair nearer than the depth drawn first, so the piece that drew it passes, and no other.
	DEPTH = 0.5 + 0.4 * (1.0 - 0.25 * clamp((ends.w + off) / max(unit, 1e-5), 0.0, 4.0)) + (depth_only ? 0.0 : 2e-6);
}
