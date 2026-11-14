class_name Settlements
extends Node3D
## Each county's seat as a settlement on the ground (settlements.gdshader), in the terrain and political modes: a
## cluster of houses from the MegaKit (tools/build_houses.gd), more of them and bigger the more people the county has,
## set in a spiral around its seat on its own land; a walled county's ringed by walls and towers, and a keep at its
## middle. Houses are drawn many times life size, as the reference pictures draw them, and only up close (CLOSE_UP_TO). The map is cut
## into square blocks, each drawn as one MultiMesh per model, so the camera's view leaves out the rest and each block
## takes the simpler versions of its models from afar.
##
## On trial in one region (TRIAL): towns that belong to the land (crates/mapmesh's towns, through the bridge): many
## small buildings on lots along streets, grown over the flat ground of their county in an outline of their own,
## inside walls that follow it, on ground they have cleared (town_ground.gdshader), with trees among and around them.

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

## The region where the new towns are tried: longitudes and latitudes (northern Italy, from the Alps to the
## Apennines).
const TRIAL := Rect2(6.6, 43.9, 7.2, 3.3)

var material: ShaderMaterial
## The ground the new towns have cleared.
var ground_material: ShaderMaterial
var houses := 0
var _meshes := {}


func build(map: WorldMap, sim: SimHost, terrain: Terrain) -> void:
	material = ShaderMaterial.new()
	material.shader = load("res://map/settlements.gdshader")
	material.set_shader_parameter("relief_map", terrain.relief_texture)
	material.set_shader_parameter("map_size", Vector2(map.width, map.height))
	ground_material = ShaderMaterial.new()
	ground_material.shader = load("res://map/town_ground.gdshader")
	ground_material.set_shader_parameter("relief_map", terrain.relief_texture)
	ground_material.set_shader_parameter("height_map", terrain.height_texture)
	ground_material.set_shader_parameter("coast_map", terrain.coast_texture)
	ground_material.set_shader_parameter("noise_map", terrain.noise_texture)
	ground_material.set_shader_parameter("map_size", Vector2(map.width, map.height))
	for model in HOUSES + [WALL, KEEP]:
		_meshes[model] = load("res://map/models/%s.res" % model)
	var town_models := TownModels.build()
	for kind in town_models.size():
		_meshes[kind] = town_models[kind]
	var seats: PackedVector2Array = sim.seats().seat
	var ports: PackedVector2Array = sim.seats().port
	var sizes := sim.county_sizes()
	var pops: PackedInt32Array = sizes.pop
	var walls: PackedInt32Array = sizes.walls
	# Instances by block and model: [Transform3D, roof Color] lists.
	var blocks := {}
	# The new towns' sites (seven floats each, as the bridge takes them) and their counties.
	var sites := PackedFloat32Array()
	var trial: Array[int] = []
	for i in pops.size():
		var at := map.project(seats[i].x, seats[i].y)
		if TRIAL.has_point(seats[i]):
			sites.append_array([at.x, at.y, i + 1, pops[i], walls[i], 0.0 if is_nan(ports[i].x) else 1.0, i])
			trial.append(i)
			continue
		var key := Vector2i(floori(at.x / BLOCK), floori(at.y / BLOCK))
		if not blocks.has(key):
			blocks[key] = {}
		_settlement(blocks[key], map, at, i + 1, pops[i], walls[i], _roof(seats[i]), i)
	var towns := MapMeshes.towns(map.ids, terrain.coast_bytes, map.width, map.height, Terrain.COAST_ZERO, Terrain.COAST_STEPS, terrain.heights, sites)
	# The cleared ground of each block's towns: [vertices, how much of a town each is, indices].
	var grounds := {}
	for t in towns.size():
		var roof := _roof(seats[trial[t]])
		var pieces: PackedFloat32Array = towns[t].pieces
		for k in range(0, pieces.size(), 8):
			var at := Vector3(pieces[k + 1], 0.0, pieces[k + 2])
			var key := Vector2i(floori(at.x / BLOCK), floori(at.z / BLOCK))
			if not blocks.has(key):
				blocks[key] = {}
			var basis := Basis(Vector3.UP, -pieces[k + 3]) * Basis.from_scale(Vector3(pieces[k + 4], pieces[k + 5], pieces[k + 6]))
			_add(blocks[key], int(pieces[k]), Transform3D(basis, at), Color(roof.r, roof.g, roof.b, pieces[k + 7]))
		var ground: PackedFloat32Array = towns[t].ground
		if ground.is_empty():
			continue
		var block := Vector2i(floori(ground[0] / BLOCK), floori(ground[1] / BLOCK))
		if not grounds.has(block):
			grounds[block] = [PackedVector3Array(), PackedVector2Array(), PackedInt32Array()]
		var first: int = grounds[block][0].size()
		for k in range(0, ground.size(), 3):
			grounds[block][0].append(Vector3(ground[k], 0.0, ground[k + 1]))
			grounds[block][1].append(Vector2(ground[k + 2], 0.0))
		for index in towns[t].indices:
			grounds[block][2].append(first + index)
	for block in grounds:
		var arrays := []
		arrays.resize(Mesh.ARRAY_MAX)
		arrays[Mesh.ARRAY_VERTEX] = grounds[block][0]
		arrays[Mesh.ARRAY_TEX_UV] = grounds[block][1]
		arrays[Mesh.ARRAY_INDEX] = grounds[block][2]
		var mesh := ArrayMesh.new()
		mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
		var instance := MeshInstance3D.new()
		instance.mesh = mesh
		instance.material_override = ground_material
		instance.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		var aabb := mesh.get_aabb()
		instance.custom_aabb = AABB(aabb.position - Vector3(0, 10, 0), aabb.size + Vector3(0, 60, 0))
		add_child(instance)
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


func _add(block: Dictionary, model: Variant, where: Transform3D, roof: Color) -> void:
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
		ground_material.set_shader_parameter("height_scale", height_scale)
		ground_material.set_shader_parameter("fade", fade)
