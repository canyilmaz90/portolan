// Armies' figures (army_figures.gd): colored in their vertices, the parts in the nation's color (alpha 1) taking it
// from the instance's custom data. Each stands on the ground at its instance's place, rises from it as the camera
// comes close (fade), and bobs while its army marches (custom alpha 1 or more; its hundredths stagger the steps).
shader_type spatial;
render_mode unshaded, world_vertex_coords, cull_disabled;
// Marked in the stencil, so that the bands along the borders (band.gdshader) are not painted over them.
stencil_mode write, compare_always, 2;

#include "res://map/terrain.gdshaderinc"

uniform float fade = 1.0;

varying vec3 tint;
varying vec3 world_normal;

void vertex() {
	vec3 origin = MODEL_MATRIX[3].xyz;
	float ground = ground_height(origin.xz, 0.0);
	float marching = step(0.5, INSTANCE_CUSTOM.a);
	float phase = fract(INSTANCE_CUSTOM.a) * 100.0;
	float bob = marching * abs(sin(TIME * 7.0 + phase * 2.1)) * 0.03;
	VERTEX.y = ground + (VERTEX.y - origin.y) * fade + bob;
	tint = mix(COLOR.rgb, INSTANCE_CUSTOM.rgb, COLOR.a);
	world_normal = normalize(NORMAL);
}

void fragment() {
	vec3 sun = normalize(vec3(-0.55, 0.75, -0.45));
	float light = 0.55 + 0.5 * max(dot(world_normal, sun), 0.0);
	ALBEDO = tint * light;
}
