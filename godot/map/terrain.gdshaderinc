// The terrain's heights, shared by every shader that draws on the ground (the terrain, borders, names), so they all
// stand on the same surface. The ground is raised by the relief (relief_map: the heights smoothed until their slopes
// are gentle, and level along every shore, in metres on a grid of relief_cell map pixels), so what is drawn on it
// keeps its shape; the heights themselves (height_map: metres on the map's pixel grid) only shade it. x is east, z
// south; x wraps; the ground never dips below the sea. height_scale is world units a metre: 0 on the flat maps.

#include "res://map/map_mode.gdshaderinc"

uniform sampler2D height_map : filter_linear_mipmap, repeat_enable;
uniform sampler2D relief_map : filter_linear_mipmap, repeat_enable;
uniform float relief_cell = 2.0;
// Map pixels a cell of height_map: its finest detail, which shading reads down to.
uniform float height_cell = 1.0;
uniform float height_scale = 0.0;
uniform vec2 map_size = vec2(8192.0, 4096.0);

vec2 map_uv(vec2 xz) {
	return vec2(xz.x / map_size.x, clamp(xz.y / map_size.y, 0.0, 1.0));
}

// The ground's height in metres at a point of the map, from mip level `lod`.
float ground_metres(vec2 xz, float lod) {
	return max(textureLod(height_map, map_uv(xz), lod).r, 0.0);
}

// The towns' level ground (settlements.gd, crates/mapmesh's flats): over town_flats_rect (x, z, width, depth in map pixels),
// each texel the level in metres the ground under a town is brought to (r) and how far (g).
global uniform sampler2D town_flats;
global uniform vec4 town_flats_rect;
// Seconds for the water's waves: the game's clock, but fixed at 0 when the tools shoot views (main.gd).
global uniform float clock;

// The ground's height in world units, from the mip level that suits `lod` on the map's pixel grid: the relief, level
// under the towns (up close: far off, where the mesh is coarse, a town's flat is finer than it).
float ground_height(vec2 xz, float lod) {
	float metres = max(textureLod(relief_map, map_uv(xz), max(lod - log2(relief_cell), 0.0)).r, 0.0);
	vec2 f = (xz - town_flats_rect.xy) / town_flats_rect.zw;
	if (lod < 2.0 && f.x > 0.0 && f.y > 0.0 && f.x < 1.0 && f.y < 1.0) {
		vec2 level = textureLod(town_flats, f, 0.0).rg;
		metres = mix(metres, level.r, level.g * (1.0 - smoothstep(1.0, 2.0, lod)));
	}
	return metres * height_scale;
}
