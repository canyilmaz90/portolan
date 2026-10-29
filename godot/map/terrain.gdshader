// The ground in the terrain and political modes. Heights from the height map. The land's colors from space (Blue
// Marble), graded toward a painted palette: warmer and less green. Land cover on top: forests as a canopy of crowns
// with their shade, fields as a patchwork of strips, rock on steep slopes, sand where the land is bare, and snow above
// a snowline that falls with latitude. Lit softly from the north-west, with valleys in shadow and ridges catching the
// light (ambient occlusion from the heights' mips). Water by depth, with waves and foam at the shore; a beach
// along low coasts. Haze with distance when the camera tilts. Each pattern fades into its average once it's finer
// than a few screen pixels (footprint: map pixels a screen pixel). In the political mode the land is painted in its
// holders' colors, with its light and shade. Each instance is one square chunk of a unit grid mesh (terrain.gd);
// its skirt vertices (y = -1) hang below the edge to hide cracks between chunks of different detail.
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
// For the political mode: the county image, a county's number a pixel (low byte, high byte).
uniform sampler2D county_ids : filter_nearest, repeat_enable;
uniform vec3 pale : source_color = vec3(0.93, 0.91, 0.86);
// The spacing of the stripes on occupied land, in map pixels (set as the camera moves).
uniform float stripe_period = 4.0;
// Resource n's color at (n, 0), for the resources mode.
uniform sampler2D resource_colors : source_color, filter_nearest;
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

// Fields: blocks of land on a jittered grid, each laid out along its own direction in rows of rectangular fields
// (a row's fields offset from the next row's, as bricks), each field a little lighter or darker, yellower or greener,
// some left as pasture; hedges and tracks between them. A tone to multiply the ground by.
vec3 fields(vec2 xz, float footprint) {
	vec2 p = xz * 1.1;
	vec2 base = floor(p - 0.5);
	float best = 1e9;
	float second = 1e9;
	vec2 block = vec2(0.0);
	for (int j = 0; j < 2; j++) {
		for (int i = 0; i < 2; i++) {
			vec2 cell = base + vec2(float(i), float(j));
			vec2 d = p - cell - 0.15 - 0.7 * hash2(cell);
			float d2 = dot(d, d);
			if (d2 < best) {
				second = best;
				best = d2;
				block = cell;
			} else {
				second = min(second, d2);
			}
		}
	}
	float angle = hash(block + vec2(13.0, 29.0)) * PI;
	vec2 q = mat2(vec2(cos(angle), -sin(angle)), vec2(sin(angle), cos(angle))) * xz;
	vec2 size = vec2(0.16, 0.07) * (0.75 + 0.5 * hash2(block + vec2(41.0, 5.0)));
	float row = floor(q.y / size.y);
	q.x += hash(vec2(row, block.x * 31.0 + block.y)) * size.x;
	vec2 field = vec2(floor(q.x / size.x), row);
	vec2 inside = fract(q / size) * size;
	float to_edge = min(min(inside.x, size.x - inside.x), min(inside.y, size.y - inside.y));
	float width = max(0.006, 0.6 * footprint);
	float hedge = max(1.0 - smoothstep(0.0, width, to_edge), 1.0 - smoothstep(0.0, 0.03, sqrt(second) - sqrt(best)));
	float tone = hash(field + block * 97.0);
	vec3 toward = tone < 0.28 ? vec3(1.18, 1.1, 0.76) : (tone < 0.55 ? vec3(0.86, 0.97, 0.78) : (tone < 0.8 ? vec3(1.05, 0.95, 0.82) : vec3(0.82, 0.8, 0.7)));
	return mix(vec3(1.0), toward, 0.5 + 0.4 * fract(tone * 7.3)) * (1.0 - 0.16 * hedge);
}

// A county's color in the political mode: its holder's, a subject paler, the selected nation and its subjects lit,
// the selected province lit, the hovered one a little.
vec3 county_color(int county) {
	int holder = holder_of(county);
	vec3 color = color_of(holder);
	if (overlord_of(holder) != 0) {
		color = mix(color, pale, 0.42);
	}
	if (selected_nation != 0 && under(holder, selected_nation)) {
		color = mix(color, vec3(1.0, 0.97, 0.89), 0.2);
	}
	int province = province_of(county);
	if (province != 0 && province == selected_province) {
		color = mix(color, vec3(1.0, 0.96, 0.85), 0.22);
	} else if (province != 0 && province == hovered_province) {
		color = mix(color, vec3(1.0, 0.96, 0.86), 0.1);
	}
	return color;
}

// The political colors at a point: the four nearest pixels' counties' colors, blended over a screen pixel where they
// differ, so edges stay crisp up close and soft from afar.
vec3 political(vec2 xz, float footprint) {
	vec2 p = xz - 0.5;
	vec2 base = floor(p);
	vec2 f = p - base;
	float w = clamp(0.5 * footprint, 0.02, 0.5);
	vec2 t = smoothstep(0.5 - w, 0.5 + w, f);
	ivec2 size = textureSize(county_ids, 0);
	vec3 c[4];
	for (int k = 0; k < 4; k++) {
		ivec2 at = ivec2(base) + ivec2(k % 2, k / 2);
		at = ivec2((at.x % size.x + size.x) % size.x, clamp(at.y, 0, size.y - 1));
		vec2 rg = texelFetch(county_ids, at, 0).rg;
		int county = pair(rg);
		c[k] = county == 0 ? stateless_color : county_color(county);
	}
	return mix(mix(c[0], c[1], t.x), mix(c[2], c[3], t.x), t.y);
}

void fragment() {
	vec2 uv = map_uv(map_xz);
	float footprint = length(fwidth(map_xz));
	float d = (texture(coast_map, uv).r * 255.0 - 128.0) / 8.0;
	float edge = max(fwidth(d), 1e-4);
	float land = smoothstep(-edge, edge, d);

	// Light: a normal from the heights, exaggerated for shading; a little finer relief from noise where the land is
	// rough; valleys darker than the ground around them, ridges lighter.
	float e = max(1.0, footprint);
	float lod = log2(e);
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
	float around = 0.5 * (ground_metres(map_xz, lod + 3.0) + ground_metres(map_xz, lod + 5.0));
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

	// Fields where crops grow, up close.
	float near_fields = 1.0 - smoothstep(0.04, 0.09, footprint);
	if (near_fields > 0.0 && c.b > 0.05) {
		float farmed = smoothstep(0.15, 0.45, c.b + 0.3 * (broad.a - 0.5));
		base *= mix(vec3(1.0), fields(map_xz, footprint), farmed * near_fields);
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
	// The canopy keeps its own light: its crowns are lit already, so the ground's light reaches it only in part.
	float forest_light = mix(light, 1.0, clumps_shown * 0.5);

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
	if (map_mode == MODE_POLITICAL) {
		land_color = political(map_xz, footprint) * (0.58 + 0.42 * sun) * mix(1.0, occlusion, 0.6) * (1.0 - 0.1 * mass);
	}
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
		land_color = mix(land_color, ink, stripe * (map_mode == MODE_POLITICAL ? 0.85 : 0.6));
	}
	// The resources mode: the land greyed, washed in the color of its county's chief resource.
	if (map_mode == MODE_RESOURCES) {
		float grey = dot(land_color, vec3(0.3, 0.59, 0.11));
		int chief = county == 0 ? 0 : chief_resource_of(county);
		vec3 wash = chief == 0 ? vec3(0.62) : texelFetch(resource_colors, ivec2(chief, 0), 0).rgb;
		land_color = mix(vec3(grey), wash * (0.55 + 0.6 * grey), chief == 0 ? 0.2 : 0.62);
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
