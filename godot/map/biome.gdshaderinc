// The woods' biomes (P-18, step 4), shared by the trees (forest_place.gdshaderinc: which species stand where) and the
// canopy and its floor (terrain.gdshader). Chosen by climate as the map can tell it without a climate map of its own:
// latitude (the tropics, the boreal north), height, the land's colour from space (summer-dry ground is tawny, wet
// ground green: Blue Marble's), the land cover (how much of it is wooded, how much of the wood conifers) and, for
// the few biomes that are regional (East Asia's bamboo and evergreen laurel woods, the baobab's Africa and India),
// longitude. After the Köppen–Geiger climates (Beck et al. 2018) and the WWF / RESOLVE terrestrial biomes (Olson et
// al. 2001; Dinerstein et al. 2017), read for where each lies, not loaded.

const int TEMPERATE = 0;
const int MEDITERRANEAN = 1;
const int BOREAL = 2;
const int RAINFOREST = 3;
const int SAVANNA = 4;
const int EAST_ASIA = 5;

// How dry the land looks from space (0 green, 1 tawny), from the colour of its ground (linear RGB).
float land_dryness(vec3 ground_rgb) {
	float sum = max(ground_rgb.r + ground_rgb.g + ground_rgb.b, 1e-4);
	return smoothstep(-0.02, 0.07, (ground_rgb.r - ground_rgb.g) / sum);
}

// The biome at a point: its signed latitude and longitude (degrees), height (metres), the colour of its ground
// (linear), its cover (land_color.gdshaderinc's: r wooded, g conifers' share, b crops, a not bare), and `j` (-1 to 1)
// a jitter, so a biome's edge is a band where its stands and the next one's mingle, not a line: the trees pass their
// stand's number, the canopy a fine noise.
int biome_at(float lat, float lon, float metres, vec3 ground_rgb, vec4 cov, float j) {
	lat += 0.35 * j;
	lon += 0.5 * j;
	metres += 60.0 * j;
	float alat = abs(lat);
	float dry = land_dryness(ground_rgb) + 0.07 * j;
	// The tropics (and their mountains up to the cloud forest, which reads as rainforest from above).
	if (alat < 23.5 + 2.5 * (1.0 - dry)) {
		return (dry < 0.5 && cov.r > 0.35) ? RAINFOREST : SAVANNA;
	}
	// The boreal north: Scandinavia, Russia and Siberia, Canada and Alaska.
	if (lat > 60.0 || (lat > 55.0 && lon > 22.0) || (lat > 51.0 && lon > 85.0) || (lat > 50.0 && lon < -55.0)) {
		return BOREAL;
	}
	// East Asia's monsoon woods, south of the boreal.
	if (lon > 98.0 && lon < 148.0 && lat > 18.0 && lat < 42.0) {
		return EAST_ASIA;
	}
	// Summer-dry lands between 30 and 45 degrees: the Mediterranean's own and its kin (California, Chile, the Cape,
	// south-west Australia), below the mountains' cooler woods.
	bool med_band = alat > 28.0 && alat < 45.5 && metres < 1100.0;
	bool europe_med = lat > 34.0 && lat < 44.4 && lon > -10.0 && lon < 45.0 && metres < 750.0;
	if (med_band && (dry > 0.45 || europe_med)) {
		return MEDITERRANEAN;
	}
	// The subtropics' dry woods (Australia's, the Sahel's edge, Mexico's) read as savanna.
	if (alat < 32.0 && dry > 0.6) {
		return SAVANNA;
	}
	return TEMPERATE;
}

// A glade in a wood (0 none, 1 open): rare, a few crowns across, where the land explains it: on a ridge's top
// (thin soil, the herders' and charcoal burners' clearings by the tracks along it) and where the cover itself says
// the wood is thinner (rocky or poor ground). At most one in a cell of 2.5 map pixels, its centre well inside it, so
// one hash finds it; its outline lobed by a broad noise and ragged by `fine_g` (land_color's noise at 24 a map pixel,
// the terrain's `fine.g`). The trees' lattice leaves it open but for a straggler or two (forest_place.gdshaderinc),
// and the terrain shows its grass (terrain.gdshader), so the two agree.
float wood_glade(vec2 xz, float fine_g) {
	const float G = 2.5;
	ivec2 cell = ivec2(floor(xz / G));
	uvec2 q = uvec2(cell) * uvec2(2246822519u, 3266489917u);
	uint n = (q.x ^ (q.y >> 7u) ^ q.y ^ 0x9e3779b9u) * 668265263u;
	n ^= n >> 15u;
	vec4 h = vec4(uvec4(n, n * 747796405u, n * 2891336453u, n * 1103515245u) >> 8u) / 16777216.0;
	vec2 c = (vec2(cell) + 0.3 + 0.4 * h.zw) * G;
	vec2 off = xz - c;
	// (Out early, before any read: beyond any glade's reach, or a cell whose number allows none whatever its land.)
	if (dot(off, off) > 0.09 || h.x > 0.66) {
		return 0.0;
	}
	float h0 = ground_metres(c, 0.0);
	float ridge = smoothstep(15.0, 90.0, h0 - ground_metres(c, 3.0));
	float thin = 1.0 - smoothstep(0.55, 0.9, textureLod(cover, map_uv(c), 0.0).r);
	if (h.x > 0.06 + 0.3 * ridge + 0.3 * thin) {
		return 0.0;
	}
	float r = 0.06 + 0.07 * h.y + 0.03 * ridge;
	vec4 w = textureLod(noise_map, xz * 6.0 / NOISE_PX, 0.0);
	float d = length(off + (w.rg - 0.5) * 0.9 * r) * (0.8 + 0.5 * w.b) + 0.35 * r * (fine_g - 0.5);
	return 1.0 - smoothstep(0.5 * r, r, d);
}

// How much of a year's leaf a deciduous tree carries today at a latitude (land_color.gdshaderinc's FOLIAGE, half a
// year on south of the equator; none shed in the tropics).
float foliage_at(float lat) {
	int a;
	int b;
	float w = season_blend(season_day + (lat < 0.0 ? 182.6 : 0.0), a, b);
	return mix(1.0, mix(FOLIAGE[a], FOLIAGE[b], w), smoothstep(22.0, 30.0, abs(lat)));
}

// The broadleaves' colour today against its summer's at a latitude (season_leaf's, likewise).
vec3 leaf_at(float lat) {
	int a;
	int b;
	float w = season_blend(season_day + (lat < 0.0 ? 182.6 : 0.0), a, b);
	vec3 now = mix(LEAF_COLOR[a], LEAF_COLOR[b], w) / LEAF_COLOR[6];
	return mix(vec3(1.0), now, smoothstep(22.0, 30.0, abs(lat)));
}

// The floor of a wood (linear, before the light), as it shows between its trees: the ground's own, by biome: dry tan
// soil and grass under Mediterranean pines, brown oak litter under oaks; brown leaf litter under broadleaves (green under them in summer
// where the light comes through); dark needle litter and moss under spruce and fir; red-brown earth and green
// undergrowth in the tropics; dry grass in the savanna. `conif` is the conifers' share, `foliage` the broadleaves'
// leaf today, `ground_rgb` the land's colour round about (a little of it, so each place keeps its own cast).
vec3 forest_floor(int biome, float conif, float foliage, vec3 ground_rgb, float noise) {
	vec3 floor_col;
	if (biome == MEDITERRANEAN) {
		floor_col = mix(vec3(0.42, 0.32, 0.2), vec3(0.4, 0.35, 0.21), noise);
	} else if (biome == SAVANNA) {
		floor_col = mix(vec3(0.56, 0.47, 0.3), vec3(0.46, 0.33, 0.22), noise);
	} else if (biome == RAINFOREST) {
		floor_col = mix(vec3(0.17, 0.26, 0.11), vec3(0.32, 0.21, 0.13), 0.35 * noise);
	} else if (biome == BOREAL) {
		floor_col = mix(vec3(0.27, 0.3, 0.18), vec3(0.36, 0.36, 0.28), noise);
	} else {
		vec3 litter = mix(vec3(0.34, 0.25, 0.16), vec3(0.4, 0.3, 0.18), noise);
		vec3 under = vec3(0.24, 0.3, 0.14);
		floor_col = mix(litter, under, 0.45 * smoothstep(0.5, 1.0, foliage));
	}
	// Needles under the conifers: dark brown under spruce and fir, lighter under the pines of the dry lands.
	vec3 needles = (biome == MEDITERRANEAN || biome == SAVANNA) ? vec3(0.44, 0.35, 0.23) : vec3(0.23, 0.18, 0.12);
	floor_col = mix(floor_col, needles, 0.7 * conif);
	return mix(floor_col, ground_rgb, 0.3);
}
