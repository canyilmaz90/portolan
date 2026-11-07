// The flat maps' water (political and resources modes): one quad spanning the map three times over for the wrap,
// under the counties' fills (fill.gdshader), which cover the land. Flat colors by depth: lighter over the shelf and
// along the coast, darker in the deep. Lakes, holes in the fills, take the shallow color.
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled, depth_test_disabled, blend_mix;

// 255 x sqrt(metres / 6000).
uniform sampler2D depth_map : filter_linear_mipmap, repeat_enable;
// 128 + 8 x the signed distance to the shore in map pixels, positive on land.
uniform sampler2D coast_map : filter_linear_mipmap, repeat_enable;
uniform vec2 map_size = vec2(8192.0, 4096.0);
uniform vec3 coastal : source_color = vec3(0.56, 0.7, 0.72);
uniform vec3 shelf : source_color = vec3(0.43, 0.6, 0.66);
uniform vec3 deep : source_color = vec3(0.27, 0.42, 0.53);

varying vec2 map_xz;

void vertex() {
	map_xz = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xz;
}

void fragment() {
	vec2 uv = vec2(map_xz.x / map_size.x, clamp(map_xz.y / map_size.y, 0.0, 1.0));
	float depth = pow(texture(depth_map, uv).r, 2.0) * 6000.0;
	float shore = -(texture(coast_map, uv).r * 255.0 - 128.0) / 8.0;
	vec3 color = mix(shelf, deep, smoothstep(150.0, 2500.0, depth));
	color = mix(coastal, color, smoothstep(0.0, 1.5, shore));
	ALBEDO = color;
}
