shader_type canvas_item;
// A symbol (a white game-icons.net SVG) as gilt relief: its edges bevelled from its coverage, lit from the upper left,
// with a soft dark shadow below it. `shine` brightens it (hover) or dulls it; `grey` takes the gold out (disabled).

uniform float shine = 1.0;
uniform float grey = 0.0;

vec3 gold(float t) {
	t = clamp(t, 0.0, 1.0);
	vec3 a = vec3(0.13, 0.08, 0.03);
	vec3 b = vec3(0.6, 0.43, 0.19);
	vec3 c = vec3(0.86, 0.7, 0.38);
	vec3 d = vec3(1.0, 0.93, 0.68);
	return t < 0.4 ? mix(a, b, t / 0.4) : (t < 0.8 ? mix(b, c, (t - 0.4) / 0.4) : mix(c, d, (t - 0.8) / 0.2));
}

float cover(sampler2D tex, vec2 uv) {
	return texture(tex, uv).a;
}

void fragment() {
	vec2 e = TEXTURE_PIXEL_SIZE * 1.5;
	float a = cover(TEXTURE, UV);
	// A softened height from the coverage around this pixel.
	float h = (a * 2.0 + cover(TEXTURE, UV + vec2(e.x, 0.0)) + cover(TEXTURE, UV - vec2(e.x, 0.0)) +
		cover(TEXTURE, UV + vec2(0.0, e.y)) + cover(TEXTURE, UV - vec2(0.0, e.y))) / 6.0;
	float hx = cover(TEXTURE, UV + vec2(e.x, 0.0)) - cover(TEXTURE, UV - vec2(e.x, 0.0));
	float hy = cover(TEXTURE, UV + vec2(0.0, e.y)) - cover(TEXTURE, UV - vec2(0.0, e.y));
	vec3 n = normalize(vec3(-hx * 1.6, -hy * 1.6, 1.0));
	vec3 l = normalize(vec3(-0.55, -0.7, 0.9));
	float diffuse = max(dot(n, l), 0.0);
	vec3 r = reflect(-l, n);
	float spec = pow(max(r.z, 0.0), 18.0);
	vec3 c = gold((diffuse * 0.85 + 0.12) * shine * (0.85 + 0.15 * h)) + spec * vec3(0.5, 0.45, 0.32) * shine;
	float l2 = dot(c, vec3(0.3, 0.59, 0.11));
	c = mix(c, vec3(l2 * 0.95), grey);
	// The shadow: the coverage a little down and right, dark, under the gold.
	float s = cover(TEXTURE, UV - TEXTURE_PIXEL_SIZE * vec2(2.0, 2.5));
	vec4 under = vec4(0.05, 0.03, 0.01, s * 0.6);
	vec4 top = vec4(c, a);
	COLOR = vec4(mix(under.rgb, top.rgb, top.a), max(top.a, under.a)) * vec4(1.0, 1.0, 1.0, COLOR.a);
}
