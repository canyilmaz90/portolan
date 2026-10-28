// The ground up close: heights from the height map, painted from Natural Earth II's land colors, land cover (trees as
// many small dots, fields as patches) and snow above a snowline that falls with latitude, lit from the north-west;
// water colored by depth, with the shore where the coast field crosses 0. Patterns finer than a few screen pixels
// fade into their average. Each instance is one square chunk of a unit grid mesh (terrain.gd); its skirt vertices
// (y = -1) hang below the edge to hide cracks between chunks of different detail.
shader_type spatial;
render_mode unshaded, world_vertex_coords, cull_disabled;

#include "res://map/terrain.gdshaderinc"

uniform sampler2D ground : source_color, filter_linear_mipmap, repeat_enable;
// Red: share of trees; green: crops; blue: conifers among the trees.
uniform sampler2D cover : filter_linear_mipmap, repeat_enable;
// 255 x sqrt(metres / 6000).
uniform sampler2D depth_map : filter_linear_mipmap, repeat_enable;
// 128 + 8 x the signed distance to the shore in map pixels, positive on land.
uniform sampler2D coast_map : filter_linear_mipmap, repeat_enable;
// Height exaggeration for shading only, so relief shows before the ground rises.
uniform float shade_relief = 0.0042;
uniform float lat_top = 84.0;
uniform vec3 shallow_water : source_color = vec3(0.23, 0.47, 0.52);
uniform vec3 deep_water : source_color = vec3(0.06, 0.15, 0.27);
uniform vec3 forest : source_color = vec3(0.16, 0.25, 0.11);
uniform vec3 conifer : source_color = vec3(0.09, 0.18, 0.13);
uniform vec3 snow : source_color = vec3(0.93, 0.94, 0.96);
uniform vec3 rock : source_color = vec3(0.45, 0.41, 0.36);

varying vec2 map_xz;

const vec3 SUN = vec3(-0.55, 0.68, -0.48);

void vertex() {
	// A chunk's grid spacing in map pixels picks the heights' mip level, so far chunks don't alias.
	float spacing = length(MODEL_MATRIX[0].xyz) / 32.0;
	float lod = max(0.0, log2(spacing));
	bool skirt = VERTEX.y < -0.5;
	VERTEX.y = ground_height(VERTEX.xz, lod) - (skirt ? spacing * 2.0 : 0.0);
	map_xz = VERTEX.xz;
}

// 0 to 1 for a cell of a grid (integer coordinates, any size: an integer hash keeps far cells as random as near ones).
float hash(vec2 cell) {
	uvec2 q = uvec2(ivec2(floor(cell))) * uvec2(1597334673u, 3812015801u);
	uint n = (q.x ^ q.y) * 1597334673u;
	return float(n >> 8u) / 16777216.0;
}

vec2 hash2(vec2 cell) {
	return vec2(hash(cell), hash(cell + vec2(1031.0, 2617.0)));
}

// Gradient noise, 0 to 1.
float noise(vec2 p) {
	vec2 i = floor(p);
	vec2 f = fract(p);
	vec2 u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
	float a = hash(i) * TAU;
	float b = hash(i + vec2(1.0, 0.0)) * TAU;
	float c = hash(i + vec2(0.0, 1.0)) * TAU;
	float d = hash(i + vec2(1.0, 1.0)) * TAU;
	float v = mix(
		mix(dot(vec2(cos(a), sin(a)), f), dot(vec2(cos(b), sin(b)), f - vec2(1.0, 0.0)), u.x),
		mix(dot(vec2(cos(c), sin(c)), f - vec2(0.0, 1.0)), dot(vec2(cos(d), sin(d)), f - vec2(1.0, 1.0)), u.x),
		u.y);
	return clamp(0.5 + 0.75 * v, 0.0, 1.0);
}

float coast_distance(vec2 uv) {
	return (texture(coast_map, uv).r * 255.0 - 128.0) / 8.0;
}

float latitude(float z) {
	float y_top = 1.25 * log(tan(PI / 4.0 + 0.4 * radians(lat_top)));
	float y = y_top - z / (map_size.x / TAU);
	return degrees(2.5 * atan(exp(0.8 * y)) - 0.625 * PI);
}

// Each octave turned and shifted, so their grids never line up.
const mat2 OCTAVE[3] = mat2[](mat2(vec2(1.0, 0.0), vec2(0.0, 1.0)), mat2(vec2(0.8, 0.6), vec2(-0.6, 0.8)), mat2(vec2(0.28, -0.96), vec2(0.96, 0.28)));

// Ridges: 1 at a ridge line, falling away on either side.
float ridged(vec2 p) {
	return 1.0 - abs(2.0 * noise(p) - 1.0);
}

// Relief finer than the heights' pixel, in metres, for shading: ridged noise in three octaves, each fading out once
// it's finer than a couple of screen pixels (footprint: map pixels a screen pixel).
float fine_relief(vec2 xz, float footprint) {
	float total = 0.0;
	float amplitude = 1.0;
	float frequency = 1.3;
	for (int i = 0; i < 3; i++) {
		float shown = 1.0 - smoothstep(0.25, 0.6, frequency * footprint);
		total += amplitude * ridged(OCTAVE[i] * xz * frequency) * shown;
		amplitude *= 0.45;
		frequency *= 2.7;
	}
	return total;
}

// Trees on a jittered grid `per_px` cells a map pixel, where `density` asks for them, looked for in the four cells
// nearest the point so they can overlap: (canopy cover, shadow cover, how lit the canopy is).
vec3 trees(vec2 xz, float per_px, float density) {
	vec2 p = xz * per_px;
	vec2 base = floor(p - 0.5);
	vec3 found = vec3(0.0, 0.0, 0.5);
	for (int j = 0; j < 2; j++) {
		for (int i = 0; i < 2; i++) {
			vec2 cell = base + vec2(float(i), float(j));
			if (hash(cell + vec2(91.0, 7.0)) >= density) {
				continue;
			}
			float r = 0.32 + 0.16 * hash(cell + vec2(37.0, 3.0));
			vec2 d = (p - cell - hash2(cell)) / r;
			float canopy = 1.0 - smoothstep(0.7, 1.0, length(d));
			// Shadows fall away from the sun, to the south-east.
			found.y = max(found.y, 1.0 - smoothstep(0.5, 1.0, length(d - vec2(0.5, 0.45))));
			if (canopy > found.x) {
				found.x = canopy;
				found.z = clamp(0.8 - 0.6 * dot(d, normalize(SUN.xz)), 0.0, 1.0);
			}
		}
	}
	return found;
}

void fragment() {
	vec2 uv = map_uv(map_xz);
	// Map pixels per screen pixel here, to fade patterns too fine to see.
	float footprint = length(fwidth(map_xz));
	float d = coast_distance(uv);
	float edge = max(fwidth(d), 1e-4);
	float land = smoothstep(-edge, edge, d);

	// Light: a normal from the heights, exaggerated for shading, with finer relief where the land is rough.
	float e = max(1.0, footprint);
	float lod = log2(e);
	float hx = ground_metres(map_xz + vec2(e, 0.0), lod) - ground_metres(map_xz - vec2(e, 0.0), lod);
	float hz = ground_metres(map_xz + vec2(0.0, e), lod) - ground_metres(map_xz - vec2(0.0, e), lod);
	float metres = ground_metres(map_xz, lod);
	float rough = clamp(length(vec2(hx, hz)) / (2.0 * e) / 300.0, 0.0, 1.0) + 0.5 * smoothstep(1000.0, 2800.0, metres);
	float fine = 150.0 * rough * rough;
	float k = 0.03;
	float f0 = fine_relief(map_xz, footprint);
	hx += fine * (fine_relief(map_xz + vec2(k, 0.0), footprint) - f0) * (2.0 * e / k);
	hz += fine * (fine_relief(map_xz + vec2(0.0, k), footprint) - f0) * (2.0 * e / k);
	vec3 n = normalize(vec3(-hx * shade_relief, 2.0 * e, -hz * shade_relief));
	float sun = max(dot(n, normalize(SUN)), 0.0);

	// Land: the source's colors, richer than its pastel, varied a little.
	vec3 base = texture(ground, uv).rgb;
	float grey = dot(base, vec3(0.299, 0.587, 0.114));
	base = mix(vec3(grey), base, 1.45) * (0.86 + 0.14 * noise(map_xz * 0.35));
	vec4 c = texture(cover, uv);
	float detail = 1.0 - smoothstep(0.05, 0.15, footprint);
	// Fields: patches of slightly different tones where crops grow.
	vec2 field = floor(map_xz * 2.5 + 0.35 * vec2(noise(map_xz * 0.7), noise(map_xz * 0.7 + 5.3)));
	vec3 crop = mix(vec3(0.62, 0.56, 0.30), vec3(0.40, 0.50, 0.22), hash(field));
	base = mix(base, mix(base, crop, 0.5), c.g * step(hash(field + 2.0), c.g + 0.15) * detail);
	// Forests in clumps: their average color far out, trees with shadows up close.
	vec3 tree_color = mix(forest, conifer, c.b);
	float woods = smoothstep(0.3, 0.7, c.r + 0.7 * (noise(map_xz * 0.9) - 0.5));
	vec3 even = mix(base, tree_color, woods * 0.75);
	vec3 t = trees(map_xz, 3.5, woods);
	vec3 dotted = base * (1.0 - 0.35 * t.y);
	dotted = mix(dotted, tree_color * (0.7 + 0.75 * t.z), t.x);
	base = mix(even, dotted, 1.0 - smoothstep(0.04, 0.1, footprint));
	// Rock on steep slopes, snow above the snowline (about 4,800 m at the equator, sea level at 70°).
	float slope = 1.0 - n.y;
	base = mix(base, rock, smoothstep(0.3, 0.6, slope) * 0.6);
	float lat = abs(latitude(map_xz.y));
	float snowline = 4800.0 * (1.0 - smoothstep(25.0, 72.0, lat)) + 300.0 * step(lat, 25.0);
	float snowy = smoothstep(snowline - 300.0, snowline + 300.0, metres + 400.0 * (noise(map_xz * 3.0) - 0.5));
	base = mix(base, snow, snowy * (1.0 - smoothstep(0.5, 0.75, slope)));
	vec3 land_color = base * (0.45 + 0.8 * sun);

	// Water: lighter in the shallows, foam along the shore.
	float depth = max(pow(texture(depth_map, uv).r, 2.0) * 6000.0, -d * 25.0);
	vec3 water = mix(shallow_water, deep_water, sqrt(smoothstep(0.0, 3000.0, depth)));
	float ripple = noise(map_xz * 9.0 + TIME * vec2(0.3, 0.2)) * (1.0 - smoothstep(0.02, 0.08, footprint));
	water *= 0.94 + 0.12 * ripple;
	float foam = (1.0 - smoothstep(0.0, 0.25 + footprint, -d)) * (1.0 - smoothstep(0.1, 0.4, footprint));
	water = mix(water, vec3(0.85, 0.9, 0.88), foam * 0.35);

	ALBEDO = mix(water, land_color, land);
}
