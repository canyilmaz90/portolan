shader_type canvas_item;
// A slip of parchment: a strip torn from a skin of vellum, its edge ragged and browned as old skins are, with a soft
// shadow under it. `size` is the rect in pixels (set by the Slip that draws it); `tear` gives each slip's edge its own
// wandering, so no two slips are torn alike.

uniform sampler2D paper : repeat_enable, filter_linear_mipmap;
uniform vec2 size = vec2(470.0, 60.0);
uniform float tear = 0.0;
// How far the vellum sits inside the rect, leaving room for the shadow.
uniform float edge = 8.0;

// A smooth wander along an edge, a couple of pixels either way, from a pixel's place: a hand-torn side.
float wander(float t, float s) {
	return sin(t * 0.7 + s * 5.3) * 0.9 + sin(t * 1.9 + s * 2.1) * 0.5 + sin(t * 4.7 + s * 8.9) * 0.25;
}

void fragment() {
	vec2 px = UV * size;
	// The slip's own sides, each torn a little, each slip its own way.
	float left = edge + wander(px.y, tear);
	float right = size.x - edge - wander(px.y * 1.3 + 41.0, tear + 1.0);
	float top = edge + wander(px.x, tear + 2.0);
	float bottom = size.y - edge - wander(px.x * 1.1 + 17.0, tear + 3.0);
	float inside = min(min(px.x - left, right - px.x), min(px.y - top, bottom - px.y));
	// The tear is soft-edged; the shadow lies under it, a touch below and to the right.
	float under = min(min(px.x - left - 1.0, right + 1.0 - px.x), min(px.y + 2.0 - top, bottom - px.y));
	float cover = smoothstep(-0.6, 0.6, inside);
	float shade = (1.0 - smoothstep(-10.0, 0.5, under)) * 0.3;
	// Vellum: the paper's own grain, browned toward the torn edge, with a darker line of fibre at the tear itself.
	vec3 c = texture(paper, px / 1024.0).rgb;
	float brown = 1.0 - smoothstep(0.0, 26.0, inside);
	c = mix(c, c * vec3(0.8, 0.68, 0.5), brown * 0.5);
	float fibre = 1.0 - smoothstep(0.0, 2.0, inside);
	c = mix(c, c * vec3(0.86, 0.76, 0.6), fibre * 0.7);
	COLOR = mix(vec4(0.0, 0.0, 0.0, shade), vec4(c, 1.0), cover);
}
