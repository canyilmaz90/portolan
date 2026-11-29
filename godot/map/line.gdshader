// Lines along borders, coasts and lake shores, lying on the ground, a few screen pixels wide at any zoom, styled by
// the map's mode. Each line is a strip of vertex pairs (crates/mapmesh/src/build.rs's strip); CUSTOM0 holds the
// direction to push each vertex out (xy) and the counties either side (zw: the one the even vertices are pushed into,
// then the one behind; 0 for water). What a line is (a realm's border, a holder's, a province's, a county's, a coast)
// is decided here from county_data, so a conquest redraws borders with no new geometry. Along the borders between
// holders the bands lie under them (band.gdshader), where a line is a fine seam between the two sides' rims. Coasts
// are drawn on the flat maps; on the terrain its own shore shows, on the same line (the shapes are cut to it). In
// every mode the selected nation's edge is gold; inside the selected province its counties' borders show clearly
// (what's picked is lit on the land itself: the fills, the terrain). The rivers are drawn over the lines (a river on
// a border hides its line).
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled, depth_test_disabled, blend_mix;
// Each pixel is drawn once a frame: where a strip folds over itself at a sharp turn, or lines cross, a second coat
// of a soft edge would darken it.
stencil_mode read, write, compare_not_equal, 1;

#include "res://map/map.gdshaderinc"
#include "res://map/terrain.gdshaderinc"
#include "res://map/behind.gdshaderinc"

uniform vec3 border_color : source_color = vec3(0.16, 0.12, 0.09);
uniform vec3 coast_color : source_color = vec3(0.3, 0.22, 0.14);
uniform vec3 gold : source_color = vec3(0.95, 0.66, 0.2);
// Widths in screen pixels.
uniform float realm_width = 2.0;
uniform float holder_width = 1.5;
uniform float province_width = 1.1;
uniform float county_width = 0.9;
uniform float coast_width = 1.3;
// Distance from the line's middle in screen pixels, its half width and its color.
varying float across;
varying flat float half_width;
varying flat vec4 line_color;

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
		bool frontier = (hp == 0) != (hm == 0);
		if (frontier) {
			// A realm meeting unheld land fades into the wild (band.gdshader): no hard ink line.
			width = 0.0;
			line_color = vec4(dark, 0.0);
		} else {
			// On the terrain, a fine seam between the two holders' bands.
			width = terrain ? 1.0 : (realms ? realm_width : holder_width);
			line_color = vec4(dark, terrain ? 0.3 : (realms ? 0.9 : 0.75));
		}
	} else if (pp != pm) {
		bool wild = hp == 0 && hm == 0;
		width = terrain ? 1.0 : province_width;
		line_color = vec4(dark, (terrain ? 0.4 : 0.6) * province_fade * (wild ? 0.45 : 1.0));
	} else {
		bool wild = hp == 0 && hm == 0;
		width = county_width;
		line_color = vec4(dark, (terrain ? 0.32 : 0.45) * county_fade * (wild ? 0.5 : 1.0));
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

	half_width = 0.5 * width;
	// Pushed out with a pixel for the soft edge; it stands on the ground where it's pushed to.
	float reach = half_width + 1.0;
	VERTEX.xz += CUSTOM0.xy * reach * map_px;
	VERTEX.y = ground_height(VERTEX.xz, 0.0);
	across = (VERTEX_ID % 2 == 0 ? 1.0 : -1.0) * reach;
}

void fragment() {
	if (behind_ground(SCREEN_UV, VERTEX, INV_PROJECTION_MATRIX)) {
		discard;
	}
	float alpha = (1.0 - smoothstep(half_width - 0.6, half_width + 0.6, abs(across))) * line_color.a;
	// Nothing here: leave the pixel free for another line.
	if (alpha < 0.004) {
		discard;
	}
	ALBEDO = line_color.rgb;
	ALPHA = alpha;
}
