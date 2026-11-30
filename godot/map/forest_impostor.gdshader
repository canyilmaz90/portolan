// The trees up close (P-18): each a picture of a real tree's crown and trunk turned to face the camera, chosen from
// its 4 x 4 views round the hemisphere (the atlas's: scripts/forest/build_impostors.mjs) as the camera looks at it,
// lit by the sun from the north-west and by the sky, the woods' palette going bare in winter but for the evergreens.
// Where each stands and what it is: forest_place.gdshaderinc (the lattice's woods and open land, or the towns'
// placed trees). A tree that isn't there, or is too far or the camera too high, is a quad of no area: it costs the
// fragments nothing. Deep in a closed wood a tree sits a little lower and its trunk is not drawn: its neighbours'
// crowns hide it, and between them the canopy's shade (terrain.gdshader) shows. They write the stencil (2), so the
// ground's later layers (the towns' ground, the rivers, the shadows) keep off them.
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled;
stencil_mode write, compare_always, 2;

#include "res://map/forest_place.gdshaderinc"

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
const vec2 SPECIES_SIZE = vec2(0.25, 1.0 / 3.0);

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
		t = lattice_tree(INSTANCE_ID, INV_VIEW_MATRIX[3].xyz, pixels, 10.0);
	}
	v_cell_uv = UV;
	v_species = t.species;
	v_bare_kind = deciduous(floor(t.species + 0.5)) ? 1.0 : 0.0;
	v_season = vec4(season_foliage(), pow(clamp(season_leaf(), vec3(0.45), vec3(1.65)), vec3(1.8)));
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
		float size = t.size;
		float gy = ground_height(t.xz, 0.0);
		// A slope turned to the camera shows more ground than level land does: its trees a little bigger there, so
		// the woods stay as close on it as on the level (the lattice adds trees by the slope's surface; this, by how
		// the camera sees it, eases smoothly as it turns).
		vec3 to_eye = normalize(INV_VIEW_MATRIX[3].xyz - vec3(t.xz.x, gy, t.xz.y));
		vec3 slope_n = normalize(vec3(-t.grad.x, 1.0, -t.grad.y));
		float seen = dot(slope_n, to_eye) / max(to_eye.y * slope_n.y, 0.25);
		size *= clamp(1.0 + 0.35 * (seen - 1.0), 1.0, 1.25);
		// Deep in the wood a tree stands a little lower, its bare trunk below its neighbours' crowns.
		vec3 pivot = vec3(t.xz.x, gy + size * (0.45 - 0.1 * t.interior), t.xz.y);

		vec3 cam_w = INV_VIEW_MATRIX[3].xyz;
		vec3 to_cam = normalize(cam_w - pivot);
		vec3 world_up = abs(to_cam.y) > 0.96 ? vec3(0.0, 0.0, -1.0) : vec3(0.0, 1.0, 0.0);
		vec3 cam_right = normalize(cross(world_up, to_cam));
		vec3 cam_up = normalize(cross(to_cam, cam_right));

		vec3 pos_w = pivot + (cam_right * VERTEX.x + cam_up * VERTEX.y) * size;
		// Toward the camera by nearly half its size: a camera-facing card leans back, and on a hillside its crown would
		// cut into the slope behind it in a straight line.
		pos_w += to_cam * (size * 0.45);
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

		// Lit as the ground under it is (the relief's slope; the terrain's light reads the same heights, as steep).
		vec3 gn = normalize(vec3(-t.grad.x, 1.0, -t.grad.y));
		float metres = t.metres;
		float gsun = clamp((dot(gn, normalize(SUN)) + 0.2) / 1.2, 0.0, 1.0);
		v_ground_light = 0.52 + 0.52 * gsun;

		float lat = abs(place_latitude(t.xz.y));
		float snowline = 4800.0 * (1.0 - smoothstep(25.0, 72.0, lat)) + 300.0 * step(lat, 25.0) - season_snow_drop(lat);
		float shaded_face = 260.0 * clamp(-dot(gn.xz, normalize(SUN.xz)) * 4.0, -1.0, 1.0);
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
	vec4 col_s = texture(trees_albedo, uv_a);
	if (two) {
		col_s = mix(col_s, texture(trees_albedo, uv_b), v_blend);
	}
	if (bare_kind && foliage < 0.85) {
		vec4 col_w = texture(trees_winter, uv_a);
		if (two) {
			col_w = mix(col_w, texture(trees_winter, uv_b), v_blend);
		}
		float bare_t = 1.0 - smoothstep(0.08, 0.72, foliage);
		col_s = mix(col_s, col_w, bare_t);
	}

	float cutoff = (bare_kind && foliage < 0.25) ? 0.30 : 0.44;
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
		float snow_top = smoothstep(0.18, 0.72, n_world.y) * smoothstep(0.30, 0.78, crown_ao);
		// Snow lies on the tops of the boughs, never wraps a tree whole: a conifer stays dark under its white, a bare
		// tree's twigs hold little of it.
		float s_mask = v_snowy * snow_top * (bare_kind ? 0.3 : 0.5);
		vec3 snow_lit = snow_color * (0.52 + 0.42 * ndl) * v_ground_light;
		color = mix(color, snow_lit, s_mask);
	}

	color = land_haze(color, VERTEX, CAMERA_POSITION_WORLD.y);
	ALBEDO = color;

}
