class_name WorldMap
extends Node3D
## The political map, drawn from the counties' shapes in four detail levels (built by crates/mapmesh through the
## bridge): fills in each county's holder's color (fill.gdshader), lakes (lake.gdshader), and borders and coasts
## (line.gdshader). Colors come from each county's holder and the holders' colors, so a conquest only rewrites a
## small texture. One world unit is one pixel of the county-id image, which is kept for picking; x runs east and
## wraps, z runs south from the image's top edge. Three copies of the map side by side keep the wrap seamless.

const DATA := "res://data/map/"
const LEVELS := ["lo", "mid", "hi", "max"]
## The screen pixels per map pixel from which each level shows: learn-cc's detail levels in this map's pixels.
const LEVEL_FROM := [0.0, 0.35, 1.1, 3.5]
const TILE := 1024.0
## Counties per row of the county-to-holder texture, and holders per row of the color texture (as in the shaders).
const COUNTY_ROW := 128
const HOLDER_ROW := 256

var width: int
var height: int
## From counties.json: county n (from 1) is counties[n - 1]; holder h (from 1) is holders[h - 1].
var counties: Array
var holders: Array
## The detail level showing, an index into LEVELS.
var level := -1
## Milliseconds each level took to build.
var build_ms := {}
var _lat_top: float
## The county-id image, two bytes per pixel, for picking.
var _ids: PackedByteArray
## County n's holder at bytes 2n and 2n + 1.
var _holder_bytes: PackedByteArray
var _holder_image: Image
var _holder_texture: ImageTexture
var _levels: Array[Node3D] = []


func load_map() -> void:
	var table: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(DATA + "counties.json"))
	width = int(table.image.width)
	height = int(table.image.height)
	_lat_top = table.image.latTop
	counties = table.counties
	holders = table.holders
	_ids = FileAccess.get_file_as_bytes(DATA + table.image.file).decompress(width * height * 2, FileAccess.COMPRESSION_ZSTD)

	var rows := ceili((counties.size() + 1) / float(COUNTY_ROW))
	_holder_bytes.resize(COUNTY_ROW * rows * 2)
	for n in range(1, counties.size() + 1):
		var h = counties[n - 1].holder
		_set_holder(n, 0 if h == null else int(h) + 1)
	_holder_image = Image.create_from_data(COUNTY_ROW, rows, false, Image.FORMAT_RG8, _holder_bytes)
	_holder_texture = ImageTexture.create_from_image(_holder_image)
	var colors := Image.create_empty(HOLDER_ROW, ceili((holders.size() + 1) / float(HOLDER_ROW)), false, Image.FORMAT_RGBA8)
	for h in range(1, holders.size() + 1):
		colors.set_pixel(h % HOLDER_ROW, h / HOLDER_ROW, Color.html(holders[h - 1].color))
	var color_texture := ImageTexture.create_from_image(colors)

	var materials := {}
	for kind in ["fills", "lakes", "lines"]:
		var material := ShaderMaterial.new()
		material.shader = load("res://map/%s.gdshader" % {"fills": "fill", "lakes": "lake", "lines": "line"}[kind])
		material.set_shader_parameter("county_holders", _holder_texture)
		material.set_shader_parameter("holder_colors", color_texture)
		materials[kind] = material
	# Lakes over the fills, lines over both.
	materials.lakes.render_priority = 1
	materials.lines.render_priority = 2

	for name in LEVELS:
		var start := Time.get_ticks_msec()
		var file: Dictionary = table.shapes[name]
		var shapes := FileAccess.get_file_as_bytes(DATA + file.file).decompress(int(file.bytes), FileAccess.COMPRESSION_ZSTD)
		var node := Node3D.new()
		node.name = name
		node.visible = false
		add_child(node)
		for part in MapMeshes.build(shapes, width, TILE):
			var mesh := _mesh(part)
			for copy in [-1, 0, 1]:
				var instance := MeshInstance3D.new()
				instance.mesh = mesh
				instance.material_override = materials[part.kind]
				instance.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
				instance.position.x = copy * width
				node.add_child(instance)
		_levels.append(node)
		build_ms[name] = Time.get_ticks_msec() - start


## Shows the finest detail level the zoom calls for.
func show_level_for(pixels_per_map_pixel: float) -> void:
	var wanted := 0
	for i in LEVELS.size():
		if pixels_per_map_pixel >= LEVEL_FROM[i]:
			wanted = i
	if wanted != level:
		if level >= 0:
			_levels[level].visible = false
		_levels[wanted].visible = true
		level = wanted


## Sets every county's holder (0 for no one), county 1 first, as the sim has them.
func set_holders(numbers: PackedInt32Array) -> void:
	for n in range(1, numbers.size() + 1):
		_set_holder(n, numbers[n - 1])
	_holder_image.set_data(COUNTY_ROW, _holder_image.get_height(), false, Image.FORMAT_RG8, _holder_bytes)
	_holder_texture.update(_holder_image)


func holder_of(county: int) -> int:
	return _holder_bytes[county * 2] | (_holder_bytes[county * 2 + 1] << 8)


## Applies changes as flat pairs (county, holder, ...) and uploads the county-to-holder texture once.
func apply_changes(changes: PackedInt32Array) -> void:
	for i in range(0, changes.size(), 2):
		_set_holder(changes[i], changes[i + 1])
	_holder_image.set_data(COUNTY_ROW, _holder_image.get_height(), false, Image.FORMAT_RG8, _holder_bytes)
	_holder_texture.update(_holder_image)


## The county under a point of the map (in its pixels), 0 for water.
func county_at(point: Vector2) -> int:
	var x := posmod(floori(point.x), width)
	var y := clampi(floori(point.y), 0, height - 1)
	var i := (y * width + x) * 2
	return _ids[i] | (_ids[i + 1] << 8)


## Where a longitude and latitude fall on the map, in its pixels (Miller cylindrical, as scripts/map/export.ts).
func project(lon: float, lat: float) -> Vector2:
	var scale := width / TAU
	return Vector2((lon + 180.0) / 360.0 * width, (_miller(_lat_top) - _miller(lat)) * scale)


func _mesh(part: Dictionary) -> ArrayMesh:
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = part.positions
	arrays[Mesh.ARRAY_INDEX] = part.indices
	var flags := 0
	match part.kind:
		"fills":
			arrays[Mesh.ARRAY_CUSTOM0] = part.custom
			flags = Mesh.ARRAY_CUSTOM_R_FLOAT << Mesh.ARRAY_FORMAT_CUSTOM0_SHIFT
		"lines":
			arrays[Mesh.ARRAY_CUSTOM0] = part.custom
			flags = Mesh.ARRAY_CUSTOM_RGBA_FLOAT << Mesh.ARRAY_FORMAT_CUSTOM0_SHIFT
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays, [], {}, flags)
	return mesh


func _set_holder(county: int, holder: int) -> void:
	_holder_bytes[county * 2] = holder & 0xff
	_holder_bytes[county * 2 + 1] = holder >> 8


static func _miller(lat: float) -> float:
	return 1.25 * log(tan(PI / 4.0 + 0.4 * deg_to_rad(lat)))
