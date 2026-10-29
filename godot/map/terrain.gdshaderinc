// The terrain's heights, shared by every shader that draws on the ground (the terrain, borders, names), so they all
// stand on the same surface. Heights are metres on the map's pixel grid (x east, z south; x wraps); the ground never
// dips below the sea. height_scale is world units a metre: 0 far out, where the map is flat.

#include "res://map/map_mode.gdshaderinc"

uniform sampler2D height_map : filter_linear_mipmap, repeat_enable;
uniform float height_scale = 0.0;
uniform vec2 map_size = vec2(8192.0, 4096.0);

vec2 map_uv(vec2 xz) {
	return vec2(xz.x / map_size.x, clamp(xz.y / map_size.y, 0.0, 1.0));
}

// The ground's height in metres at a point of the map, from mip level `lod`.
float ground_metres(vec2 xz, float lod) {
	return max(textureLod(height_map, map_uv(xz), lod).r, 0.0);
}

// The ground's height in world units.
float ground_height(vec2 xz, float lod) {
	return ground_metres(xz, lod) * height_scale;
}
