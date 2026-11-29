// Smooth evaluation of the signed coast field (coast.r8.zst): positive on land, negative on water, in map pixels.
// Stored at coast_size (twice the map's grid: 16384 x 8192), encoded as coast_zero + coast_steps * d.
// Near water and up close, evaluated with exact C1 Catmull-Rom cubic interpolation (3x3 hardware bilinear taps,
// preserving narrow straits, small islands and tiny lakes with zero shrinkage) plus subtle, deterministic,
// topology-safe coastal wandering (identical to scripts/map/coast.ts and crates/mapmesh/src/coast.rs),
// so every sea coast and lake shore curves organically with no polygon facets or ruled edges.

uniform sampler2D coast_map : filter_linear_mipmap, repeat_enable;
uniform vec2 coast_size = vec2(16384.0, 8192.0);
uniform float coast_zero = 128.0;
uniform float coast_steps = 12.0;

float coast_linear(vec2 xz, vec2 msize) {
	vec2 uv = vec2(xz.x / msize.x, clamp(xz.y / msize.y, 0.0, 1.0));
	return (texture(coast_map, uv).r * 255.0 - coast_zero) / coast_steps;
}

float coast_linear_lod0(vec2 xz, vec2 msize) {
	vec2 uv = vec2(xz.x / msize.x, clamp(xz.y / msize.y, 0.0, 1.0));
	return (textureLod(coast_map, uv, 0.0).r * 255.0 - coast_zero) / coast_steps;
}

// Exact C1 Catmull-Rom cubic interpolation of coast_map via 3x3 hardware bilinear taps.
float coast_catmull(vec2 xz, vec2 msize) {
	vec2 uv = vec2(xz.x / msize.x, clamp(xz.y / msize.y, 0.0, 1.0));
	vec2 p = uv * coast_size - 0.5;
	vec2 i = floor(p);
	vec2 f = p - i;
	vec2 f2 = f * f;
	vec2 f3 = f2 * f;
	vec2 w0 = -0.5 * f + f2 - 0.5 * f3;
	vec2 w1 = 1.0 - 2.5 * f2 + 1.5 * f3;
	vec2 w2 = 0.5 * f + 2.0 * f2 - 1.5 * f3;
	vec2 w3 = -0.5 * f2 + 0.5 * f3;
	vec2 w12 = w1 + w2;
	vec2 t0 = (i - 0.5) / coast_size;
	vec2 t12 = (i + 0.5 + w2 / w12) / coast_size;
	vec2 t3 = (i + 2.5) / coast_size;
	float half_y = 0.5 / coast_size.y;
	t0.y = clamp(t0.y, half_y, 1.0 - half_y);
	t12.y = clamp(t12.y, half_y, 1.0 - half_y);
	t3.y = clamp(t3.y, half_y, 1.0 - half_y);
	float r0 = w0.x * textureLod(coast_map, vec2(t0.x, t0.y), 0.0).r
		+ w12.x * textureLod(coast_map, vec2(t12.x, t0.y), 0.0).r
		+ w3.x * textureLod(coast_map, vec2(t3.x, t0.y), 0.0).r;
	float r12 = w0.x * textureLod(coast_map, vec2(t0.x, t12.y), 0.0).r
		+ w12.x * textureLod(coast_map, vec2(t12.x, t12.y), 0.0).r
		+ w3.x * textureLod(coast_map, vec2(t3.x, t12.y), 0.0).r;
	float r3 = w0.x * textureLod(coast_map, vec2(t0.x, t3.y), 0.0).r
		+ w12.x * textureLod(coast_map, vec2(t12.x, t3.y), 0.0).r
		+ w3.x * textureLod(coast_map, vec2(t3.x, t3.y), 0.0).r;
	float v = w0.y * r0 + w12.y * r12 + w3.y * r3;
	return (v * 255.0 - coast_zero) / coast_steps;
}

// Deterministic 32-bit hash in [0, 1), wrapping x at `period`. Identical in coast.ts and coast.rs.
float coast_hash(ivec2 c, int period) {
	int wx = ((c.x % period) + period) % period;
	uvec2 q = uvec2(uint(wx), uint(c.y + 65536)) * uvec2(1597334673u, 3812015801u);
	uint n = (q.x ^ q.y) * 1597334673u;
	return float(n >> 8u) / 16777216.0;
}

// C2 quintic value noise in [-1, 1], wrapping seamlessly in x at `period`.
float coast_vnoise(vec2 p, int period) {
	vec2 fl = floor(p);
	ivec2 i = ivec2(fl);
	vec2 f = p - fl;
	vec2 u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
	float a = coast_hash(i, period);
	float b = coast_hash(i + ivec2(1, 0), period);
	float c = coast_hash(i + ivec2(0, 1), period);
	float d = coast_hash(i + ivec2(1, 1), period);
	return 2.0 * mix(mix(a, b, u.x), mix(c, d, u.x), u.y) - 1.0;
}

// Smooth signed distance to the shore in map pixels, positive on land.
// Also outputs the inland gradient `grad` when evaluated near water (for coastal rock/beach slope).
float coast_signed(vec2 xz, vec2 msize, float footprint, out vec2 grad) {
	float d = coast_linear(xz, msize);
	grad = vec2(0.0);
	float near_view = 1.0 - smoothstep(0.35, 0.6, footprint);
	float near_shore = 1.0 - smoothstep(1.0, 1.5, abs(d));
	float blend = near_view * near_shore;
	if (blend > 0.001) {
		float ds = coast_catmull(xz, msize);
		grad = vec2(
			coast_linear_lod0(xz + vec2(0.5, 0.0), msize) - coast_linear_lod0(xz - vec2(0.5, 0.0), msize),
			coast_linear_lod0(xz + vec2(0.0, 0.5), msize) - coast_linear_lod0(xz - vec2(0.0, 0.5), msize)
		);
		float safety = smoothstep(0.35, 0.85, length(grad));
		float band = 1.0 - smoothstep(0.45, 1.1, abs(ds));
		vec2 wpos = vec2(mod(xz.x, msize.x), xz.y);
		int p1 = max(1, int(round(msize.x * 0.75)));
		int p2 = max(1, int(round(msize.x * 2.0)));
		int p3 = max(1, int(round(msize.x * 5.0)));
		float w = 0.055 * coast_vnoise(wpos * 0.75, p1)
			+ 0.025 * coast_vnoise(wpos * 2.0 + vec2(31.7, 17.3), p2)
			+ 0.011 * coast_vnoise(wpos * 5.0 + vec2(11.3, 47.9), p3);
		ds += w * safety * band;
		d = mix(d, ds, blend);
	}
	return d;
}

float coast_dist(vec2 xz, vec2 msize, float footprint) {
	vec2 g;
	return coast_signed(xz, msize, footprint, g);
}

// Average of coast_map around `uv` at ~16 map px radius, to tell lakes from the open sea.
float coast_wide(vec2 uv, vec2 msize) {
	float mip = 4.0 + log2(max(coast_size.x / msize.x, 1.0));
	vec2 o = 8.0 / msize;
	float wide = 0.25 * (
		textureLod(coast_map, uv + vec2(o.x, o.y), mip).r +
		textureLod(coast_map, uv + vec2(-o.x, o.y), mip).r +
		textureLod(coast_map, uv + vec2(o.x, -o.y), mip).r +
		textureLod(coast_map, uv - o, mip).r
	);
	return (wide * 255.0 - coast_zero) / coast_steps;
}
