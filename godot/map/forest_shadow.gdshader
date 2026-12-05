// The trees' shadows on the ground (P-18): each tree's silhouette as the sun sees it (the atlas's view nearest the
// sun's direction, as the tree stands turned), laid on the ground away from the sun as a shadow falls: across as it
// is, along stretched by the sun's height (some 43 degrees). On the fields and the roads as on the land, never over a
// tree (the stencil). Placed as the trees are (forest_place.gdshaderinc); a tree deep in a closed wood casts none
// that would show.
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled, depth_test_disabled, blend_mix;
stencil_mode read, compare_greater, 2;

#include "res://map/forest_place.gdshaderinc"
#include "res://map/behind.gdshaderinc"

// The lattice's block: its first cell (forest.gd).
instance uniform vec2 block_cell;

uniform sampler2D trees_albedo : source_color, filter_linear_mipmap, repeat_disable;
uniform sampler2D trees_winter : source_color, filter_linear_mipmap, repeat_disable;
uniform vec3 dark : source_color = vec3(0.05, 0.06, 0.09);
uniform float strength = 0.44;

varying vec2 v_uv;
varying vec2 v_sp_origin;
varying float v_species;
varying vec2 v_map_xz;
// How much leaf the tree has today (1 for an evergreen).
varying float v_leaf;

const vec3 SUN = vec3(-0.55, 0.68, -0.48);
const vec2 SPECIES_SIZE = vec2(0.25, 0.2);

void vertex() {
	Tree t;
	if (placed) {
		t = placed_tree(MODEL_MATRIX[3].xz, INSTANCE_CUSTOM, INV_VIEW_MATRIX[3].xyz, abs(PROJECTION_MATRIX[1][1]) * VIEWPORT_SIZE.y * 0.5, 12.0);
	} else {
		float pixels = abs(PROJECTION_MATRIX[1][1]) * VIEWPORT_SIZE.y * 0.5;
		t = lattice_tree(INSTANCE_ID, block_cell, INV_VIEW_MATRIX[3].xyz, pixels, 6.0);
	}
	v_species = t.species;
	v_leaf = (t.size >= 0.004 && deciduous(floor(t.species + 0.5))) ? foliage_at(place_latitude(t.xz.y)) : 1.0;
	v_uv = VERTEX.xz + 0.5;
	v_map_xz = t.xz;
	if (t.size < 0.004 || t.interior > 0.5 || map_mode != MODE_TERRAIN) {
		VERTEX = vec3(0.0);
		v_sp_origin = vec2(0.0);
	} else {
		vec3 sun = normalize(SUN);
		float c = cos(t.yaw);
		float s = sin(t.yaw);
		// The sun as the tree, turned by its yaw, sees it; the view of the atlas nearest it.
		vec3 sun_l = vec3(sun.x * c + sun.z * s, sun.y, -sun.x * s + sun.z * c);
		vec3 d = sun_l;
		d.y = max(d.y, 0.08);
		d /= abs(d.x) + abs(d.y) + abs(d.z);
		vec2 oct = vec2(d.x + d.z, d.x - d.z) * 0.5 + 0.5;
		vec2 view = clamp(floor(oct * 3.0 + 0.5), vec2(0.0), vec2(3.0));
		int sp = int(t.species + 0.5);
		v_sp_origin = vec2(float(sp % 4), float(sp / 4)) * SPECIES_SIZE + view * SPECIES_SIZE / 4.0;
		// Its picture's right on the ground, and the way the shadow falls (the picture's up).
		vec3 right_l = normalize(cross(vec3(0.0, 1.0, 0.0), sun_l));
		vec2 across = vec2(right_l.x * c - right_l.z * s, right_l.x * s + right_l.z * c);
		vec2 away = -normalize(sun.xz);
		float sin_e = sun.y;
		float cot_e = sqrt(1.0 - sin_e * sin_e) / sin_e;
		float size = t.size;
		vec2 middle = t.xz + away * (0.45 * size * cot_e);
		vec2 xz = middle + across * (VERTEX.x * size) + away * (-VERTEX.z * size / sin_e);
		v_map_xz = xz;
		float gy = terrain_mesh_height(xz);
		VERTEX = vec3(xz.x, gy, xz.y) - MODEL_MATRIX[3].xyz;
	}
}

void fragment() {
	if (map_mode != MODE_TERRAIN || behind_ground(SCREEN_UV, VERTEX, INV_PROJECTION_MATRIX)) {
		discard;
	}
	vec2 pad_uv = mix(vec2(0.015), vec2(0.985), v_uv);
	vec2 uv_top = v_sp_origin + pad_uv * SPECIES_SIZE / 4.0;
	float a = texture(trees_albedo, uv_top).a;
	{
		float foliage = v_leaf;
		if (foliage < 0.85) {
			float aw = texture(trees_winter, uv_top).a;
			float bare_t = 1.0 - smoothstep(0.08, 0.72, foliage);
			a = mix(a, aw * 0.65, bare_t);
		}
	}
	if (a < 0.08) {
		discard;
	}
	float shore = coast_dist(v_map_xz, map_size, length(fwidth(v_map_xz)));
	ALBEDO = dark;
	// Only nearer the camera's focus than most of the trees: further off a tree's shadow is a speck among the canopy's
	// own shade, and costs as much as a near one.
	vec4 lat_near = lattice_near();
	float near = 1.0 - smoothstep(0.42 * lat_near.w, 0.55 * lat_near.w, length(v_map_xz - lat_near.xy));
	ALPHA = strength * smoothstep(0.08, 0.65, a) * smoothstep(0.1, 0.9, shore) * near;
}
