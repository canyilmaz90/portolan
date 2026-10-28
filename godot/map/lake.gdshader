// Lakes, drawn over the county fills (lakes aren't cut out of counties).
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled, depth_test_disabled, blend_mix;

uniform vec3 water_color : source_color = vec3(0.78, 0.76, 0.67);
// As the fills' (fill.gdshader).
uniform float opacity = 1.0;

void fragment() {
	ALBEDO = water_color;
	ALPHA = opacity;
}
