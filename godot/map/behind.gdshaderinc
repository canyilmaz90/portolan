// What is drawn over the ground (lines, rivers, names, a town's ground and shadows) after it, without the depth test:
// hidden where the ground in front of it stands up between it and the camera (a ridge over a valley: the relief is
// steeper than the camera looks down at its view's top), as read from the scene's depth (the terrain and what stands).
// Draped things lie a little above or below the drawn ground where its mesh is coarser than their own points, so
// they hide only behind ground some way in front of them.
uniform sampler2D scene_depth : hint_depth_texture, repeat_disable, filter_nearest;

// Whether the scene at `screen_uv` stands in front of `vertex` (in the view's space) by more than that slack.
bool behind_ground(vec2 screen_uv, vec3 vertex, mat4 inv_projection) {
	float depth = textureLod(scene_depth, screen_uv, 0.0).r;
	vec4 at = inv_projection * vec4(screen_uv * 2.0 - 1.0, depth, 1.0);
	float scene = -at.z / at.w;
	return scene < -vertex.z * 0.96 - 0.03;
}
