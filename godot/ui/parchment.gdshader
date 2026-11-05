shader_type canvas_item;
// Vellum as a portolan chart is drawn on: the parchment texture tiled at its own size, browned toward the edges as old
// skins are, and faint rhumb lines in black, green and red radiating from a wind rose, with the rose itself faintly
// drawn. `size` is the rect in pixels (set by the Sheet that draws it); `rose_at` where the rose sits (0 to 1).

uniform sampler2D paper : repeat_enable, filter_linear_mipmap;
uniform sampler2D rose : filter_linear_mipmap;
uniform vec2 size = vec2(400.0, 600.0);
uniform vec2 rose_at = vec2(0.72, 0.78);
uniform float rose_size = 300.0;
uniform float lines = 1.0;


void fragment() {
	vec2 px = UV * size;
	vec3 c = texture(paper, px / 1024.0).rgb;
	// Browned edges: darker and warmer within ~40 px of each side, and at the corners most.
	float edge = min(min(px.x, size.x - px.x), min(px.y, size.y - px.y));
	float brown = 1.0 - smoothstep(0.0, 46.0, edge);
	c = mix(c, c * vec3(0.78, 0.66, 0.5), brown * 0.55);
	// Rhumb lines: 32 rays from the rose, a pixel wide, black for the eight winds, green and red between.
	vec2 centre = rose_at * size;
	vec2 d = px - centre;
	float r = length(d);
	float a = atan(d.y, d.x);
	float k = a / TAU * 32.0;
	float near = abs(fract(k + 0.5) - 0.5) * TAU / 32.0 * r;
	float ray = (1.0 - smoothstep(0.35, 1.0, near)) * smoothstep(rose_size * 0.42, rose_size * 0.5, r);
	int wind = int(floor(k + 0.5)) & 31;
	vec3 ink = (wind % 4 == 0) ? vec3(0.16, 0.12, 0.08) : ((wind % 2 == 0) ? vec3(0.18, 0.42, 0.22) : vec3(0.62, 0.16, 0.12));
	c = mix(c, ink, ray * 0.16 * lines);
	// The rose, faint, as if seen through the skin.
	vec2 ruv = (px - centre) / rose_size + 0.5;
	if (ruv.x >= 0.0 && ruv.x <= 1.0 && ruv.y >= 0.0 && ruv.y <= 1.0) {
		vec4 rc = texture(rose, ruv);
		c = mix(c, rc.rgb * 0.9 + c * 0.1, rc.a * 0.13 * lines);
	}
	COLOR = vec4(c, 1.0);
}
