// What stands in a port city (settlements.gd, from crates/mapmesh's city): its houses, churches, walls, quays, ships
// and trees, one mesh. Each vertex carries its height above the ground its piece stands on (VERTEX.y), where that
// piece stands (CUSTOM0.xy, so a house stands level on a slope), its color, and in the color's alpha what its face
// is made of; UV is the face's place in that material's pattern, drawn here: windows by bay and storey on plaster,
// courses on stone, rows of tiles on a roof, merlons cut from a battlement's top, bands on striped marble. Lit as the
// terrain is. Marked in the stencil, so that what is laid on the ground (bands, shadows, the city's own ground) keeps
// off it.
shader_type spatial;
render_mode unshaded, cull_disabled;
stencil_mode write, compare_always, 2;

#include "res://map/terrain.gdshaderinc"

uniform sampler2D noise_map : filter_linear_mipmap, repeat_enable;
// 1 up close, 0 where the settlements have faded out: the city rises from the ground as the camera comes down.
uniform float fade = 1.0;

varying vec3 normal_w;
varying vec3 base;
varying float made_of;
varying vec2 map_xz;

const vec3 SUN = vec3(-0.55, 0.68, -0.48);

float hash(vec2 cell) {
	uvec2 q = uvec2(ivec2(floor(cell))) * uvec2(1597334673u, 3812015801u);
	uint n = (q.x ^ q.y) * 1597334673u;
	return float(n >> 8u) / 16777216.0;
}

// 1 inside low..high, soft over `soft` at each end.
float within(float x, float low, float high, float soft) {
	return smoothstep(low - soft, low + soft, x) * (1.0 - smoothstep(high - soft, high + soft, x));
}

void vertex() {
	map_xz = VERTEX.xz;
	VERTEX.y = ground_height(CUSTOM0.xy, 0.0) + VERTEX.y * fade;
	normal_w = NORMAL;
	base = COLOR.rgb;
	made_of = COLOR.a;
}

void fragment() {
	int material = int(made_of * 5.0 + 0.5);
	vec2 uv = UV;
	vec2 span = fwidth(uv);
	// The patterns go as they shrink under a pixel.
	float shown = 1.0 - smoothstep(0.3, 0.8, max(span.x, span.y));
	vec3 color = base;
	if (material == 0) {
		// Plaster: a window in each bay of each storey, a door or an arch at the street, a line under each floor.
		vec2 f = fract(uv);
		float street = 1.0 - step(1.0, uv.y);
		float window = within(f.x, 0.3, 0.7, span.x) * within(f.y, mix(0.32, 0.0, street), mix(0.78, 0.66, street), span.y);
		color = mix(color, color * vec3(0.16, 0.15, 0.17), window * shown * 0.9);
		color *= 1.0 - 0.14 * shown * smoothstep(0.9, 0.97, f.y);
		color *= 0.94 + 0.12 * texture(noise_map, uv * 0.11).r;
	} else if (material == 1) {
		// Stone: courses.
		color *= 1.0 - 0.1 * shown * smoothstep(0.82, 0.95, fract(uv.y * 3.0));
		color *= 0.9 + 0.2 * texture(noise_map, uv * 0.13).g;
	} else if (material == 2) {
		// Tiles: rows up the slope, each row's tiles a little apart in tone.
		vec2 tile = vec2(uv.x * 4.0, uv.y * 3.0);
		float row = fract(tile.y);
		color *= mix(1.0, 0.8 + 0.3 * row, shown);
		color *= 1.0 + shown * 0.16 * (hash(floor(tile)) - 0.5);
		color *= 0.94 + 0.12 * texture(noise_map, uv * 0.07).b;
	} else if (material == 3) {
		// A battlement: the gaps between its merlons cut away above the walk.
		if (uv.y > 1.0 && fract(uv.x) < 0.5) {
			discard;
		}
		color *= 1.0 - 0.1 * shown * smoothstep(0.8, 0.95, fract(uv.y * 5.0));
		color *= 0.9 + 0.2 * texture(noise_map, uv * vec2(0.05, 0.6)).g;
	} else if (material == 5) {
		// Marble in dark and light bands, with tall windows.
		color = mix(color, color * 0.3, step(0.5, fract(uv.y * 2.0)) * mix(0.5, 1.0, shown));
		vec2 f = fract(uv * vec2(0.5, 0.4));
		color = mix(color, vec3(0.03, 0.03, 0.04), within(f.x, 0.4, 0.6, span.x) * within(f.y, 0.3, 0.8, span.y) * shown * step(0.6, uv.y));
	}
	vec3 n = normalize(normal_w);
	float sun = max(dot(n, normalize(SUN)), 0.0);
	float light = 0.42 + 0.72 * sun + 0.1 * n.y;
	ALBEDO = color * light;
}
