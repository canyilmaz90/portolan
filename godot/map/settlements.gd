class_name Settlements
extends Node3D
## Each county's seat as a compact, irregular regional town cluster on the ground (settlements.gdshader,
## settlements_ground.gdshader, built by crates/mapmesh's clusters.rs): tightly packed small roofs around narrow
## lanes and a central market square, thinning outward along the roads leaving the seat, sized by county population,
## with regional roof forms and ground-contrasting palettes.
##
## In Italy (ITALY), each seat built as a town of its own in its region's style (crates/mapmesh's
## city, through the bridge's Towns): its fabric of blocks along the shore, its landmarks as it is great, its walls as
## the sim has them, its harbor and ships (city.gdshader, with their shadows on the ground: city_shadow.gdshader), on
## the ground it has made (city_ground.gdshader): its streets and squares, and around it its suburbs, fields, roads
## and villages; and the roads between the region's seats (crates/mapmesh's roads). Built towns draw identically to
## main; clusters stand in for Italian seats only above the height where main stops drawing them (`TOWN_SEEN_TO`).

## The side of a cluster block, in map pixels.
const BLOCK := 32.0
## Camera heights over which settlements fade out (terrain mode, and the flat political/resources maps).
const CLOSE_UP_TO := [260.0, 380.0]
const FLAT_CLOSE_UP_TO := [70.0, 100.0]

## Regional styles matching crates/mapmesh/src/clusters.rs's RegionStyle.
const REGION_MEDITERRANEAN := 0
const REGION_NORTH_EUROPE := 1
const REGION_NEAR_EAST := 2
const REGION_JAPAN := 3
const REGION_EAST_ASIA := 4
const REGION_SOUTH_ASIA := 5
const REGION_AFRICA := 6
const REGION_AMERICAS := 7

## The lands whose seats are built as towns, in longitude and latitude: Italy with its islands (the user, 15
## November: "Northern Italy first", then on).
const ITALY := [
	[Vector2(6.6, 43.5), Vector2(6.6, 46.05), Vector2(13.7, 46.2), Vector2(13.7, 45.4), Vector2(12.6, 44.2),
		Vector2(14.5, 42.3), Vector2(16.2, 42.0), Vector2(18.6, 40.3), Vector2(18.6, 39.6), Vector2(15.8, 37.7),
		Vector2(15.8, 36.5), Vector2(12.2, 36.5), Vector2(12.2, 38.3), Vector2(10.6, 42.6), Vector2(9.9, 43.6)],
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
## at most TOWNS_KEPT are kept.
const BUILD_WITHIN := 90.0
const TOWNS_KEPT := 40
## How far from the camera (world units, as map pixels) a town is drawn, its ground and its shadows:
## further off they are specks, and drawing every town in view at once costs the GPU too dear. (The user, 19
## November: "we load the cities too close to the ground ... show the cities from a little more zoom out".)
const TOWN_SEEN_TO := 70.0
const GROUND_SEEN_TO := 60.0
const SHADOWS_SEEN_TO := 8.0
## How often (seconds) the sim's walls are asked again, so a town whose walls changed is built anew.
const WALLS_EVERY := 3.0
## The surfaces a city is drawn with, as the shaders count them.
const SURFACES := [
	"plaster", "stone", "tiles", "wood", "brick", "cobble", "earth", "grass", "paving",
	"stone_tuscan", "stone_roman", "stone_southern", "brick_old", "whitewash", "marble", "slabs", "lava",
	"plaster_venetian",
]

var material: ShaderMaterial
var apron_material: ShaderMaterial
## The towns': what stands, its shadows, its ground, and the ways of earth over every town's ground (the network's
## and the towns' own: the same shader as the ground, drawn after it).
var city_materials: Array[ShaderMaterial] = []
var houses := 0
## The skirt of contact shade round every foot (a chain of coats: `_city_materials`).
var _skirt: ShaderMaterial
var towns := Towns.new()
var _sim: SimHost
## Per seat (its place in the content's order): its middle in map pixels, and whether it is built as a town (1).
var _at := PackedVector2Array()
var _built := PackedByteArray()
var _buildable := PackedInt32Array()
## The towns standing: seat -> {walls, node}; and those asked for, nearest first, with their walls.
var _towns := {}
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
## Cluster proxies for built Italian seats, shown only above `TOWN_SEEN_TO` where built towns cull.
var _italian_clusters: Node3D
## The relief the towns stand on (`_on_ground`).
var _terrain: Terrain
var _chart := false
## The trees (forest.gd): kept off what the towns and houses cover; the towns' own trees drawn with them.
var forest: Forest


func build(map: WorldMap, sim: SimHost, terrain: Terrain) -> void:
	_terrain = terrain
	var haze: Variant = terrain.material.get_shader_parameter("haze")
	if haze == null:
		haze = RenderingServer.shader_get_parameter_default(terrain.material.shader.get_rid(), "haze")

	material = ShaderMaterial.new()
	material.shader = load("res://map/settlements.gdshader")
	material.set_shader_parameter("relief_map", terrain.relief_texture)
	material.set_shader_parameter("map_size", Vector2(map.width, map.height))
	material.set_shader_parameter("noise_map", terrain.noise_texture)
	material.set_shader_parameter("haze", haze)

	apron_material = ShaderMaterial.new()
	apron_material.shader = load("res://map/settlements_ground.gdshader")
	apron_material.set_shader_parameter("relief_map", terrain.relief_texture)
	apron_material.set_shader_parameter("height_map", terrain.height_texture)
	apron_material.set_shader_parameter("height_cell", terrain.height_cell)
	apron_material.set_shader_parameter("map_size", Vector2(map.width, map.height))
	apron_material.render_priority = 0
	terrain.share_coast(apron_material)
	_share_land(apron_material, terrain)
	map.share_ground(apron_material)

	var seats: PackedVector2Array = sim.seats().seat
	var sizes := sim.county_sizes()
	var pops: PackedInt32Array = sizes.pop
	var walls: PackedInt32Array = sizes.walls
	_sim = sim
	_walls = walls
	_city_materials(map, terrain)
	var region := PackedByteArray()
	var cluster_regions := PackedByteArray()
	var special := PackedByteArray()
	var names: PackedStringArray = sim.seats().names
	for i in pops.size():
		_at.append(map.project(seats[i].x, seats[i].y))
		region.append(VENETIAN if names[i] == "Venice" else (_style(seats[i]) if not names[i] in LEFT_OUT else 0))
		cluster_regions.append(_region(seats[i]))
		special.append(SPECIAL.get(names[i], 0) | HAVEN.get(names[i], 0) << 4)
	_built = towns.start(map.ids, terrain.coast_bytes, map.width, map.height, terrain.coast_zero, terrain.coast_steps, terrain.heights, terrain.relief, _at, pops, region, special, map.river_bytes, map.finest_bytes)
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
			_buildable.append(i)

	_italian_clusters = Node3D.new()
	_italian_clusters.visible = false
	add_child(_italian_clusters)

	var cluster_seen := CLOSE_UP_TO[1] + 40.0
	for block: Dictionary in towns.clusters(seats, walls, cluster_regions, _built, map.river_bytes, BLOCK):
		var buildings := _add_mesh(block.buildings, material, self, cluster_seen, 0)
		if buildings:
			houses += block.buildings.indices.size() / 3
			_keep_trees_off(buildings, Forest.Mask.SOLID)
		_add_mesh(block.aprons, apron_material, self, cluster_seen, 0)
		var built_buildings := _add_mesh(block.built_buildings, material, _italian_clusters, cluster_seen, 0)
		if built_buildings:
			houses += block.built_buildings.indices.size() / 3
		_add_mesh(block.built_aprons, apron_material, _italian_clusters, cluster_seen, 0)


## A seat's town style (0: not built), by where it lies.
static func _style(lon_lat: Vector2) -> int:
	var inside := false
	for shape: Array in ITALY:
		inside = inside or Geometry2D.is_point_in_polygon(lon_lat, PackedVector2Array(shape))
	if not inside:
		return 0
	var lon := lon_lat.x
	var lat := lon_lat.y
	if lat > 43.75 and lat < 44.55 and lon > 7.4 and lon < 10.05 or (lon < 9.7 and lat > 41.3 and lat < 43.1):
		return LIGURIAN
	if lat > 44.05 or (lat > 43.5 and lon > 12.2):
		return LOMBARD
	if lat > 42.35 and lon < 13.4:
		return TUSCAN
	if lat > 41.25 and lon < 13.9:
		return ROMAN
	return SOUTHERN


## Regional cluster style (RegionStyle in crates/mapmesh/src/clusters.rs): Mediterranean red tile, northern grey slate,
## thatch and clay tile, Near Eastern and North African flat earth roofs, Japanese weathered wood/shingle, etc.
static func _region(lon_lat: Vector2) -> int:
	for shape: Array in ITALY:
		if Geometry2D.is_point_in_polygon(lon_lat, PackedVector2Array(shape)):
			return REGION_MEDITERRANEAN
	var lon := lon_lat.x
	var lat := lon_lat.y
	if lon < -25.0:
		return REGION_AMERICAS
	if (lon >= 130.6 and lon <= 147.0 and lat >= 30.0 and lat <= 46.0) or (lon >= 129.4 and lon < 130.6 and lat >= 30.0 and lat < 34.5):
		return REGION_JAPAN
	if lon >= 74.0 and lat >= 20.0 and not (lon < 98.0 and lat < 28.0):
		return REGION_EAST_ASIA
	if lon >= -20.0 and lon <= 55.0 and lat < 14.5:
		return REGION_AFRICA
	if lon >= -10.5 and lon <= 3.5 and lat >= 35.9 and lat <= 43.8:
		return REGION_MEDITERRANEAN
	if lon >= 32.0 and lon <= 34.8 and lat >= 34.4 and lat <= 35.8:
		return REGION_MEDITERRANEAN
	if lon >= -18.0 and lon <= 35.0 and lat >= 14.5 and (lat < 35.9 or (lon >= 6.5 and lon <= 11.6 and lat < 37.4)):
		return REGION_NEAR_EAST
	if lon >= 30.5 and lon <= 74.0 and lat >= 12.0 and lat < 42.5 and not (lat >= 40.5 and lon < 46.0):
		return REGION_NEAR_EAST
	if lon >= 62.0 and lon <= 130.0 and lat >= -12.0 and lat < 30.0:
		return REGION_SOUTH_ASIA
	if lon > -2.0 and lon < 7.5 and lat >= 42.0 and lat < 44.5:
		return REGION_MEDITERRANEAN
	if lon >= 13.7 and lon <= 30.5 and lat >= 34.5 and lat <= 43.6:
		return REGION_MEDITERRANEAN
	if lat >= 43.0 and lon >= -25.0 and lon <= 74.0:
		return REGION_NORTH_EUROPE
	return REGION_NORTH_EUROPE if lat > 42.0 else REGION_SOUTH_ASIA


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
	# The skirt: three coats, each wider and fainter, so the shade is soft, deepest at the foot.
	var next: ShaderMaterial = null
	for widths in [[0.7, 0.10], [0.4, 0.12], [0.18, 0.14]]:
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


## Gives a ground material (anything drawn with land_color.gdshaderinc) the land's colour as the terrain has it: the
## ground and cover textures and the grade, read from the terrain's material, a shader default where it left one.
func _share_land(m: ShaderMaterial, terrain: Terrain) -> void:
	for name in ["ground", "cover", "meadow", "soil", "haze", "shade_relief", "lift", "gain", "saturation", "warm_saturation", "warmth"]:
		var value: Variant = terrain.material.get_shader_parameter(name)
		if value == null:
			value = RenderingServer.shader_get_parameter_default(terrain.material.shader.get_rid(), name)
		m.set_shader_parameter(name, value)


## Asks for the towns near `focus` (map pixels) while the camera is low enough to show them, nearest first, and lets
## go of the farthest beyond TOWNS_KEPT.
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
	var near := []
	for i in _buildable:
		if _at[i].distance_to(focus) < BUILD_WITHIN:
			near.append(i)
	near.sort_custom(func(a: int, b: int) -> bool: return _at[a].distance_squared_to(focus) < _at[b].distance_squared_to(focus))
	near = near.slice(0, TOWNS_KEPT)
	var wanted := PackedInt32Array()
	var walls := PackedInt32Array()
	for i in near:
		if not _towns.has(i) or _towns[i].walls != _walls[i]:
			wanted.append(i)
			walls.append(_walls[i])
	if wanted != _wanted or walls != _wanted_walls:
		_wanted = wanted
		_wanted_walls = walls
		towns.want(wanted, walls)
	# The farthest go once there are too many.
	if _towns.size() > TOWNS_KEPT:
		var standing := _towns.keys()
		standing.sort_custom(func(a: int, b: int) -> bool: return _at[a].distance_squared_to(focus) > _at[b].distance_squared_to(focus))
		for i in standing.slice(0, _towns.size() - TOWNS_KEPT):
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
				var at := _wanted.find(i)
				if at >= 0:
					_wanted.remove_at(at)
					_wanted_walls.remove_at(at)
				_let_go(i)
				var node := Node3D.new()
				add_child(node)
				_towns[i] = {"walls": done.walls, "node": node}
				if done.kind == "town":
					var standing := _add_mesh(done.standing, city_materials[0], node, TOWN_SEEN_TO, done.style)
					if standing:
						_shade(standing.mesh, node)
						_keep_trees_off(standing, Forest.Mask.SOLID)
					_keep_trees_off(_add_mesh(done.ground, city_materials[2], node, GROUND_SEEN_TO, done.style), Forest.Mask.GROUND)
					_keep_trees_off(_add_mesh(done.roads, city_materials[3], node, GROUND_SEEN_TO, done.style), Forest.Mask.WAYS)
					if forest:
						forest.add_placed(node, done.trees)
				_inner_shown(i)


## No tree of the woods on what `mesh` covers (forest.gd's mask), if there is one.
func _keep_trees_off(mesh: MeshInstance3D, kind: Forest.Mask) -> void:
	if mesh and forest:
		forest.add_mask(mesh, kind)


## The shadow on the ground of what a mesh holds, and the darker skirt round its feet where it meets the ground.
## Their boxes are set about the ground, or Godot would measure the seen range to a box raised over the town and
## draw nothing.
func _shade(mesh: Mesh, parent: Node3D) -> void:
	for drawn_with in [city_materials[1], _skirt]:
		var shade := MeshInstance3D.new()
		shade.mesh = mesh
		shade.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		shade.material_override = drawn_with
		shade.visibility_range_end = SHADOWS_SEEN_TO
		parent.add_child(shade)
		_on_ground(shade)


## Seen out to a distance from the ground it stands on: Godot measures it to the middle of a mesh's box, so the box
## is set about that ground (from the relief under the town's middle).
func _on_ground(instance: MeshInstance3D) -> void:
	var aabb := instance.mesh.get_aabb()
	var mid := aabb.get_center()
	var top := _terrain.relief.surface_at(mid.x, mid.z) * _terrain.relief_scale + aabb.end.y + 2.0
	instance.custom_aabb = AABB(Vector3(aabb.position.x - 2.0, -0.5, aabb.position.z - 2.0),
		Vector3(aabb.size.x + 4.0, top + 0.5, aabb.size.z + 4.0))


func _let_go(i: int) -> void:
	if _towns.has(i):
		_towns[i].node.queue_free()
		_towns.erase(i)
		_inner_shown(i)


## The network's roads within seat `i`'s circle: drawn always while it stands no town, else only beyond where the
## town's own roads are drawn, so the net never stops short of a town.
func _inner_shown(i: int) -> void:
	if _inner_roads.has(i):
		var built: bool = _towns.has(i) and _towns[i].node.get_child_count() > 0
		_inner_roads[i].visibility_range_begin = GROUND_SEEN_TO - 1.0 if built else 0.0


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


## Shows the settlements up close in every mode (a closer vignette range on the flat maps), standing on ground
## `height_scale` world units a metre high.
func set_view(camera_height: float, height_scale: float, chart: bool) -> void:
	var band: Array = FLAT_CLOSE_UP_TO if chart else CLOSE_UP_TO
	var fade := 1.0 - smoothstep(band[0], band[1], camera_height)
	_chart = chart
	visible = fade > 0.0
	if visible:
		if _italian_clusters:
			_italian_clusters.visible = camera_height > TOWN_SEEN_TO
		for m in [material, apron_material]:
			m.set_shader_parameter("height_scale", height_scale)
			m.set_shader_parameter("fade", fade)
			m.set_shader_parameter("camera_height", camera_height)
		for m in city_materials:
			m.set_shader_parameter("height_scale", height_scale)
			m.set_shader_parameter("fade", fade)
		var s: Material = _skirt
		while s is ShaderMaterial:
			s.set_shader_parameter("height_scale", height_scale)
			s.set_shader_parameter("fade", fade)
			s = s.next_pass
