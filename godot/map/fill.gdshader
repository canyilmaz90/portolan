// County fills in their holder's color. Each vertex carries its county (CUSTOM0.r).
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled;

#include "res://map/map.gdshaderinc"

varying flat vec3 color;

void vertex() {
	color = color_of(holder_of(int(CUSTOM0.r + 0.5)));
}

void fragment() {
	ALBEDO = color;
}
