// The forest's mask (forest.gd): what no tree of the lattice may stand on, drawn again from straight above, red on
// black. `kind`: 0 what stands, or a way: all of it; 1 a town's ground (crates/mapmesh's city): its fields, their
// margins and its grown earth as far as they show (CUSTOM0.z: the farmed land fades into the wild, and trees take
// it back), the rest all of it; 2 the houses of a settlement, their footprints a little wider; 3 a river's strip
// (world_map.gd: rivers.rs's strips), its water and bed as wide as they are on the map, as they meander, and a little
// more for the bank; 4 a town's ways or the roads between towns (crates/mapmesh's lay_way: NORMAL the way out from its
// middle, UV.x how far), each a crown's half wider on either hand, so the trees by a road leave it open to the sky.
shader_type spatial;
render_mode unshaded, cull_disabled, depth_test_disabled, depth_draw_never, blend_add, fog_disabled;

uniform int kind = 0;
// The river's widths (river.gdshader's own, from its material).
uniform float least_width = 0.1;
uniform float width_per_weight = 0.12;
uniform float spring_length = 3.0;

const float JOINED = 1.0e4;
const float MOUTH = 2.0e4;

varying float v_weight;
varying vec4 v_river;

// As river.gdshader's: a number from 0 to 1 for each integer; smooth noise from -1 to 1.
float hash(int i) {
	uint h = uint(i) * 747796405u + 2891336453u;
	h = ((h >> ((h >> 28u) + 4u)) ^ h) * 277803737u;
	return float((h >> 22u) ^ h) / 4294967295.0;
}

float noise1(float x) {
	float i = floor(x);
	float f = x - i;
	return 2.0 * mix(hash(int(i)), hash(int(i) + 1), f * f * f * (f * (f * 6.0 - 15.0) + 10.0)) - 1.0;
}

float meander(float p) {
	float size = smoothstep(-0.55, 0.45, noise1(p * 0.21 + 11.0)) * (0.75 + 0.35 * noise1(p * 0.9 + 5.0));
	float turn = 6.2831853 * (fract(p) + 0.3 * noise1(p * 0.5));
	return size * (sin(turn) + 0.22 * sin(2.0 * turn + 1.2));
}

void vertex() {
	v_weight = 1.0;
	v_river = vec4(0.0);
	if (kind == 1) {
		int material = int(COLOR.a * 10.0 + 0.5);
		if (material == 2 || material == 3 || material == 5) {
			v_weight = smoothstep(0.45, 0.75, CUSTOM0.z);
		}
	} else if (kind == 2) {
		VERTEX.xz *= 1.4;
	} else if (kind == 4) {
		if (int(COLOR.a * 10.0 + 0.5) == 4 && length(NORMAL.xz) > 0.5) {
			VERTEX.xz += NORMAL.xz * 0.04;
		}
	} else if (kind == 3) {
		float place = VERTEX.y;
		float water = (least_width + width_per_weight * CUSTOM0.z) * CUSTOM2.x;
		float half_w = 0.5 * water * max(1.0, 0.8 * CUSTOM2.y);
		float from_start = CUSTOM1.x;
		float from_end = CUSTOM1.y;
		bool mouth_start = from_start > 0.75 * MOUTH;
		bool mouth_end = from_end > 0.75 * MOUTH;
		from_start -= mouth_start ? MOUTH : (from_start > 0.75 * JOINED ? JOINED : 0.0);
		from_end -= mouth_end ? MOUTH : (from_end > 0.75 * JOINED ? JOINED : 0.0);
		half_w *= (mouth_start ? 1.0 : sqrt(smoothstep(0.0, spring_length, from_start)))
			* (mouth_end ? 1.0 : sqrt(smoothstep(0.0, spring_length, from_end)));
		float mouth = min(mouth_start ? from_start : JOINED, mouth_end ? from_end : JOINED);
		float swing = CUSTOM1.w * smoothstep(0.0, 1.5, mouth);
		float reach = min(half_w * 1.3 + 1.4 * swing + 0.06, max(CUSTOM0.w, 0.07));
		VERTEX.xz += CUSTOM0.xy * reach;
		v_river = vec4(place * reach, half_w, swing, CUSTOM1.z);
	}
	VERTEX.y = 0.0;
}

void fragment() {
	float w = v_weight;
	if (kind == 3) {
		float x = v_river.x - v_river.z * meander(v_river.w);
		w = 1.0 - smoothstep(v_river.y * 1.1 + 0.03, v_river.y * 1.1 + 0.05, abs(x));
	}
	ALBEDO = vec3(w, 0.0, 0.0);
}
