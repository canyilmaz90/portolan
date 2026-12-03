class_name Settlements
extends Node3D
## Each county's seat as a settlement on the ground (settlements.gdshader), in the terrain and political modes: a
## cluster of houses from the MegaKit (tools/build_houses.gd), more of them and bigger the more people the county has,
## set in a spiral around its seat on its own land; a walled county's ringed by walls and towers, and a keep at its
## middle. Houses are drawn many times life size, as the reference pictures draw them, and only up close (CLOSE_UP_TO). The map is cut
## into square blocks, each drawn as one MultiMesh per model, so the camera's view leaves out the rest and each block
## takes the simpler versions of its models from afar.
##
## In Italy (ITALY), each seat built as a town of its own in its region's style (crates/mapmesh's
## city, through the bridge's Towns): its fabric of blocks along the shore, its landmarks as it is great, its walls as
## the sim has them, its harbor and ships (city.gdshader, with their shadows on the ground: city_shadow.gdshader), on
## the ground it has made (city_ground.gdshader): its streets and squares, and around it its suburbs, fields, roads
## and villages; and the roads between the region's seats (crates/mapmesh's roads). The roads are found once at
## load, and each town is built on the bridge's threads when the camera comes near it, nearest first, and let go when
## it is far.

## The models, by how big a house is, smallest first; the walls' and the keep's.
const HOUSES := ["cottage", "cottage-long", "house", "townhouse", "merchant", "hall", "manor"]
const WALL := "wall"
const KEEP := "tower"
## Map pixels a metre: houses stand about four hundred times their size, as the reference pictures draw towns.
const SCALE := 0.08
## Map pixels between neighboring houses.
const SPACING := 0.7
## The side of a block, in map pixels.
const BLOCK := 64.0
## How soon blocks take their models' simpler versions (Godot's LOD bias: 1 is its default).
const DETAIL := 0.05
## Camera heights over which settlements fade out (terrain mode, and the flat political/resources maps).
const CLOSE_UP_TO := [260.0, 380.0]
const FLAT_CLOSE_UP_TO := [70.0, 100.0]

## The lands whose seats are built as towns, in longitude and latitude: Italy with its islands (the user, 15
## November: "Northern Italy first", then on).
const ITALY := [
	[Vector2(6.6, 43.5), Vector2(6.6, 46.05), Vector2(13.7, 46.2), Vector2(13.7, 45.8), Vector2(13.88, 45.68),
		Vector2(14.22, 45.35), Vector2(14.22, 44.7), Vector2(14.1, 43.5), Vector2(15.1, 42.4), Vector2(16.2, 42.0),
		Vector2(18.6, 40.3), Vector2(18.6, 39.6), Vector2(15.8, 37.7), Vector2(15.8, 36.5), Vector2(12.2, 36.5),
		Vector2(12.2, 38.3), Vector2(10.6, 42.6), Vector2(9.9, 43.6)],
	[Vector2(8.0, 38.7), Vector2(10.0, 38.7), Vector2(10.0, 43.2), Vector2(8.0, 43.2)],
]
const LEFT_OUT := []
## Each town's style (crates/mapmesh's city), by where it lies: 1 Liguria's plaster by the sea, 2 the Po plain's
## brick, 3 Tuscany's golden stone, 4 Rome's brick and tufa, 5 the south's pale tuff and limestone.
const LIGURIAN := 1
const LOMBARD := 2
const TUSCAN := 3
const ROMAN := 4
const SOUTHERN := 5
## Venice's own, on its lagoon: its plaster over brick, Istrian stone, brick campanili.
const VENETIAN := 6
## Towns with landmarks of their own (crates/mapmesh's city): Florence's dome, Pisa's leaning tower, Rome's ancient
## walls about its fields and ruins, Naples' castle on its harbor.
const SPECIAL := {"Florence": 1, "Pisa": 2, "Rome": 3, "Naples": 4, "Venice": 5}
## The great ports' havens as they were in 1490 (crates/mapmesh's `Haven`; the user, 20 November: "you build all the
## breakwaters same. In real world they differ based on the coast they are built near"); the rest are read from
## their coasts. 1: a deep inlet closed by its chain (Palermo's Cala, Messina's sickle of San Raineri, the natural
## harbors of Syracuse, Trapani, Brindisi and Taranto's Mar Piccolo, Marseille's Lacydon); 2: a bay behind one mole
## from its open hand (Genoa's Molo Vecchio with the Lanterna on the far point, Naples' Molo Grande of 1302,
## Ancona's on Trajan's, Savona's with its tower, Bari's by San Nicola, Cagliari's, Barcelona's begun in 1477);
## 3: two moles round a basin (Ragusa's Kaše of 1484 and Porporela, Rhodes'); 4: a river's mouth between two piers
## (the porti canali of Rimini, Pesaro, Fano, Senigallia); 5: an open beach (Nice, which had no port before 1749).
const HAVEN := {"Palermo": 1, "Messina": 1, "Syracuse": 1, "Trapani": 1, "Brindisi": 1, "Taranto": 1,
	"Marseille": 1, "Genoa": 2, "Naples": 2, "Ancona": 2, "Savona": 2, "Bari": 2, "Cagliari": 2, "Barcelona": 2,
	"Ragusa": 3, "Rhodes": 3, "Rimini": 4, "Pesaro": 4, "Fano": 4, "Senigallia": 4, "Nice": 5}
## Towns are built within this many map pixels of the view's middle while the camera is low enough to show them, and
## at most TOWNS_KEPT seats and SMALL_KEPT small towns are kept.
const BUILD_WITHIN := 90.0
const TOWNS_KEPT := 40
const SMALL_BUILD_WITHIN := 48.0
const SMALL_KEPT := 64
## How far from the camera (world units, as map pixels) a town is drawn, its ground and its shadows:
## further off they are specks, and drawing every town in view at once costs the GPU too dear. (The user, 19
## November: "we load the cities too close to the ground ... show the cities from a little more zoom out".)
const TOWN_SEEN_TO := 70.0
const SMALL_SEEN_TO := 45.0
## How far from the camera an inland town's houses are drawn each its own (crates/mapmesh's City::near); beyond, each
## run of them wall to wall as one long house (City::far), far fewer faces to draw where a house is a few pixels.
const HOUSES_SEEN_TO := 3.5
const GROUND_SEEN_TO := 60.0
const SMALL_GROUND_SEEN_TO := 40.0
const SHADOWS_SEEN_TO := 8.0
const SMALL_SHADOWS_SEEN_TO := 5.5
const PLACES_FILE := "res://data/map/places.bin.zst"
## How often (seconds) the sim's walls are asked again, so a town whose walls changed is built anew.
const WALLS_EVERY := 3.0
## The surfaces a city is drawn with, as the shaders count them.
const SURFACES := [
	"plaster", "stone", "tiles", "wood", "brick", "cobble", "earth", "grass", "paving",
	"stone_tuscan", "stone_roman", "stone_southern", "brick_old", "whitewash", "marble", "slabs", "lava",
	"plaster_venetian",
]

var material: ShaderMaterial
## The towns': what stands, its shadows, its ground, and the ways of earth over every town's ground (the network's
## and the towns' own: the same shader as the ground, drawn after it).
var city_materials: Array[ShaderMaterial] = []
var houses := 0
## The skirt of contact shade round every foot (a chain of coats: `_city_materials`).
var _skirt: ShaderMaterial
var _houses_skirt: ShaderMaterial
var towns := Towns.new()
var _meshes := {}
var _sim: SimHost
## Per seat + small town: its middle in map pixels, whether it is built as a town (1), and index lists.
var _seat_count := 0
var _at := PackedVector2Array()
var _built := PackedByteArray()
var _buildable_seats := PackedInt32Array()
var _buildable_towns := PackedInt32Array()
var _small_walls := PackedInt32Array()
## Small towns of `places.bin`, exposed for close-zoom names (`names.gd`).
var town_positions := PackedVector2Array()
var town_names := PackedStringArray()
var town_pops := PackedInt32Array()
## Cheap far silhouettes for distant or not-yet-built small towns: [MultiMesh, instance_index, tint] per town id.
var _far_material: ShaderMaterial
var _far_slots := {}
## The towns standing: id -> {walls, node} (separated into seats and small towns for independent cache budgets);
## and those asked for, nearest first, with their walls.
var _towns := {}
var _small_towns := {}
var _wanted := PackedInt32Array()
var _wanted_walls := PackedInt32Array()
var _roads_laid := false
## The network's roads within each town's circle (seat -> its mesh), drawn while the town's own roads are not.
var _inner_roads := {}
## The network's meshes (outside the towns and within them), shown only while the camera is low enough for a road to
## be seen (city_ground's fades), so that from afar they cost nothing.
var _net_meshes: Array[MeshInstance3D] = []
var _walls := PackedInt32Array()
var _walls_asked := -1e9
## The towns' level ground as the shaders read it (crates/mapmesh's flats).
var _flat_image: Image
var _flat_texture: ImageTexture
var _flats_wait := 0.0
## The relief the towns stand on (`_on_ground`).
var _terrain: Terrain
var _chart := false
## The trees (forest.gd): kept off what the towns and houses cover; the towns' own trees drawn with them.
var forest: Forest


func build(map: WorldMap, sim: SimHost, terrain: Terrain) -> void:
	_terrain = terrain
	material = ShaderMaterial.new()
	material.shader = load("res://map/settlements.gdshader")
	material.set_shader_parameter("relief_map", terrain.relief_texture)
	material.set_shader_parameter("map_size", Vector2(map.width, map.height))
	for model in HOUSES + [WALL, KEEP]:
		_meshes[model] = load("res://map/models/%s.res" % model)
	var seats: PackedVector2Array = sim.seats().seat
	var sizes := sim.county_sizes()
	var pops: PackedInt32Array = sizes.pop
	var walls: PackedInt32Array = sizes.walls
	_sim = sim
	_walls = walls
	_seat_count = pops.size()
	_city_materials(map, terrain)
	var all_pops := PackedInt32Array()
	var all_counties := PackedInt32Array()
	var region := PackedByteArray()
	var special := PackedByteArray()
	var evidence := PackedByteArray()
	var names: PackedStringArray = sim.seats().names
	for i in _seat_count:
		_at.append(map.project(seats[i].x, seats[i].y))
		all_pops.append(pops[i])
		all_counties.append(i + 1)
		region.append(VENETIAN if names[i] == "Venice" else (_style(seats[i]) if not names[i] in LEFT_OUT else 0))
		special.append(SPECIAL.get(names[i], 0) | HAVEN.get(names[i], 0) << 4)
		evidence.append(0)
	# Small towns of 1490 from `places.bin.zst` (P-49): appended after the county seats.
	var small_styles := PackedByteArray()
	var raw_places := FileAccess.get_file_as_bytes(PLACES_FILE)
	if not raw_places.is_empty():
		var places_size := _zstd_content_size(raw_places)
		var decompressed := raw_places.decompress(places_size, FileAccess.COMPRESSION_ZSTD) if places_size > 0 else PackedByteArray()
		var parsed := Towns.read_towns(decompressed) if not decompressed.is_empty() else {}
		if not parsed.is_empty():
			town_positions = parsed.positions
			town_pops = parsed.pops
			town_names = parsed.names
			var town_counties: PackedInt32Array = parsed.counties
			var town_evidence: PackedByteArray = parsed.evidence
			for j in town_positions.size():
				var p := town_positions[j]
				var st := _style_of(map.unproject(p))
				_at.append(p)
				all_pops.append(town_pops[j])
				all_counties.append(town_counties[j])
				region.append(st)
				small_styles.append(st)
				special.append(0)
				evidence.append(town_evidence[j])
	_built = towns.start(map.ids, terrain.coast_bytes, map.width, map.height, terrain.coast_zero, terrain.coast_steps,
		terrain.heights, terrain.relief, {
			"seats": _at,
			"pops": all_pops,
			"counties": all_counties,
			"seat_count": _seat_count,
			"region": region,
			"special": special,
			"evidence": evidence,
		}, map.river_bytes, map.finest_bytes)
	_small_walls = towns.small_walls()
	_roads_laid = _built.is_empty()
	# The towns' level ground, which every shader's ground and the camera's read.
	var cells := towns.flat_size()
	_flat_image = Image.create_empty(cells.x, cells.y, false, Image.FORMAT_RGH)
	_flat_texture = ImageTexture.create_from_image(_flat_image)
	var rect := towns.flat_rect()
	RenderingServer.global_shader_parameter_set("town_flats", _flat_texture)
	RenderingServer.global_shader_parameter_set("town_flats_rect", Vector4(rect.position.x, rect.position.y, rect.size.x, rect.size.y))
	terrain.relief.share_flats(towns)
	for i in _built.size():
		if _built[i] == 1:
			if i < _seat_count:
				_buildable_seats.append(i)
			else:
				_buildable_towns.append(i)
	_build_far_towns(map, terrain, small_styles)
	# Instances by block and model: [Transform3D, roof Color] lists (seats outside Italy only).
	var blocks := {}
	for i in _seat_count:
		var at := _at[i]
		if i < _built.size() and _built[i] == 1:
			continue
		var key := Vector2i(floori(at.x / BLOCK), floori(at.y / BLOCK))
		if not blocks.has(key):
			blocks[key] = {}
		_settlement(blocks[key], map, at, i + 1, pops[i], walls[i], _roof(seats[i]), i)
	for key in blocks:
		for model in blocks[key]:
			var list: Array = blocks[key][model]
			var multimesh := MultiMesh.new()
			multimesh.transform_format = MultiMesh.TRANSFORM_3D
			multimesh.use_custom_data = true
			multimesh.mesh = _meshes[model]
			multimesh.instance_count = list.size()
			for k in list.size():
				multimesh.set_instance_transform(k, list[k][0])
				multimesh.set_instance_custom_data(k, list[k][1])
			var instance := MultiMeshInstance3D.new()
			instance.multimesh = multimesh
			instance.material_override = material
			instance.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
			instance.lod_bias = DETAIL
			# The shader lifts houses onto the ground.
			var aabb := multimesh.get_aabb()
			instance.custom_aabb = AABB(aabb.position - Vector3(0, 10, 0), aabb.size + Vector3(0, 60, 0))
			add_child(instance)
			houses += list.size()
			if forest:
				forest.add_mask(instance, Forest.Mask.HOUSES)


## A county's houses (and walls) into `block`: `n` houses in a golden-angle spiral, kept on its land.
func _settlement(block: Dictionary, map: WorldMap, at: Vector2, county: int, pop: int, walls: int, roof: Color, seed: int) -> void:
	var rng := RandomNumberGenerator.new()
	rng.seed = seed * 7919 + 17
	var n := clampi(roundi(2.0 + 3.0 * log(maxf(pop, 1000.0) / 5000.0)), 2, 30)
	var biggest := clampi(roundi(log(maxf(pop, 1000.0) / 3000.0) * 1.2), 0, HOUSES.size() - 1)
	var spin := rng.randf() * TAU
	var placed := 0
	var k := 0
	var reach := 0.0
	while placed < n and k < n * 3:
		var r := SPACING * sqrt(k + 0.5)
		var a := spin + k * 2.39996
		var p := at + Vector2(cos(a), sin(a)) * r + Vector2(rng.randf() - 0.5, rng.randf() - 0.5) * SPACING * 0.4
		k += 1
		if map.county_at(p) != county:
			continue
		# The bigger houses toward the middle.
		var size := clampi(biggest - int(r / SPACING / 1.6) + rng.randi_range(-1, 0), 0, biggest)
		var model: String = KEEP if placed == 0 and walls >= 2 else HOUSES[size]
		var basis := Basis(Vector3.UP, a + PI / 2.0 + rng.randf_range(-0.25, 0.25)).scaled(Vector3.ONE * SCALE)
		_add(block, model, Transform3D(basis, Vector3(p.x, 0.0, p.y)), roof)
		reach = maxf(reach, r)
		placed += 1
	if walls == 0 or placed < 2:
		return
	# A ring of walls with towers just outside the houses.
	var ring := reach + SPACING * 0.8
	var stretch := 6.0 * SCALE
	var count := maxi(6, ceili(TAU * ring / stretch))
	for j in count:
		var a := TAU * j / count
		var p := at + Vector2(cos(a), sin(a)) * ring
		if map.county_at(p) != county:
			continue
		var tangent := Basis(Vector3.UP, -a + PI / 2.0)
		var basis := tangent.scaled(Vector3(TAU * ring / count / (6.0 * SCALE), 1.0, 1.0) * SCALE)
		_add(block, WALL, Transform3D(basis, Vector3(p.x, 0.0, p.y)), roof)
		if j % maxi(2, count / (4 + 2 * walls)) == 0:
			_add(block, KEEP, Transform3D(tangent.scaled(Vector3.ONE * SCALE * 0.8), Vector3(p.x, 0.0, p.y)), roof)


## Reads the uncompressed content size from a ZSTD frame header (RFC 8878), or 0 if absent/invalid.
static func _zstd_content_size(raw: PackedByteArray) -> int:
	if raw.size() < 6 or raw.decode_u32(0) != 0xFD2FB528:
		return 0
	var fhd := raw[4]
	var fcs_flag := (fhd >> 6) & 3
	var single_seg := (fhd >> 5) & 1
	var dict_id := fhd & 3
	var off := 5 + (0 if single_seg == 1 else 1) + [0, 1, 2, 4][dict_id]
	if fcs_flag == 0 and single_seg == 1 and off + 1 <= raw.size():
		return raw[off]
	if fcs_flag == 1 and off + 2 <= raw.size():
		return raw.decode_u16(off) + 256
	if fcs_flag == 2 and off + 4 <= raw.size():
		return raw.decode_u32(off)
	if fcs_flag == 3 and off + 8 <= raw.size():
		return raw.decode_u64(off)
	return 0


## A seat's town style (0: not built), by where it lies.
static func _style(lon_lat: Vector2) -> int:
	var inside := false
	for shape: Array in ITALY:
		inside = inside or Geometry2D.is_point_in_polygon(lon_lat, PackedVector2Array(shape))
	if not inside:
		return 0
	return _style_of(lon_lat)


## Regional Italian town style for a point known to belong to Italy (seats inside ITALY and all towns of places.bin).
static func _style_of(lon_lat: Vector2) -> int:
	var lon := lon_lat.x
	var lat := lon_lat.y
	# Istria and Trieste: Venetian plaster and Istrian stone.
	if lon > 13.55 and lon < 14.3 and lat > 44.6 and lat < 45.8:
		return VENETIAN
	if lat > 43.75 and lat < 44.55 and lon > 7.4 and lon < 10.05 or (lon < 9.7 and lat > 41.3 and lat < 43.1):
		return LIGURIAN
	# The Po plain, Romagna and the Marche's brick coast and hills (Pesaro, Ancona, Macerata, Fermo).
	if lat > 44.05 or (lat > 43.5 and lon > 12.2) or (lat > 43.1 and lon > 13.25):
		return LOMBARD
	if lat > 42.35 and lon < 13.35:
		return TUSCAN
	if lat > 41.25 and lon < 13.38:
		return ROMAN
	# Abruzzo's pale limestone hills, Ascoli's travertine, Molise and the south.
	return SOUTHERN


## The towns' materials, shared by all: what stands, its shadows, its ground, its roads.
func _city_materials(map: WorldMap, terrain: Terrain) -> void:
	for shader in ["city", "city_shadow", "city_ground", "city_ground"]:
		var m := ShaderMaterial.new()
		m.shader = load("res://map/%s.gdshader" % shader)
		m.set_shader_parameter("relief_map", terrain.relief_texture)
		m.set_shader_parameter("height_map", terrain.height_texture)
		m.set_shader_parameter("map_size", Vector2(map.width, map.height))
		city_materials.append(m)
	var surfaces := _surfaces("")
	for k in [0, 2, 3]:
		city_materials[k].set_shader_parameter("noise_map", terrain.noise_texture)
		city_materials[k].set_shader_parameter("surfaces", surfaces)
		city_materials[k].set_shader_parameter("unit", Towns.scale())
	city_materials[0].set_shader_parameter("reliefs", _surfaces("_n"))
	# The ground and the roads over it alike.
	for k in [2, 3]:
		terrain.share_coast(city_materials[k])
		city_materials[k].set_shader_parameter("height_cell", terrain.height_cell)
		_share_land(city_materials[k], terrain)
		map.share_ground(city_materials[k])
	# The roads after every town's ground (its fields, its earth), so that nothing lies over a road; the borders,
	# rivers and shadows after them (world_map.gd's order: the sea, the fills, the ground, the roads, the bands, the
	# lines, the rivers, the shadows, the names). Each town's its own instance, so only the near ones cast shadows.
	city_materials[3].render_priority = 1
	# The shadows over the rivers' water (drawn at 5 and 6) and under the names (8+), so shadow stencils never cut rivers.
	city_materials[1].render_priority = 7
	terrain.share_coast(city_materials[1])
	# The houses' shadows (closed solids): only their faces toward the sun cast.
	var houses_shadow: ShaderMaterial = city_materials[1].duplicate()
	houses_shadow.set_shader_parameter("sunward_only", true)
	city_materials.append(houses_shadow)
	# The skirt: three coats, each wider and fainter, so the shade is soft, deepest at the foot.
	var next: ShaderMaterial = null
	for widths in [[0.006, 0.10], [0.0035, 0.12], [0.0015, 0.14]]:
		var coat := ShaderMaterial.new()
		coat.shader = load("res://map/city_skirt.gdshader")
		for k in ["relief_map", "height_map"]:
			coat.set_shader_parameter(k, city_materials[1].get_shader_parameter(k))
		coat.set_shader_parameter("map_size", Vector2(map.width, map.height))
		terrain.share_coast(coat)
		coat.set_shader_parameter("skirt", widths[0])
		coat.set_shader_parameter("strength", widths[1])
		coat.render_priority = 4
		coat.next_pass = next
		next = coat
	_skirt = next
	# The houses' skirt (closed solids standing wall to wall, many): one coat, between the three's widths.
	_houses_skirt = _skirt.duplicate()
	_houses_skirt.next_pass = null
	_houses_skirt.set_shader_parameter("skirt", 0.004)
	_houses_skirt.set_shader_parameter("strength", 0.22)


## Gives a ground material (anything drawn with land_color.gdshaderinc) the land's colour as the terrain has it: the
## ground and cover textures and the grade, read from the terrain's material, a shader default where it left one.
func _share_land(m: ShaderMaterial, terrain: Terrain) -> void:
	for name in ["ground", "cover", "meadow", "soil", "haze", "shade_relief", "lift", "gain", "saturation", "warm_saturation", "warmth"]:
		var value: Variant = terrain.material.get_shader_parameter(name)
		if value == null:
			value = RenderingServer.shader_get_parameter_default(terrain.material.shader.get_rid(), name)
		m.set_shader_parameter(name, value)


## Asks for the seats and small towns near `focus` (map pixels) while the camera is low enough to show them, nearest
## first, with independent caches so small towns never evict county seats.
func follow(focus: Vector2, camera_height: float) -> void:
	var limit: float = FLAT_CLOSE_UP_TO[1] if _chart else CLOSE_UP_TO[1]
	for mesh in _net_meshes:
		mesh.visible = camera_height <= limit
	if camera_height > limit:
		return
	var now := Time.get_ticks_msec() / 1000.0
	if now - _walls_asked > WALLS_EVERY:
		_walls_asked = now
		_walls = _sim.county_sizes().walls
	var near_seats := []
	for i in _buildable_seats:
		if _at[i].distance_to(focus) < BUILD_WITHIN:
			near_seats.append(i)
	near_seats.sort_custom(func(a: int, b: int) -> bool: return _at[a].distance_squared_to(focus) < _at[b].distance_squared_to(focus))
	near_seats = near_seats.slice(0, TOWNS_KEPT)
	# Scale small-town build radius with camera height so close-ups stay snappy while wide views build every town in sight.
	var small_radius := clampf(camera_height * 2.2 + 8.0, 14.0, SMALL_BUILD_WITHIN)
	var near_towns := []
	for i in _buildable_towns:
		if _at[i].distance_to(focus) < small_radius:
			near_towns.append(i)
	near_towns.sort_custom(func(a: int, b: int) -> bool: return _at[a].distance_squared_to(focus) < _at[b].distance_squared_to(focus))
	near_towns = near_towns.slice(0, SMALL_KEPT)
	var combined := []
	combined.append_array(near_seats)
	combined.append_array(near_towns)
	combined.sort_custom(func(a: int, b: int) -> bool: return _at[a].distance_squared_to(focus) < _at[b].distance_squared_to(focus))
	var wanted := PackedInt32Array()
	var walls := PackedInt32Array()
	for i in combined:
		var is_seat: bool = i < _seat_count
		var w: int = _walls[i] if is_seat else _small_walls[i - _seat_count]
		var table: Dictionary = _towns if is_seat else _small_towns
		if not table.has(i) or table[i].walls != w:
			wanted.append(i)
			walls.append(w)
	if wanted != _wanted or walls != _wanted_walls:
		_wanted = wanted
		_wanted_walls = walls
		towns.want(wanted, walls)
	# The farthest seats and small towns go once their respective caches are full.
	if _towns.size() > TOWNS_KEPT:
		var standing := _towns.keys()
		standing.sort_custom(func(a: int, b: int) -> bool: return _at[a].distance_squared_to(focus) > _at[b].distance_squared_to(focus))
		for i in standing.slice(0, _towns.size() - TOWNS_KEPT):
			_let_go(i)
	if _small_towns.size() > SMALL_KEPT:
		var standing_small := _small_towns.keys()
		standing_small.sort_custom(func(a: int, b: int) -> bool: return _at[a].distance_squared_to(focus) > _at[b].distance_squared_to(focus))
		for i in standing_small.slice(0, _small_towns.size() - SMALL_KEPT):
			_let_go(i)


## Whether a town asked for, or the roads, are still being built.
func building() -> bool:
	return not _roads_laid or not _wanted.is_empty()


func _process(delta: float) -> void:
	# The level ground, as towns add to it: at most four times a second while they stream in.
	_flats_wait -= delta
	if _flats_wait <= 0.0:
		var flats := towns.new_flats()
		if not flats.is_empty():
			_flat_image.set_data(_flat_image.get_width(), _flat_image.get_height(), false, Image.FORMAT_RGH, flats)
			_flat_texture.update(_flat_image)
			_flats_wait = 0.25
	for done in towns.poll():
		match done.kind:
			"roads":
				var net := _add_mesh(done.ground, city_materials[3], self, 0.0, 0)
				if net:
					_net_meshes.append(net)
					_keep_trees_off(net, Forest.Mask.WAYS)
				for inner: Dictionary in done.inner:
					var mesh := _add_mesh(inner.ground, city_materials[3], self, 0.0, 0)
					if mesh:
						_net_meshes.append(mesh)
						_keep_trees_off(mesh, Forest.Mask.WAYS)
						_inner_roads[inner.seat] = mesh
						_inner_shown(inner.seat)
				_roads_laid = true
			"town", "none":
				var i: int = done.seat
				var is_seat: bool = i < _seat_count
				var seen_to: float = TOWN_SEEN_TO if is_seat else SMALL_SEEN_TO
				var ground_to: float = GROUND_SEEN_TO if is_seat else SMALL_GROUND_SEEN_TO
				var shadow_to: float = SHADOWS_SEEN_TO if is_seat else SMALL_SHADOWS_SEEN_TO
				var at := _wanted.find(i)
				if at >= 0:
					_wanted.remove_at(at)
					_wanted_walls.remove_at(at)
				_let_go(i)
				var node := Node3D.new()
				add_child(node)
				var table: Dictionary = _towns if is_seat else _small_towns
				table[i] = {"walls": done.walls, "node": node}
				if done.kind == "town":
					var standing := _add_mesh(done.standing, city_materials[0], node, seen_to, done.style)
					if standing:
						_shade(standing.mesh, node, false, shadow_to)
						_keep_trees_off(standing, Forest.Mask.SOLID)
					# An inland town's houses within its walls: each its own up close, with its shadow; from further
					# off each run of them along a street as one. Their seen ranges are measured from the ground.
					var near := _add_mesh(done.near, city_materials[0], node, HOUSES_SEEN_TO, done.style)
					if near:
						_on_ground(near)
						near.set_instance_shader_parameter("closed", 1.0)
					var far := _add_mesh(done.far, city_materials[0], node, seen_to, done.style)
					if far:
						_on_ground(far)
						far.set_instance_shader_parameter("closed", 1.0)
						# The houses' shadows up close, cast by their runs (as long, as high on the whole, at less than
						# half the faces), from what is drawn near.
						if near:
							for shade in _shade(far.mesh, node, true, HOUSES_SEEN_TO):
								shade.visibility_range_end = HOUSES_SEEN_TO
						far.visibility_range_begin = HOUSES_SEEN_TO
						far.visibility_range_begin_margin = 0.25
						if near:
							near.visibility_range_end_margin = 0.25
						# The trees keep off the houses as their runs cover them.
						_keep_trees_off(far, Forest.Mask.SOLID)
					_keep_trees_off(_add_mesh(done.ground, city_materials[2], node, ground_to, done.style), Forest.Mask.GROUND)
					_keep_trees_off(_add_mesh(done.roads, city_materials[3], node, ground_to, done.style), Forest.Mask.WAYS)
					if forest:
						forest.add_placed(node, done.trees)
					_set_far_built(i, true)
				_inner_shown(i)


## No tree of the woods on what `mesh` covers (forest.gd's mask), if there is one.
func _keep_trees_off(mesh: MeshInstance3D, kind: Forest.Mask) -> void:
	if mesh and forest:
		forest.add_mask(mesh, kind)


## The shadow on the ground of what a mesh holds, and the darker skirt round its feet where it meets the ground.
## Their boxes are set about the ground, or Godot would measure the seen range to a box raised over the town and
## draw nothing.
func _shade(mesh: Mesh, parent: Node3D, closed := false, seen_to := SHADOWS_SEEN_TO) -> Array[MeshInstance3D]:
	var out: Array[MeshInstance3D] = []
	for drawn_with in [city_materials[4], _houses_skirt] if closed else [city_materials[1], _skirt]:
		var shade := MeshInstance3D.new()
		shade.mesh = mesh
		shade.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		shade.material_override = drawn_with
		shade.visibility_range_end = seen_to
		parent.add_child(shade)
		_on_ground(shade)
		out.append(shade)
	return out


## Seen out to a distance from the ground it stands on: Godot measures it to the middle of a mesh's box, so the box
## is set about that ground (from the relief under the town's middle).
func _on_ground(instance: MeshInstance3D) -> void:
	var aabb := instance.mesh.get_aabb()
	var mid := aabb.get_center()
	var top := _terrain.relief.surface_at(mid.x, mid.z) * _terrain.relief_scale + aabb.end.y + 2.0
	instance.custom_aabb = AABB(Vector3(aabb.position.x - 2.0, -0.5, aabb.position.z - 2.0),
		Vector3(aabb.size.x + 4.0, top + 0.5, aabb.size.z + 4.0))


func _let_go(i: int) -> void:
	var table: Dictionary = _towns if i < _seat_count else _small_towns
	if table.has(i):
		table[i].node.queue_free()
		table.erase(i)
		_set_far_built(i, false)
		_inner_shown(i)


## The network's roads within seat `i`'s circle: drawn always while it stands no town, else only beyond where the
## town's own roads are drawn, so the net never stops short of a town.
func _inner_shown(i: int) -> void:
	if _inner_roads.has(i):
		var is_seat: bool = i < _seat_count
		var table: Dictionary = _towns if is_seat else _small_towns
		var ground_to: float = GROUND_SEEN_TO if is_seat else SMALL_GROUND_SEEN_TO
		var built: bool = table.has(i) and table[i].node.get_child_count() > 0
		_inner_roads[i].visibility_range_begin = ground_to - 1.0 if built else 0.0


## Cheap far silhouettes for distant or not-yet-built small towns: two batched MultiMeshInstance3D nodes across Italy
## (one for walled terre murate, one for open street towns), hidden automatically when the full town stands nearby.
func _build_far_towns(map: WorldMap, terrain: Terrain, small_styles: PackedByteArray) -> void:
	if _buildable_towns.is_empty():
		return
	_far_material = ShaderMaterial.new()
	_far_material.shader = load("res://map/small_far.gdshader")
	_far_material.set_shader_parameter("relief_map", terrain.relief_texture)
	_far_material.set_shader_parameter("map_size", Vector2(map.width, map.height))
	_far_material.set_shader_parameter("seen_to", SMALL_SEEN_TO - 1.0)
	_far_material.set_shader_parameter("far_to", TOWN_SEEN_TO + 30.0)
	var walled_mesh := _far_town_mesh(true)
	var open_mesh := _far_town_mesh(false)
	var groups := {true: [], false: []}
	for i in _buildable_towns:
		var j: int = i - _seat_count
		var is_walled: bool = j < _small_walls.size() and _small_walls[j] > 0
		var st: int = small_styles[j] if j < small_styles.size() else LOMBARD
		var pop: float = float(town_pops[j]) if j < town_pops.size() else 2000.0
		var s: float = clampf((0.20 * sqrt(pop / 1000.0) + 0.12) * Towns.scale(), 0.11, 0.34)
		var angle := fmod(float(i) * 1.6180339, 1.0) * TAU
		var xform := Transform3D(Basis(Vector3.UP, angle).scaled(Vector3(s, s, s)), Vector3(_at[i].x, 0.0, _at[i].y))
		var tint := _style_tint(st)
		groups[is_walled].append([i, xform, tint])
	for is_walled in [true, false]:
		var list: Array = groups[is_walled]
		if list.is_empty():
			continue
		var mm := MultiMesh.new()
		mm.transform_format = MultiMesh.TRANSFORM_3D
		mm.use_custom_data = true
		mm.mesh = walled_mesh if is_walled else open_mesh
		mm.instance_count = list.size()
		for k in list.size():
			var item: Array = list[k]
			mm.set_instance_transform(k, item[1])
			var c: Color = item[2]
			mm.set_instance_custom_data(k, Color(c.r, c.g, c.b, 0.0))
			_far_slots[item[0]] = [mm, k, c]
		var inst := MultiMeshInstance3D.new()
		inst.multimesh = mm
		inst.material_override = _far_material
		inst.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		var aabb := mm.get_aabb()
		inst.custom_aabb = AABB(aabb.position - Vector3(2, 10, 2), aabb.size + Vector3(4, 60, 4))
		add_child(inst)


func _set_far_built(i: int, built: bool) -> void:
	if _far_slots.has(i):
		var slot: Array = _far_slots[i]
		var mm: MultiMesh = slot[0]
		var idx: int = slot[1]
		var c: Color = slot[2]
		mm.set_instance_custom_data(idx, Color(c.r, c.g, c.b, 1.0 if built else 0.0))


static func _style_tint(style: int) -> Color:
	match style:
		LOMBARD: return Color(0.68, 0.45, 0.34)
		TUSCAN: return Color(0.76, 0.67, 0.50)
		ROMAN: return Color(0.72, 0.54, 0.42)
		SOUTHERN: return Color(0.84, 0.80, 0.70)
		VENETIAN: return Color(0.78, 0.58, 0.46)
		_: return Color(0.78, 0.70, 0.58)


## Low-poly unit-radius silhouette mesh for a distant small town (~80-120 tris): pitched terracotta roof blocks, a
## slender campanile/rocca tower, and (if `walled`) an 8-sided low perimeter curtain.
static func _far_town_mesh(walled: bool) -> ArrayMesh:
	var st := SurfaceTool.new()
	st.begin(Mesh.PRIMITIVE_TRIANGLES)
	var wall_col := Color(0.75, 0.72, 0.66, 0.0)
	var roof_col := Color(0.66, 0.36, 0.25, 1.0)
	var roof_alt := Color(0.58, 0.32, 0.23, 1.0)
	var add_box := func(cx: float, cz: float, hx: float, hz: float, h: float, col: Color) -> void:
		var pts := [
			Vector3(cx - hx, 0.0, cz - hz), Vector3(cx + hx, 0.0, cz - hz),
			Vector3(cx + hx, 0.0, cz + hz), Vector3(cx - hx, 0.0, cz + hz),
			Vector3(cx - hx, h, cz - hz), Vector3(cx + hx, h, cz - hz),
			Vector3(cx + hx, h, cz + hz), Vector3(cx - hx, h, cz + hz),
		]
		var faces := [
			[0, 1, 5, 4, Vector3(0, 0, -1)], [1, 2, 6, 5, Vector3(1, 0, 0)],
			[2, 3, 7, 6, Vector3(0, 0, 1)], [3, 0, 4, 7, Vector3(-1, 0, 0)],
			[4, 5, 6, 7, Vector3(0, 1, 0)],
		]
		st.set_color(col)
		for f in faces:
			st.set_normal(f[4])
			st.add_vertex(pts[f[0]]); st.add_vertex(pts[f[1]]); st.add_vertex(pts[f[2]])
			st.add_vertex(pts[f[0]]); st.add_vertex(pts[f[2]]); st.add_vertex(pts[f[3]])
	var add_house := func(cx: float, cz: float, hx: float, hz: float, h: float, rcol: Color) -> void:
		add_box.call(cx, cz, hx, hz, h, wall_col)
		# Gabled roof cap.
		var ridge := h + minf(hx, hz) * 0.75
		var a := Vector3(cx - hx, h, cz - hz)
		var b := Vector3(cx + hx, h, cz - hz)
		var c := Vector3(cx + hx, h, cz + hz)
		var d := Vector3(cx - hx, h, cz + hz)
		var r0 := Vector3(cx - hx, ridge, cz)
		var r1 := Vector3(cx + hx, ridge, cz)
		st.set_color(rcol)
		st.set_normal(Vector3(0, 0.8, -0.6).normalized())
		st.add_vertex(a); st.add_vertex(b); st.add_vertex(r1)
		st.add_vertex(a); st.add_vertex(r1); st.add_vertex(r0)
		st.set_normal(Vector3(0, 0.8, 0.6).normalized())
		st.add_vertex(c); st.add_vertex(d); st.add_vertex(r0)
		st.add_vertex(c); st.add_vertex(r0); st.add_vertex(r1)
	# Cluster of houses + central church/campanile silhouette.
	var layout := [
		[-0.32, -0.18, 0.26, 0.14, 0.12, roof_col],
		[0.24, -0.22, 0.28, 0.13, 0.13, roof_alt],
		[-0.18, 0.24, 0.30, 0.14, 0.11, roof_alt],
		[0.34, 0.18, 0.22, 0.15, 0.12, roof_col],
		[0.0, 0.0, 0.22, 0.14, 0.15, roof_col],
	]
	for h in layout:
		add_house.call(h[0], h[1], h[2], h[3], h[4], h[5])
	# Campanile / rocca tower.
	add_box.call(0.06, -0.04, 0.07, 0.07, 0.34, wall_col)
	if walled:
		var segs := 8
		var r_in := 0.82
		var r_out := 0.94
		var wh := 0.14
		st.set_color(wall_col)
		for k in segs:
			var a0 := TAU * float(k) / float(segs)
			var a1 := TAU * float(k + 1) / float(segs)
			var p0 := Vector3(cos(a0) * r_out, 0.0, sin(a0) * r_out)
			var p1 := Vector3(cos(a1) * r_out, 0.0, sin(a1) * r_out)
			var q0 := Vector3(cos(a0) * r_out, wh, sin(a0) * r_out)
			var q1 := Vector3(cos(a1) * r_out, wh, sin(a1) * r_out)
			var i0 := Vector3(cos(a0) * r_in, wh, sin(a0) * r_in)
			var i1 := Vector3(cos(a1) * r_in, wh, sin(a1) * r_in)
			var n := Vector3(cos(0.5 * (a0 + a1)), 0.0, sin(0.5 * (a0 + a1)))
			st.set_normal(n)
			st.add_vertex(p0); st.add_vertex(p1); st.add_vertex(q1)
			st.add_vertex(p0); st.add_vertex(q1); st.add_vertex(q0)
			st.set_normal(Vector3(0, 1, 0))
			st.add_vertex(q0); st.add_vertex(q1); st.add_vertex(i1)
			st.add_vertex(q0); st.add_vertex(i1); st.add_vertex(i0)
	return st.commit()


## A mesh of a town's or the roads' (crates/mapmesh's city geometry) under `parent`, drawn with `drawn_with` up to
## `seen_to` from the camera (0: always), in its town's `style` (the shaders' instance uniform; 0 for none); null if
## there is nothing to draw.
func _add_mesh(part: Dictionary, drawn_with: ShaderMaterial, parent: Node3D, seen_to: float, style: int) -> MeshInstance3D:
	if part.positions.is_empty():
		return null
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = part.positions
	arrays[Mesh.ARRAY_NORMAL] = part.normals
	arrays[Mesh.ARRAY_COLOR] = part.colors
	arrays[Mesh.ARRAY_TEX_UV] = part.uvs
	arrays[Mesh.ARRAY_CUSTOM0] = part.feet
	arrays[Mesh.ARRAY_INDEX] = part.indices
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays, [], {}, Mesh.ARRAY_CUSTOM_RGBA_FLOAT << Mesh.ARRAY_FORMAT_CUSTOM0_SHIFT)
	var instance := MeshInstance3D.new()
	instance.mesh = mesh
	instance.material_override = drawn_with
	instance.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	var aabb := mesh.get_aabb()
	instance.custom_aabb = AABB(aabb.position - Vector3(2, 10, 2), aabb.size + Vector3(4, 60, 4))
	instance.visibility_range_end = seen_to
	if style > 0:
		instance.set_instance_shader_parameter("style", style)
	parent.add_child(instance)
	return instance


## The city's surfaces (SURFACES, in the order the shaders count them: `npm run city:build`), their colors ("") or
## which way each point of them faces ("_n"), one above the other for the shaders to pick from.
func _surfaces(suffix: String) -> Texture2DArray:
	var images: Array[Image] = []
	for surface in SURFACES:
		var image: Image = load("res://map/art/city/%s%s.jpg" % [surface, suffix]).get_image()
		if image.is_compressed():
			image.decompress()
		image.convert(Image.FORMAT_RGBA8)
		image.generate_mipmaps()
		images.append(image)
	var array := Texture2DArray.new()
	array.create_from_images(images)
	return array


func _add(block: Dictionary, model: String, where: Transform3D, roof: Color) -> void:
	if not block.has(model):
		block[model] = []
	block[model].append([where, roof])


## The roofs of a region: red tile in the south, dark slate and thatch in the north, pale and flat-toned in the dry
## lands, grey-blue tile in East Asia, straw in Africa and the Americas.
static func _roof(lon_lat: Vector2) -> Color:
	var lon := lon_lat.x
	var lat := lon_lat.y
	if lon < -30.0:
		return Color(0.62, 0.52, 0.32)
	if lon > 95.0 and lat > 15.0:
		return Color(0.32, 0.36, 0.4)
	if lat < 12.0 and lon < 55.0:
		return Color(0.6, 0.5, 0.3)
	if lat < 36.0 and lon > -20.0 and lon < 75.0:
		return Color(0.8, 0.72, 0.58)
	if lat > 49.0:
		return Color(0.38, 0.33, 0.3)
	return Color(0.72, 0.34, 0.22)


## Shows the settlements up close in every mode (a closer vignette range on the flat maps), standing on ground
## `height_scale` world units a metre high.
func set_view(camera_height: float, height_scale: float, chart: bool) -> void:
	var band: Array = FLAT_CLOSE_UP_TO if chart else CLOSE_UP_TO
	var fade := 1.0 - smoothstep(band[0], band[1], camera_height)
	_chart = chart
	visible = fade > 0.0
	if visible:
		material.set_shader_parameter("height_scale", height_scale)
		material.set_shader_parameter("fade", fade)
		if _far_material:
			_far_material.set_shader_parameter("height_scale", height_scale)
			_far_material.set_shader_parameter("fade", fade)
		for m in city_materials:
			m.set_shader_parameter("height_scale", height_scale)
			m.set_shader_parameter("fade", fade)
		_houses_skirt.set_shader_parameter("height_scale", height_scale)
		_houses_skirt.set_shader_parameter("fade", fade)
		var s: Material = _skirt
		while s is ShaderMaterial:
			s.set_shader_parameter("height_scale", height_scale)
			s.set_shader_parameter("fade", fade)
			s = s.next_pass
