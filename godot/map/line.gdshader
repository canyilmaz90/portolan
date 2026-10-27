// Lines along borders, coasts and lake shores, a fixed number of screen pixels wide. Each line is a strip of vertex
// pairs; CUSTOM0 holds the direction to push each vertex out (xy) and the counties on either side (zw: b = 0 for a
// coast, a = b = 0 for a lake shore). Whether a border is a holder's or only a county's is decided here, from
// county_holders, so a conquest redraws borders with no new geometry.
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled, depth_test_disabled, blend_mix;

#include "res://map/map.gdshaderinc"

uniform vec3 border_color : source_color = vec3(0.12, 0.1, 0.09);
uniform vec3 coast_color : source_color = vec3(0.09, 0.15, 0.22);
// Widths in screen pixels.
uniform float holder_width = 1.7;
uniform float county_width = 0.9;
uniform float coast_width = 1.3;

// Distance from the line's middle in screen pixels, its half width, and its color.
varying float across;
varying flat float half_width;
varying flat vec4 line_color;

void vertex() {
	int a = int(CUSTOM0.z + 0.5);
	int b = int(CUSTOM0.w + 0.5);
	// Map pixels per screen pixel at this depth.
	float depth = -(MODELVIEW_MATRIX * vec4(VERTEX, 1.0)).z;
	float map_px = 2.0 * depth / (PROJECTION_MATRIX[1][1] * VIEWPORT_SIZE.y);

	float width = 0.0;
	line_color = vec4(0.0);
	if (a == 0) {
		width = coast_width * 0.8;
		line_color = vec4(coast_color, 0.8);
	} else if (b == 0) {
		width = coast_width;
		line_color = vec4(coast_color, 0.9);
	} else if (holder_of(a) != holder_of(b)) {
		width = holder_width;
		line_color = vec4(border_color, 0.85);
	} else {
		// County borders fade out as counties shrink on screen.
		width = county_width;
		line_color = vec4(border_color, 0.4 * (1.0 - smoothstep(0.35, 0.7, map_px)));
	}
	half_width = 0.5 * width;
	// One more pixel each side for a soft edge.
	float reach = half_width + 1.0;
	VERTEX.xz += CUSTOM0.xy * reach * map_px;
	across = (VERTEX_ID % 2 == 0 ? 1.0 : -1.0) * reach;
}

void fragment() {
	float coverage = 1.0 - smoothstep(half_width - 0.5, half_width + 0.5, abs(across));
	ALBEDO = line_color.rgb;
	ALPHA = line_color.a * coverage;
}
