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

// The ground's height in world units, from the mip level that suits `lod` on the map's pixel grid.
float ground_height(vec2 xz, float lod) {
	return max(textureLod(relief_map, map_uv(xz), max(lod - log2(relief_cell), 0.0)).r, 0.0) * height_scale;
}
