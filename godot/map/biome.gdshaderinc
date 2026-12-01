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
// (linear) and its cover (land_color.gdshaderinc's: r wooded, g conifers' share, b crops, a not bare).
int biome_at(float lat, float lon, float metres, vec3 ground_rgb, vec4 cov) {
	float alat = abs(lat);
	float dry = land_dryness(ground_rgb);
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

// A glade in a wood (0 none, 1 open), a few trees across, its edge wandering (`fine_g`: land_color's noise at 24 a
// map pixel, the terrain's `fine.g`): the trees' lattice leaves it open (forest_place.gdshaderinc) and the terrain
// lights its floor (terrain.gdshader), so the two agree.
float wood_glade(vec2 xz, float fine_g) {
	float n = textureLod(noise_map, xz * 6.0 / NOISE_PX, 0.0).r;
	return smoothstep(0.64, 0.8, n + 0.16 * (fine_g - 0.5));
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
// soil and grass under Mediterranean pines and oaks; brown leaf litter under broadleaves (green under them in summer
// where the light comes through); dark needle litter and moss under spruce and fir; red-brown earth and green
// undergrowth in the tropics; dry grass in the savanna. `conif` is the conifers' share, `foliage` the broadleaves'
// leaf today, `ground_rgb` the land's colour round about (a little of it, so each place keeps its own cast).
vec3 forest_floor(int biome, float conif, float foliage, vec3 ground_rgb, float noise) {
	vec3 floor_col;
	if (biome == MEDITERRANEAN) {
		floor_col = mix(vec3(0.56, 0.43, 0.27), vec3(0.47, 0.42, 0.25), noise);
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
