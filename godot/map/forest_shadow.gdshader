// Cast ground shadows for close-up 3D tree impostors (P-18, Candidate C).
// Uses the exact same GPU-driven placement rule in vertex() as forest_impostor.gdshader so every
// standing tree casts a matching ground shadow SE along the sun direction.
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled, depth_test_disabled, blend_mix;
stencil_mode read, compare_not_equal, 2;

#include "res://map/land_color.gdshaderinc"
#include "res://map/behind.gdshaderinc"
#include "res://map/coast.gdshaderinc"

uniform sampler2D trees_albedo : source_color, filter_linear_mipmap, repeat_disable;
uniform sampler2D trees_winter : source_color, filter_linear_mipmap, repeat_disable;
uniform float impostor_fade = 1.0;
uniform vec3 dark : source_color = vec3(0.05, 0.06, 0.09);
uniform float strength = 0.44;

varying vec2 v_uv;
varying vec2 v_sp_origin;
varying float v_species;
varying vec2 v_map_xz;

const vec3 SUN = vec3(-0.55, 0.68, -0.48);
const vec2 FLORENCE_CENTER = vec2(4352.11, 1545.11);
const vec2 MUGELLO_CENTER = vec2(4354.5, 1540.3);

vec3 eval_shadow_slot(vec2 xz, vec4 rnd) {
	float d_fl = length(xz - FLORENCE_CENTER);
	float d_mu = length(xz - MUGELLO_CENTER);
	if (d_fl < 2.25 || d_mu < 0.95) {
		return vec3(0.0);
	}
	float shore = coast_linear_lod0(xz, map_size);
	if (shore < 0.18) {
		return vec3(0.0);
	}
	vec4 clump = textureLod(noise_map, xz * 2.2 / NOISE_PX, 0.0);
	vec4 stand = textureLod(noise_map, xz * 0.55 / NOISE_PX, 0.0);
	vec2 warp = (clump.rg - 0.5) * 0.18;
	vec4 cov = textureLod(cover, map_uv(xz + warp), 0.0);

	float near_fields = 1.0 - smoothstep(2.25, 3.15, d_fl);
	float field_push = clamp((cov.b - 0.08) * 3.2, 0.0, 1.0) + near_fields * 0.36;
	float eff = cov.r - field_push * 0.58 + (clump.b - 0.5) * 0.24;
	float prob = clamp((eff - 0.26) / 0.42, 0.0, 1.0);
	if (prob <= 0.0 || rnd.z > prob * 0.94) {
		return vec3(0.0);
	}
	float metres = ground_metres(xz, 0.0);
	float conif_p = clamp(cov.g * 1.45 + (stand.r - 0.5) * 0.34 + clamp((metres - 620.0) / 850.0, 0.0, 0.25), 0.0, 0.92);
	float sp = 0.0;
	if (rnd.x < conif_p) {
		sp = (metres > 520.0 || fract(rnd.x * 13.7 + rnd.y) < 0.58) ? 3.0 : 2.0;
	} else {
		if (stand.g > 0.58 || metres > 560.0) {
			sp = 1.0;
		} else if (rnd.x > 0.84 && metres < 480.0) {
			sp = 2.0;
		} else {
			sp = 0.0;
		}
	}
	float edge_scale = mix(0.66, 1.18, prob);
	float size = (0.098 + 0.088 * rnd.y * rnd.y) * edge_scale;
	return vec3(size, sp, rnd.w * TAU);
}

void vertex() {
	vec3 origin_w = MODEL_MATRIX[3].xyz;
	vec3 slot = eval_shadow_slot(origin_w.xz, INSTANCE_CUSTOM);
	float size = slot.x * impostor_fade;
	if (size < 0.004 || map_mode != MODE_TERRAIN) {
		VERTEX = vec3(0.0);
		v_uv = vec2(0.0);
		v_sp_origin = vec2(0.0);
		v_species = 0.0;
		v_map_xz = origin_w.xz;
	} else {
		v_species = slot.y;
		float yaw = slot.z;
		vec3 sun = normalize(SUN);
		vec2 shift = -sun.xz * (size * 0.42 / sun.y);
		float c = cos(yaw);
		float s = sin(yaw);
		vec2 local = vec2(VERTEX.x * c - VERTEX.z * s, VERTEX.x * s + VERTEX.z * c) * size * 0.96;
		vec2 xz = origin_w.xz + shift + local;
		v_map_xz = xz;
		float gy = ground_height(xz, 0.0);
		VERTEX = vec3(xz.x - origin_w.x, gy - origin_w.y, xz.y - origin_w.z);

		int sp = int(v_species + 0.5);
		v_sp_origin = vec2(float(sp % 2) * 0.5, float(sp / 2) * 0.5);
		v_uv = UV;
	}
}

void fragment() {
	if (map_mode != MODE_TERRAIN || impostor_fade < 0.02 || behind_ground(SCREEN_UV, VERTEX, INV_PROJECTION_MATRIX)) {
		discard;
	}
	vec2 pad_uv = mix(vec2(0.03), vec2(0.97), v_uv);
	vec2 uv_top = v_sp_origin + (vec2(1.0, 1.0) + pad_uv) * 0.125;
	float a = texture(trees_albedo, uv_top).a;
	bool deciduous = v_species < 1.5;
	float foliage = season_foliage();
	if (deciduous && foliage < 0.85) {
		float aw = texture(trees_winter, uv_top).a;
		float bare_t = 1.0 - smoothstep(0.08, 0.72, foliage);
		a = mix(a, aw * 0.65, bare_t);
	}
	if (a < 0.08) {
		discard;
	}
	float shore = coast_dist(v_map_xz, map_size, length(fwidth(v_map_xz)));
	ALBEDO = dark;
	ALPHA = strength * smoothstep(0.08, 0.65, a) * impostor_fade * smoothstep(0.1, 0.9, shore);
}
