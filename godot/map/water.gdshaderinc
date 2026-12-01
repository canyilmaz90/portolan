// The map's own water, as the terrain paints it and as a river takes it at its mouth (P-37 part 4), so the sea, a lake
// and the river running into either are one water: both call map_water() and get the same colour, and a mouth has no
// seam but a short fade.
//
// The sea's colour seen from above, after true-colour satellite and aerial imagery (NASA Blue Marble Next Generation;
// Sentinel-2 and Landsat over the Mediterranean, the North Sea, the Baltic, the northern Adriatic, the Nile delta and
// the Red Sea) and after how the campaign maps of the age paint it (Europa Universalis V's hand-painted 3D watermap,
// watercolor_rgb_waterspec_a.dds over a depth heightmap; Total War's painted seas, likewise by depth and region):
// - deep, clear, enclosed water is a dark ultramarine, not teal: the Mediterranean and the Black Sea, poor in nutrients
//   and far from any river's silt;
// - the open ocean is a deep blue a shade greener and darker, greyer toward the north (the Atlantic, the Norwegian Sea);
// - the shelf is the seabed seen through the water: turquoise only over pale sand where it drops away steeply (the
//   Balearics, the Aegean's clear coasts, the Red Sea's reefs), grey-green in the cold north (the North Sea, the Baltic,
//   the Channel), and olive green-brown where a broad shallow shelf is muddy (the northern Adriatic and the Po delta,
//   the Thames estuary, the Nile's shelf);
// - all of it varies softly with depth and with the bed, never in bands.
//
// Whoever includes this declares depth_map, map_size, lat_top, lake_class_map and the lakes' two palettes, and includes
// coast.gdshaderinc first (coast_wide tells the sea from a lake).

// Map latitude (Miller's, as terrain.gdshader's latitude()): the caller passes it where it has it, so the sea costs no
// more trigonometry than the land already does.
float water_latitude(float z) {
	float y_top = 1.25 * log(tan(PI / 4.0 + 0.4 * radians(lat_top)));
	float y = y_top - z / (map_size.x / TAU);
	return degrees(2.5 * atan(exp(0.8 * y)) - 0.625 * PI);
}

// A lake's water (P-37): one class for the whole lake (lake_class_map: 1 silty plain lake .. 255 mountain lake, 0 not
// a lake), its deep, its shallow and its pale rim; depth shades it from the rim to its deep.
uniform vec3 alpine_deep : source_color = vec3(0.06, 0.20, 0.24);
uniform vec3 alpine_shallow : source_color = vec3(0.13, 0.33, 0.35);
uniform vec3 alpine_rim : source_color = vec3(0.30, 0.48, 0.44);
uniform vec3 silt_deep : source_color = vec3(0.21, 0.29, 0.23);
uniform vec3 silt_shallow : source_color = vec3(0.30, 0.37, 0.28);
uniform vec3 silt_rim : source_color = vec3(0.42, 0.45, 0.34);

// The sea's own palette (P-37 part 4). Deep open water: the Mediterranean's ultramarine, the ocean's blue, the north's
// grey-blue. The shelf: pale turquoise over warm sand, grey-green in the cold north, olive mud over a broad shallow bed.
uniform vec3 sea_deep_med : source_color = vec3(0.05, 0.13, 0.31);
uniform vec3 sea_deep_ocean : source_color = vec3(0.06, 0.15, 0.26);
uniform vec3 sea_deep_north : source_color = vec3(0.09, 0.15, 0.18);
uniform vec3 sea_deep_abyss : source_color = vec3(0.03, 0.08, 0.17);
uniform vec3 sea_shelf_warm : source_color = vec3(0.20, 0.45, 0.44);
uniform vec3 sea_shelf_cold : source_color = vec3(0.29, 0.39, 0.37);
uniform vec3 sea_mud_warm : source_color = vec3(0.31, 0.35, 0.25);
uniform vec3 sea_mud_cold : source_color = vec3(0.30, 0.34, 0.30);

// The water at a point: `uv` and `xz` on the map, `d` the signed coast distance (map pixels, positive on land), the
// screen footprint (map pixels a pixel), the ground's height (metres: a lake's surface, 0 at sea) and the latitude.
struct Water {
	vec3 color;
	float lake; // 0 at sea, 1 on a lake: how much the lake's own palette owns the colour.
};

// The open sea's colour: by depth (one blurred read of depth_map), by the bed's slope and by the region (latitude and
// the Mediterranean's lon/lat box), all smooth.
vec3 sea_water(vec2 uv, vec2 xz, float d, float footprint, float lat) {
	float depth_lod = log2(max(footprint / 4.0, 1.0)) + 1.0;
	float bed = pow(textureLod(depth_map, uv, depth_lod).r, 2.0) * 6000.0;
	// Near a shore the map's water is shallow even where the coarse depth says otherwise.
	float depth = max(bed, -d * 25.0);
	float lon = uv.x * 360.0 - 180.0;
	// The Mediterranean and the Black Sea: enclosed, warm, nutrient-poor.
	float med = smoothstep(-6.0, -1.0, lon) * (1.0 - smoothstep(40.0, 46.0, lon))
		* smoothstep(28.0, 32.0, lat) * (1.0 - smoothstep(45.0, 48.0, lat));
	// The north's grey-green: the Channel, the North Sea, the Baltic, the Norwegian Sea.
	float north = smoothstep(48.0, 62.0, lat);
	// Warmth: the south's clear water, and the enclosed Mediterranean even in its northern reach (the Adriatic, where mud
	// turns the water green-brown rather than grey).
	float warm = max(1.0 - smoothstep(36.0, 50.0, lat), med);
	// The bed rises steeply offshore on a clear coast, flatly over a broad shelf: metres a map pixel.
	float rise = bed / max(-d, 0.3);
	float mud = (1.0 - smoothstep(6.0, 34.0, rise)) * (1.0 - smoothstep(40.0, 320.0, depth));
	// A shallow lagoon behind its bars is sandy, not the open shelf's mud: clear its water a little (the Venice lagoon,
	// the Wadden Sea; in the cold north the shelf's colour is grey-green anyway).
	float lagoon = (1.0 - smoothstep(6.0, 22.0, bed)) * (1.0 - smoothstep(1.0, 3.0, max(-d, 0.0)));
	mud *= 1.0 - 0.75 * lagoon;
	vec3 shelf = mix(sea_shelf_cold, sea_shelf_warm, warm);
	shelf = mix(shelf, mix(sea_mud_cold, sea_mud_warm, warm), mud);
	vec3 deep = mix(sea_deep_ocean, sea_deep_med, med);
	deep = mix(deep, sea_deep_north, north * (1.0 - med));
	// Its deepest basins a shade darker, so the deep keeps the sea floor's own slow swell and never goes flat.
	deep = mix(deep, sea_deep_abyss, smoothstep(1600.0, 5000.0, depth) * 0.55);
	// Clear turquoise only over the truly shallow bed: the shelf drops into the deep within a few kilometres of a steep
	// coast, and the whole Ligurian and Aegean sea is ultramarine a short way out.
	return mix(shelf, deep, smoothstep(20.0, 450.0, depth));
}

// The water at a point: the sea's colour, or a lake's whole-lake palette where the map says there is a lake above the
// sea's own level (a lagoon at 0-2 m and the open sea stay the sea's; a low lake like Bientina, at 5 m, is a lake).
// `rim_share` is 1 on the terrain (a lake's pale shelf at its waterline) and 0 for a river at its mouth, where the
// channel interrupts the shelf rather than taking its colour.
Water map_water(vec2 uv, vec2 xz, float d, float footprint, float metres, float lat, float rim_share) {
	Water w;
	w.color = sea_water(uv, xz, d, footprint, lat);
	w.lake = 0.0;
	float lake_byte = 0.0;
	if (metres > 1.5 && d < 0.3) {
		// The class is carried a little onto the land, so at a lake's edge and a river's mouth it is still the lake's;
		// the largest byte around is the lake's. Sampled a little either way so a lake only a pixel or two wide
		// (Como, Lugano) still gives its own class at its rim.
		vec2 ox = vec2(0.6 / map_size.x, 0.0);
		vec2 oy = vec2(0.0, 0.6 / map_size.y);
		float bytes = max(
			max(textureLod(lake_class_map, uv, 0.0).r, textureLod(lake_class_map, uv + ox, 0.0).r),
			max(textureLod(lake_class_map, uv - ox, 0.0).r, textureLod(lake_class_map, uv + oy, 0.0).r));
		lake_byte = bytes * 255.0;
		// A lake is where the coast field's wide average is on land all around (a big lake in the open sea) or where the
		// baked class says so (a narrow lake tip, a lagoon-sized lake, a river's mouth: coast_wide alone misses these).
		float near_lake = smoothstep(0.0, 1.0, lake_byte);
		w.lake = max(smoothstep(1.0, 4.0, coast_wide(uv, map_size)), near_lake) * smoothstep(2.5, 4.5, metres);
	}
	if (w.lake > 0.01) {
		float alpine = clamp((lake_byte - 1.0) / 254.0, 0.0, 1.0);
		float from_shore = max(-d, 0.0);
		// A river's channel is scoured deep at its middle, so it takes the lake's deep water there and the shelf only
		// toward its banks; the terrain's lake keeps its own shelf.
		float lake_depth = from_shore + (1.0 - rim_share) * 10.0;
		vec3 deep_col = mix(silt_deep, alpine_deep, alpine);
		vec3 shallow_col = mix(silt_shallow, alpine_shallow, alpine);
		vec3 rim_col = mix(silt_rim, alpine_rim, alpine);
		// A soft shelf: pale at the waterline, then the shallow water, then the deep, over a hundred metres in the
		// mountains and a kilometre or more in the plain (the distances, in map pixels, of the lake's own bed). The
		// pale rim fades once it is finer than a couple of screen pixels, so a lake from afar is its water, not its edge.
		float rim = rim_share * (1.0 - smoothstep(0.012, 0.05, footprint))
			* (1.0 - smoothstep(0.0, max(mix(0.15, 0.012, alpine), footprint), from_shore));
		vec3 lake_water = mix(shallow_col, rim_col, rim);
		lake_water = mix(lake_water, deep_col, smoothstep(
			max(mix(0.25, 0.035, alpine), 2.0 * footprint), max(mix(1.1, 0.35, alpine), 8.0 * footprint), lake_depth));
		w.color = mix(w.color, lake_water, w.lake);
	}
	return w;
}
