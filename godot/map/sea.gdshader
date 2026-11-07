// The flat maps' water (political and resources modes): one quad spanning the map three times over for the wrap,
// under the counties' fills (fill.gdshader), which cover the land. The land's earthy rim goes on under the water as a
// sandy shallow, then clear coastal water, the shelf and the deep, by depth; the land casts a soft shadow away from
// the sun; up close, a few faint water lines follow the coast, as engravers drew them. Lakes, holes in the fills,
// stay clear.
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled, depth_test_disabled, blend_mix;

// 255 x sqrt(metres / 6000).
uniform sampler2D depth_map : filter_linear_mipmap, repeat_enable;
// 128 + 8 x the signed distance to the shore in map pixels, positive on land.
uniform sampler2D coast_map : filter_linear_mipmap, repeat_enable;
// The terrain's tiling noise, NOISE_PX map pixels across.
uniform sampler2D noise_map : filter_linear_mipmap, repeat_enable;
uniform vec2 map_size = vec2(8192.0, 4096.0);
uniform vec3 shallows : source_color = vec3(0.68, 0.66, 0.53);
// How strongly the earth shows under the shallows, and how dark the land's shadow falls on the water.
uniform float shallow_tint = 0.6;
uniform float land_shadow = 0.18;
uniform vec3 coastal : source_color = vec3(0.5, 0.68, 0.71);
uniform vec3 shelf : source_color = vec3(0.43, 0.6, 0.66);
uniform vec3 deep : source_color = vec3(0.27, 0.42, 0.53);
uniform vec3 water_line : source_color = vec3(0.22, 0.36, 0.45);

const float NOISE_PX = 48.0;
const vec3 SUN = vec3(-0.55, 0.68, -0.48);

varying vec2 map_xz;

// The distance to the shore in map pixels (positive at sea), read as a cubic B-spline of the coast field: its contours
// curve smoothly where the bilinear ones break at every pixel's edge (Sigg and Hadwiger's four bilinear taps).
float smooth_shore(vec2 uv) {
	vec2 p = uv * map_size - 0.5;
	vec2 i = floor(p);
	vec2 f = p - i;
	vec2 w0 = (1.0 - f) * (1.0 - f) * (1.0 - f) / 6.0;
	vec2 w1 = (3.0 * f * f * f - 6.0 * f * f + 4.0) / 6.0;
	vec2 w3 = f * f * f / 6.0;
	vec2 w2 = 1.0 - w0 - w1 - w3;
	vec2 g0 = w0 + w1;
	vec2 g1 = w2 + w3;
	vec2 h0 = (i - 0.5 + w1 / g0) / map_size;
	vec2 h1 = (i + 1.5 + w3 / g1) / map_size;
	float v = g0.y * (g0.x * textureLod(coast_map, h0, 0.0).r + g1.x * textureLod(coast_map, vec2(h1.x, h0.y), 0.0).r)
		+ g1.y * (g0.x * textureLod(coast_map, vec2(h0.x, h1.y), 0.0).r + g1.x * textureLod(coast_map, h1, 0.0).r);
	return -(v * 255.0 - 128.0) / 8.0;
}

void vertex() {
	map_xz = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xz;
}

void fragment() {
	vec2 uv = vec2(map_xz.x / map_size.x, clamp(map_xz.y / map_size.y, 0.0, 1.0));
	float footprint = length(fwidth(map_xz));
	float depth = pow(texture(depth_map, uv).r, 2.0) * 6000.0;
	// Map pixels out from the shore: as the fills' edge has it at the waterline, smoothed further out when close.
	float shore = -(texture(coast_map, uv).r * 255.0 - 128.0) / 8.0;
	float near = 1.0 - smoothstep(0.03, 0.25, footprint);
	if (footprint < 0.3) {
		shore = mix(shore, smooth_shore(uv), smoothstep(0.05, 0.4, shore) * (1.0 - smoothstep(0.2, 0.3, footprint)));
	}
	vec3 color = mix(shelf, deep, smoothstep(150.0, 2500.0, depth));
	// Soft falloffs, not bands: the coast field is coarse out at sea, and a band's edge would show its facets.
	shore = max(shore, 0.0);
	color = mix(color, coastal, exp(-2.0 * shore / max(1.5, 10.0 * footprint)));
	// The earth going under: brown at the waterline, fading into the water over about the land's rim; barely in lakes
	// (water with land all around it: the coast field's average over some 32 pixels around is on land; along a sea's
	// coast it is about the shore), which stay clear.
	vec2 o = 8.0 / map_size;
	float wide = 0.25 * (textureLod(coast_map, uv + vec2(o.x, o.y), 4.0).r + textureLod(coast_map, uv + vec2(-o.x, o.y), 4.0).r
		+ textureLod(coast_map, uv + vec2(o.x, -o.y), 4.0).r + textureLod(coast_map, uv - o, 4.0).r);
	float lake = smoothstep(1.0, 4.0, (wide * 255.0 - 128.0) / 8.0);
	color = mix(color, shallows, shallow_tint * (1.0 - 0.7 * lake) * exp(-2.5 * shore / max(0.4, 4.0 * footprint)));
	// The land's shadow on the water, down from the sun: land a short way toward the sun darkens the water here.
	float reach = max(0.25, 2.5 * footprint);
	vec2 toward = map_xz + normalize(SUN.xz) * reach;
	float land_there = smoothstep(0.0, 0.3, (texture(coast_map, vec2(toward.x / map_size.x, clamp(toward.y / map_size.y, 0.0, 1.0))).r * 255.0 - 128.0) / 8.0);
	color *= 1.0 - land_shadow * land_there * exp(-1.5 * shore / reach) * (1.0 - smoothstep(2.0, 4.0, footprint));

	// Water lines up close: three, further apart and fainter outward, each about a screen pixel thick.
	if (near > 0.0) {
		float wobble = 0.08 * (texture(noise_map, map_xz * 2.0 / NOISE_PX).r - 0.5);
		float alpha = 0.0;
		for (int k = 1; k <= 3; k++) {
			float at = 0.15 * float(k * k + k) * 0.5 + 0.1 + wobble;
			float aa = max(footprint, 1e-4);
			float line = 1.0 - smoothstep(0.5 * aa, 1.5 * aa, abs(shore - at));
			alpha = max(alpha, line * (0.42 - 0.1 * float(k)));
		}
		color = mix(color, water_line, alpha * near * (1.0 - lake));
	}
	ALBEDO = color;
}
