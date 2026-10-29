class_name Marks
extends Node3D
## The portolan chart's drawings (marks.gdshader): hills in profile wherever the land is high and rough (the bridge's
## Heights.hills), in tiers each shown over its own band of camera heights so the hills stay a drawing's size on screen;
## and castles flying their holder's pennant at each nation's capital and at the great towns and ports. Built the first
## time the chart is shown.

## Each tier of hills: their spacing (map pixels), and the camera heights over which they show, fading in from the first
## to the second and out from the third to the fourth.
const HILL_TIERS := [
	[30.0, [1300.0, 1500.0, 2800.0, 3400.0]],
	[13.0, [560.0, 660.0, 1300.0, 1500.0]],
	[5.5, [0.0, 0.0, 560.0, 660.0]],
]
## Castles stand at every nation's capital, at towns this big, and at ports half this big.
const GREAT_TOWN := 70000
## A castle's size on the map (map pixels), kept between the shader's sizes on screen; the camera height up to which
## castles show.
const CASTLE_SIZE := 9.0
const CASTLES_UP_TO := [2600.0, 3000.0]

var built := false
## [instances (three copies for the wrap), material, band] per tier of hills, then the castles'.
var _layers: Array = []


func build(heights: Heights, map: WorldMap, sim: SimHost) -> void:
	built = true
	var hills_art: Texture2D = load("res://map/art/hills.svg")
	for tier in HILL_TIERS:
		var list := heights.hills(tier[0], 1483)
		var count := list.size() / 4
		var multimesh := _multimesh(count)
		for i in count:
			var size := list[4 * i + 2]
			var basis := Basis.from_scale(Vector3(size, 1.0, size))
			multimesh.set_instance_transform(i, Transform3D(basis, Vector3(list[4 * i], 0.0, list[4 * i + 1] - 0.35 * size)))
			multimesh.set_instance_custom_data(i, Color(list[4 * i + 3], 0.0, 0.0, 0.0))
		var material := _material(hills_art, 3.0, false)
		material.set_shader_parameter("max_px", 46.0)
		_layers.append([_place(multimesh, material, map.width), material, tier[1]])

	var towns := sim.towns()
	var county_of: PackedInt32Array = towns.county
	var pops: PackedInt32Array = towns.pop
	var ports: PackedInt32Array = towns.port
	var lon_lat: PackedVector2Array = towns.lon_lat
	# Each county's greatest town, for the capitals.
	var greatest := {}
	for i in pops.size():
		var county := county_of[i]
		if not greatest.has(county) or pops[i] > pops[greatest[county]]:
			greatest[county] = i
	var chosen := {}
	for n in range(1, map.holders.size() + 1):
		var capital: int = sim.nation(n).get("capital", 0)
		if greatest.has(capital):
			chosen[greatest[capital]] = true
	for i in pops.size():
		if pops[i] >= GREAT_TOWN or (ports[i] == 1 and pops[i] >= GREAT_TOWN / 2):
			chosen[i] = true
	var at := []
	for i in chosen:
		at.append([map.project(lon_lat[i].x, lon_lat[i].y), county_of[i]])
	# North to south, so nearer castles stand in front.
	at.sort_custom(func(a, b): return a[0].y < b[0].y)
	var multimesh := _multimesh(at.size())
	for i in at.size():
		var basis := Basis.from_scale(Vector3(CASTLE_SIZE, 1.0, CASTLE_SIZE))
		multimesh.set_instance_transform(i, Transform3D(basis, Vector3(at[i][0].x, 0.0, at[i][0].y - 0.4 * CASTLE_SIZE)))
		multimesh.set_instance_custom_data(i, Color(0.0, at[i][1], 0.0, 0.0))
	var material := _material(load("res://map/art/castle.svg"), 1.0, true)
	material.set_shader_parameter("min_px", 16.0)
	material.set_shader_parameter("max_px", 40.0)
	map.share_politics(material)
	material.render_priority = 4
	_layers.append([_place(multimesh, material, map.width), material, [0.0, 0.0, CASTLES_UP_TO[0], CASTLES_UP_TO[1]]])


## Shows each tier of drawings over its band of camera heights.
func set_view(camera_height: float) -> void:
	for layer in _layers:
		var band: Array = layer[2]
		var opacity := Names.rise(band[0], band[1], camera_height) * (1.0 - Names.rise(band[2], band[3], camera_height))
		layer[1].set_shader_parameter("opacity", opacity)
		for instance in layer[0]:
			instance.visible = opacity > 0.01


func _multimesh(count: int) -> MultiMesh:
	var multimesh := MultiMesh.new()
	multimesh.transform_format = MultiMesh.TRANSFORM_3D
	multimesh.use_custom_data = true
	var quad := PlaneMesh.new()
	quad.size = Vector2.ONE
	multimesh.mesh = quad
	multimesh.instance_count = count
	return multimesh


func _material(art: Texture2D, cells: float, castles: bool) -> ShaderMaterial:
	var material := ShaderMaterial.new()
	material.shader = preload("res://map/marks.gdshader")
	material.set_shader_parameter("atlas", art)
	material.set_shader_parameter("cells", cells)
	material.set_shader_parameter("castles", castles)
	material.render_priority = 3
	return material


## Three copies side by side for the wrap.
func _place(multimesh: MultiMesh, material: ShaderMaterial, width: float) -> Array:
	var copies := []
	for copy in [-1, 0, 1]:
		var instance := MultiMeshInstance3D.new()
		instance.multimesh = multimesh
		instance.material_override = material
		instance.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		instance.position.x = copy * width
		add_child(instance)
		copies.append(instance)
	return copies
