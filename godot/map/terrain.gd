class_name Terrain
extends Node3D
## The ground up close (terrain.gdshader): heights, painted ground and water, drawn as square chunks of one grid mesh,
## finer near the camera. Each time the view changes, chunks are picked from a quadtree over the map, splitting while
## a chunk is large for its distance, and drawn as one MultiMesh. The ground is raised by the relief (the heights
## smoothed, level along the shores) and shaded by the heights; the relief is also kept on the CPU (the bridge's
## Heights), so the camera finds the ground it sees.

const DATA := "res://data/terrain/"
## The coast field written by scripts/map/export.ts (metadata in counties.json): coast_zero + coast_steps x the signed
## distance to the shore in map pixels, positive on land.
const MAP_META := "res://data/map/counties.json"
const COAST := "res://data/map/coast.r8.zst"
const COAST_ZERO := 128.0
const COAST_STEPS := 12.0
## Quads along a chunk's side, and the largest and smallest chunks' sides in map pixels.
const QUADS := 32
const ROOT := 1024.0
const LEAF := 16.0
## A chunk splits while its side is more than this times its distance from the camera: its quads then span at most
## about 63 x SPLIT screen pixels on a view 1080 pixels high (30° field of view).
const SPLIT := 0.2
const MAX_CHUNKS := 4096
## The side of the tiling noise the shader's patterns read (MapMeshes.noise), in texels.
const NOISE_SIZE := 256

var heights := Heights.new()
## The ground as it is raised.
var relief := Heights.new()
var material := ShaderMaterial.new()
var height_texture: ImageTexture
var relief_texture: ImageTexture
var coast_texture: ImageTexture
var depth_texture: Texture2D
## The tiling noise the ground's patterns read (the flat maps' grain too).
var noise_texture: ImageTexture
## The coast field's bytes and encoding, for towns and port names.
var coast_bytes: PackedByteArray
var coast_size := Vector2(8192.0, 4096.0)
var coast_zero := COAST_ZERO
var coast_steps := COAST_STEPS
## Chunks drawn now.
var chunks := 0
var _map_size: Vector2
var _multimesh := MultiMesh.new()
var _buffer := PackedFloat32Array()
## Map pixels a cell of the heights (1, or less where the terrain is finer than the map).
var height_cell := 1.0
## Map pixels a cell of the relief, and world units a metre of it, as scripts/terrain/export.ts made it (terrain.json).
var relief_cell := 2
var relief_scale := 0.0035


func load_terrain(map_size: Vector2, lat_top: float) -> void:
	_map_size = map_size
	var w := int(map_size.x)
	var h := int(map_size.y)
	# The heights may be finer than the map (terrain.json's detail: scripts/terrain/export.ts).
	var detail := 1
	if FileAccess.file_exists(DATA + "terrain.json"):
		var made: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(DATA + "terrain.json"))
		detail = int(made.detail)
		relief_cell = int(made.get("reliefCell", relief_cell))
		relief_scale = float(made.get("reliefScale", relief_scale))
	height_cell = 1.0 / detail
	var raw := FileAccess.get_file_as_bytes(DATA + "height.i16.zst").decompress(w * h * 2 * detail * detail, FileAccess.COMPRESSION_ZSTD)
	var error := heights.load(raw, w * detail, h * detail, height_cell)
	if error:
		push_error("terrain heights: " + error)
	var image := Image.create_from_data(w * detail, h * detail, false, Image.FORMAT_RH, heights.half_floats())
	image.generate_mipmaps()
	height_texture = ImageTexture.create_from_image(image)
	@warning_ignore("integer_division")
	var cells := Vector2i(w / relief_cell, h / relief_cell)
	raw = FileAccess.get_file_as_bytes(DATA + "relief.i16.zst").decompress(cells.x * cells.y * 2, FileAccess.COMPRESSION_ZSTD)
	error = relief.load(raw, cells.x, cells.y, float(relief_cell))
	if error:
		push_error("terrain relief: " + error)
	image = Image.create_from_data(cells.x, cells.y, false, Image.FORMAT_RH, relief.half_floats())
	image.generate_mipmaps()
	relief_texture = ImageTexture.create_from_image(image)
	var cw := w
	var ch := h
	if FileAccess.file_exists(MAP_META):
		var meta: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(MAP_META))
		var cm: Dictionary = meta.get("coast", {})
		cw = int(cm.get("width", w))
		ch = int(cm.get("height", h))
		coast_zero = float(cm.get("zero", COAST_ZERO))
		coast_steps = float(cm.get("stepsPerPixel", COAST_STEPS))
	coast_size = Vector2(cw, ch)
	coast_bytes = FileAccess.get_file_as_bytes(COAST).decompress(cw * ch, FileAccess.COMPRESSION_ZSTD)
	var coast := Image.create_from_data(cw, ch, false, Image.FORMAT_R8, coast_bytes)
	coast.generate_mipmaps()
	coast_texture = ImageTexture.create_from_image(coast)

	material.shader = load("res://map/terrain.gdshader")
	material.set_shader_parameter("height_map", height_texture)
	material.set_shader_parameter("relief_map", relief_texture)
	material.set_shader_parameter("relief_cell", float(relief_cell))
	material.set_shader_parameter("height_cell", height_cell)
	share_coast(material)
	material.set_shader_parameter("ground", load(DATA + "ground.webp"))
	material.set_shader_parameter("cover", load(DATA + "cover.webp"))
	material.set_shader_parameter("meadow", _grain("grass"))
	material.set_shader_parameter("soil", _grain("earth"))
	material.set_shader_parameter("canopy_albedo", _forest_tex("canopy_albedo.png"))
	material.set_shader_parameter("canopy_data", _forest_tex("canopy_data.png"))
	material.set_shader_parameter("forest_trial", 0)
	depth_texture = load(DATA + "depth.webp")
	material.set_shader_parameter("depth_map", depth_texture)
	material.set_shader_parameter("map_size", map_size)
	material.set_shader_parameter("lat_top", lat_top)
	var noise := Image.create_from_data(NOISE_SIZE, NOISE_SIZE, false, Image.FORMAT_RGBA8, MapMeshes.noise(NOISE_SIZE, 1483))
	noise.generate_mipmaps()
	noise_texture = ImageTexture.create_from_image(noise)
	material.set_shader_parameter("noise_map", noise_texture)

	_multimesh.transform_format = MultiMesh.TRANSFORM_3D
	_multimesh.mesh = _grid()
	_multimesh.instance_count = MAX_CHUNKS
	_multimesh.visible_instance_count = 0
	_buffer.resize(MAX_CHUNKS * 12)
	var instance := MultiMeshInstance3D.new()
	instance.multimesh = _multimesh
	instance.material_override = material
	instance.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	# The shader lifts the ground, and chunks reach a map's width either side for the wrap.
	instance.custom_aabb = AABB(Vector3(-map_size.x, -100.0, 0.0), Vector3(3.0 * map_size.x, 200.0, map_size.y))
	add_child(instance)


## Sets the coast field and its encoding on any shader material that includes coast.gdshaderinc.
func share_coast(m: ShaderMaterial) -> void:
	m.set_shader_parameter("coast_map", coast_texture)
	m.set_shader_parameter("coast_size", coast_size)
	m.set_shader_parameter("coast_zero", coast_zero)
	m.set_shader_parameter("coast_steps", coast_steps)


## Sets how high the ground stands (world units a metre) for every shader that uses terrain.gdshaderinc.
func set_height_scale(scale: float) -> void:
	material.set_shader_parameter("height_scale", scale)


## Sets the P-18 step 2 forest study candidate (0 = bare, 1 = A texture, 2 = B procedural, 3 = C hybrid impostors).
func set_forest_trial(trial: int) -> void:
	material.set_shader_parameter("forest_trial", trial)


## Picks the chunks that cover `region` (map pixels, x may run past the map's edges) for a camera at `eye`.
func update(eye: Vector3, region: Rect2) -> void:
	chunks = 0
	for rx in range(floori(region.position.x / ROOT), ceili(region.end.x / ROOT)):
		for ry in ceili(_map_size.y / ROOT):
			_visit(Vector2(rx * ROOT, ry * ROOT), ROOT, eye, region)
	_multimesh.buffer = _buffer
	_multimesh.visible_instance_count = chunks


func _visit(origin: Vector2, size: float, eye: Vector3, region: Rect2) -> void:
	var rect := Rect2(origin, Vector2(size, size))
	if not rect.intersects(region) or chunks >= MAX_CHUNKS:
		return
	var nearest := Vector2(clampf(eye.x, rect.position.x, rect.end.x), clampf(eye.z, rect.position.y, rect.end.y))
	var distance := Vector3(nearest.x - eye.x, eye.y, nearest.y - eye.z).length()
	if size > LEAF and size > SPLIT * distance:
		var half := size / 2.0
		for corner in [Vector2.ZERO, Vector2(half, 0.0), Vector2(0.0, half), Vector2(half, half)]:
			_visit(origin + corner, half, eye, region)
		return
	# A 3 x 4 transform, row by row: scaled by the chunk's side across the ground, moved to its corner.
	var i := chunks * 12
	_buffer[i] = size
	_buffer[i + 3] = origin.x
	_buffer[i + 5] = 1.0
	_buffer[i + 10] = size
	_buffer[i + 11] = origin.y
	chunks += 1


## A unit square of QUADS x QUADS quads on the ground, with a skirt (y = -1) along its edges.
func _grid() -> ArrayMesh:
	var n := QUADS + 1
	var vertices := PackedVector3Array()
	var indices := PackedInt32Array()
	for j in n:
		for i in n:
			vertices.append(Vector3(i / float(QUADS), 0.0, j / float(QUADS)))
	for j in QUADS:
		for i in QUADS:
			var a := j * n + i
			indices.append_array([a, a + 1, a + n, a + 1, a + n + 1, a + n])
	# Each edge's vertices in order, and a hanging copy of each.
	var edges := [[], [], [], []]
	for k in n:
		edges[0].append(k)
		edges[1].append(QUADS * n + k)
		edges[2].append(k * n)
		edges[3].append(k * n + QUADS)
	for edge in edges:
		var base := vertices.size()
		for v in edge:
			vertices.append(Vector3(vertices[v].x, -1.0, vertices[v].z))
		for k in QUADS:
			indices.append_array([edge[k], edge[k + 1], base + k, edge[k + 1], base + k + 1, base + k])
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = vertices
	arrays[Mesh.ARRAY_INDEX] = indices
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	return mesh


## A city surface's photograph (godot/map/art/city) as a texture with its mipmaps, for the ground's grain up close.
func _grain(surface: String) -> ImageTexture:
	var image: Image = load("res://map/art/city/%s.jpg" % surface).get_image()
	if image.is_compressed():
		image.decompress()
	image.convert(Image.FORMAT_RGBA8)
	image.generate_mipmaps()
	return ImageTexture.create_from_image(image)


## A P-18 forest canopy texture (godot/map/art/forest) with mipmaps, loaded safely with or without .import files.
func _forest_tex(filename: String) -> ImageTexture:
	var res_path := "res://map/art/forest/" + filename
	var image: Image
	if ResourceLoader.exists(res_path):
		var res := load(res_path)
		if res is Texture2D:
			image = res.get_image()
	if image == null:
		image = Image.load_from_file(ProjectSettings.globalize_path(res_path))
	if image.is_compressed():
		image.decompress()
	image.convert(Image.FORMAT_RGBA8)
	image.generate_mipmaps()
	return ImageTexture.create_from_image(image)
