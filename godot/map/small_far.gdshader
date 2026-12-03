// Cheap far silhouette for distant or not-yet-built small towns (settlements.gd, P-49): a compact low-poly cluster
// of terracotta roofs, a bell tower, and (for walled towns) a low stone/brick circuit, drawn in two batched MultiMeshes
// across all of Italy. Collapses cleanly when the full built town is standing within `seen_to`, or past `far_to`.
shader_type spatial;
render_mode unshaded, world_vertex_coords, cull_disabled;
stencil_mode write, compare_always, 2;

#include "res://map/terrain.gdshaderinc"

uniform float fade = 1.0;
uniform float seen_to = 44.0;
uniform float far_to = 110.0;

varying vec3 tint;
varying vec3 world_normal;

void vertex() {
	vec3 origin = MODEL_MATRIX[3].xyz;
	float ground = ground_height(origin.xz, 0.0);
	float dist = length(CAMERA_POSITION_WORLD - vec3(origin.x, ground, origin.z));
	// INSTANCE_CUSTOM.a > 0.5 means the full small town mesh is currently standing in the scene.
	bool hidden = (INSTANCE_CUSTOM.a > 0.5 && dist < seen_to) || dist > far_to || fade <= 0.001;
	if (hidden) {
		VERTEX = vec3(origin.x, ground - 20.0, origin.z);
	} else {
		VERTEX.y = ground + (VERTEX.y - origin.y) * fade;
	}
	// COLOR.a == 1.0 marks roofs (terracotta); COLOR.a == 0.0 marks walls/towers tinted by regional stone/brick (INSTANCE_CUSTOM.rgb).
	tint = mix(COLOR.rgb * INSTANCE_CUSTOM.rgb * 1.4, COLOR.rgb, COLOR.a);
	world_normal = normalize(NORMAL);
}

void fragment() {
	vec3 sun = normalize(vec3(-0.55, 0.68, -0.48));
	float light = 0.52 + 0.56 * max(dot(world_normal, sun), 0.0);
	ALBEDO = tint * light;
}
