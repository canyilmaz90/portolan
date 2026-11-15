class_name ArmyFigures
extends Node3D
## Armies on the ground up close, in the terrain, political and resources modes: each a small group of figures under
## its banner (ui/army_markers.gd draws the plate with its men above them): a standard-bearer flying its nation's
## color, and a figure for each of its main arms, foot, horse and guns, in the share it has of them. The figures
## bob as they march. Built from boxes here, colored in their vertices; the parts in the nation's color (alpha 1)
## take it from each instance's custom data. Drawn many times life size, as towns are (map/towns.gd).

## Map pixels a metre: figures stand larger than towns' houses, so they read at a glance.
const SCALE := 0.7
## Map pixels between figures of a group.
const GAP := 1.9
## How far in front of its banner's plate (south, toward the camera) a group stands, in map pixels.
const IN_FRONT := 2.8
## Camera heights over which figures fade out.
const CLOSE_UP_TO := [260.0, 380.0]
## Figures in a group besides the standard-bearer.
const FIGURES := 3

enum Kind { BANNER, FOOT, HORSE, GUN }

var map: WorldMap
var markers: ArmyMarkers
var material: ShaderMaterial
var _multimeshes: Array[MultiMesh] = []


## Off until the armies' own step gives them figures in scale with the towns: until then an army is its banner alone.
const SHOWN := false


func build(world_map: WorldMap, army_markers: ArmyMarkers, relief_texture: Texture2D) -> void:
	map = world_map
	markers = army_markers
	material = ShaderMaterial.new()
	material.shader = load("res://map/army_figures.gdshader")
	material.set_shader_parameter("relief_map", relief_texture)
	material.set_shader_parameter("map_size", Vector2(map.width, map.height))
	for kind in Kind.values():
		var multimesh := MultiMesh.new()
		multimesh.transform_format = MultiMesh.TRANSFORM_3D
		multimesh.use_custom_data = true
		multimesh.mesh = _mesh(kind)
		_multimeshes.append(multimesh)
		var instance := MultiMeshInstance3D.new()
		instance.multimesh = multimesh
		instance.material_override = material
		instance.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		instance.custom_aabb = AABB(Vector3(-map.width, -10.0, 0.0), Vector3(3.0 * map.width, 80.0, map.height))
		add_child(instance)


## Places every army's group where its banner stands, for a camera at `camera_height` on ground `height_scale`
## world units a metre high.
func update(camera_height: float, height_scale: float, chart: bool) -> void:
	var fade := 1.0 - smoothstep(CLOSE_UP_TO[0], CLOSE_UP_TO[1], camera_height)
	visible = SHOWN and not chart and fade > 0.0 and not markers.armies.is_empty()
	if not visible:
		return
	material.set_shader_parameter("height_scale", height_scale)
	material.set_shader_parameter("fade", fade)
	var armies: Dictionary = markers.armies
	var ids: PackedInt32Array = armies.id
	var lists: Array = [[], [], [], []]
	var view := markers.cam.view_rect().grow(8.0)
	for i in ids.size():
		var at: Vector2 = markers.army_point(i) + Vector2(0.0, IN_FRONT)
		if not view.has_point(at):
			continue
		var owner: int = armies.owner[i]
		var color := Color.html(map.holders[owner - 1].color)
		var marching: bool = armies.next[i] != 0
		# Facing where it marches, else south.
		var heading := 0.0
		if marching:
			var to: Vector2 = markers.county_point(armies.next[i]) - at
			heading = atan2(to.x, to.y)
		var arms: PackedInt32Array = armies.arms[i] if armies.has("arms") else PackedInt32Array([1, 0, 0])
		var kinds := _figures(arms)
		var custom := Color(color.r, color.g, color.b, 1.0 if marching else 0.0)
		var basis := Basis(Vector3.UP, heading)
		lists[Kind.BANNER].append([Transform3D(basis.scaled(Vector3.ONE * SCALE), Vector3(at.x, 0.0, at.y)), custom])
		for k in kinds.size():
			var offset := basis * Vector3((k - 1) * GAP, 0.0, -GAP * (1.0 if k == 1 else 0.6))
			var place := Vector3(at.x, 0.0, at.y) + offset
			lists[kinds[k]].append([Transform3D(basis.scaled(Vector3.ONE * SCALE), place), Color(custom.r, custom.g, custom.b, custom.a + 0.01 * k)])
	for kind in Kind.values():
		var multimesh := _multimeshes[kind]
		var list: Array = lists[kind]
		if multimesh.instance_count < list.size():
			multimesh.instance_count = list.size() + 64
		multimesh.visible_instance_count = list.size()
		for k in list.size():
			multimesh.set_instance_transform(k, list[k][0])
			multimesh.set_instance_custom_data(k, list[k][1])


## The figures for an army whose regiments are [foot, horse, guns]: FIGURES of them, shared out by the arms' sizes,
## each arm it has getting at least one while there's room.
static func _figures(arms: PackedInt32Array) -> Array:
	var total := maxi(arms[0] + arms[1] + arms[2], 1)
	var out := []
	var kinds := [Kind.FOOT, Kind.HORSE, Kind.GUN]
	var counts := [0, 0, 0]
	for a in 3:
		if arms[a] > 0:
			counts[a] = 1
	while counts[0] + counts[1] + counts[2] < FIGURES:
		var best := 0
		for a in 3:
			if float(arms[a]) / total - float(counts[a]) / FIGURES > float(arms[best]) / total - float(counts[best]) / FIGURES:
				best = a
		counts[best] += 1
	for a in 3:
		for c in counts[a]:
			out.append(kinds[a])
	return out.slice(0, FIGURES)


## A figure's mesh, in metres, standing on the ground at its origin and facing +z.
static func _mesh(kind: Kind) -> ArrayMesh:
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	var skin := Color(0.78, 0.6, 0.45, 0.0)
	var wood := Color(0.4, 0.28, 0.16, 0.0)
	var iron := Color(0.55, 0.56, 0.58, 0.0)
	var dark := Color(0.2, 0.17, 0.14, 0.0)
	var own := Color(1, 1, 1, 1.0)
	match kind:
		Kind.BANNER:
			_box(tool, Vector3(0, 0.6, 0), Vector3(0.35, 1.2, 0.25), dark)
			_box(tool, Vector3(0, 1.6, 0), Vector3(0.6, 0.9, 0.35), own)
			_box(tool, Vector3(0, 2.25, 0), Vector3(0.32, 0.32, 0.32), skin)
			_box(tool, Vector3(0.35, 2.4, 0), Vector3(0.08, 4.8, 0.08), wood)
			_box(tool, Vector3(1.0, 4.1, 0), Vector3(1.3, 0.9, 0.05), own)
		Kind.FOOT:
			_box(tool, Vector3(0, 0.6, 0), Vector3(0.35, 1.2, 0.25), dark)
			_box(tool, Vector3(0, 1.6, 0), Vector3(0.6, 0.9, 0.35), own)
			_box(tool, Vector3(0, 2.25, 0), Vector3(0.32, 0.32, 0.32), skin)
			_box(tool, Vector3(0, 2.48, 0), Vector3(0.38, 0.14, 0.38), iron)
			_box(tool, Vector3(0.38, 1.9, 0.05), Vector3(0.07, 3.4, 0.07), wood)
			_box(tool, Vector3(0.38, 3.65, 0.05), Vector3(0.12, 0.3, 0.12), iron)
			_box(tool, Vector3(-0.36, 1.45, 0.12), Vector3(0.1, 0.9, 0.7), own.darkened(0.3))
		Kind.HORSE:
			var horse := Color(0.36, 0.25, 0.16, 0.0)
			for leg in [Vector3(-0.3, 0.5, 0.75), Vector3(0.3, 0.5, 0.75), Vector3(-0.3, 0.5, -0.75), Vector3(0.3, 0.5, -0.75)]:
				_box(tool, leg, Vector3(0.18, 1.0, 0.18), horse)
			_box(tool, Vector3(0, 1.3, 0), Vector3(0.75, 0.7, 2.0), horse)
			_box(tool, Vector3(0, 1.9, 1.05), Vector3(0.35, 0.9, 0.4), horse)
			_box(tool, Vector3(0, 2.2, 1.35), Vector3(0.3, 0.3, 0.6), horse)
			_box(tool, Vector3(0, 1.25, 0), Vector3(0.8, 0.3, 1.0), own)
			_box(tool, Vector3(0, 2.1, -0.1), Vector3(0.55, 0.85, 0.35), own)
			_box(tool, Vector3(0, 2.75, -0.1), Vector3(0.3, 0.3, 0.3), skin)
			_box(tool, Vector3(0.4, 2.3, 0.8), Vector3(0.07, 0.07, 3.0), wood)
		Kind.GUN:
			_box(tool, Vector3(0, 0.75, 0.1), Vector3(0.5, 0.5, 2.6), iron.darkened(0.2))
			_box(tool, Vector3(0, 0.45, -0.3), Vector3(0.9, 0.25, 1.6), wood)
			for side in [-0.55, 0.55]:
				_box(tool, Vector3(side, 0.45, -0.3), Vector3(0.12, 0.9, 0.9), wood.darkened(0.2))
			_box(tool, Vector3(0.9, 0.6, -1.4), Vector3(0.4, 1.2, 0.25), dark)
			_box(tool, Vector3(0.9, 1.45, -1.4), Vector3(0.55, 0.7, 0.3), own)
	tool.generate_normals()
	return tool.commit()


## A box centered at `at`, of `size`, in `color`.
static func _box(tool: SurfaceTool, at: Vector3, size: Vector3, color: Color) -> void:
	var h := size / 2.0
	var corners := [
		Vector3(-h.x, -h.y, -h.z), Vector3(h.x, -h.y, -h.z), Vector3(h.x, h.y, -h.z), Vector3(-h.x, h.y, -h.z),
		Vector3(-h.x, -h.y, h.z), Vector3(h.x, -h.y, h.z), Vector3(h.x, h.y, h.z), Vector3(-h.x, h.y, h.z),
	]
	var faces := [[0, 3, 2, 1], [4, 5, 6, 7], [0, 4, 7, 3], [1, 2, 6, 5], [3, 7, 6, 2], [0, 1, 5, 4]]
	tool.set_color(color)
	for f in faces:
		for i in [0, 1, 2, 0, 2, 3]:
			tool.add_vertex(at + corners[f[i]])
