extends SceneTree
## Builds the houses, towers and walls that towns are drawn with (map/towns.gd) from Quaternius's Medieval Village
## MegaKit (CC0; `npm run models:download` puts it in data/raw/models). Each model is put together from the kit's
## walls, corners, roofs and chimneys on its 2 m grid, its colors baked into the vertices from the kit's textures (so a
## model is one surface with no textures), its roof's vertices marked for tinting by region (alpha 1), and simpler
## versions made for distance. Saved as map/models/<name>.res. Run with `npm run models:build`.

const KIT := "res://../data/raw/models/medieval_village_megakit/glTF/"
const OUT := "res://map/models/"

## Each model: name, width and depth (m, even), stories, the ground floor's walls, the upper floors', the roof, and
## whether it has a chimney.
const MODELS := [
	["cottage", 4, 4, 1, ["Wall_Plaster_Straight", "Wall_Plaster_Door_Round", "Wall_Plaster_Window_Thin_Round"], [], "Roof_RoundTiles_4x4", false],
	["cottage-long", 4, 6, 1, ["Wall_UnevenBrick_Straight", "Wall_UnevenBrick_Door_Round", "Wall_UnevenBrick_Window_Thin_Round"], [], "Roof_RoundTiles_4x6", true],
	["house", 4, 6, 2, ["Wall_Plaster_Straight", "Wall_Plaster_Door_Flat", "Wall_Plaster_Window_Wide_Flat"], ["Wall_Plaster_WoodGrid", "Wall_Plaster_Window_Wide_Flat2"], "Roof_RoundTiles_4x6", true],
	["townhouse", 4, 8, 3, ["Wall_UnevenBrick_Straight", "Wall_UnevenBrick_Door_Round", "Wall_UnevenBrick_Window_Wide_Round"], ["Wall_Plaster_WoodGrid", "Wall_Plaster_Window_Thin_Round"], "Roof_RoundTiles_4x8", true],
	["hall", 6, 8, 2, ["Wall_UnevenBrick_Straight", "Wall_UnevenBrick_Door_Flat", "Wall_UnevenBrick_Window_Wide_Flat"], ["Wall_Plaster_Window_Wide_Round", "Wall_Plaster_Straight"], "Roof_RoundTiles_6x8", true],
	["merchant", 6, 6, 3, ["Wall_Plaster_Straight", "Wall_Plaster_Door_RoundInset", "Wall_Plaster_Window_Wide_Round"], ["Wall_Plaster_WoodGrid", "Wall_Plaster_Window_Wide_Flat"], "Roof_RoundTiles_6x6", false],
	["manor", 8, 10, 2, ["Wall_UnevenBrick_Straight", "Wall_UnevenBrick_Door_Round", "Wall_UnevenBrick_Window_Wide_Round"], ["Wall_Plaster_Window_Wide_Round", "Wall_Plaster_WoodGrid"], "Roof_RoundTiles_8x10", true],
	["tower", 4, 4, 4, ["Wall_UnevenBrick_Straight", "Wall_UnevenBrick_Door_Round", "Wall_UnevenBrick_Window_Thin_Round"], ["Wall_UnevenBrick_Straight", "Wall_UnevenBrick_Window_Thin_Round"], "Roof_Tower_RoundTiles", false],
]
## A stretch of town wall: brick walls in a row, taller and thicker than a house's.
const WALL := ["wall", 6, "Wall_UnevenBrick_Straight", Vector3(1.0, 1.6, 3.0)]

var _scenes := {}
var _images := {}


func _init() -> void:
	DirAccess.make_dir_recursive_absolute(ProjectSettings.globalize_path(OUT))
	for spec in MODELS:
		var tool := SurfaceTool.new()
		tool.begin(Mesh.PRIMITIVE_TRIANGLES)
		_house(tool, spec)
		_save(tool, spec[0])
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	for i in WALL[1] / 2:
		_put(tool, WALL[2], Transform3D(Basis().scaled(WALL[3]), Vector3(-WALL[1] / 2.0 + 1.0 + 2.0 * i, 0.0, 0.0)))
	_save(tool, WALL[0])
	quit()


## A house: walls on each side of each story, posts at the corners, the roof on top and perhaps a chimney.
func _house(tool: SurfaceTool, spec: Array) -> void:
	var w: int = spec[1]
	var d: int = spec[2]
	var stories: int = spec[3]
	var ground: Array = spec[4]
	var upper: Array = spec[5] if not spec[5].is_empty() else ground
	var k := 0
	for story in stories:
		var y := 3.0 * story
		var pieces: Array = ground if story == 0 else upper
		# The long sides face +z and -z, the short ones +x and -x; the door on the front's middle.
		for side in 4:
			var along := w if side < 2 else d
			for i in along / 2:
				var offset := -along / 2.0 + 1.0 + 2.0 * i
				var piece: String = pieces[0]
				if story == 0 and side == 0 and i == along / 4:
					piece = pieces[1]
				elif (i + side + story) % 2 == 1 and pieces.size() > 2:
					piece = pieces[2]
				elif (i + side + story) % 2 == 1 and pieces.size() == 2:
					piece = pieces[1]
				var basis := Basis(Vector3.UP, [0.0, PI, PI / 2.0, -PI / 2.0][side])
				var at: Vector3 = [Vector3(offset, y, d / 2.0), Vector3(-offset, y, -d / 2.0),
					Vector3(w / 2.0, y, -offset), Vector3(-w / 2.0, y, offset)][side]
				_put(tool, piece, Transform3D(basis, at))
				k += 1
		for corner in [Vector2(1, 1), Vector2(-1, 1), Vector2(1, -1), Vector2(-1, -1)]:
			_put(tool, "Corner_Exterior_Wood", Transform3D(Basis(), Vector3(corner.x * w / 2.0, y, corner.y * d / 2.0)))
	_put(tool, spec[6], Transform3D(Basis(), Vector3(0.0, 3.0 * stories, 0.0)), true)
	if spec[7]:
		_put(tool, "Prop_Chimney", Transform3D(Basis(), Vector3(w / 4.0, 3.0 * stories, -d / 4.0)))


## Adds a kit piece's triangles at `where`, colored from its textures at each vertex.
func _put(tool: SurfaceTool, piece: String, where: Transform3D, roof := false) -> void:
	var root: Node3D = _scene(piece)
	for node in root.find_children("*", "MeshInstance3D", true, false):
		var instance := node as MeshInstance3D
		var to := where * _local(instance, root)
		var mesh := instance.mesh
		for s in mesh.get_surface_count():
			var material := instance.get_active_material(s) as BaseMaterial3D
			var tiles := material != null and material.resource_name.contains("RoundTiles")
			var arrays := mesh.surface_get_arrays(s)
			var vertices: PackedVector3Array = arrays[Mesh.ARRAY_VERTEX]
			var normals: PackedVector3Array = arrays[Mesh.ARRAY_NORMAL]
			var uvs: PackedVector2Array = arrays[Mesh.ARRAY_TEX_UV] if arrays[Mesh.ARRAY_TEX_UV] else PackedVector2Array()
			var indices: PackedInt32Array = arrays[Mesh.ARRAY_INDEX] if arrays[Mesh.ARRAY_INDEX] else PackedInt32Array(range(vertices.size()))
			for i in indices:
				var color := _color(material, uvs[i] if i < uvs.size() else Vector2.ZERO)
				color.a = 1.0 if roof and tiles else 0.0
				tool.set_color(color)
				tool.set_normal((to.basis * normals[i]).normalized())
				tool.add_vertex(to * vertices[i])


func _local(node: Node3D, root: Node3D) -> Transform3D:
	var t := Transform3D()
	var n: Node = node
	while n != null and n != root:
		t = (n as Node3D).transform * t
		n = n.get_parent()
	return t


func _scene(piece: String) -> Node3D:
	if not _scenes.has(piece):
		var doc := GLTFDocument.new()
		var state := GLTFState.new()
		var error := doc.append_from_file(ProjectSettings.globalize_path(KIT + piece + ".gltf"), state)
		assert(error == OK, "can't read %s: run npm run models:download" % piece)
		_scenes[piece] = doc.generate_scene(state)
	return _scenes[piece]


## The material's color at a point of its texture, a little darkened toward its average so the colors don't flicker.
func _color(material: BaseMaterial3D, uv: Vector2) -> Color:
	if material == null:
		return Color(0.6, 0.6, 0.6)
	var texture := material.albedo_texture
	if texture == null:
		return material.albedo_color
	if not _images.has(texture):
		var image := texture.get_image()
		if image.is_compressed():
			image.decompress()
		image.resize(64, 64, Image.INTERPOLATE_LANCZOS)
		_images[texture] = image
	var image: Image = _images[texture]
	var x := posmod(int(uv.x * 64.0), 64)
	var y := posmod(int(uv.y * 64.0), 64)
	return image.get_pixel(x, y) * material.albedo_color


## Merges the triangles, makes simpler versions for distance, and saves the model.
func _save(tool: SurfaceTool, model: String) -> void:
	tool.index()
	var arrays := tool.commit_to_arrays()
	var importer := ImporterMesh.new()
	importer.add_surface(Mesh.PRIMITIVE_TRIANGLES, arrays)
	importer.generate_lods(25.0, 60.0, [])
	var mesh := importer.get_mesh()
	var triangles: int = arrays[Mesh.ARRAY_INDEX].size() / 3
	var error := ResourceSaver.save(mesh, OUT + model + ".res", ResourceSaver.FLAG_COMPRESS)
	print("%s: %d triangles, %d simpler versions%s" % [model, triangles, importer.get_surface_lod_count(0),
		"" if error == OK else ", not saved (%d)" % error])
