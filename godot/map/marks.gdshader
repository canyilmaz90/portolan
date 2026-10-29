// The portolan chart's drawings (marks.gd): hills in profile where the land is high, and castles at capitals and great
// ports flying their holder's pennant. Each is a quad of a MultiMesh lying on the sheet. INSTANCE_CUSTOM: x the
// drawing (a cell of the atlas), y for a castle its county (whose holder colors the pennant). Each keeps its size on the
// map, within min_px and max_px on screen.
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled, depth_test_disabled, blend_mix;

#include "res://map/map.gdshaderinc"

uniform sampler2D atlas : source_color, filter_linear_mipmap;
// Cells across the atlas.
uniform float cells = 1.0;
uniform bool castles = false;
uniform float min_px = 0.0;
uniform float max_px = 1e6;
uniform float opacity = 1.0;

varying flat float cell;
varying flat vec3 pennant;

void vertex() {
	cell = INSTANCE_CUSTOM.x;
	vec3 at = (MODEL_MATRIX * vec4(0.0, 0.0, 0.0, 1.0)).xyz;
	float depth = -(VIEW_MATRIX * vec4(at, 1.0)).z;
	// Map pixels a screen pixel spans there (the projection's y is flipped on Vulkan, hence abs).
	float map_px = 2.0 * depth / (abs(PROJECTION_MATRIX[1][1]) * VIEWPORT_SIZE.y);
	float size = length(MODEL_MATRIX[0].xyz);
	VERTEX.xz *= clamp(size, min_px * map_px, max_px * map_px) / size;
	if (castles) {
		pennant = color_of(holder_of(int(INSTANCE_CUSTOM.y + 0.5)));
	}
	VERTEX.y += 0.05;
}

void fragment() {
	vec4 drawing = texture(atlas, vec2((cell + UV.x) / cells, UV.y));
	if (castles) {
		// The pennant is painted magenta in the drawing.
		float flag = clamp((min(drawing.r, drawing.b) - drawing.g) * 3.0, 0.0, 1.0);
		drawing.rgb = mix(drawing.rgb, pennant, flag);
	}
	ALBEDO = drawing.rgb;
	ALPHA = drawing.a * opacity;
}
