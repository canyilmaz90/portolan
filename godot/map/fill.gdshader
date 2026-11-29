// The flat maps' land (political and resources modes): each county's shape filled flat, from the same shapes as the
// borders (world_map.gd), so colors and borders meet exactly at every zoom. CUSTOM0.x is the county's number.
// - political: its holder's color washed over the portolan chart's vellum (the map's own color, which unheld land
//   keeps), a subject paler; what's picked washed stronger (map.gdshaderinc's county_color);
// - resources: the color of its chief resource, or a pale ground where it has none.
// Occupied land is striped in its occupier's color, and land the selected army can't march to is dimmed.
// The land rises from the sea: its edge shaded as a slope to the sun or away (the sea takes its shadow, sea.gdshader),
// with a light earthy rim the sea goes on with under the water; closer in, a soft relief from the terrain's heights
// and a paper's grain, as on a printed atlas. From afar the map stays flat.
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled, depth_test_disabled, blend_mix;
stencil_mode read, compare_not_equal, 2;

#include "res://map/map.gdshaderinc"
#include "res://map/coast.gdshaderinc"

// Resource n's color at (n, 0).
uniform sampler2D resource_colors : source_color, filter_nearest;
// The stripes' spacing on occupied land, in map pixels (set as the camera moves).
uniform float stripe_period = 4.0;
// The terrain's heights (metres) and its tiling noise (NOISE_PX map pixels across).
uniform sampler2D height_map : filter_linear_mipmap, repeat_enable;
// Map pixels a cell of height_map.
uniform float height_cell = 1.0;
uniform sampler2D noise_map : filter_linear_mipmap, repeat_enable;
uniform vec2 map_size = vec2(8192.0, 4096.0);
// The shore's earth, and how strongly it tints the land's rim.
uniform vec3 shore_earth : source_color = vec3(0.74, 0.62, 0.44);
uniform float shore_tint = 0.45;
// How strongly the coast's slope is lit and shaded.
uniform float shore_relief = 0.3;
// The relief's strength up close (0 for none), and how much its heights are exaggerated.
uniform float relief = 0.9;
uniform float relief_scale = 0.006;

// The political map's paper, uneven, and how strongly a holder's or resource's pigment is washed over it.
uniform vec3 vellum : source_color = vec3(0.92, 0.86, 0.72);
uniform vec3 aged : source_color = vec3(0.84, 0.74, 0.56);
uniform float wash = 0.6;
uniform float resource_wash = 0.62;

const vec3 SUN = vec3(-0.55, 0.68, -0.48);
const float NOISE_PX = 48.0;

varying flat int county;
varying vec2 map_xz;

void vertex() {
	county = int(CUSTOM0.x + 0.5);
	map_xz = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xz;
}

vec2 map_uv(vec2 xz) {
	return vec2(xz.x / map_size.x, clamp(xz.y / map_size.y, 0.0, 1.0));
}

float metres(vec2 xz, float lod) {
	return max(textureLod(height_map, map_uv(xz), lod).r, 0.0);
}

float shore_at(vec2 xz, float footprint) {
	return coast_dist(xz, map_size, footprint);
}

void fragment() {
	bool political = map_mode != MODE_RESOURCES;
	// The paper: broad patches darker and browner, in two scales so their tiling doesn't show.
	float tone = texture(noise_map, map_xz * 0.11 / NOISE_PX).b * 0.6 + texture(noise_map, map_xz * 0.37 / NOISE_PX + 0.3).a * 0.4;
	vec3 paper = mix(vellum, aged, smoothstep(0.3, 0.8, tone) * 0.5);
	float footprint = length(fwidth(map_xz));
	// Hand-laid watercolor wash variation, visible at closer zooms without mottling continents.
	float mid_wash = texture(noise_map, map_xz * 1.4 / NOISE_PX + 0.17).g;
	float near = 1.0 - smoothstep(0.5, 2.5, footprint);
	float uneven = mix(1.0, 0.95 + 0.10 * mid_wash, 1.0 - smoothstep(0.4, 2.0, footprint));
	vec3 color;
	if (political) {
		color = county_color(county, paper, wash);
	} else {
		int chief = chief_resource_of(county);
		if (chief == 0) {
			color = paper;
		} else {
			vec3 pigment = texelFetch(resource_colors, ivec2(chief, 0), 0).rgb;
			color = mix(paper, pigment, resource_wash);
		}
		color *= picked_light(county);
	}
	color *= uneven;
	int occupier = occupier_of(county);
	if (occupier != 0) {
		vec3 theirs = political ? mix(paper, color_of(occupier), wash + 0.15) : color_of(occupier);
		float band = abs(fract((map_xz.x + map_xz.y) / stripe_period) - 0.5);
		float aa = clamp(footprint / stripe_period, 0.01, 0.5);
		float stripe = mix(1.0 - smoothstep(0.22 - aa, 0.22 + aa, band), 0.44, smoothstep(0.15, 0.4, aa));
		color = mix(color, theirs, stripe * 0.85);
	}
	if (reach_of(county) >= 2) {
		float grey = dot(color, vec3(0.3, 0.59, 0.11));
		color = mix(color, vec3(grey) * 0.5, 0.65);
	}
	if (near > 0.0) {
		// Relief: hill shading from the heights, flat ground unchanged, slopes to the sun lighter and away darker.
		// From the heights a mip level coarser, two pixels apart: an atlas's soft shading, without the creases the
		// bilinear heights' facets would draw.
		float e = 2.0 * max(1.0, footprint);
		float lod = log2(e / height_cell);
		float hx = metres(map_xz + vec2(e, 0.0), lod) - metres(map_xz - vec2(e, 0.0), lod);
		float hz = metres(map_xz + vec2(0.0, e), lod) - metres(map_xz - vec2(0.0, e), lod);
		vec3 n = normalize(vec3(-hx * relief_scale, 2.0 * e, -hz * relief_scale));
		vec3 sun = normalize(SUN);
		float shade = dot(n, sun) - sun.y;
		color *= 1.0 + relief * near * clamp(shade, -0.6, 0.4);
		// The paper's fibre grain up close.
		vec4 grain = texture(noise_map, map_xz * 30.0 / NOISE_PX);
		vec4 fibre = texture(noise_map, map_xz * 95.0 / NOISE_PX + 0.23);
		color *= 1.0 + 0.065 * near * ((grain.r + grain.g - 1.0) * 0.65 + (fibre.b + fibre.a - 1.0) * 0.35);
	}
	// The rim and coastal slope: only near shores where they are visible, skipping inland pixels in one fetch.
	float far_fade = 1.0 - smoothstep(2.0, 4.0, footprint);
	if (far_fade > 0.0) {
		float max_reach = max(0.45, 4.0 * footprint) * 3.5 + 0.5;
		if (coast_linear(map_xz, map_size) < max_reach) {
			float shore = shore_at(map_xz, footprint);
			float rim = exp(-2.5 * max(shore, 0.0) / max(0.3, 3.0 * footprint));
			vec2 uv = map_uv(map_xz);
			rim *= 1.0 - 0.6 * smoothstep(1.0, 4.0, coast_wide(uv, map_size));
			color = mix(color, shore_earth, shore_tint * rim * far_fade);
			float s = max(0.2, 2.0 * footprint);
			vec2 inland = vec2(coast_linear(map_xz + vec2(s, 0.0), map_size) - coast_linear(map_xz - vec2(s, 0.0), map_size),
				coast_linear(map_xz + vec2(0.0, s), map_size) - coast_linear(map_xz - vec2(0.0, s), map_size));
			float facing = dot(-inland / max(length(inland), 1e-4), normalize(SUN.xz));
			float slope = exp(-2.0 * max(shore, 0.0) / max(0.45, 4.0 * footprint));
			color *= 1.0 + shore_relief * slope * facing * far_fade;
		}
	}
	ALBEDO = color;
}
