// The trees up close (P-18): each a picture of a real tree's crown and trunk turned to face the camera, chosen from
// its 4 x 4 views round the hemisphere (the atlas's: scripts/forest/build_impostors.mjs) as the camera looks at it,
// lit by the sun from the north-west and by the sky, the woods' palette going bare in winter but for the evergreens.
// Where each stands and what it is: forest_place.gdshaderinc (the lattice's woods and open land, or the towns'
// placed trees). A tree that isn't there, or is too far or the camera too high, is a quad of no area: it costs the
// fragments nothing. Deep in a closed wood a tree sits a little lower and its trunk is not drawn: its neighbours'
// crowns hide it, and between them the canopy's shade (terrain.gdshader) shows. They write the stencil (3: what
// stands writes 2), so the ground's later layers (the towns' ground, the rivers, the shadows: "compare_greater 2",
// only over 0 and 1) keep off them, while the realm's border bands (which keep off only 2) lie over them as over
// the ground.
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled;
stencil_mode write, compare_always, 3;

#include "res://map/forest_place.gdshaderinc"

// The lattice's block: its first cell (forest.gd).
instance uniform vec2 block_cell;

uniform sampler2D trees_albedo : source_color, filter_linear_mipmap, repeat_disable;
uniform sampler2D trees_normal : filter_linear_mipmap, repeat_disable;
uniform sampler2D trees_winter : source_color, filter_linear_mipmap, repeat_disable;
uniform vec3 snow_color : source_color = vec3(0.88, 0.9, 0.94);

varying vec2 v_cell_uv;
varying vec2 v_sp_origin;
varying vec2 v_cell_a;
varying vec2 v_cell_b;
varying float v_blend;
varying float v_cos_yaw;
varying float v_sin_yaw;
varying float v_species;
varying float v_tint;
varying float v_ground_light;
varying float v_snowy;
varying float v_interior;
// The season's, the same for every tree: worked out at the vertices, not at every pixel. How much leaf a deciduous
// tree has (x), how far its leaves have turned (yzw: season_leaf's shift); and whether this one is deciduous.
varying vec4 v_season;
varying float v_bare_kind;

const vec3 SUN = vec3(-0.55, 0.68, -0.48);
const vec3 SUNLIGHT = vec3(1.0, 0.92, 0.78);
const vec3 SKYLIGHT = vec3(0.42, 0.50, 0.64);
const vec3 BOUNCE = vec3(0.28, 0.25, 0.19);
// The atlas: 4 x 3 species, each 4 x 4 views.
const vec2 SPECIES_SIZE = vec2(0.25, 0.2);

vec2 dir_to_hemi_oct(vec3 d) {
	d.y = max(d.y, 0.08);
	d /= (abs(d.x) + abs(d.y) + abs(d.z));
	return vec2(d.x + d.z, d.x - d.z) * 0.5 + 0.5;
}

void vertex() {
	Tree t;
	if (placed) {
		t = placed_tree(MODEL_MATRIX[3].xz, INSTANCE_CUSTOM, INV_VIEW_MATRIX[3].xyz, abs(PROJECTION_MATRIX[1][1]) * VIEWPORT_SIZE.y * 0.5, 7.0);
	} else {
		float pixels = abs(PROJECTION_MATRIX[1][1]) * VIEWPORT_SIZE.y * 0.5;
		t = lattice_tree(INSTANCE_ID, block_cell, INV_VIEW_MATRIX[3].xyz, pixels, 6.0);
	}
	v_cell_uv = UV;
	v_species = t.species;
	v_bare_kind = 0.0;
	v_season = vec4(1.0);
	v_tint = t.tint;
	v_interior = t.interior;
	if (t.size < 0.004 || map_mode != MODE_TERRAIN) {
		VERTEX = vec3(0.0);
		v_sp_origin = vec2(0.0);
		v_cell_a = vec2(0.0);
		v_cell_b = vec2(0.0);
		v_blend = 0.0;
		v_cos_yaw = 1.0;
		v_sin_yaw = 0.0;
		v_ground_light = 1.0;
		v_snowy = 0.0;
	} else {
		v_bare_kind = deciduous(floor(t.species + 0.5)) ? 1.0 : 0.0;
		float tree_lat = place_latitude(t.xz.y);
		if (v_bare_kind > 0.5) {
			v_season = vec4(foliage_at(tree_lat), pow(clamp(leaf_at(tree_lat), vec3(0.45), vec3(1.65)), vec3(1.8)));
		}
		float size = t.size;
		float gy = terrain_mesh_height(t.xz);
		// Deep in the wood a tree stands a little lower, its bare trunk below its neighbours' crowns.
		vec3 pivot = vec3(t.xz.x, gy + size * (0.45 - 0.1 * t.interior), t.xz.y);

		vec3 cam_w = INV_VIEW_MATRIX[3].xyz;
		vec3 to_cam = normalize(cam_w - pivot);
		vec3 world_up = abs(to_cam.y) > 0.96 ? vec3(0.0, 0.0, -1.0) : vec3(0.0, 1.0, 0.0);
		vec3 cam_right = normalize(cross(world_up, to_cam));
		vec3 cam_up = normalize(cross(to_cam, cam_right));

		vec3 pos_w = pivot + (cam_right * VERTEX.x + cam_up * VERTEX.y) * size;
		// Toward the camera by half its size: a camera-facing card leans back, and on a hillside its crown would
		// cut into the slope behind it in a straight line.
		pos_w += to_cam * (size * 0.50);
		// The instance is a translation only (the lattice's at the origin; a placed tree's at its foot).
		VERTEX = pos_w - MODEL_MATRIX[3].xyz;

		v_cos_yaw = cos(t.yaw);
		v_sin_yaw = sin(t.yaw);
		vec3 local_view = vec3(
			to_cam.x * v_cos_yaw + to_cam.z * v_sin_yaw,
			to_cam.y,
			-to_cam.x * v_sin_yaw + to_cam.z * v_cos_yaw
		);
		vec2 oct = clamp(dir_to_hemi_oct(local_view), vec2(0.0), vec2(1.0));
		vec2 g = oct * 3.0;
		vec2 base_cell = floor(g);
		vec2 f = g - base_cell;
		v_cell_a = clamp(base_cell, vec2(0.0), vec2(3.0));
		if (f.x > f.y) {
			v_cell_b = clamp(base_cell + vec2(1.0, 0.0), vec2(0.0), vec2(3.0));
			v_blend = f.x;
		} else {
			v_cell_b = clamp(base_cell + vec2(0.0, 1.0), vec2(0.0), vec2(3.0));
			v_blend = f.y;
		}
		// A tree a few pixels across takes its nearest view alone (half the reads); a near one eases between two.
		float px = size * abs(PROJECTION_MATRIX[1][1]) * VIEWPORT_SIZE.y * 0.5 / max(length(cam_w - pivot), 0.01);
		if (px < 40.0) {
			v_cell_a = v_blend > 0.5 ? v_cell_b : v_cell_a;
			v_blend = 0.0;
		}

		int sp = int(t.species + 0.5);
		v_sp_origin = vec2(float(sp % 4), float(sp / 4)) * SPECIES_SIZE;

		// Lit as the ground under it is (the relief's slope, as forest_place.gdshaderinc's ground_sun has it).
		float metres = t.metres;
		v_ground_light = 0.52 + 0.52 * t.sun;

		float lat = abs(tree_lat);
		float snowline = 4800.0 * (1.0 - smoothstep(25.0, 72.0, lat)) + 300.0 * step(lat, 25.0) - season_snow_drop(lat);
		// Snow lies longer on faces away from the sun (level ground's sun is about 0.73).
		float shaded_face = 260.0 * clamp((0.733 - t.sun) * 8.0, -1.0, 1.0);
		v_snowy = smoothstep(snowline - 240.0, snowline + 240.0, metres + shaded_face);
	}
}

void fragment() {
	if (map_mode != MODE_TERRAIN) {
		discard;
	}
	vec2 cell = SPECIES_SIZE / 4.0;
	vec2 pad_uv = mix(vec2(0.015), vec2(0.985), v_cell_uv);
	vec2 uv_a = v_sp_origin + (v_cell_a + pad_uv) * cell;
	vec2 uv_b = v_sp_origin + (v_cell_b + pad_uv) * cell;

	float foliage = v_season.x;
	bool bare_kind = v_bare_kind > 0.5;

	bool two = v_blend > 0.001;
	vec4 col_s;
	float bare_t = 0.0;
	if (bare_kind && foliage <= 0.08) {
		// Full winter bare crown: skip trees_albedo entirely (saves a texture fetch on every winter broadleaf fragment).
		bare_t = 1.0;
		col_s = texture(trees_winter, uv_a);
		if (two) {
			col_s = mix(col_s, texture(trees_winter, uv_b), v_blend);
		}
		col_s.rgb *= vec3(0.84, 0.76, 0.66);
	} else {
		col_s = texture(trees_albedo, uv_a);
		if (two) {
			col_s = mix(col_s, texture(trees_albedo, uv_b), v_blend);
		}
		if (bare_kind && foliage < 0.85) {
			vec4 col_w = texture(trees_winter, uv_a);
			if (two) {
				col_w = mix(col_w, texture(trees_winter, uv_b), v_blend);
			}
			bare_t = 1.0 - smoothstep(0.08, 0.72, foliage);
			// Bare twigs seen from above are a warm brown-grey lace (beech's grey bark warmed by its buds and its last
			// leaves, oak's brown), darker than their drawing, and the floor shows through them.
			col_w.rgb *= vec3(0.84, 0.76, 0.66);
			col_s = mix(col_s, col_w, bare_t);
		}
	}

	float cutoff = mix(0.44, 0.36, bare_t);
	if (col_s.a < cutoff) {
		discard;
	}

	vec4 n_data = texture(trees_normal, uv_a);
	if (two) {
		n_data = mix(n_data, texture(trees_normal, uv_b), v_blend);
	}
	bool bark = n_data.a < 0.12;
	// Deep in a closed wood, no trunk below the crown: the crowns about it hide it.
	if (bark && v_interior > 0.5 && v_cell_uv.y > 0.5) {
		discard;
	}
	vec3 n_local = normalize(n_data.xyz * 2.0 - 1.0);
	vec3 n_world = normalize(vec3(
		n_local.x * v_cos_yaw - n_local.z * v_sin_yaw,
		n_local.y,
		n_local.x * v_sin_yaw + n_local.z * v_cos_yaw
	));
	float crown_ao = bark ? 0.42 : n_data.a;

	vec3 albedo = col_s.rgb;
	if (bare_kind) {
		float is_leaf = smoothstep(0.02, 0.08, albedo.g - albedo.r * 0.88);
		vec3 leaf_shift = v_season.yzw;
		albedo = mix(albedo, albedo * leaf_shift, is_leaf * smoothstep(0.05, 0.4, foliage));
	}
	albedo *= vec3(0.88 + 0.24 * v_tint, 0.90 + 0.20 * fract(v_tint * 3.71), 0.86 + 0.22 * fract(v_tint * 7.13));
	// The rainforest's crowns are deep, cool greens from above (aerial photographs of Sri Lanka's and the Amazon's
	// woods), darker than a temperate wood's, and each crown its own: many species side by side, some dark, some
	// yellow-green, now and then one in a reddish flush of new leaves.
	float sp_code = floor(v_species + 0.5);
	if (sp_code == TROPICAL || sp_code == EMERGENT) {
		float own = fract(v_tint * 5.3);
		vec3 tone = mix(vec3(0.5, 0.62, 0.62), vec3(0.8, 0.86, 0.62), smoothstep(0.2, 0.9, own));
		tone = mix(tone, vec3(0.86, 0.62, 0.5), step(0.93, fract(v_tint * 11.7)));
		albedo *= tone;
	}
	// The woods' depth of colour, as the canopy's texture under them (terrain.gdshader), so near and far agree.
	albedo = pow(albedo, vec3(1.12)) * 0.54;

	vec3 sun_dir = normalize(SUN);
	float ndl = clamp((dot(n_world, sun_dir) + 0.14) / 1.14, 0.0, 1.0);
	float sky = 0.5 + 0.5 * n_world.y;
	vec3 light = (SUNLIGHT * (1.02 * ndl) + SKYLIGHT * (0.52 * sky) + BOUNCE * (0.24 * (1.0 - sky)))
		* mix(0.24, 1.10, crown_ao) * v_ground_light;
	// Lower in a closed wood, in its neighbours' shade.
	light *= mix(1.0, mix(0.62, 1.0, smoothstep(0.25, 0.8, 1.0 - v_cell_uv.y)), v_interior);

	vec3 color = albedo * light;

	if (v_snowy > 0.01) {
		// Snow lies in clots on the tops of the boughs, white on the dark green, not as a grey veil over the whole
		// crown; a bare tree's twigs hold little of it.
		float snow_top = smoothstep(0.62, 0.86, n_world.y) * smoothstep(0.5, 0.8, crown_ao);
		float s_mask = v_snowy * snow_top * (bare_kind ? 0.12 : 0.9);
		vec3 snow_lit = snow_color * (0.55 + 0.4 * ndl) * v_ground_light;
		color = mix(color, snow_lit, s_mask);
	}

	color = land_haze(color, VERTEX, CAMERA_POSITION_WORLD.y);
	ALBEDO = color;


}
