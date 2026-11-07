// Rivers, lying on the terrain's ground: strips (crates/mapmesh/src/rivers.rs) as wide as their stroke weight says
// (CUSTOM0.z, growing downstream), never thinner than a screen pixel; a river shows once it's wide enough on screen,
// so brooks appear only up close. Water with darker banks.
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled, depth_test_disabled, blend_mix;

#include "res://map/terrain.gdshaderinc"

uniform vec3 water : source_color = vec3(0.34, 0.56, 0.6);
uniform vec3 bank : source_color = vec3(0.22, 0.3, 0.28);
// Map pixels of width per unit of stroke weight: about three times a great river's true width, as maps draw them.
uniform float width_scale = 0.3;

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
	half_width = 0.5 * max(wide, 2.0);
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
	float inside = 1.0 - smoothstep(half_width - 0.5, half_width + 0.5, off);
	// The banks: the outer part of the river, at least a pixel.
	float edge = smoothstep(max(half_width - 1.0, half_width * 0.6), half_width, off);
	ALBEDO = mix(water, bank, edge * 0.6);
	ALPHA = inside * mix(0.95, 0.75, edge) * shown;
}
