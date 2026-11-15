class_name Settlements
extends Node3D
## Each county's seat as a settlement on the ground (settlements.gdshader), in the terrain and political modes: a
## cluster of houses from the MegaKit (tools/build_houses.gd), more of them and bigger the more people the county has,
## set in a spiral around its seat on its own land; a walled county's ringed by walls and towers, and a keep at its
## middle. Houses are drawn many times life size, as the reference pictures draw them, and only up close (CLOSE_UP_TO). The map is cut
## into square blocks, each drawn as one MultiMesh per model, so the camera's view leaves out the rest and each block
## takes the simpler versions of its models from afar.
##
## On trial at one seat (CITY): a great port city drawn as one mesh of its own (crates/mapmesh's city, through the
## bridge): its fabric of blocks along the shore, its cathedral, palace, citadel, market, churches and walls, its
## harbor and ships (city.gdshader, with their shadows on the ground: city_shadow.gdshader), on the ground it has
## made (city_ground.gdshader): its streets and squares, and around it its fields, roads and villages.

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
## Camera heights over which settlements fade out.
const CLOSE_UP_TO := [260.0, 380.0]

## The county whose seat is built as a port city, by its name.
const CITY := "Genoa"
## How far (map pixels) the towns are that a city's roads may lead to.
const TOWNS := 45.0
## The surfaces a city is drawn with, as the shaders count them.
const SURFACES := ["plaster", "stone", "tiles", "wood", "brick", "cobble", "earth", "grass", "paving"]

var material: ShaderMaterial
## The city's: what stands, its shadows, its ground.
var city_materials: Array[ShaderMaterial] = []
var houses := 0
var _meshes := {}


func build(map: WorldMap, sim: SimHost, terrain: Terrain) -> void:
	material = ShaderMaterial.new()
	material.shader = load("res://map/settlements.gdshader")
	material.set_shader_parameter("relief_map", terrain.relief_texture)
	material.set_shader_parameter("map_size", Vector2(map.width, map.height))
	for model in HOUSES + [WALL, KEEP]:
		_meshes[model] = load("res://map/models/%s.res" % model)
	var seats: PackedVector2Array = sim.seats().seat
	var names: PackedStringArray = sim.seats().names
	var sizes := sim.county_sizes()
	var pops: PackedInt32Array = sizes.pop
	var walls: PackedInt32Array = sizes.walls
	# Instances by block and model: [Transform3D, roof Color] lists.
	var blocks := {}
	for i in pops.size():
		var at := map.project(seats[i].x, seats[i].y)
		if names[i] == CITY and _city(map, terrain, at, i + 1, pops[i], i, _towns(map, seats, pops, i, at)):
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


## The seats around seat `i` (at `at`) that a city's roads may lead to: x, z and people of each within TOWNS.
func _towns(map: WorldMap, seats: PackedVector2Array, pops: PackedInt32Array, i: int, at: Vector2) -> PackedFloat32Array:
	var out := PackedFloat32Array()
	for j in seats.size():
		var q := map.project(seats[j].x, seats[j].y)
		if j != i and q.distance_to(at) < TOWNS:
			out.append_array([q.x, q.y, pops[j]])
	return out


## Builds the port city at a seat, its roads toward `towns`; false if the seat is not by the water.
func _city(map: WorldMap, terrain: Terrain, at: Vector2, county: int, pop: int, seed: int, towns: PackedFloat32Array) -> bool:
	var site := PackedFloat32Array([at.x, at.y, county, pop, seed])
	site.append_array(towns)
	var city := MapMeshes.city(map.ids, terrain.coast_bytes, map.width, map.height, Terrain.COAST_ZERO, Terrain.COAST_STEPS, terrain.heights, site)
	if city.is_empty():
		return false
	for shader in ["city", "city_shadow", "city_ground"]:
		var m := ShaderMaterial.new()
		m.shader = load("res://map/%s.gdshader" % shader)
		m.set_shader_parameter("relief_map", terrain.relief_texture)
		m.set_shader_parameter("height_map", terrain.height_texture)
		m.set_shader_parameter("map_size", Vector2(map.width, map.height))
		city_materials.append(m)
	city_materials[2].set_shader_parameter("coast_map", terrain.coast_texture)
	for k in [0, 2]:
		city_materials[k].set_shader_parameter("noise_map", terrain.noise_texture)
		city_materials[k].set_shader_parameter("surfaces", _surfaces(""))
		city_materials[k].set_shader_parameter("unit", city.scale)
	city_materials[0].set_shader_parameter("reliefs", _surfaces("_n"))
	# The shadows are drawn after the borders and rivers, the ground before them.
	city_materials[1].render_priority = 4
	city_materials[0].next_pass = city_materials[1]
	for part in ["ground", "standing"]:
		var arrays := []
		arrays.resize(Mesh.ARRAY_MAX)
		arrays[Mesh.ARRAY_VERTEX] = city[part].positions
		arrays[Mesh.ARRAY_NORMAL] = city[part].normals
		arrays[Mesh.ARRAY_COLOR] = city[part].colors
		arrays[Mesh.ARRAY_TEX_UV] = city[part].uvs
		arrays[Mesh.ARRAY_CUSTOM0] = city[part].feet
		arrays[Mesh.ARRAY_INDEX] = city[part].indices
		var mesh := ArrayMesh.new()
		mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays, [], {}, Mesh.ARRAY_CUSTOM_RGBA_FLOAT << Mesh.ARRAY_FORMAT_CUSTOM0_SHIFT)
		var instance := MeshInstance3D.new()
		instance.mesh = mesh
		instance.material_override = city_materials[0 if part == "standing" else 2]
		instance.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		var aabb := mesh.get_aabb()
		instance.custom_aabb = AABB(aabb.position - Vector3(2, 10, 2), aabb.size + Vector3(4, 60, 4))
		add_child(instance)
	return true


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


## Shows the settlements up close in the terrain and political modes, standing on ground `height_scale` world units a
## metre high.
func set_view(camera_height: float, height_scale: float, chart: bool) -> void:
	var fade := 1.0 - smoothstep(CLOSE_UP_TO[0], CLOSE_UP_TO[1], camera_height)
	visible = not chart and fade > 0.0
	if visible:
		material.set_shader_parameter("height_scale", height_scale)
		material.set_shader_parameter("fade", fade)
		for m in city_materials:
			m.set_shader_parameter("height_scale", height_scale)
			m.set_shader_parameter("fade", fade)
