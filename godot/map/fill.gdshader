// County fills in their holder's color: a subject paler (its overlord's color bands its border, line.gdshader), the
// selected nation and its subjects lit, the province under the pointer and the selected one lit a little; washed onto
// the chart's parchment. Each vertex carries its county (CUSTOM0.r). They lie over the terrain and fade out as it
// comes in (opacity).
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled, depth_test_disabled, blend_mix;

#include "res://map/map.gdshaderinc"
#include "res://map/paper.gdshaderinc"

uniform float opacity = 1.0;
uniform vec3 paper : source_color = vec3(0.9, 0.85, 0.73);
uniform vec3 pale : source_color = vec3(0.93, 0.91, 0.86);

varying flat vec3 color;
varying vec2 map_xz;

void vertex() {
	map_xz = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xz;
	int county = int(CUSTOM0.r + 0.5);
	int holder = holder_of(county);
	color = color_of(holder);
	if (overlord_of(holder) != 0) {
		color = mix(color, pale, 0.42);
	}
	if (selected_nation != 0 && under(holder, selected_nation)) {
		color = mix(color, vec3(1.0, 0.97, 0.89), 0.2);
	}
	int province = province_of(county);
	if (province == selected_province) {
		color = mix(color, vec3(1.0, 0.96, 0.85), 0.22);
	} else if (province == hovered_province) {
		color = mix(color, vec3(1.0, 0.96, 0.86), 0.1);
	}
}

void fragment() {
	float footprint = max(length(fwidth(map_xz)) * 0.7071, 1e-4);
	// Watercolor on parchment: a little of the paper through the wash, and its mottling.
	vec3 wash = mix(color, paper, 0.12) * (0.9 + 0.2 * parchment(map_xz, footprint));
	ALBEDO = wash;
	ALPHA = opacity;
}
