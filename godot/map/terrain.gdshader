// The ground in the terrain mode (the political and resources modes are flat maps: world_map.gd). Heights from the
// height map. The land's colors from space (Blue Marble), graded toward a painted palette: warmer and less green. Land
// cover on top: forests as a canopy of crowns with their shade, the open country in soft drifting colors with the grain
// of meadow and earth up close, rock on steep slopes, sand where the land is bare, and snow above a snowline that
// falls with latitude. Lit softly from the north-west, with valleys in shadow and ridges catching the light (ambient
// occlusion from the heights' mips). Water by depth, with waves and foam at the shore; a beach along low coasts. Haze
// with distance when the camera tilts. Each pattern fades into its average once it's finer than a few screen pixels
// (footprint: map pixels a screen pixel). Occupied land is striped in its occupier's color. Each instance is one
// square chunk of a unit grid mesh (terrain.gd); its skirt vertices (y = -1) hang below the edge to hide cracks
// between chunks of different detail.
shader_type spatial;
render_mode unshaded, world_vertex_coords, cull_disabled;

#include "res://map/terrain.gdshaderinc"
#include "res://map/map.gdshaderinc"

uniform sampler2D ground : source_color, filter_linear_mipmap, repeat_enable;
// Red: the land's share under trees; green: the conifers' share of the trees; blue: under crops; alpha: the share
// that isn't bare.
uniform sampler2D cover : filter_linear_mipmap, repeat_enable;
// 255 x sqrt(metres / 6000).
uniform sampler2D depth_map : filter_linear_mipmap, repeat_enable;
// 128 + 8 x the signed distance to the shore in map pixels, positive on land.
uniform sampler2D coast_map : filter_linear_mipmap, repeat_enable;
// Four independent tiling noises, one a channel (MapMeshes.noise), NOISE_PX map pixels across.
uniform sampler2D noise_map : filter_linear_mipmap, repeat_enable;
// Photographs of meadow and of bare earth (the city's surfaces: godot/map/art/city), each around 0.5, for the ground's
// grain up close.
uniform sampler2D meadow : source_color, filter_linear_mipmap_anisotropic, repeat_enable;
uniform sampler2D soil : source_color, filter_linear_mipmap_anisotropic, repeat_enable;
// The county image, a county's number a pixel (low byte, high byte), for occupied land's stripes.
uniform sampler2D county_ids : filter_nearest, repeat_enable;
// The spacing of the stripes on occupied land, in map pixels (set as the camera moves).
uniform float stripe_period = 4.0;
// Height exaggeration for shading only, so relief shows before the ground rises.
uniform float shade_relief = 0.0042;
uniform float lat_top = 84.0;
// The grade of the colors from space: dark land lifted more than light (gain x color^lift), less saturated, warmer.
uniform float lift = 0.75;
uniform float gain = 1.28;
// Greens lose more saturation than warm colors, so deserts and dry plains keep theirs.
uniform float saturation = 0.68;
uniform float warm_saturation = 0.85;
uniform vec3 warmth = vec3(1.08, 1.0, 0.88);
uniform vec3 broadleaf : source_color = vec3(0.29, 0.33, 0.15);
uniform vec3 needleleaf : source_color = vec3(0.17, 0.25, 0.17);
uniform vec3 understory : source_color = vec3(0.08, 0.09, 0.05);
uniform vec3 rock_dark : source_color = vec3(0.33, 0.31, 0.28);
uniform vec3 rock_light : source_color = vec3(0.58, 0.55, 0.5);
uniform vec3 sand : source_color = vec3(0.78, 0.68, 0.5);
uniform vec3 snow : source_color = vec3(0.88, 0.9, 0.94);
uniform vec3 shallow_water : source_color = vec3(0.18, 0.41, 0.47);
uniform vec3 coastal_water : source_color = vec3(0.32, 0.6, 0.58);
uniform vec3 deep_water : source_color = vec3(0.05, 0.16, 0.28);
uniform vec3 haze : source_color = vec3(0.7, 0.76, 0.82);

varying vec2 map_xz;

const vec3 SUN = vec3(-0.55, 0.68, -0.48);
const float NOISE_PX = 48.0;

void vertex() {
	// A chunk's grid spacing in map pixels picks the heights' mip level, so far chunks don't alias.
	float spacing = length(MODEL_MATRIX[0].xyz) / 32.0;
	float lod = max(0.0, log2(spacing));
	bool skirt = VERTEX.y < -0.5;
	VERTEX.y = ground_height(VERTEX.xz, lod) - (skirt ? spacing * 2.0 : 0.0);
	map_xz = VERTEX.xz;
}

// 0 to 1 for a cell of a grid (integer coordinates, any size: an integer hash keeps far cells as random as near ones).
float hash(vec2 cell) {
	uvec2 q = uvec2(ivec2(floor(cell))) * uvec2(1597334673u, 3812015801u);
	uint n = (q.x ^ q.y) * 1597334673u;
	return float(n >> 8u) / 16777216.0;
}

vec2 hash2(vec2 cell) {
	return vec2(hash(cell), hash(cell + vec2(1031.0, 2617.0)));
}

// The four noises at a point, `scale` times finer than the tile.
vec4 noise4(vec2 xz, float scale) {
	return texture(noise_map, xz * scale / NOISE_PX);
}

float latitude(float z) {
	float y_top = 1.25 * log(tan(PI / 4.0 + 0.4 * radians(lat_top)));
	float y = y_top - z / (map_size.x / TAU);
	return degrees(2.5 * atan(exp(0.8 * y)) - 0.625 * PI);
}

// How much of a point a forest covers, 0 to 1: its share of trees, with the edge bent by noise into clumps and
// clearings.
float forest_mass(float trees, vec2 xz) {
	vec4 n = noise4(xz, 10.0);
	float bent = trees + 0.42 * (n.r - 0.5) + 0.22 * (n.g - 0.5);
	return smoothstep(0.32, 0.5, bent);
}

// Tree crowns on a jittered grid, `per_px` a map pixel, each kept with chance `mass` (so a forest thins out at its
// edge); where crowns overlap the nearer the top wins: (cover, how lit, shade cast on what lies below).
vec3 crowns(vec2 xz, float per_px, float mass, float size) {
	vec2 p = xz * per_px;
	vec2 base = floor(p - 0.5);
	float top = -1.0;
	vec3 found = vec3(0.0, 0.5, 0.0);
	for (int j = 0; j < 2; j++) {
		for (int i = 0; i < 2; i++) {
			vec2 cell = base + vec2(float(i), float(j));
			if (hash(cell + vec2(91.0, 7.0)) >= mass * 1.15) {
				continue;
			}
			float r = size * (0.8 + 0.4 * hash(cell + vec2(37.0, 3.0)));
			vec2 d = (p - cell - 0.2 - 0.6 * hash2(cell)) / r;
			float d2 = dot(d, d);
			// Shade falls away from the sun, to the south-east.
			vec2 s = d - vec2(0.45, 0.4);
			found.z = max(found.z, 1.0 - smoothstep(0.55, 1.0, length(s)));
			if (d2 < 1.0) {
				float h = sqrt(1.0 - d2) + 0.4 * hash(cell + vec2(5.0, 11.0));
				if (h > top) {
					top = h;
					vec3 normal = normalize(vec3(d.x, sqrt(1.0 - d2) * 0.8, d.y));
					found.x = 1.0 - smoothstep(0.75, 1.0, sqrt(d2));
					found.y = clamp(dot(normal, normalize(SUN)) * 0.85 + 0.15 * hash(cell + vec2(3.0, 17.0)), 0.0, 1.0);
				}
			}
		}
	}
	return found;
}

// Erosion's pattern, after Clay John's eroded terrain noise: in each cell of a jittered grid, waves whose crests run
// along `down` (the slope's direction), blended over the nine nearest cells: (height -1 to 1, its gradient).
vec3 gullies(vec2 p, vec2 down) {
	vec2 cell = floor(p);
	vec2 f = fract(p);
	vec2 across = vec2(-down.y, down.x);
	vec3 sum = vec3(0.0);
	float weights = 0.0;
	for (int j = -1; j <= 1; j++) {
		for (int i = -1; i <= 1; i++) {
			vec2 o = vec2(float(i), float(j));
			vec2 r = f - o - hash2(cell + o);
			float w = exp(-2.0 * dot(r, r));
			float phase = dot(r, across) * TAU;
			sum += w * vec3(cos(phase), -sin(phase) * across * TAU);
			weights += w;
		}
	}
	return sum / weights;
}

// The open country, up close (the user, 20 November, of the fields drawn here as rows of bricks: "Can we make the
// ground consists of natural continuous colors?"): no pattern, the land's own colors drifting softly, as a
// countryside does seen from a height, between the green of grass and meadow, the ochre of stubble and dry grass and
// the brown of ploughed earth, over a few kilometres and over a few hundred metres. A tone to multiply the ground by,
// `farmed` (0 to 1) as much as the land is farmed.
vec3 country(vec2 xz, float farmed) {
	vec4 wide = noise4(xz, 3.0);
	vec4 mid = noise4(xz, 9.0);
	vec4 near = noise4(xz, 23.0);
	float dry = 0.5 * wide.g + 0.32 * mid.r + 0.18 * near.b;
	float ploughed = 0.55 * mid.a + 0.45 * near.g;
	vec3 tone = mix(vec3(0.86, 1.05, 0.8), vec3(1.17, 1.05, 0.76), smoothstep(0.34, 0.66, dry));
	tone = mix(tone, vec3(1.0, 0.86, 0.72), 0.6 * smoothstep(0.55, 0.78, ploughed));
	// Farmed land a little warmer on the whole than the wild: as much stubble and plough as green.
	tone *= mix(vec3(1.0), vec3(1.08, 1.02, 0.86), farmed);
	return mix(vec3(1.0), tone, 0.45 + 0.4 * farmed);
}

// The ground's grain from photographs of meadow and of bare earth (the city's surfaces), around 1: sampled twice,
// at two sizes and turned, and the two blended by a noise, so no tile repeats; more earth where the land is `bare`.
vec3 grain(vec2 xz, float bare) {
	vec2 a = xz / 0.31;
	vec2 b = mat2(vec2(0.8, 0.6), vec2(-0.6, 0.8)) * xz / 0.53;
	float which = smoothstep(0.3, 0.7, noise4(xz, 14.0).r);
	vec3 sward = mix(texture(meadow, a).rgb, texture(meadow, b).rgb, which);
	vec3 earth = mix(texture(soil, a * 1.4).rgb, texture(soil, b * 1.4).rgb, which);
	vec3 g = 2.0 * mix(sward, earth, bare);
	return mix(vec3(dot(g, vec3(0.3, 0.59, 0.11))), g, 0.45);
}

void fragment() {
	vec2 uv = map_uv(map_xz);
	float footprint = length(fwidth(map_xz));
	float d = (texture(coast_map, uv).r * 255.0 - 128.0) / 8.0;
	float edge = max(fwidth(d), 1e-4);
	float land = smoothstep(-edge, edge, d);

	// Light: a normal from the heights, exaggerated for shading; a little finer relief from noise where the land is
	// rough; valleys darker than the ground around them, ridges lighter.
	float e = max(height_cell, footprint);
	float lod = log2(e / height_cell);
	float hx = ground_metres(map_xz + vec2(e, 0.0), lod) - ground_metres(map_xz - vec2(e, 0.0), lod);
	float hz = ground_metres(map_xz + vec2(0.0, e), lod) - ground_metres(map_xz - vec2(0.0, e), lod);
	float metres = ground_metres(map_xz, lod);
	float grade = length(vec2(hx, hz)) / (2.0 * e);
	float rough = clamp(grade / 250.0, 0.0, 1.0);
	vec4 fine = noise4(map_xz, 24.0);
	// Gullies finer than the heights, running downhill as water cuts them, in two octaves; each also tells how deep
	// in a gully the point lies (snow lingers there, rock shows on the ridges between).
	float fine_shown = 1.0 - smoothstep(0.035, 0.14, footprint);
	float gully = 0.0;
	float steep = smoothstep(0.3, 0.85, rough) * (0.5 + fine.b);
	if (fine_shown * steep > 0.01) {
		vec2 slope = vec2(hx, hz) / (2.0 * e);
		for (int o = 0; o < 2; o++) {
			float scale = o == 0 ? 1.4 : 3.7;
			vec3 g = gullies(map_xz * scale + float(o) * 17.3, normalize(slope + 1e-4));
			float amount = (o == 0 ? 55.0 : 45.0) * steep * fine_shown;
			slope += g.yz * amount * scale;
			gully += g.x * (o == 0 ? 0.65 : 0.35);
		}
		hx = slope.x * 2.0 * e;
		hz = slope.y * 2.0 * e;
		gully *= steep * fine_shown;
	}
	vec3 n = normalize(vec3(-hx * shade_relief, 2.0 * e, -hz * shade_relief));
	float sun = clamp((dot(n, normalize(SUN)) + 0.2) / 1.2, 0.0, 1.0);
	// The ground around, as far off however fine the heights.
	float wide = log2(1.0 / height_cell);
	float around = 0.5 * (ground_metres(map_xz, lod + wide + 3.0) + ground_metres(map_xz, lod + wide + 5.0));
	float occlusion = clamp(1.0 + (metres - around) / 1600.0, 0.66, 1.06);
	float light = (0.38 + 0.66 * sun) * occlusion;

	// The colors from space, graded.
	vec3 base = gain * pow(texture(ground, uv).rgb, vec3(lift));
	float grey = dot(base, vec3(0.2126, 0.7152, 0.0722));
	base = mix(vec3(grey), base, mix(warm_saturation, saturation, smoothstep(-0.02, 0.04, base.g - base.r))) * warmth;
	vec4 c = texture(cover, uv);
	float bare = 1.0 - c.a;
	vec4 broad = noise4(map_xz, 1.5);
	base *= 0.9 + 0.2 * broad.b;

	// The open country's own colors, from a little way off; its grain up close.
	float country_shown = 1.0 - smoothstep(0.08, 0.3, footprint);
	if (country_shown > 0.0) {
		float farmed = smoothstep(0.1, 0.45, c.b + 0.3 * (broad.a - 0.5));
		base *= mix(vec3(1.0), country(map_xz, farmed), country_shown);
	}
	float grain_shown = 1.0 - smoothstep(0.012, 0.035, footprint);
	if (grain_shown > 0.0) {
		base *= mix(vec3(1.0), grain(map_xz, clamp(0.3 * bare + 0.4 * (fine.a - 0.3), 0.0, 1.0)), 0.6 * grain_shown);
	}
	// Sand ripples where the land is bare, up close.
	base *= 1.0 + 0.08 * bare * (noise4(map_xz * vec2(1.0, 3.0), 30.0).r - 0.5) * (1.0 - smoothstep(0.03, 0.08, footprint));

	// Rock on steep slopes, in strata; scree a little below.
	float slope = 1.0 - n.y;
	float rocky = smoothstep(0.32, 0.62, slope + 0.2 * (fine.r - 0.5) + 0.25 * gully) * (1.0 - 0.6 * c.r);
	vec3 rock = mix(rock_dark, rock_light, 0.25 + 0.6 * fine.r * fine.g);
	base = mix(base, rock * mix(vec3(1.0), base / max(grey, 0.05), 0.15), rocky * 0.75);

	// Forests: a canopy far out, crowns with their shade up close; shade cast past the forest's south-east edge.
	float mass = forest_mass(c.r, map_xz);
	float conifers = c.g;
	vec3 tree_color = mix(mix(base, broadleaf, 0.55), needleleaf, conifers * 0.8);
	float groves_shown = 1.0 - smoothstep(0.12, 0.28, footprint);
	float clumps_shown = 1.0 - smoothstep(0.045, 0.12, footprint);
	float crowns_shown = 1.0 - smoothstep(0.012, 0.03, footprint);
	vec3 canopy = tree_color * (0.62 + 0.25 * broad.r);
	if (groves_shown > 0.0 && mass > 0.0) {
		// Far enough that crowns blur, groves still show: clumps of trees with shade between them.
		vec3 grove = crowns(map_xz + 0.61, 2.6, mass, 0.85);
		vec3 groves = mix(understory * 1.4 * (1.0 - 0.3 * grove.z), tree_color * (0.5 + 0.55 * grove.y), grove.x * 0.85 + 0.15);
		canopy = mix(canopy, groves, groves_shown * (1.0 - clumps_shown));
	}
	if (clumps_shown > 0.0 && mass > 0.0) {
		vec3 clump = crowns(map_xz, 9.0, mass, 0.75);
		vec3 lit = tree_color * (0.45 + 0.8 * clump.y);
		vec3 clumped = mix(understory * (1.0 - 0.3 * clump.z), lit, clump.x);
		if (crowns_shown > 0.0) {
			vec3 crown = crowns(map_xz + 0.37, 34.0 + 10.0 * conifers, mass, 0.7 - 0.15 * conifers);
			vec3 hue = mix(vec3(1.0), vec3(1.12, 1.05, 0.8), step(0.7, hash(floor(map_xz * 34.0))));
			vec3 fine_lit = tree_color * hue * (0.5 + 0.8 * crown.y);
			vec3 fine_canopy = mix(clumped * (1.0 - 0.35 * crown.z), fine_lit, crown.x * clump.x + 0.6 * crown.x * (1.0 - clump.x));
			clumped = mix(clumped, fine_canopy, crowns_shown);
		}
		canopy = mix(canopy, clumped, clumps_shown);
	}
	float cast = clamp(forest_mass(texture(cover, map_uv(map_xz - normalize(SUN.xz) * 0.06)).r, map_xz - normalize(SUN.xz) * 0.06) - mass, 0.0, 1.0);
	base *= 1.0 - 0.35 * cast * (1.0 - smoothstep(0.02, 0.06, footprint));
	// The canopy keeps some light of its own (its crowns are lit already), but most of the ground's, so a forested
	// mountain's sides still read.
	float forest_light = mix(light, 1.0, clumps_shown * 0.2);

	// Snow above the snowline (about 4,800 m at the equator, sea level at 70°), first on faces away from the sun.
	float lat = abs(latitude(map_xz.y));
	float snowline = 4800.0 * (1.0 - smoothstep(25.0, 72.0, lat)) + 300.0 * step(lat, 25.0);
	float shaded_face = 300.0 * clamp(-dot(n.xz, normalize(SUN.xz)) * 4.0, -1.0, 1.0);
	float snowy = smoothstep(snowline - 250.0, snowline + 250.0, metres + shaded_face + 500.0 * (fine.g - 0.5) - 500.0 * gully);
	snowy *= 1.0 - smoothstep(0.55, 0.8, slope);

	// A beach where low land meets the sea.
	float beach = (1.0 - smoothstep(0.08, 0.3, d)) * (1.0 - smoothstep(10.0, 60.0, metres)) * (1.0 - rocky);
	base = mix(base, sand * (0.9 + 0.2 * fine.r), beach * 0.7 * (1.0 - smoothstep(0.03, 0.12, footprint)));

	vec3 land_color = mix(base * light, canopy * forest_light, mass);
	land_color = mix(land_color, snow * (0.5 + 0.42 * sun) * mix(1.0, occlusion, 0.5), snowy * 0.92);
	// Occupied land: stripes of the occupier's color, about ten screen pixels apart where the camera looks.
	ivec2 size = textureSize(county_ids, 0);
	ivec2 here = ivec2(floor(map_xz));
	here = ivec2((here.x % size.x + size.x) % size.x, clamp(here.y, 0, size.y - 1));
	int county = pair(texelFetch(county_ids, here, 0).rg);
	int occupier = county == 0 ? 0 : occupier_of(county);
	if (occupier != 0) {
		float band = abs(fract((map_xz.x + map_xz.y) / stripe_period) - 0.5);
		float aa = clamp(footprint / stripe_period, 0.01, 0.5);
		// Where the stripes would shimmer (far off in a tilted view), their average.
		float stripe = mix(1.0 - smoothstep(0.22 - aa, 0.22 + aa, band), 0.44, smoothstep(0.15, 0.4, aa));
		vec3 ink = color_of(occupier) * (0.58 + 0.42 * sun);
		land_color = mix(land_color, ink, stripe * 0.6);
	}
	// What's picked, lit on the land itself: blended between the four nearest pixels of the county image, so its edge
	// is soft, not stepped (water takes the light of the land beside it).
	if (selected_nation != 0 || selected_province != 0 || hovered_province != 0) {
		float own = county == 0 ? 1.0 : picked_light(county);
		vec2 at = map_xz - 0.5;
		ivec2 corner = ivec2(floor(at));
		vec2 f = smoothstep(0.0, 1.0, fract(at));
		vec4 lights;
		for (int i = 0; i < 4; i++) {
			ivec2 p = corner + ivec2(i % 2, i / 2);
			p = ivec2((p.x % size.x + size.x) % size.x, clamp(p.y, 0, size.y - 1));
			int c = pair(texelFetch(county_ids, p, 0).rg);
			lights[i] = c == 0 ? own : picked_light(c);
		}
		float lit = mix(mix(lights.x, lights.y, f.x), mix(lights.z, lights.w, f.x), f.y);
		land_color = land_color * lit + (lit - 1.0) * 0.1;
	}
	// Where the selected army can't march, the land is dimmed and greyed.
	if (county != 0 && reach_of(county) >= 2) {
		float grey = dot(land_color, vec3(0.3, 0.59, 0.11));
		land_color = mix(land_color, vec3(grey) * 0.5, 0.65);
	}

	// Water: lighter in the shallows and along the coast, waves, foam at the shore.
	// The depth a little blurred (its texels are four map pixels), so the shelf's edge is soft.
	float depth_lod = log2(max(footprint / 4.0, 1.0)) + 1.0;
	float depth = max(pow(textureLod(depth_map, uv, depth_lod).r, 2.0) * 6000.0, -d * 25.0);
	vec3 water = mix(shallow_water, deep_water, pow(smoothstep(0.0, 4000.0, depth), 0.6));
	water = mix(water, coastal_water, (1.0 - smoothstep(0.0, 1.2, -d)) * 0.45 * (1.0 - smoothstep(20.0, 200.0, depth)));
	vec2 drift = TIME * vec2(0.004, 0.0025);
	vec4 w1 = texture(noise_map, map_xz * 6.0 / NOISE_PX + drift);
	vec4 w2 = texture(noise_map, map_xz * 15.0 / NOISE_PX - drift * 1.7);
	float waves_shown = 1.0 - smoothstep(0.04, 0.2, footprint);
	vec3 wn = normalize(vec3((w1.r - 0.5) + 0.5 * (w2.g - 0.5), 3.0, (w1.b - 0.5) + 0.5 * (w2.a - 0.5)));
	water *= 0.95 + 0.12 * dot(wn.xz, vec2(0.7, 0.7)) * waves_shown;
	float foam = (1.0 - smoothstep(0.0, 0.12 + footprint, -d)) * (1.0 - smoothstep(0.1, 0.4, footprint)) * (0.6 + 0.4 * w2.r);
	water = mix(water, vec3(0.78, 0.83, 0.8), foam * 0.18 * smoothstep(0.35, 0.65, w2.r + 0.3 * w1.g));

	vec3 color = mix(water, land_color, land);
	// Haze with distance, once the camera tilts enough to see far.
	float far = length(VERTEX) / max(CAMERA_POSITION_WORLD.y, 1.0);
	color = mix(color, haze, smoothstep(1.4, 4.0, far) * 0.55);
	ALBEDO = color;
}
