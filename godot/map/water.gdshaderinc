// The map's own water, as the terrain paints it and as a river takes it at its mouth (P-37 part 4), so the sea, a lake
// and the river running into either are one water: both call map_water() and get the same colour, and a mouth has no
// seam but a short fade.
//
// The sea's colour seen from above, after true-colour satellite mosaics — NASA Blue Marble Next Generation (Reto
// Stöckli, NASA Earth Observatory; public domain) and Sentinel-2 Cloudless by EOX (ESA Copernicus Sentinel-2, CC BY
// 4.0) — together with GEBCO/ETOPO bathymetry and the campaign maps of the age (Europa Universalis V's hand-painted
// 3D watermap, watercolor_rgb_waterspec_a.dds over a depth heightmap; Total War's painted seas by depth and region):
// - depth reads clearly at a glance, as in real orbital mosaics and 3c853b5: shallow continental shelves are light,
//   slopes and intermediate basins are mid-toned, and deep basins and abyssal plains are dark, all on smooth
//   gradients with no bands or contour lines;
// - shallow shelves read as muted coastal steel-blue-teal in the Mediterranean and Black Sea (Adriatic, Gulf of Lion,
//   Sicily-Tunisia bank, Cyclades, NW Black Sea) and as greyer, greener slate-teal in the northern seas (English
//   Channel, North Sea, Baltic, Brittany/Celtic shelf) — never plain saturated cyan;
// - deep clear enclosed seas (Mediterranean, Black Sea) are deep sapphire-ultramarine; the open Atlantic is a slightly
//   cooler oceanic deep blue darkening gently over abyssal plains; the northern deep is dark Nordic blue-green;
// - turquoise appears only as a subtle fringe over very shallow, clear, warm sandy beds (Balearics, Aegean coves,
//   Red Sea); broad river-fed shelves (Po/northern Adriatic, Nile delta, Thames) shift gently toward lighter milky
//   olive-teal; enclosed shallow lagoons behind barrier bars (Venice lagoon) stay dark turbid green-blue.
//
// Whoever includes this declares depth_map, map_size, lat_top, lake_class_map and the lakes' two palettes, and includes
// coast.gdshaderinc first (coast_wide tells the sea from a lake) and land_color.gdshaderinc (noise_map and NOISE_PX,
// for the sea's broad, soft variation).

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

// The sea's own palette (P-37 part 6): depth clearly readable from light continental shelves through mid slopes to
// deep basins, in natural satellite-mosaic hues (NASA Blue Marble Next Generation, Sentinel-2 Cloudless by EOX),
// never plain cyan.
uniform vec3 sea_deep_med : source_color = vec3(0.042, 0.125, 0.275);
uniform vec3 sea_deep_ocean : source_color = vec3(0.048, 0.140, 0.245);
uniform vec3 sea_deep_north : source_color = vec3(0.055, 0.160, 0.205);
uniform vec3 sea_deep_abyss : source_color = vec3(0.032, 0.095, 0.195);
uniform vec3 sea_mid_warm : source_color = vec3(0.088, 0.220, 0.355);
uniform vec3 sea_mid_cold : source_color = vec3(0.095, 0.215, 0.265);
uniform vec3 sea_shelf_warm : source_color = vec3(0.155, 0.325, 0.415);
uniform vec3 sea_shelf_cold : source_color = vec3(0.140, 0.275, 0.305);
uniform vec3 sea_shoal_warm : source_color = vec3(0.215, 0.390, 0.455);
uniform vec3 sea_shoal_cold : source_color = vec3(0.205, 0.355, 0.365);
uniform vec3 sea_mud_warm : source_color = vec3(0.205, 0.315, 0.275);
uniform vec3 sea_mud_cold : source_color = vec3(0.170, 0.275, 0.265);
// Enclosed shallow lagoons behind barrier bars (Venice lagoon): dark turbid green-blue.
uniform vec3 sea_lagoon : source_color = vec3(0.095, 0.205, 0.215);
// Pale sand seen through very shallow, clear, warm water (Balearics, Aegean coves, Red Sea): subtle turquoise fringe.
uniform vec3 sea_sand : source_color = vec3(0.23, 0.46, 0.45);

// The water at a point: `uv` and `xz` on the map, `d` the signed coast distance (map pixels, positive on land), the
// screen footprint (map pixels a pixel), the ground's height (metres: a lake's surface, 0 at sea) and the latitude.
struct Water {
	vec3 color;
	float lake; // 0 at sea, 1 on a lake: how much the lake's own palette owns the colour.
};

// The open sea's colour: clearly graded by depth (light shelves, mid slopes, dark deep) in natural orbital hues, with
// smooth latitude/region shifts (ultramarine Mediterranean, cooler Atlantic, greener-greyer northern seas, lighter
// milky olive-teal off silty deltas, dark turbid lagoons) and no bands or contour lines.
vec3 sea_water(vec2 uv, vec2 xz, float d, float footprint, float lat) {
	// depth.webp is half the map's grid (2 map pixels a texel), encoded as sqrt(metres / 6000). Blend a moderate blur
	// (+1.4) with a broader regional read (+2.8) so island and coastal shelves (Adriatic, Sicily-Tunisia, Gulf of Lion,
	// Cyclades, Dogger Bank) read clearly while steep continental slopes (Biscay, Liguria) fall away softly with no line.
	float depth_texels = max(footprint / 2.0, 1.0);
	float depth_lod = log2(depth_texels);
	float r_mid = textureLod(depth_map, uv, depth_lod + 1.4).r;
	float r_broad = textureLod(depth_map, uv, depth_lod + 2.8).r;
	float r_fine = textureLod(depth_map, uv, depth_lod).r;
	float r_smooth = mix(r_mid, r_broad, 0.45);
	float bed = r_smooth * r_smooth * 6000.0;
	float bed_fine = r_fine * r_fine * 6000.0;
	// Near a shore the map's water is shallow even where the coarse depth says otherwise.
	float depth = max(bed, -d * 20.0);
	float fine = max(bed_fine, -d * 20.0);
	float lon = uv.x * 360.0 - 180.0;
	// The Mediterranean and the Black Sea: enclosed, clear, deep sapphire-ultramarine.
	float med = smoothstep(-6.0, -1.0, lon) * (1.0 - smoothstep(40.0, 46.0, lon))
		* smoothstep(28.0, 32.0, lat) * (1.0 - smoothstep(45.5, 48.5, lat));
	// Northern seas (Channel, North Sea, Baltic, Norwegian Sea): greener, greyer, more muted.
	float north = smoothstep(47.0, 58.0, lat);
	// Warmth: southern/tropical clear water, and the enclosed Mediterranean even in its northern reach.
	float warm = max(1.0 - smoothstep(35.0, 49.0, lat), med);
	vec3 deep = mix(sea_deep_ocean, sea_deep_med, med);
	deep = mix(deep, sea_deep_north, north * (1.0 - med));
	// Its deepest basins darken gently further so abyssal plains (Biscay, open Atlantic) keep slow oceanic relief.
	deep = mix(deep, sea_deep_abyss, smoothstep(2200.0, 5400.0, depth) * 0.32);
	vec3 mid_col = mix(sea_mid_cold, sea_mid_warm, warm);
	vec3 shelf = mix(sea_shelf_cold, sea_shelf_warm, warm);
	vec3 shoal_col = mix(sea_shoal_cold, sea_shoal_warm, warm);
	// Very shallow banks (< ~150 m) lift gently from shelf toward shoal_col on a smooth exponential (no contour knee),
	// giving readable internal structure across the North Sea (coastal banks vs central basin vs Norwegian Trench),
	// northern Adriatic, Gulf of Gabes and island banks.
	vec3 shallow = mix(shelf, shoal_col, exp(-depth / 150.0) * 0.80);
	// Main depth progression (3c853b5's broad, easily read 0..4200 m curve), passing smoothly through mid_col on
	// continental slopes and intermediate basins with broad overlapping transitions so nothing traces a contour.
	float basin = pow(smoothstep(0.0, 4200.0, depth), 0.55);
	vec3 color = mix(shallow, mid_col, smoothstep(0.0, 0.70, basin));
	color = mix(color, deep, smoothstep(0.24, 1.0, basin));
	// The bed rises steeply offshore on a clear rocky coast, flatly over a broad shelf: metres a map pixel.
	float rise = bed_fine / max(-d, 0.25);
	// Broad flat shallow shelves fed by silt (Po delta / northernmost Adriatic, Nile shelf, Thames estuary) shift
	// gently toward milky olive-teal / green-grey.
	float mud = (1.0 - smoothstep(6.0, 38.0, rise)) * (1.0 - smoothstep(30.0, 260.0, depth));
	// Enclosed shallow lagoons behind barrier bars (Venice lagoon) read as dark turbid green-blue; guarded so
	// coast_wide only runs on the tiny sliver of very shallow near-shore water (zero cost on open sea).
	float lagoon = 0.0;
	if (bed_fine < 18.0 && d > -2.5) {
		lagoon = (1.0 - smoothstep(3.0, 18.0, bed_fine)) * (1.0 - smoothstep(0.8, 2.5, max(-d, 0.0)))
			* smoothstep(1.9, 3.5, coast_wide(uv, map_size));
	}
	color = mix(color, mix(sea_mud_cold, sea_mud_warm, warm), mud * (1.0 - lagoon) * 0.45);
	color = mix(color, sea_lagoon, lagoon * 0.78);
	// Pale turquoise only in small amounts over very shallow, clear, warm, gently shelving sand (Balearics, Aegean
	// coves, Red Sea). Steep coasts (Liguria, Riviera) drop away rapidly so their water stays deeper close in.
	float sand_fringe = (1.0 - smoothstep(35.0, 240.0, rise)) * exp(-fine / 22.0) * warm * (1.0 - mud) * (1.0 - lagoon);
	color = mix(color, sea_sand, sand_fringe * 0.42);
	// Large, soft changes of light over the whole sea, a few hundred kilometres across, so open basins never go flat.
	vec4 sea_noise = textureLod(noise_map, xz / (NOISE_PX * 4.0), 1.0);
	float mottle = 1.4 * (sea_noise.g - 0.5) + (sea_noise.b - 0.5);
	color *= 1.0 + 0.07 * mottle;
	return color;
}

// The water at a point: the sea's colour, or a lake's whole-lake palette where the map says there is a lake above the
// sea's own level (a lagoon at 0-2 m and the open sea stay the sea's; a low lake like Bientina, at 5 m, is a lake).
// `rim_share` is 1 on the terrain (a lake's pale shelf at its waterline); a river fades it to 1 as it nears a mouth, so
// the river's water becomes the lake's own, rim included, before it enters the water.
Water map_water(vec2 uv, vec2 xz, float d, float footprint, float metres, float lat, float rim_share) {
	Water w;
	w.color = sea_water(uv, xz, d, footprint, lat);
	w.lake = 0.0;
	float lake_byte = 0.0;
	// The class is carried two map pixels onto the land, so a river's mouth and a lake's low shore are still the lake's.
	if (metres > 1.5 && d < 2.5) {
		// The class is carried two map pixels onto the land, so at a lake's edge and a river's mouth it is still the
		// lake's; the largest byte around is the lake's. Sampled a little either way so a lake only a pixel or two wide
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
		// A river's water at its mouth is the lake's water as it stands there (its shelf and rim), never the lake's deep
		// carried onto the shore: that drew a dark tongue in the channel (the user, 1 Dec: "they are both water so they
		// must fade into each other").
		float lake_depth = from_shore;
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
