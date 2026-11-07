// Not drawn for now: the portolan mode is gone, and the fog of war is to lay this sheet over the lands and seas a
// nation doesn't know yet. The portolan sheet, after the sea charts of the 1300s and 1400s (Vesconte, Dulcert, the Catalan Atlas,
// Benincasa): one vellum for land and sea, aged and uneven, with its grain, fibres, foxing and stains; land left blank
// but for a wash along its coasts; small islands painted red, gold or blue, lakes blue-green, the Red Sea red,
// shoals marked by red dots. Over it, networks of rhumb lines: in each, sixteen roses on a hidden circle and one at its center, every rose
// sending thirty-two hairlines across the circle, the eight winds in black, the half winds in green, the quarter winds
// in red; a painted rose at each center, and a scale of leagues. Coasts, borders and their hand-colored washes are the
// lines' (line.gdshader). The quad spans the map three times over for the wrap.
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled, depth_test_disabled, blend_mix;

#include "res://map/paper.gdshaderinc"

// 128 + 8 x the signed distance to the shore in map pixels, positive on land.
uniform sampler2D coast_map : filter_linear_mipmap, repeat_enable;
// 255 x sqrt(metres / 6000).
uniform sampler2D depth_map : filter_linear_mipmap, repeat_enable;
uniform sampler2D rose_map : source_color, filter_linear_mipmap;
uniform sampler2D scale_map : source_color, filter_linear_mipmap;
uniform vec2 map_size = vec2(8192.0, 4096.0);
uniform vec3 vellum : source_color = vec3(0.9, 0.83, 0.68);
uniform vec3 aged : source_color = vec3(0.76, 0.64, 0.46);
uniform vec3 ink : source_color = vec3(0.22, 0.16, 0.11);
uniform vec3 green_ink : source_color = vec3(0.24, 0.42, 0.27);
uniform vec3 red_ink : source_color = vec3(0.66, 0.2, 0.13);
uniform vec3 ochre : source_color = vec3(0.78, 0.62, 0.36);
uniform vec3 gold : source_color = vec3(0.8, 0.64, 0.25);
uniform vec3 blue : source_color = vec3(0.3, 0.42, 0.62);
uniform vec3 lake_wash : source_color = vec3(0.45, 0.62, 0.6);
// Rhumb-line networks: the hidden circle's center (map pixels) and radius; the rose drawn at the center spans
// rose_scale of the radius.
uniform vec3 networks[8];
uniform int network_count = 0;
uniform float rose_scale = 0.12;
// The Red Sea's box (west, north, east, south in map pixels), and the scale of leagues (x, y, length).
uniform vec4 red_sea;
uniform vec3 scale_bar;

varying vec2 map_xz;

void vertex() {
	map_xz = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xz;
}

// How much a line `width` screen pixels wide covers a point `distance` map pixels from it.
float stroke(float distance, float width, float footprint) {
	return 1.0 - smoothstep(0.5 * width - 0.5, 0.5 * width + 0.5, distance / footprint);
}

// The nearest of a rose's thirty-two lines to `to` (from the rose): its ink, and how much it covers the point. The
// winds are symmetric under the eight reflections that fold any direction into 0-45°, so the five lines there
// (0° and 45° winds, 22.5° a half wind, the rest quarter winds) stand for all thirty-two: no arctangent.
vec4 rhumbs(vec2 to, float footprint) {
	vec2 p = abs(to);
	p = p.y > p.x ? p.yx : p;
	// Distances to the lines at 0°, 11.25°, 22.5°, 33.75° and 45°.
	float d0 = p.y;
	float d1 = abs(p.x * 0.19509 - p.y * 0.98079);
	float d2 = abs(p.x * 0.38268 - p.y * 0.92388);
	float d3 = abs(p.x * 0.55557 - p.y * 0.83147);
	float d4 = abs(p.x - p.y) * 0.70711;
	float wind = min(d0, d4);
	float quarter = min(d1, d3);
	float half_wind = d2;
	vec4 found = vec4(ink, stroke(wind, 0.9, footprint));
	float q = stroke(quarter, 0.7, footprint);
	found = q > found.a ? vec4(red_ink, q) : found;
	float h = stroke(half_wind, 0.7, footprint);
	return h > found.a ? vec4(green_ink, h) : found;
}

// The sixteen roses on a network's hidden circle, as unit vectors from its center.
const vec2 CIRCLE[16] = vec2[](vec2(1.0, 0.0), vec2(0.92388, 0.38268), vec2(0.70711, 0.70711), vec2(0.38268, 0.92388),
	vec2(0.0, 1.0), vec2(-0.38268, 0.92388), vec2(-0.70711, 0.70711), vec2(-0.92388, 0.38268), vec2(-1.0, 0.0),
	vec2(-0.92388, -0.38268), vec2(-0.70711, -0.70711), vec2(-0.38268, -0.92388), vec2(0.0, -1.0),
	vec2(0.38268, -0.92388), vec2(0.70711, -0.70711), vec2(0.92388, -0.38268));

void fragment() {
	vec2 uv = vec2(map_xz.x / map_size.x, clamp(map_xz.y / map_size.y, 0.0, 1.0));
	float d = (texture(coast_map, uv).r * 255.0 - 128.0) / 8.0;
	// Map pixels a screen pixel spans here.
	float footprint = max(length(fwidth(map_xz)) * 0.7071, 1e-4);
	float land = smoothstep(-footprint, footprint, d);

	// The vellum: darker and browner in broad patches, its grain and fibres, foxing, the rings of old stains.
	float tone = paper_noise(map_xz * 0.0011 + 3.1) * 0.6 + paper_noise(map_xz * 0.004 + 7.7) * 0.4;
	vec3 color = mix(vellum, aged, smoothstep(0.35, 0.85, tone) * 0.55);
	color *= 0.93 + 0.12 * parchment(map_xz, footprint);
	vec2 fibre_at = mat2(vec2(0.9, 0.44), vec2(-0.44, 0.9)) * map_xz;
	float fibres = paper_noise(fibre_at * vec2(0.08, 1.4)) * (1.0 - smoothstep(0.15, 0.5, footprint));
	color *= 0.97 + 0.05 * fibres;
	vec2 fox_cell = floor(map_xz * 0.12);
	vec2 fox_at = fox_cell + vec2(paper_hash(fox_cell + 1.3), paper_hash(fox_cell + 7.1));
	float fox = (1.0 - smoothstep(0.05, 0.25, length(map_xz * 0.12 - fox_at))) * step(0.93, paper_hash(fox_cell + 3.3));
	color = mix(color, aged * 0.8, fox * 0.22 * (1.0 - smoothstep(0.2, 0.8, footprint)));
	float stain = paper_noise(map_xz * 0.0025 + 11.0);
	color = mix(color, aged * 0.85, (1.0 - smoothstep(0.0, 0.012, abs(stain - 0.62))) * 0.25);

	// Land: a wash along its coasts, a few screen pixels deep; small islands painted.
	color = mix(color, mix(color, ochre, 0.45), land * (1.0 - smoothstep(1.0, 7.0, d / footprint)));
	float around = (textureLod(coast_map, uv, 3.5).r * 255.0 - 128.0) / 8.0;
	float island = land * (1.0 - smoothstep(-6.0, -3.0, around));
	float pick = paper_hash(floor(map_xz / 30.0) + 0.5);
	vec3 paint = pick < 0.4 ? red_ink : (pick < 0.7 ? gold : blue);
	color = mix(color, paint, island * 0.75);

	// Water: lakes (no sea depth) washed blue-green; the Red Sea red; shoals as red dots where the sea is shallow near
	// a coast.
	float sea = 1.0 - land;
	float depth = pow(texture(depth_map, uv).r, 2.0) * 6000.0;
	float lake = sea * (1.0 - smoothstep(0.2, 1.0, depth));
	color = mix(color, lake_wash, lake * 0.55);
	vec2 wrapped = vec2(mod(map_xz.x, map_size.x), map_xz.y);
	bool in_red_sea = wrapped.x > red_sea.x && wrapped.x < red_sea.z && wrapped.y > red_sea.y && wrapped.y < red_sea.w;
	color = mix(color, mix(color, red_ink, 0.45), sea * (in_red_sea ? 1.0 : 0.0));
	vec2 shoal_cell = floor(map_xz * 4.0);
	vec2 shoal_at = (shoal_cell + 0.2 + 0.6 * vec2(paper_hash(shoal_cell), paper_hash(shoal_cell + 5.0))) / 4.0;
	float shoal = (sea - lake) * (1.0 - smoothstep(10.0, 40.0, depth)) * step(-2.0, d) * step(0.6, paper_hash(shoal_cell + 9.0));
	shoal *= stroke(length(map_xz - shoal_at), 2.6, footprint) * (1.0 - smoothstep(0.03, 0.08, footprint));
	color = mix(color, red_ink, shoal * 0.9);

	// Rhumb lines and roses, network by network; fainter over land.
	for (int n = 0; n < 8; n++) {
		if (n >= network_count) {
			break;
		}
		vec2 to_center = map_xz - networks[n].xy;
		to_center.x -= map_size.x * round(to_center.x / map_size.x);
		float radius = networks[n].z;
		float reach = length(to_center);
		if (reach > radius * 1.25) {
			continue;
		}
		float fade = (1.0 - smoothstep(radius * 1.05, radius * 1.25, reach)) * mix(0.55, 0.3, land);
		vec4 line = rhumbs(to_center, footprint);
		for (int k = 0; k < 16; k++) {
			vec4 other = rhumbs(to_center - CIRCLE[k] * radius, footprint);
			line = other.a > line.a ? other : line;
		}
		color = mix(color, line.rgb, line.a * fade);
		// The painted rose at the center.
		float size = radius * rose_scale;
		if (reach < size) {
			vec4 rose = texture(rose_map, to_center / size * 0.5 + 0.5);
			color = mix(color, rose.rgb, rose.a);
		}
	}

	// The scale of leagues.
	vec2 offset = map_xz - scale_bar.xy;
	offset.x -= map_size.x * round(offset.x / map_size.x);
	vec2 in_bar = offset / vec2(scale_bar.z, scale_bar.z / 8.0);
	if (all(greaterThan(in_bar, vec2(0.0))) && all(lessThan(in_bar, vec2(1.0)))) {
		vec4 bar = texture(scale_map, in_bar);
		color = mix(color, bar.rgb, bar.a);
	}
	ALBEDO = color;
}
