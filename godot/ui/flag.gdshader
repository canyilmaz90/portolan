shader_type canvas_item;
// A banner as cloth: a fine weave, soft folds of light and shade from the upper left, and a darker hem. With `stir`
// the folds move, as a banner does in the wind.

uniform float stir = 0.0;

void fragment() {
	vec2 uv = UV;
	float t = TIME * stir;
	// Folds: long vertical waves, drifting when stirred; they also nudge the picture a little.
	float wave = sin(uv.x * 9.0 - t * 2.2 + uv.y * 1.3) * 0.5 + sin(uv.x * 4.3 - t * 1.3 + 1.7) * 0.5;
	vec2 at = uv + vec2(0.0, wave * 0.012 * stir * uv.x);
	vec4 c = texture(TEXTURE, at);
	float light = 1.0 + wave * 0.07 * (0.6 + 0.4 * uv.x);
	light += 0.06 * (1.0 - uv.x) * (1.0 - uv.y) - 0.07 * uv.y;
	// The weave: threads across and down, faint.
	vec2 px = UV / TEXTURE_PIXEL_SIZE;
	float weave = (sin(px.x * 2.2) * sin(px.y * 2.2)) * 0.025;
	// The hem: a darker edge all round.
	float edge = min(min(uv.x, 1.0 - uv.x) * 1.5, min(uv.y, 1.0 - uv.y));
	float hem = smoothstep(0.0, 0.035, edge);
	vec3 rgb = c.rgb * (light + weave) * mix(0.55, 1.0, hem);
	COLOR = vec4(rgb, c.a * COLOR.a);
}
