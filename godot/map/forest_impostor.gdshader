// Close-up 3D hemi-octahedral tree impostors (P-18, Candidate C).
// GPU-driven placement in vertex(): reads cover.webp, coast_map, town_flats, noise_map, and height_map
// directly from VRAM so startup takes ~2 ms and non-forest slots degenerate to zero-area quads at zero fragment cost.
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled;
stencil_mode write, compare_always, 2;

#include "res://map/land_color.gdshaderinc"
#include "res://map/coast.gdshaderinc"

uniform sampler2D trees_albedo : source_color, filter_linear_mipmap, repeat_disable;
uniform sampler2D trees_normal : filter_linear_mipmap, repeat_disable;
uniform sampler2D trees_winter : source_color, filter_linear_mipmap, repeat_disable;
uniform float lat_top = 84.0;
uniform vec3 snow_color : source_color = vec3(0.88, 0.9, 0.94);
uniform float impostor_fade = 1.0;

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

const vec3 SUN = vec3(-0.55, 0.68, -0.48);
const vec3 SUNLIGHT = vec3(1.0, 0.92, 0.78);
const vec3 SKYLIGHT = vec3(0.42, 0.50, 0.64);
const vec3 BOUNCE = vec3(0.28, 0.25, 0.19);
const vec2 FLORENCE_CENTER = vec2(4352.11, 1545.11);
const vec2 MUGELLO_CENTER = vec2(4354.5, 1540.3);

float latitude(float z) {
	float y_top = 1.25 * log(tan(PI / 4.0 + 0.4 * radians(lat_top)));
	float y = y_top - z / (map_size.x / TAU);
	return degrees(2.5 * atan(exp(0.8 * y)) - 0.625 * PI);
}

vec2 dir_to_hemi_oct(vec3 d) {
	d.y = max(d.y, 0.08);
	d /= (abs(d.x) + abs(d.y) + abs(d.z));
	return vec2(d.x + d.z, d.x - d.z) * 0.5 + 0.5;
}

// Shared deterministic GPU placement rule: returns vec4(size, species, yaw, tint); size == 0 means culled.
vec4 eval_tree_slot(vec2 xz, vec4 rnd) {
	// Keep Florence's walled core & field ring and Mugello's town/fields clear so no tree stands in wheat fields.
	float d_fl = length(xz - FLORENCE_CENTER);
	float d_mu = length(xz - MUGELLO_CENTER);
	if (d_fl < 2.25 || d_mu < 0.95) {
		return vec4(0.0);
	}
	float shore = coast_linear_lod0(xz, map_size);
	if (shore < 0.18) {
		return vec4(0.0);
	}
	vec4 clump = textureLod(noise_map, xz * 2.2 / NOISE_PX, 0.0);
	vec4 stand = textureLod(noise_map, xz * 0.55 / NOISE_PX, 0.0);
	vec2 warp = (clump.rg - 0.5) * 0.18;
	vec4 cov = textureLod(cover, map_uv(xz + warp), 0.0);

	// Extra protection across Florence's outer field apron (2.25..3.1 map px) so trees begin cleanly at the field border.
	float near_fields = 1.0 - smoothstep(2.25, 3.15, d_fl);
	float field_push = clamp((cov.b - 0.08) * 3.2, 0.0, 1.0) + near_fields * 0.36;
	float eff = cov.r - field_push * 0.58 + (clump.b - 0.5) * 0.24;
	float prob = clamp((eff - 0.26) / 0.42, 0.0, 1.0);
	if (prob <= 0.0 || rnd.z > prob * 0.94) {
		return vec4(0.0);
	}

	float metres = ground_metres(xz, 0.0);
	float conif_p = clamp(cov.g * 1.45 + (stand.r - 0.5) * 0.34 + clamp((metres - 620.0) / 850.0, 0.0, 0.25), 0.0, 0.92);
	float sp = 0.0;
	if (rnd.x < conif_p) {
		sp = (metres > 520.0 || fract(rnd.x * 13.7 + rnd.y) < 0.58) ? 3.0 : 2.0;
	} else {
		if (stand.g > 0.58 || metres > 560.0) {
			sp = 1.0; // Apennine beech
		} else if (rnd.x > 0.84 && metres < 480.0) {
			sp = 2.0; // Mediterranean holm oak
		} else {
			sp = 0.0; // Tuscan oak / sweet chestnut
		}
	}

	float edge_scale = mix(0.66, 1.18, prob);
	float size = (0.098 + 0.088 * rnd.y * rnd.y) * edge_scale;
	float yaw = rnd.w * TAU;
	float tint = fract(rnd.x * 7.31 + rnd.w * 3.17);
	return vec4(size, sp, yaw, tint);
}

void vertex() {
	vec3 origin_w = MODEL_MATRIX[3].xyz;
	vec2 base_xz = origin_w.xz;
	vec4 slot = eval_tree_slot(base_xz, INSTANCE_CUSTOM);
	float size = slot.x * impostor_fade;
	if (size < 0.004 || map_mode != MODE_TERRAIN) {
		VERTEX = vec3(0.0);
		v_cell_uv = vec2(0.0);
		v_sp_origin = vec2(0.0);
		v_cell_a = vec2(0.0);
		v_cell_b = vec2(0.0);
		v_blend = 0.0;
		v_cos_yaw = 1.0;
		v_sin_yaw = 0.0;
		v_species = 0.0;
		v_tint = 0.5;
		v_ground_light = 1.0;
		v_snowy = 0.0;
	} else {
		v_species = slot.y;
		float yaw = slot.z;
		v_tint = slot.w;

		float gy = ground_height(base_xz, 0.0);
		vec3 pivot = vec3(origin_w.x, gy + size * 0.45, origin_w.z);

		vec3 cam_w = INV_VIEW_MATRIX[3].xyz;
		vec3 to_cam = normalize(cam_w - pivot);
		vec3 world_up = abs(to_cam.y) > 0.96 ? vec3(0.0, 0.0, -1.0) : vec3(0.0, 1.0, 0.0);
		vec3 cam_right = normalize(cross(world_up, to_cam));
		vec3 cam_up = normalize(cross(to_cam, cam_right));

		vec3 pos_w = pivot + (cam_right * VERTEX.x + cam_up * VERTEX.y) * size;
		// Bias billboard slightly toward camera so crowns on steep hillsides never clip into the slope behind them.
		pos_w += to_cam * (size * 0.44);
		VERTEX = pos_w - origin_w;

		v_cos_yaw = cos(yaw);
		v_sin_yaw = sin(yaw);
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

		int sp = int(v_species + 0.5);
		v_sp_origin = vec2(float(sp % 2) * 0.5, float(sp / 2) * 0.5);
		v_cell_uv = UV;

		float e = max(height_cell, 0.5);
		float hx = ground_metres(base_xz + vec2(e, 0.0), 0.0) - ground_metres(base_xz - vec2(e, 0.0), 0.0);
		float hz = ground_metres(base_xz + vec2(0.0, e), 0.0) - ground_metres(base_xz - vec2(0.0, e), 0.0);
		float metres = ground_metres(base_xz, 0.0);
		vec3 gn = normalize(vec3(-hx * shade_relief, 2.0 * e, -hz * shade_relief));
		float gsun = clamp((dot(gn, normalize(SUN)) + 0.2) / 1.2, 0.0, 1.0);
		v_ground_light = 0.52 + 0.52 * gsun;

		float lat = abs(latitude(base_xz.y));
		float snowline = 4800.0 * (1.0 - smoothstep(25.0, 72.0, lat)) + 300.0 * step(lat, 25.0) - season_snow_drop(lat);
		float shaded_face = 260.0 * clamp(-dot(gn.xz, normalize(SUN.xz)) * 4.0, -1.0, 1.0);
		v_snowy = smoothstep(snowline - 240.0, snowline + 240.0, metres + shaded_face);
	}
}

void fragment() {
	if (map_mode != MODE_TERRAIN || impostor_fade < 0.02) {
		discard;
	}
	vec2 pad_uv = mix(vec2(0.015), vec2(0.985), v_cell_uv);
	vec2 uv_a = v_sp_origin + (v_cell_a + pad_uv) * 0.125;
	vec2 uv_b = v_sp_origin + (v_cell_b + pad_uv) * 0.125;

	float foliage = season_foliage();
	bool deciduous = v_species < 1.5;

	vec4 col_s = mix(texture(trees_albedo, uv_a), texture(trees_albedo, uv_b), v_blend);
	if (deciduous && foliage < 0.85) {
		vec4 col_w = mix(texture(trees_winter, uv_a), texture(trees_winter, uv_b), v_blend);
		float bare_t = 1.0 - smoothstep(0.08, 0.72, foliage);
		col_s = mix(col_s, col_w, bare_t);
	}

	float cutoff = (deciduous && foliage < 0.25) ? 0.30 : 0.44;
	if (col_s.a < cutoff) {
		discard;
	}

	vec4 n_data = mix(texture(trees_normal, uv_a), texture(trees_normal, uv_b), v_blend);
	vec3 n_local = normalize(n_data.xyz * 2.0 - 1.0);
	vec3 n_world = normalize(vec3(
		n_local.x * v_cos_yaw - n_local.z * v_sin_yaw,
		n_local.y,
		n_local.x * v_sin_yaw + n_local.z * v_cos_yaw
	));
	float crown_ao = n_data.a;

	vec3 albedo = col_s.rgb;
	if (deciduous) {
		float is_leaf = smoothstep(0.02, 0.08, albedo.g - albedo.r * 0.88);
		vec3 leaf_shift = pow(clamp(season_leaf(), vec3(0.45), vec3(1.65)), vec3(1.8));
		albedo = mix(albedo, albedo * leaf_shift, is_leaf * smoothstep(0.05, 0.4, foliage));
	}
	albedo *= vec3(0.88 + 0.24 * v_tint, 0.90 + 0.20 * fract(v_tint * 3.71), 0.86 + 0.22 * fract(v_tint * 7.13));
	// Calibrate value to match Candidate A's deepened natural woodland palette so distance transitions are seamless.
	albedo = pow(albedo, vec3(1.12)) * 0.54;

	vec3 sun_dir = normalize(SUN);
	float ndl = clamp((dot(n_world, sun_dir) + 0.14) / 1.14, 0.0, 1.0);
	float sky = 0.5 + 0.5 * n_world.y;
	vec3 light = (SUNLIGHT * (1.02 * ndl) + SKYLIGHT * (0.52 * sky) + BOUNCE * (0.24 * (1.0 - sky)))
		* mix(0.24, 1.10, crown_ao) * v_ground_light;

	vec3 color = albedo * light;

	if (v_snowy > 0.01) {
		float snow_top = smoothstep(0.18, 0.72, n_world.y) * smoothstep(0.30, 0.78, crown_ao);
		float s_mask = v_snowy * snow_top * (deciduous ? 0.82 : 0.68);
		vec3 snow_lit = snow_color * (0.52 + 0.42 * ndl) * v_ground_light;
		color = mix(color, snow_lit, s_mask);
	}

	color = land_haze(color, VERTEX, CAMERA_POSITION_WORLD.y);
	ALBEDO = color;
}
