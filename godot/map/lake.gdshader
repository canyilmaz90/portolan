// Lakes, drawn over the county fills (lakes aren't cut out of counties).
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled, depth_test_disabled, blend_mix;

uniform vec3 water_color : source_color = vec3(0.17, 0.27, 0.38);

void fragment() {
	ALBEDO = water_color;
	ALPHA = 1.0;
}
