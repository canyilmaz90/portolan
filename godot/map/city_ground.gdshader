// The ground a port city has made (settlements.gd, from crates/mapmesh's city): the fields of its country, each
// against its neighbors with nothing between them but their colors, its own earth from the water to a little past its walls, its
// streets' cobbles, its paved squares, its courtyards' grass and its roads. Each face has its color and, in the
// color's alpha, what it is; each point how far it is from its field's edge (CUSTOM0.x), how much of it shows
// (CUSTOM0.z: the farmed land's edges fade into the wild) and its mark (CUSTOM0.w: a field sown, meadow or vines (an olive grove's trees stand);
// how green the town's earth is; paving of stone or of brick). Each kind takes its grain from a photograph of the
// real thing (`surfaces`: the city's, shared with city.gdshader), tinted by the face's color. A field's color is
// its crop's own (from a photograph of farmland), pulled a little toward the land under it (land_color.gdshaderinc,
// as the terrain draws it), and goes to the land's where the farmland thins, so fields fade into the plain around
// them. Laid on the terrain's
// ground and lit as it is; the ground never hides it, and what stands keeps it off through the stencil.
shader_type spatial;
render_mode unshaded, cull_disabled, fog_disabled, depth_test_disabled, blend_mix;
stencil_mode read, compare_not_equal, 2;

#include "res://map/land_color.gdshaderinc"
#include "res://map/behind.gdshaderinc"
#include "res://map/coast.gdshaderinc"

uniform sampler2DArray surfaces : source_color, filter_linear_mipmap_anisotropic, repeat_enable;
uniform float fade = 1.0;
// Map pixels to one of the city's own measure (the size it is drawn at).
uniform float unit = 1.7;
// The flat maps' water, shore ink, vellum and period road tones (matching sea.gdshader and river.gdshader).
uniform vec3 flat_coastal : source_color = vec3(0.5, 0.68, 0.71);
uniform vec3 coast_color : source_color = vec3(0.3, 0.22, 0.14);
uniform vec3 vellum : source_color = vec3(0.92, 0.86, 0.72);
uniform vec3 flat_road : source_color = vec3(0.91, 0.84, 0.69);
uniform vec3 flat_road_edge : source_color = vec3(0.32, 0.21, 0.13);
// The town's region (crates/mapmesh's Site::style): Tuscany's and Rome's streets of flagstones, the south's of dark
// lava stone, the rest of cobbles.
instance uniform int style = 1;

varying vec2 map_xz;
varying vec3 base;
varying float made_of;
varying vec4 mark;
// A way's: how much of the strip drawn is the way laid (1, or less where it is drawn wider than laid, a pixel across
// far off), and how many screen pixels across it is laid.
varying float coverage;
varying float way_px;
// Map pixels a screen pixel spans at a way, to fade the lesser ways out as the camera rises.
varying float map_px;

const vec3 SUN = vec3(-0.55, 0.68, -0.48);
// The plain the crops' colors are set against (crates/mapmesh's country REFERENCE): the Po plain's open ground as it
// looks lit flat. Where the plain is lighter or darker, warmer or greener than this, its fields are a little
// (PLAIN_PULL, in proportion) too, so the farmland keeps its region's cast.
const vec3 PLAIN_LOOK = vec3(0.37, 0.39, 0.235);
const float PLAIN_PULL = 0.35;
// land_light() on level ground.
const float FLAT_LIGHT = 0.865;

// A surface's grain at this point, around 1.
vec3 grain(float layer, float size) {
	return texture(surfaces, vec3(map_xz / (unit * size), layer)).rgb * 2.0;
}

// How a value `f` changes across the map here (its gradient in map x and z), from its change across the screen.
vec2 map_gradient(float f) {
	vec2 dx = dFdx(map_xz);
	vec2 dy = dFdy(map_xz);
	float det = dx.x * dy.y - dx.y * dy.x;
	if (abs(det) < 1e-14) {
		return vec2(0.0);
	}
	float fx = dFdx(f);
	float fy = dFdy(f);
	return vec2(fx * dy.y - fy * dx.y, fy * dx.x - fx * dy.x) / det;
}

vec2 unit_or_zero(vec2 v) {
	float l = length(v);
	return l > 1e-9 ? v / l : vec2(0.0);
}

// A grain's light, with a little of its own hue.
vec3 grey_most(vec3 g) {
	return mix(vec3(dot(g, vec3(0.2126, 0.7152, 0.0722))), g, 0.2);
}

void vertex() {
	map_xz = VERTEX.xz;
	base = COLOR.rgb;
	made_of = COLOR.a;
	mark = CUSTOM0;
	coverage = 1.0;
	way_px = 100.0;
	map_px = 0.0;
	// A way (crates/mapmesh's lay_way: NORMAL the way out from its middle to this side, UV.x how far): one finer than
	// a pixel or two is drawn that wide (a great road a little wider) and as faint as it is fine, so far off it reads
	// as a soft continuous line, not broken into dashes.
	if (int(COLOR.a * 10.0 + 0.5) == 4 && length(NORMAL.xz) > 0.5) {
		vec2 middle = VERTEX.xz - NORMAL.xz * UV.x;
		vec4 seen = MODELVIEW_MATRIX * vec4(VERTEX.x, ground_height(VERTEX.xz, 0.0), VERTEX.z, 1.0);
		// (The projection's y is flipped: its scale's sign is not ours.)
		float per_px = max(-seen.z, 1e-3) * 2.0 / (abs(PROJECTION_MATRIX[1][1]) * VIEWPORT_SIZE.y);
		float least = CUSTOM0.w < 0.5 ? 1.5 : (CUSTOM0.w < 1.5 ? 1.2 : 1.0);
		// Past where its rank has faded out (the fragment's `fades`), none of it is drawn.
		float gone = CUSTOM0.w < 0.5 ? 0.2 : (CUSTOM0.w < 1.5 ? 0.08 : (CUSTOM0.w < 2.5 ? 0.025 : (CUSTOM0.w < 3.5 ? 0.012 : 0.006)));
		float drawn = per_px > gone ? 0.0 : max(UV.x, least * per_px);
		VERTEX.xz = middle + NORMAL.xz * drawn;
		map_xz = VERTEX.xz;
		coverage = UV.x / max(drawn, 1e-6);
		way_px = UV.x / per_px;
		map_px = per_px;
	}
	VERTEX.y = ground_height(VERTEX.xz, 0.0);
}

void fragment() {
	if (behind_ground(SCREEN_UV, VERTEX, INV_PROJECTION_MATRIX)) {
		discard;
	}
	int material = int(made_of * 10.0 + 0.5);
	bool flat_map = map_mode != MODE_TERRAIN;
	vec2 span = fwidth(UV);
	float shown = 1.0 - smoothstep(0.3, 0.8, max(span.x, span.y));
	float lit = -1.0;
	float sun_at = 0.0;
	float footprint = length(fwidth(map_xz));
	vec4 broad = texture(noise_map, map_xz / (unit * 1.7));
	vec3 color = base;
	float alpha = 1.0;
	if (flat_map) {
		// On the flat maps, keep only roads and canals/moats (plus Venice's islands over the lagoon): no terrain
		// fields, grass, earth or country shadows showing through the political/resource wash.
		if (material == 2 || material == 3 || material == 7) {
			discard;
		} else if (material == 0 || material == 1 || material == 5) {
			if (style != 6) {
				discard;
			}
			// Venice's islands on the flat lagoon: warm vellum-ochre islands matching the parchment.
			color = mix(vellum, vec3(0.70, 0.58, 0.42), material == 5 ? 0.28 : 0.36) * (0.95 + 0.08 * broad.g);
		} else if (material == 4) {
			// Period map roads: cream-ochre track cased in sepia ink, fading smoothly by rank.
			float rank = mark.w;
			if (rank > 3.5) {
				discard;
			}
			float across_road = abs(mark.y);
			float near = smoothstep(2.0, 7.0, way_px);
			float edge = smoothstep(0.46, 0.78, across_road) * near;
			color = mix(mix(flat_road_edge, flat_road, 0.35), mix(flat_road, flat_road_edge, edge * 0.82), near);
			color *= 0.94 + 0.12 * broad.g;
			float verge = 1.0 - smoothstep(0.6, 0.98, across_road);
			float tent = clamp(1.0 - across_road, 0.0, 1.0);
			int r = int(rank + 0.5);
			vec3 fades = r == 0 ? vec3(0.85, 0.07, 0.2) : (r == 1 ? vec3(0.6, 0.03, 0.08) : (r == 2 ? vec3(0.42, 0.012, 0.025)
				: vec3(0.26, 0.005, 0.012)));
			float seen = max(coverage, fades.x) * (1.0 - smoothstep(fades.y, fades.z, map_px));
			alpha = (0.88 - 0.12 * rank) * mix(tent, verge, near) * seen;
		} else if (material == 6) {
			// Canals, moats and brooks in the flat sea's coastal water with a soft ink-brown bank line.
			float across_stream = abs(mark.y);
			float bank = smoothstep(0.65, 0.95, across_stream);
			color = mix(flat_coastal, coast_color, bank * 0.45);
			alpha *= 1.0 - smoothstep(0.85, 1.0, across_stream);
		}
	} else {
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
		// A field: sown in furrows, a meadow (an olive grove's too, its trees standing on it) or rows of vines. It ends where its
		// neighbor's color begins; the hedges along some borders are strips of grass (material 3) laid over them.
		// Its color is its crop's (as it looks over PLAIN_LOOK lit flat: straw-gold, tan, earth light to dark, pale
		// to deep green), pulled a little toward the plain under it, then lit, hazed and dressed as the terrain is.
		// Where the farmland thins it eases into the plain's own color, so the last fields melt into the land.
		// (Its color comes linear, as every color the town gives; PLAIN_LOOK is reckoned as it looks.)
		vec3 plain = land_ground(map_xz, footprint);
		vec3 plain_ref = pow(PLAIN_LOOK, vec3(2.2)) / FLAT_LIGHT;
		vec3 crop = color / FLAT_LIGHT * pow(clamp(plain / plain_ref, vec3(0.25), vec3(4.0)), vec3(PLAIN_PULL));
		// (A country field's mark.z is how deep in the farmed land it lies: 0 at its ragged edge, 1 well in; a town's
		// garden's is 1. It shows from 0 to 0.45, its color its crop's from 0.1 to 1.)
		// (Its crop's colour is June's; the season turns it: shoots, plough, gold or stubble, the plough again.)
		int crop_kind = mark.w > 1.5 ? 2 : (mark.w > 0.5 || floor(mark.y + 0.001) < 1.5 ? (crop.g > crop.r * 1.05 ? 3 : 4)
			: (floor(mark.y + 0.001) > 2.5 ? (crop.g > crop.r ? 1 : 0) : 2));
		crop = season_crop(crop, crop_kind, fract(mark.y));
		color = mix(plain, crop, smoothstep(0.1, 1.0, mark.z));
		lit = land_light(map_xz, footprint, sun_at);
		// The grain of the earth and the sward in their light only, nearly: their own browns and greens would turn
		// ripe wheat to rust; the crop's hue is its own. Even inside, as a field is from above (its light strays by
		// some 5%), with fine furrows up close.
		vec3 earth_grain = mix(vec3(1.0), grey_most(grain(6.0, 0.6)), 0.45);
		vec3 sward = mix(vec3(1.0), grey_most(grain(7.0, 0.7)), 0.5);
		// Its surface (crates/mapmesh's Crop::surface: 0 rough grass, 1 a mown meadow, 2 bare or low, 3 standing
		// corn) and a number of its own; how far in from its edge (exact across the band inside it, 1 where unknown).
		float surface = floor(mark.y + 0.001);
		float own = fract(mark.y);
		float edge = mark.x;
		vec2 sun_way = normalize(SUN.xz);
		// Across its furrows, and in from its edge, on the map.
		vec2 across = unit_or_zero(map_gradient(UV.x));
		vec2 inward = edge < 0.029 ? unit_or_zero(map_gradient(edge)) : vec2(0.0);
		// Uneven inside: damp and dry, thick and thin patches of its own, some 0.4 across, +-5%.
		float patches = texture(noise_map, map_xz / (unit * 0.42) + vec2(own * 7.31, own * 3.17)).g;
		color *= 0.95 + 0.1 * patches;
		// Its headland, where the plough turned: a strip along the sides its furrows end on, its furrows across.
		float ends = 1.0 - abs(dot(inward, across));
		float headland = (surface > 1.5 && mark.w < 0.5) ? (1.0 - smoothstep(0.012 + 0.012 * own, 0.016 + 0.012 * own, edge)) * smoothstep(0.55, 0.85, ends) * step(0.001, length(inward)) : 0.0;
		float rows = mix(UV.x, UV.y, step(0.5, headland));
		vec2 rows_across = headland > 0.5 ? vec2(-across.y, across.x) : across;
		if (mark.w < 0.5) {
			// Furrows (drill rows in the corn, coarse ridges in ploughland): each ridge's flank toward the sun lit and
			// the other shaded, strongly where they run across the sun, faintly where they run with it.
			float facing = dot(rows_across, sun_way);
			float ridge = sin(TAU * rows) * (0.015 + 0.075 * abs(facing)) * sign(facing);
			float strength = surface > 2.5 ? 0.6 : (surface > 1.5 ? 1.0 : 0.8);
			ridge *= ridge > 0.0 ? 0.8 : 1.0;
			color *= mix(earth_grain, sward, 0.5) * mix(1.0, 1.0 + ridge * strength, shown);
			color *= 1.0 + 0.05 * headland;
		} else if (mark.w < 1.5) {
			color *= sward * (0.95 + 0.1 * broad.b);
			// A meadow mown in broad strips, light and dark as the scythe laid the swathes.
			if (surface > 0.5 && surface < 1.5) {
				vec2 swathe = fwidth(UV / 3.0);
				float swathes = 1.0 - smoothstep(0.3, 0.8, max(swathe.x, swathe.y));
				color *= 1.0 + 0.04 * clamp(sin(TAU * UV.x / 3.0) * 3.0, -1.0, 1.0) * swathes;
			}
		} else {
			// Vines in continuous rows over their earth, wandering a little, now and then thinning where a plant
			// failed; the side of each row toward the sun lit, the other in its shade. Not a hatch of dashes: a
			// row runs as a low leafy band, however little of it the eye catches from above.
			float u = UV.x * 0.7 + 0.1 * (texture(noise_map, vec2(UV.y * 0.013, own)).r - 0.5)
				+ 0.05 * (texture(noise_map, vec2(UV.y * 0.031, own + 3.7)).g - 0.5);
			float off_row = fract(u) - 0.5;
			float wide = 0.07 + 0.05 * texture(noise_map, vec2(UV.y * 0.02, own + 1.3)).b;
			float row = 1.0 - smoothstep(wide, wide * 2.2, abs(off_row));
			float thin = texture(noise_map, vec2(UV.y * 0.05, floor(u) * 0.173 + own)).g;
			row *= mix(0.6, 1.0, smoothstep(0.02, 0.24, thin));
			float lit_side = clamp(off_row * 4.0 * dot(across, sun_way), -1.0, 1.0);
			// (Bare canes grey brown from November to March, the leaves russet in October: the woods' colour.)
			float foliage = season_foliage();
			vec3 leaves = mix(vec3(0.17, 0.14, 0.1), vec3(0.1, 0.17, 0.05) * pow(season_leaf(), vec3(2.2)), foliage) * sward * (1.0 + 0.35 * lit_side)
				* (0.85 + 0.3 * texture(noise_map, vec2(UV.y * 0.09, own + 5.1)).r);
			float shade_beside = (1.0 - smoothstep(0.16, 0.26, abs(off_row))) * step(0.0, -off_row * dot(across, sun_way));
			color *= earth_grain * (1.0 - 0.15 * shade_beside * shown);
			color = mix(color, leaves, row * mix(0.2, 0.6, shown) * mix(0.6, 1.0, foliage));
		}
		// Standing corn has height: its edge toward the sun lit, the edge away from it in its own shade.
		if (surface > 2.5 && length(inward) > 0.5) {
			float facing = dot(-inward, sun_way);
			float rim = 1.0 - smoothstep(0.002, 0.007, edge);
			color *= 1.0 + rim * (0.08 * max(facing, 0.0) - 0.12 * max(-facing, 0.0));
		}
		color *= 0.97 + 0.06 * broad.r;
		// Its edge feathered into the border beside it, a hand's breadth.
		alpha = smoothstep(0.0, 0.45, mark.z) * smoothstep(0.0, 0.005, edge);
	} else if (material == 3) {
		color *= mix(vec3(1.0), grain(7.0, 0.5), 0.8);
		// A country's border (crates/mapmesh's country: mark.y 1 a hedge, 2 a bank's scrub, 3 a margin; mark.w from -1
		// to 1 across it). A hedge stands, a mass of crowns: lumpy at its edges, lit on its sunny side and dark on the
		// other, as a row of round crowns is seen from above. A margin of grass and weeds feathers into its fields.
		if (mark.y > 0.5) {
			float w = abs(mark.w);
			float lumps = texture(noise_map, map_xz / (unit * 0.045)).r;
			if (mark.y < 2.5) {
				vec2 out_way = unit_or_zero(map_gradient(mark.w)) * mark.w;
				vec2 bump = (vec2(texture(noise_map, map_xz / (unit * 0.03)).g, lumps) - 0.5) * 0.9;
				vec3 n = normalize(vec3(out_way.x + bump.x, sqrt(max(1.0 - w * w, 0.0)) * 1.1 + 0.15, out_way.y + bump.y));
				color *= 0.5 + 0.8 * max(dot(n, normalize(SUN)), 0.0);
				alpha = 1.0 - smoothstep(0.72, 1.0, w + 0.5 * (lumps - 0.5));
			} else {
				alpha = 1.0 - smoothstep(0.3, 1.0, w + 0.35 * (lumps - 0.5));
			}
		}
	} else if (material == 7) {
		// A shadow on the ground, of a hedge or a tree: soft to its edges (mark.x 1 in its middle, 0 at its rim; mark.w
		// from -1 to 1 across a strip), as dark as mark.z. A tree's (mark.y 1) goes as its tree does, past some 12
		// units off (settlements.gd's TREES_SEEN_TO).
		float soft = clamp(mark.x - abs(mark.w), 0.0, 1.0);
		alpha = smoothstep(0.0, 0.5, soft);
		if (mark.y > 0.5) {
			alpha *= 1.0 - smoothstep(9.0, 12.0, length(VERTEX));
		}
	} else if (material == 4) {
		// A way of trodden earth, part of the ground (the user, 15 November: roads "shiny ... artificial", to be
		// "soil roads as part of the ground"): the land's soil bared and beaten, warmer and paler than what grows
		// beside it, as the dirt roads of Lorenzetti's countryside and the strade bianche are seen from above; its
		// earth by rank (CUSTOM0.w: 0 a great road, beaten pale and dusty, to 4 a footpath, little more than the
		// ground trodden); a road's two ruts, a track's; its verges ragged and thinning into what grows beside it, the
		// lesser the more, a footpath faint. CUSTOM0.y is where a point is across it (1 at its edges). Far off, finer
		// than the eye, it is a soft line of its earth (`coverage`), as a map draws a road wider than it is: a great
		// road still a pale thread across the plain, a footpath gone.
		float rank = mark.w;
		float across_road = abs(mark.y);
		float near = smoothstep(2.0, 7.0, way_px);
		vec3 soil_under = land_ground(map_xz, footprint) * vec3(1.0, 0.95, 0.85);
		color = mix(soil_under, color, mix(0.85, 0.72, near));
		lit = land_light(map_xz, footprint, sun_at);
		float ragged = across_road + (0.3 + 0.06 * rank) * near * (texture(noise_map, map_xz / (unit * 0.3)).b - 0.5);
		float rut = rank < 3.5 ? 1.0 - smoothstep(0.05, 0.14, abs(across_road - 0.36)) : 0.0;
		color *= mix(vec3(1.0), grain(6.0, 0.35), 0.6 * near) * (0.86 + 0.2 * broad.g);
		color *= 1.0 - 0.14 * rut * near;
		// Across it: up close its verges ragged; finer than a few pixels a tent from its middle, which falls on the
		// screen's pixels evenly however the line lies, so a thin way never beads into dashes.
		float verge = 1.0 - smoothstep(mix(0.45, 0.42, near), 0.95, ragged);
		float tent = clamp(1.0 - across_road, 0.0, 1.0);
		// How much of a way finer than a pixel still shows, by rank, as the camera rises: a great road a pale thread
		// across the plain from high up, a road from a province's height, a lane from a county's, a track and a
		// footpath only near.
		int r = int(rank + 0.5);
		vec3 fades = r == 0 ? vec3(0.85, 0.07, 0.2) : (r == 1 ? vec3(0.6, 0.03, 0.08) : (r == 2 ? vec3(0.42, 0.012, 0.025)
			: (r == 3 ? vec3(0.3, 0.005, 0.012) : vec3(0.2, 0.0025, 0.006))));
		float seen = max(coverage, fades.x) * (1.0 - smoothstep(fades.y, fades.z, map_px));
		alpha = (0.95 - 0.08 * rank) * mix(tent, verge, near) * seen;
	} else if (material == 6) {
		// A canal's or brook's water: matching the rivers' shallow-to-coastal water with gentle ripples;
		// a natural brook (mark.w > 0.5) is narrower with ragged, soft mossy/earthy banks.
		float across_stream = abs(mark.y);
		float ripple = texture(noise_map, map_xz / (unit * 0.16)).g;
		color *= 0.88 + 0.24 * ripple;
		if (mark.w > 0.5) {
			float bank = texture(noise_map, map_xz / (unit * 0.09)).r;
			float edge = across_stream + 0.28 * (bank - 0.5);
			vec3 bank_tint = land_ground(map_xz, footprint) * vec3(0.75, 0.82, 0.68);
			color = mix(color, bank_tint, smoothstep(0.45, 0.92, edge) * 0.55);
			alpha *= 1.0 - smoothstep(0.65, 1.0, edge);
		} else {
			color = mix(color, color * vec3(1.12, 1.1, 1.0), smoothstep(0.5, 0.95, across_stream) * 0.4);
			alpha *= 1.0 - smoothstep(0.86, 1.0, across_stream);
		}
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
		color *= lit >= 0.0 ? lit : 0.5 + 0.62 * sun;
		if (material == 2 || material == 4) {
			// A field or a way is dressed as the land it lies on is: what its county's occupier, the player's pick and an
			// army's reach do to it.
			color = dress_land(map_xz, color, sun_at, footprint);
		}
	}
	// On the land only; but Venice's islands stand in its lagoon.
	float shore = coast_dist(map_xz, map_size, footprint);
	if (style != 6) {
		alpha *= smoothstep(-0.5, 0.5, shore / max(fwidth(shore), 1e-4));
	}
	ALBEDO = flat_map ? color : land_haze(color, VERTEX, CAMERA_POSITION_WORLD.y);
	ALPHA = alpha * (material == 2 && !flat_map ? 1.0 : mark.z) * fade;
}
