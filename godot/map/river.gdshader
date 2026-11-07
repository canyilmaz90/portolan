// Rivers, lying on the terrain's ground: strips (crates/mapmesh/src/rivers.rs, smoothed into curves) as wide as their
// stroke weight says (CUSTOM0.z, growing downstream), a little wider than true as maps draw them, and never thinner
// than two and a half screen pixels; a river shows once it's wide enough on screen, so brooks appear only up close. Water as it
// looks from above: deeper and darker down the middle, shallow and lighter toward the banks, with a thin earthy edge.
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled, depth_test_disabled, blend_mix;

#include "res://map/terrain.gdshaderinc"

uniform vec3 deep_water : source_color = vec3(0.24, 0.45, 0.57);
uniform vec3 shallow_water : source_color = vec3(0.46, 0.66, 0.68);
uniform vec3 bank : source_color = vec3(0.4, 0.38, 0.3);
// Map pixels of width per unit of stroke weight: about five times a great river's true width.
uniform float width_scale = 0.55;

varying float across;
varying flat float half_width;
varying flat float shown;

void vertex() {
	VERTEX.y = ground_height(VERTEX.xz, 0.0) + 0.01;
	// Map pixels per screen pixel at this depth (the projection's y is flipped on Vulkan, hence abs).
	float depth = -(MODELVIEW_MATRIX * vec4(VERTEX, 1.0)).z;
	float map_px = 2.0 * depth / (abs(PROJECTION_MATRIX[1][1]) * VIEWPORT_SIZE.y);
	float wide = width_scale * CUSTOM0.z / map_px;
	shown = smoothstep(0.3, 1.0, wide);
	half_width = 0.5 * max(wide, 2.5);
	// One more pixel each side for the banks' soft edge.
	float reach = half_width + 1.0;
	VERTEX.xz += CUSTOM0.xy * reach * map_px;
	across = (VERTEX_ID % 2 == 0 ? 1.0 : -1.0) * reach;
}

void fragment() {
	if (shown <= 0.001) {
		discard;
	}
	float off = abs(across);
	float inside = 1.0 - smoothstep(half_width - 0.6, half_width + 0.6, off);
	// Across the river, 0 in the middle and 1 at the bank.
	float t = clamp(off / max(half_width, 1e-3), 0.0, 1.0);
	vec3 color = mix(deep_water, shallow_water, smoothstep(0.1, 0.95, t));
	// The bank: the last pixel or so, where the river is wide enough to have one.
	float edge = smoothstep(max(half_width - 1.2, half_width * 0.75), half_width, off) * smoothstep(2.0, 5.0, half_width);
	ALBEDO = mix(color, bank, edge * 0.45);
	ALPHA = inside * 0.95 * shown;
}
