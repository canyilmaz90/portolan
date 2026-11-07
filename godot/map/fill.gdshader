// The flat maps' land (political and resources modes): each county's shape filled flat, from the same shapes as the
// borders (world_map.gd), so colors and borders meet exactly at every zoom. CUSTOM0.x is the county's number.
// - political: its holder's color, a subject paler, the selected nation, province and hovered province lit;
// - resources: the color of its chief resource, or a pale ground where it has none.
// Occupied land is striped in its occupier's color, and land the selected army can't march to is dimmed.
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled, depth_test_disabled, blend_mix;

#include "res://map/map.gdshaderinc"

// Resource n's color at (n, 0).
uniform sampler2D resource_colors : source_color, filter_nearest;
uniform vec3 no_resource : source_color = vec3(0.8, 0.77, 0.7);
// The stripes' spacing on occupied land, in map pixels (set as the camera moves).
uniform float stripe_period = 4.0;

varying flat int county;
varying vec2 map_xz;

void vertex() {
	county = int(CUSTOM0.x + 0.5);
	map_xz = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xz;
}

void fragment() {
	vec3 color;
	if (map_mode == MODE_RESOURCES) {
		int chief = chief_resource_of(county);
		color = chief == 0 ? no_resource : texelFetch(resource_colors, ivec2(chief, 0), 0).rgb;
	} else {
		color = county_color(county);
	}
	int occupier = occupier_of(county);
	if (occupier != 0) {
		float footprint = length(fwidth(map_xz));
		float band = abs(fract((map_xz.x + map_xz.y) / stripe_period) - 0.5);
		float aa = clamp(footprint / stripe_period, 0.01, 0.5);
		float stripe = mix(1.0 - smoothstep(0.22 - aa, 0.22 + aa, band), 0.44, smoothstep(0.15, 0.4, aa));
		color = mix(color, color_of(occupier), stripe * 0.85);
	}
	if (reach_of(county) >= 2) {
		float grey = dot(color, vec3(0.3, 0.59, 0.11));
		color = mix(color, vec3(grey) * 0.5, 0.65);
	}
	ALBEDO = color;
}
