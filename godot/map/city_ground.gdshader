// The ground a port city has made (settlements.gd, from crates/mapmesh's city): the fields of its country, each
// against its neighbors with nothing between them but their colors, its own earth from the water to a little past its walls, its
// streets' cobbles, its paved squares, its courtyards' grass and its roads. Each face has its color and, in the
// color's alpha, what it is; each point how far it is from its field's edge (CUSTOM0.x), how much of it shows
// (CUSTOM0.z: the farmed land's edges fade into the wild) and its mark (CUSTOM0.w: a field sown, meadow, vines or olive grove;
// how green the town's earth is; paving of stone or of brick). Each kind takes its grain from a photograph of the
// real thing (`surfaces`: the city's, shared with city.gdshader), tinted by the face's color. Laid on the terrain's
// ground and lit as it is; the ground never hides it, and what stands keeps it off through the stencil.
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled, depth_test_disabled, blend_mix;
stencil_mode read, compare_not_equal, 2;

#include "res://map/terrain.gdshaderinc"
#include "res://map/behind.gdshaderinc"

// 128 + 8 x the signed distance to the shore in map pixels, positive on land: the ground stays on the land.
uniform sampler2D coast_map : filter_linear_mipmap, repeat_enable;
uniform sampler2D noise_map : filter_linear_mipmap, repeat_enable;
uniform sampler2DArray surfaces : source_color, filter_linear_mipmap_anisotropic, repeat_enable;
uniform float shade_relief = 0.0042;
uniform float fade = 1.0;
// Map pixels to one of the city's own measure (the size it is drawn at).
uniform float unit = 1.7;
// The town's region (crates/mapmesh's Site::style): Tuscany's and Rome's streets of flagstones, the south's of dark
// lava stone, the rest of cobbles.
instance uniform int style = 1;

varying vec2 map_xz;
varying vec3 base;
varying float made_of;
varying vec4 mark;

const vec3 SUN = vec3(-0.55, 0.68, -0.48);

// A surface's grain at this point, around 1.
vec3 grain(float layer, float size) {
	return texture(surfaces, vec3(map_xz / (unit * size), layer)).rgb * 2.0;
}

void vertex() {
	map_xz = VERTEX.xz;
	base = COLOR.rgb;
	made_of = COLOR.a;
	mark = CUSTOM0;
	VERTEX.y = ground_height(VERTEX.xz, 0.0);
}

void fragment() {
	if (behind_ground(SCREEN_UV, VERTEX, INV_PROJECTION_MATRIX)) {
		discard;
	}
	int material = int(made_of * 10.0 + 0.5);
	vec2 span = fwidth(UV);
	float shown = 1.0 - smoothstep(0.3, 0.8, max(span.x, span.y));
	vec4 broad = texture(noise_map, map_xz / (unit * 1.7));
	vec3 color = base;
	float alpha = 1.0;
	if (material == 0) {
		// Cobbles, worn and patched; flagstones in Tuscany and Rome, lava stone in the south.
		float street = style == 3 || style == 4 ? 15.0 : (style == 5 ? 16.0 : 5.0);
		color *= mix(vec3(1.0), grain(street, style == 1 || style == 2 ? 0.3 : 0.45), 0.8) * (0.9 + 0.2 * broad.g);
	} else if (material == 1) {
		// Paving: stone setts, or brick laid herringbone.
		// Squares of stone: flagstones in Tuscany, travertine in Rome, lava stone in the south.
		float setts = style == 3 ? 15.0 : (style == 4 || style == 6 ? 10.0 : (style == 5 ? 16.0 : 5.0));
		color *= mark.w > 0.5 ? mix(vec3(1.0), grain(8.0, 0.34), 0.9) : mix(vec3(1.0), grain(setts, 0.5), 0.7);
		color *= 0.94 + 0.12 * broad.r;
	} else if (material == 2) {
		// A field: sown in furrows, a meadow, rows of vines or an olive grove. No hedge: it ends where its
		// neighbor's color begins, a little worn along the edge.
		vec3 soil = mix(vec3(1.0), grain(6.0, 0.6), 0.7);
		vec3 sward = mix(vec3(1.0), grain(7.0, 0.7), 0.8);
		float furrow = smoothstep(0.2, 0.8, abs(fract(UV.x) - 0.5) * 2.0);
		if (mark.w < 0.5) {
			color *= mix(soil, sward, 0.5) * mix(1.0, 0.9 + 0.18 * furrow, shown);
		} else if (mark.w < 1.5) {
			color *= sward * (0.9 + 0.2 * broad.b);
		} else if (mark.w < 2.5) {
			float row = step(0.45, fract(UV.x * 0.5)) * step(0.3, fract(UV.y * 0.7 + floor(UV.x * 0.5) * 0.37));
			color = mix(color * soil, vec3(0.1, 0.17, 0.05) * sward, row * mix(0.45, 0.85, shown));
		} else {
			vec2 tree = UV * 0.3;
			vec2 spot = fract(tree) - 0.5 + 0.3 * (texture(noise_map, floor(tree) / 37.0).rg - 0.5);
			float crown = 1.0 - smoothstep(0.16, 0.3, length(spot));
			color = mix(color * soil, vec3(0.09, 0.14, 0.06) * sward, crown * mix(0.5, 0.9, shown));
		}
		color *= 0.82 + 0.36 * broad.r;
		color *= 1.0 - 0.14 * (1.0 - smoothstep(0.0, 0.01, mark.x));
		alpha = 0.95;
	} else if (material == 3) {
		color *= mix(vec3(1.0), grain(7.0, 0.5), 0.8);
	} else if (material == 4) {
		// A road of trodden earth, part of the ground (the user, 15 November: roads "shiny ... artificial", to be
		// "soil roads as part of the ground"): worn into two ruts, its verges ragged and thinning into what grows
		// beside it. CUSTOM0.y is where a point is across it (1 at its edges).
		float across_road = abs(mark.y);
		float ragged = across_road + 0.35 * (texture(noise_map, map_xz / (unit * 0.3)).b - 0.5);
		float rut = 1.0 - smoothstep(0.05, 0.14, abs(across_road - 0.36));
		color *= mix(vec3(1.0), grain(6.0, 0.35), 0.9) * (0.84 + 0.32 * broad.g);
		color *= 1.0 - 0.16 * rut * shown;
		alpha = 0.88 * (1.0 - smoothstep(0.42, 0.95, ragged));
	} else if (material == 6) {
		// A canal's water (Milan's moat), still and green-brown, rippling a little.
		color *= 0.85 + 0.3 * texture(noise_map, map_xz / (unit * 0.2)).g;
	} else {
		// The town's own earth: trodden bare where it is walked, green where it is left.
		float green = smoothstep(0.35, 0.65, mark.w + 0.5 * (broad.r - 0.5));
		vec3 bare = color * mix(vec3(1.0), grain(6.0, 0.5), 0.85);
		vec3 grown = vec3(0.13, 0.17, 0.055) * mix(vec3(1.0), grain(7.0, 0.6), 0.8);
		color = mix(bare, grown, green) * (0.9 + 0.2 * broad.b);
	}
	// Lit as the terrain is.
	float e = max(height_cell, length(fwidth(map_xz)));
	float lod = log2(e / height_cell);
	float hx = ground_metres(map_xz + vec2(e, 0.0), lod) - ground_metres(map_xz - vec2(e, 0.0), lod);
	float hz = ground_metres(map_xz + vec2(0.0, e), lod) - ground_metres(map_xz - vec2(0.0, e), lod);
	vec3 n = normalize(vec3(-hx * shade_relief, 2.0 * e, -hz * shade_relief));
	float sun = clamp((dot(n, normalize(SUN)) + 0.2) / 1.2, 0.0, 1.0);
	color *= 0.5 + 0.62 * sun;
	// On the land only; but Venice's islands stand in its lagoon.
	float shore = (texture(coast_map, map_uv(map_xz)).r * 255.0 - 128.0) / 8.0;
	if (style != 6) {
		alpha *= smoothstep(-0.5, 0.5, shore / max(fwidth(shore), 1e-4));
	}
	ALBEDO = color;
	ALPHA = alpha * mark.z * fade;
}
