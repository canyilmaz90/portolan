// The chart's parchment, shared by the sea (chart.gdshader) and the realms' washes (fill.gdshader).

float paper_hash(vec2 cell) {
	uvec2 q = uvec2(ivec2(floor(cell))) * uvec2(1597334673u, 3812015801u);
	uint n = (q.x ^ q.y) * 1597334673u;
	return float(n >> 8u) / 16777216.0;
}

float paper_noise(vec2 p) {
	vec2 i = floor(p);
	vec2 f = fract(p);
	vec2 u = f * f * (3.0 - 2.0 * f);
	return mix(mix(paper_hash(i), paper_hash(i + vec2(1.0, 0.0)), u.x),
		mix(paper_hash(i + vec2(0.0, 1.0)), paper_hash(i + vec2(1.0, 1.0)), u.x), u.y);
}

// The parchment's mottling at a point of the map, 0 to 1: broad stains, then finer grain, each octave fading once
// finer than the screen shows (footprint: map pixels a screen pixel).
float parchment(vec2 p, float footprint) {
	float total = 0.0;
	float weight = 0.0;
	float amplitude = 1.0;
	float frequency = 0.004;
	for (int i = 0; i < 6; i++) {
		float shown = 1.0 - smoothstep(0.2, 0.5, frequency * footprint);
		total += amplitude * paper_noise(p * frequency + float(i) * 13.7) * shown;
		weight += amplitude * shown;
		amplitude *= 0.55;
		frequency *= 2.6;
	}
	return weight > 0.0 ? total / weight : 0.5;
}
