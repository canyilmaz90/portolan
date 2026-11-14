// Settlements' houses, walls and keeps (settlements.gd): models whose colors are in their vertices, with the roofs (alpha 1)
// tinted by region from each instance's custom data. Each model stands on the ground at its instance's place, and
// rises from it as the camera comes close (fade). Lit as the terrain is, softly from the north-west.
shader_type spatial;
render_mode unshaded, world_vertex_coords, cull_back;
// Marked in the stencil, so that the bands along the borders (band.gdshader) are not painted over them.
stencil_mode write, compare_always, 2;

#include "res://map/terrain.gdshaderinc"

uniform float fade = 1.0;

varying vec3 tint;
varying vec3 world_normal;

void vertex() {
	vec3 origin = MODEL_MATRIX[3].xyz;
	float ground = ground_height(origin.xz, 0.0);
	VERTEX.y = ground + (VERTEX.y - origin.y) * fade;
	// The instance's shade (custom alpha, 0 to 1) tells neighbors apart: 1 is the color as it is.
	tint = mix(COLOR.rgb, COLOR.rgb * INSTANCE_CUSTOM.rgb * 1.6, COLOR.a) * (0.8 + 0.2 * INSTANCE_CUSTOM.a);
	world_normal = normalize(NORMAL);
}

void fragment() {
	vec3 sun = normalize(vec3(-0.55, 0.75, -0.45));
	float light = 0.5 + 0.55 * max(dot(world_normal, sun), 0.0);
	ALBEDO = tint * light;
}
