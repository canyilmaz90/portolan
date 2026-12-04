class_name WorldMap
extends Node3D
## The map's shapes: the counties of 1490 in four detail levels (built by crates/mapmesh through the bridge), cut to
## the coast the terrain draws (scripts/map/export.ts). Their borders and coasts are lines (line.gdshader) in every
## mode, with the rivers (river.gdshader), and along the borders between holders bands in their colors
## (band.gdshader). The terrain mode draws them on the terrain (terrain.gd); the political and resources modes are flat
## maps: the counties' shapes filled (fill.gdshader) over a flat sea (sea.gdshader), with no relief. Colors and borders come from small textures (map.gdshaderinc):
## each county's holder, province and occupier, each holder's color, overlord and realm, so a conquest only rewrites a
## few bytes. One world unit is one pixel of the county-id image, which is also kept for picking; x runs east and
## wraps, z runs south from the image's top edge. Three copies of the map side by side keep the wrap seamless.

## The map's modes, as map_mode.gdshaderinc numbers them.
enum Mode { TERRAIN, POLITICAL, RESOURCES }

const DATA := "res://data/map/"
const LEVELS := ["lo", "mid", "hi", "max"]
## The screen pixels per map pixel from which each level shows: learn-cc's detail levels in this map's pixels.
const LEVEL_FROM := [0.0, 0.35, 1.1, 3.5]
const TILE := 1024.0
## Counties per row of the county texture, and holders per row of the holders' textures (as in map.gdshaderinc).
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
## The latitude of the map's top edge.
var lat_top: float
## Each nation's overlord and the head of its realm (0 for none), nation 1 at index 1.
var overlords := PackedInt32Array()
var realms := PackedInt32Array()
## The county-id image, two bytes per pixel, for picking.
var ids: PackedByteArray
## The rivers' file and the finest shapes' (after zstd), kept for the towns (settlements.gd), which keep off the rivers
## as they are drawn.
var river_bytes: PackedByteArray
var finest_bytes: PackedByteArray
## The rivers' strips as drawn (build_rivers), which the forest keeps its trees off (forest.gd).
var river_instances: Array[MeshInstance3D] = []
## County n's holder at bytes 4n and 4n + 1, its province at 4n + 2 and 4n + 3.
var _county_bytes: PackedByteArray
var _county_image: Image
var _county_texture: ImageTexture
## County n's occupier at bytes 4n and 4n + 1, at 4n + 2 whether the selected army may march there, and at 4n + 3
## its chief resource.
## The resources' colors, resource n at (n, 0), for the terrain's resources mode.
var resource_colors: ImageTexture
var _occupier_bytes: PackedByteArray
var _occupier_image: Image
var _occupier_texture: ImageTexture
## Holder h's overlord at bytes 4h and 4h + 1, its realm's head at 4h + 2 and 4h + 3.
var _ties_bytes: PackedByteArray
var _ties_texture: ImageTexture
var _color_texture: ImageTexture
var _levels: Array[Node3D] = []
## Each level's fills, shown in the flat modes.
var _fills: Array[Node3D] = []
var _materials := {}
## Other materials drawn on the terrain's ground that dress the land as it does (the towns' fields), kept in step with its
## politics, stripes and picks.
var _ground_users: Array[ShaderMaterial] = []
var _county_ids_texture: ImageTexture
var _stripe_period := 4.0
var _picked := [0, 0, 0, 0]
var _sea: MeshInstance3D
var _mode := Mode.TERRAIN


func load_map() -> void:
	var table: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(DATA + "counties.json"))
	width = int(table.image.width)
	height = int(table.image.height)
	lat_top = table.image.latTop
	counties = table.counties
	holders = table.holders
	ids = FileAccess.get_file_as_bytes(DATA + table.image.file).decompress(width * height * 2, FileAccess.COMPRESSION_ZSTD)

	var rows := ceili((counties.size() + 1) / float(COUNTY_ROW))
	_county_bytes.resize(COUNTY_ROW * rows * 4)
	for n in range(1, counties.size() + 1):
		var h = counties[n - 1].holder
		_set_pair(_county_bytes, 4 * n, 0 if h == null else int(h) + 1)
	_county_image = Image.create_from_data(COUNTY_ROW, rows, false, Image.FORMAT_RGBA8, _county_bytes)
	_county_texture = ImageTexture.create_from_image(_county_image)
	_occupier_bytes.resize(_county_bytes.size())
	_occupier_image = Image.create_from_data(COUNTY_ROW, rows, false, Image.FORMAT_RGBA8, _occupier_bytes)
	_occupier_texture = ImageTexture.create_from_image(_occupier_image)
	var holder_rows := ceili((holders.size() + 1) / float(HOLDER_ROW))
	var colors := Image.create_empty(HOLDER_ROW, holder_rows, false, Image.FORMAT_RGBA8)
	for h in range(1, holders.size() + 1):
		colors.set_pixel(h % HOLDER_ROW, h / HOLDER_ROW, Color.html(holders[h - 1].color))
	_color_texture = ImageTexture.create_from_image(colors)
	_ties_bytes.resize(HOLDER_ROW * holder_rows * 4)
	_ties_texture = ImageTexture.create_from_image(Image.create_from_data(HOLDER_ROW, holder_rows, false, Image.FORMAT_RGBA8, _ties_bytes))
	var start_overlords := PackedInt32Array([0])
	for holder in holders:
		start_overlords.append(0 if holder.overlord == null else int(holder.overlord) + 1)
	set_overlords(start_overlords.slice(1))

	var materials := _materials
	materials.fills = ShaderMaterial.new()
	materials.fills.shader = load("res://map/fill.gdshader")
	share_politics(materials.fills)
	# Over the sea, under the rivers.
	materials.fills.render_priority = -1
	materials.lines = ShaderMaterial.new()
	materials.lines.shader = load("res://map/line.gdshader")
	share_politics(materials.lines)
	# The bands in two passes (band.gdshader): where each piece lies, then their colors.
	materials.bands = ShaderMaterial.new()
	materials.bands.shader = load("res://map/band.gdshader")
	materials.bands.set_shader_parameter("depth_only", true)
	share_politics(materials.bands)
	materials.band_colors = ShaderMaterial.new()
	materials.band_colors.shader = materials.bands.shader
	share_politics(materials.band_colors)
	materials.bands.next_pass = materials.band_colors
	# The bands over the ground, the lines over the bands, the rivers over the lines: a river drawn on the border it
	# runs along hides the border's line, its bands showing on either bank.
	# After the towns' ground (0) and their roads (1: settlements.gd).
	materials.bands.render_priority = 2
	materials.band_colors.render_priority = 3
	materials.lines.render_priority = 4
	# The rivers in two passes (river.gdshader): closest-to-course depth first, then colors, so overlapping bend
	# rectangles and confluences never double-blend translucent banks or woods.
	var rivers := ShaderMaterial.new()
	rivers.shader = load("res://map/river.gdshader")
	rivers.set_shader_parameter("depth_only", true)
	rivers.render_priority = 5
	var river_colors := ShaderMaterial.new()
	river_colors.shader = rivers.shader
	river_colors.render_priority = 6
	rivers.next_pass = river_colors
	materials.rivers = rivers
	materials.river_colors = river_colors
	river_bytes = FileAccess.get_file_as_bytes(DATA + table.rivers.file).decompress(int(table.rivers.bytes), FileAccess.COMPRESSION_ZSTD)
	var finest: Dictionary = table.shapes[LEVELS[-1]]
	finest_bytes = FileAccess.get_file_as_bytes(DATA + finest.file).decompress(int(finest.bytes), FileAccess.COMPRESSION_ZSTD)
	# The rivers themselves are built once the terrain's heights and the towns are known (build_rivers): how steeply
	# each falls makes its bed, and a town holds it in one channel.

	for name in LEVELS:
		var start := Time.get_ticks_msec()
		var file: Dictionary = table.shapes[name]
		var shapes := FileAccess.get_file_as_bytes(DATA + file.file).decompress(int(file.bytes), FileAccess.COMPRESSION_ZSTD)
		var node := Node3D.new()
		node.name = name
		node.visible = false
		add_child(node)
		var fills := Node3D.new()
		fills.name = "fills"
		fills.visible = false
		node.add_child(fills)
		for part in MapMeshes.build(shapes, width, TILE):
			# The lakes are holes in the counties (their shores are the counties' coasts).
			if part.kind == "lakes":
				continue
			var mesh := _mesh(part)
			for copy in [-1, 0, 1]:
				var instance := MeshInstance3D.new()
				instance.mesh = mesh
				instance.material_override = materials[part.kind]
				instance.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
				instance.position.x = copy * width
				(fills if part.kind == "fills" else node).add_child(instance)
		_levels.append(node)
		_fills.append(fills)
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


## Lays the lines and rivers on the terrain's ground (terrain.gdshaderinc), gives the terrain who holds what (for
## occupied land's stripes), and spreads the flat maps' sea (sea.gdshader) by the terrain's coast and depths.
func set_ground(terrain: Terrain) -> void:
	_materials.ground = terrain.material
	share_politics(terrain.material)
	var image := Image.create_from_data(width, height, false, Image.FORMAT_RG8, ids)
	_county_ids_texture = ImageTexture.create_from_image(image)
	terrain.material.set_shader_parameter("county_ids", _county_ids_texture)
	for kind in ["lines", "bands", "band_colors", "rivers", "river_colors"]:
		_materials[kind].set_shader_parameter("relief_map", terrain.relief_texture)
		_materials[kind].set_shader_parameter("map_size", Vector2(width, height))
	for kind in ["bands", "band_colors"]:
		_materials[kind].set_shader_parameter("noise_map", terrain.noise_texture)
	for kind in ["rivers", "river_colors"]:
		var mat: ShaderMaterial = _materials[kind]
		mat.set_shader_parameter("noise_map", terrain.noise_texture)
		mat.set_shader_parameter("depth_map", terrain.depth_texture)
		# The land's colour as the terrain has it (land_color.gdshaderinc), for the banks and the gravel to take theirs
		# from the ground around them.
		mat.set_shader_parameter("height_map", terrain.height_texture)
		mat.set_shader_parameter("height_cell", terrain.height_cell)
		# The lakes' one class a lake (P-37), for a river's water where it enters or leaves a lake.
		mat.set_shader_parameter("lake_class_map", terrain.lake_class_texture)
		mat.set_shader_parameter("lat_top", lat_top)
		for name in ["ground", "cover", "meadow", "soil", "haze", "shade_relief", "lift", "gain", "saturation", "warm_saturation", "warmth",
				"alpine_deep", "alpine_shallow", "alpine_rim", "silt_deep", "silt_shallow", "silt_rim",
				"sea_deep_med", "sea_deep_ocean", "sea_deep_north", "sea_deep_abyss", "sea_mid_warm", "sea_mid_cold",
				"sea_shelf_warm", "sea_shelf_cold", "sea_shoal_warm", "sea_shoal_cold",
				"sea_mud_warm", "sea_mud_cold", "sea_lagoon", "sea_sand"]:
			var value: Variant = terrain.material.get_shader_parameter(name)
			if value == null:
				value = RenderingServer.shader_get_parameter_default(terrain.material.shader.get_rid(), name)
			mat.set_shader_parameter(name, value)
	for kind in ["bands", "band_colors", "rivers", "river_colors"]:
		terrain.share_coast(_materials[kind])
	var sea := ShaderMaterial.new()
	sea.shader = load("res://map/sea.gdshader")
	terrain.share_coast(sea)
	sea.set_shader_parameter("depth_map", terrain.depth_texture)
	sea.set_shader_parameter("map_size", Vector2(width, height))
	sea.set_shader_parameter("noise_map", terrain.noise_texture)
	var fills: ShaderMaterial = _materials.fills
	fills.set_shader_parameter("height_map", terrain.height_texture)
	fills.set_shader_parameter("height_cell", terrain.height_cell)
	terrain.share_coast(fills)
	fills.set_shader_parameter("noise_map", terrain.noise_texture)
	fills.set_shader_parameter("map_size", Vector2(width, height))
	# Under the fills.
	sea.render_priority = -2
	_materials.sea = sea
	var plane := PlaneMesh.new()
	plane.size = Vector2(3.0 * width, height)
	_sea = MeshInstance3D.new()
	_sea.mesh = plane
	_sea.material_override = sea
	_sea.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	_sea.position = Vector3(0.5 * width, 0.0, 0.5 * height)
	_sea.visible = false
	add_child(_sea)


## The rivers' strips (MapMeshes.rivers), their beds read from the terrain's `heights` and held in one channel by
## the `towns` (each county's seat, in map pixels, as the towns are built about them: settlements.gd), each tile three
## times over as the world wraps.
func build_rivers(heights: Heights, towns: PackedVector2Array) -> void:
	for part in MapMeshes.rivers(river_bytes, finest_bytes, heights, towns, width, TILE):
		var arrays := []
		arrays.resize(Mesh.ARRAY_MAX)
		arrays[Mesh.ARRAY_VERTEX] = part.positions
		arrays[Mesh.ARRAY_INDEX] = part.indices
		arrays[Mesh.ARRAY_CUSTOM0] = part.custom
		arrays[Mesh.ARRAY_CUSTOM1] = part.custom1
		arrays[Mesh.ARRAY_CUSTOM2] = part.custom2
		arrays[Mesh.ARRAY_CUSTOM3] = part.custom3
		var mesh := ArrayMesh.new()
		mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays, [], {},
			Mesh.ARRAY_CUSTOM_RGBA_FLOAT << Mesh.ARRAY_FORMAT_CUSTOM0_SHIFT
			| Mesh.ARRAY_CUSTOM_RGBA_FLOAT << Mesh.ARRAY_FORMAT_CUSTOM1_SHIFT
			| Mesh.ARRAY_CUSTOM_RGBA_FLOAT << Mesh.ARRAY_FORMAT_CUSTOM2_SHIFT
			| Mesh.ARRAY_CUSTOM_RGBA_FLOAT << Mesh.ARRAY_FORMAT_CUSTOM3_SHIFT)
		for copy in [-1, 0, 1]:
			var instance := MeshInstance3D.new()
			instance.mesh = mesh
			instance.material_override = _materials.rivers
			instance.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
			instance.position.x = copy * width
			add_child(instance)
			river_instances.append(instance)


## The rivers' material (river.gdshader), whose widths the forest's mask follows.
func river_material() -> ShaderMaterial:
	return _materials.rivers


## Gives another material (map.gdshaderinc's) who holds each county, each holder's color and ties.
func share_politics(material: ShaderMaterial) -> void:
	material.set_shader_parameter("county_data", _county_texture)
	material.set_shader_parameter("county_occupiers", _occupier_texture)
	material.set_shader_parameter("holder_colors", _color_texture)
	material.set_shader_parameter("holder_ties", _ties_texture)


## Has another material that uses land_color.gdshaderinc's dress_land follow the terrain's politics, stripes and picks.
func share_ground(material: ShaderMaterial) -> void:
	share_politics(material)
	material.set_shader_parameter("county_ids", _county_ids_texture)
	material.set_shader_parameter("stripe_period", _stripe_period)
	material.set_shader_parameter("selected_nation", _picked[0])
	material.set_shader_parameter("selected_province", _picked[1])
	material.set_shader_parameter("selected_county", _picked[2])
	material.set_shader_parameter("hovered_province", _picked[3])
	_ground_users.append(material)


## Shows what the map's mode draws: the fills and the sea in the flat modes; lines always.
func set_mode(mode: Mode) -> void:
	_mode = mode
	if _sea:
		_sea.visible = is_flat(mode)
	for i in _fills.size():
		_fills[i].visible = is_flat(mode)


## Whether a mode is a flat map (no terrain, no relief).
static func is_flat(mode: Mode) -> bool:
	return mode != Mode.TERRAIN


## The spacing of occupied land's stripes, in map pixels.
func set_stripes(period: float) -> void:
	_stripe_period = period
	for material in _ground_users:
		material.set_shader_parameter("stripe_period", period)
	for kind in ["ground", "fills"]:
		_materials[kind].set_shader_parameter("stripe_period", period)


## Stands the lines, bands and rivers on ground `height_scale` world units a metre high.
func set_view(height_scale: float) -> void:
	for kind in ["lines", "bands", "band_colors", "rivers", "river_colors"]:
		_materials[kind].set_shader_parameter("height_scale", height_scale)


## Sets every county's holder (0 for no one) and province, county 1 first, as the sim has them.
func set_politics(holder_numbers: PackedInt32Array, province_numbers: PackedInt32Array) -> void:
	for n in range(1, holder_numbers.size() + 1):
		_set_pair(_county_bytes, 4 * n, holder_numbers[n - 1])
		_set_pair(_county_bytes, 4 * n + 2, province_numbers[n - 1])
	_upload_counties()


## Sets each county's occupier (0 for none), county 1 first.
func set_occupiers(numbers: PackedInt32Array) -> void:
	for n in range(1, numbers.size() + 1):
		_set_pair(_occupier_bytes, 4 * n, numbers[n - 1])
	_occupier_image.set_data(COUNTY_ROW, _occupier_image.get_height(), false, Image.FORMAT_RGBA8, _occupier_bytes)
	_occupier_texture.update(_occupier_image)


## Tints each county's land by its chief resource (county 1 first: the resource's number, 0 for none), the resources'
## colors by number (1 first).
func set_resources(chief: PackedInt32Array, colors: PackedColorArray) -> void:
	for n in range(1, mini(chief.size() + 1, _occupier_bytes.size() / 4)):
		_occupier_bytes[4 * n + 3] = chief[n - 1]
	_occupier_image.set_data(COUNTY_ROW, _occupier_image.get_height(), false, Image.FORMAT_RGBA8, _occupier_bytes)
	_occupier_texture.update(_occupier_image)
	var palette := Image.create(64, 1, false, Image.FORMAT_RGBA8)
	for r in colors.size():
		palette.set_pixel(r + 1, 0, colors[r])
	resource_colors = ImageTexture.create_from_image(palette)
	_materials.fills.set_shader_parameter("resource_colors", resource_colors)


## Marks where the selected army may march, from SimHost.reach (county 1 first): land it can reach stays as it is,
## land closed to it and land across the sea are dimmed. An empty list clears the marks.
func set_reach(reach: PackedInt32Array) -> void:
	for n in range(1, _occupier_bytes.size() / 4):
		var code := 0
		if n <= reach.size():
			code = 1 if reach[n - 1] > 0 else (2 if reach[n - 1] < 0 else 3)
		_occupier_bytes[4 * n + 2] = code
	_occupier_image.set_data(COUNTY_ROW, _occupier_image.get_height(), false, Image.FORMAT_RGBA8, _occupier_bytes)
	_occupier_texture.update(_occupier_image)


## Sets each nation's overlord (0 for none), nation 1 first, and works out the realms.
func set_overlords(numbers: PackedInt32Array) -> void:
	overlords = PackedInt32Array([0])
	overlords.append_array(numbers)
	realms.resize(overlords.size())
	for h in range(1, overlords.size()):
		var head := h
		# Content forbids circles; the bound keeps a bad table from hanging the game.
		for i in 16:
			if overlords[head] == 0:
				break
			head = overlords[head]
		realms[h] = head
		_set_pair(_ties_bytes, 4 * h, overlords[h])
		_set_pair(_ties_bytes, 4 * h + 2, head)
	var image := _ties_texture.get_image()
	image.set_data(HOLDER_ROW, image.get_height(), false, Image.FORMAT_RGBA8, _ties_bytes)
	_ties_texture.update(image)


func holder_of(county: int) -> int:
	return _county_bytes[county * 4] | (_county_bytes[county * 4 + 1] << 8)


func province_of(county: int) -> int:
	return _county_bytes[county * 4 + 2] | (_county_bytes[county * 4 + 3] << 8)


## The head of a holder's realm: up its overlords to one that answers to no one (0 for no one).
func realm_of(holder: int) -> int:
	return realms[holder] if holder > 0 and holder < realms.size() else 0


## Applies what the sim's poll changed ({holders, provinces}, each flat pairs of county and number) and uploads the
## county texture once.
func apply_changes(changes: Dictionary) -> void:
	var holder_pairs: PackedInt32Array = changes.holders
	var province_pairs: PackedInt32Array = changes.provinces
	for i in range(0, holder_pairs.size(), 2):
		_set_pair(_county_bytes, 4 * holder_pairs[i], holder_pairs[i + 1])
	for i in range(0, province_pairs.size(), 2):
		_set_pair(_county_bytes, 4 * province_pairs[i] + 2, province_pairs[i + 1])
	_upload_counties()


## Lights a nation with its subjects, a province and its county picked, and the province under the pointer (0 for
## none).
func set_highlight(nation: int, province: int, hovered: int, county := 0) -> void:
	_picked = [nation, province, county, hovered]
	for material in _ground_users:
		material.set_shader_parameter("selected_nation", nation)
		material.set_shader_parameter("selected_province", province)
		material.set_shader_parameter("selected_county", county)
		material.set_shader_parameter("hovered_province", hovered)
	for kind in ["ground", "fills", "lines", "bands", "band_colors"]:
		var material: ShaderMaterial = _materials[kind]
		material.set_shader_parameter("selected_nation", nation)
		material.set_shader_parameter("selected_province", province)
		material.set_shader_parameter("selected_county", county)
		material.set_shader_parameter("hovered_province", hovered)


## The county under a point of the map (in its pixels), 0 for water.
func county_at(point: Vector2) -> int:
	var x := posmod(floori(point.x), width)
	var y := clampi(floori(point.y), 0, height - 1)
	var i := (y * width + x) * 2
	return ids[i] | (ids[i + 1] << 8)


## Where a longitude and latitude fall on the map, in its pixels (Miller cylindrical, as scripts/map/export.ts).
func project(lon: float, lat: float) -> Vector2:
	var scale := width / TAU
	return Vector2((lon + 180.0) / 360.0 * width, (_miller(lat_top) - _miller(lat)) * scale)


## Map pixels back to (longitude, latitude) in degrees.
func unproject(at: Vector2) -> Vector2:
	var scale := width / TAU
	var y_m := _miller(lat_top) - at.y / scale
	var lat := rad_to_deg(2.5 * (atan(exp(0.8 * y_m)) - PI / 4.0))
	return Vector2(at.x / width * 360.0 - 180.0, lat)


## A mesh from MapMeshes.build's part: CUSTOM0 holds a fill's county (one float), or a line's or a band's push and
## sides (four).
func _mesh(part: Dictionary) -> ArrayMesh:
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = part.positions
	arrays[Mesh.ARRAY_INDEX] = part.indices
	arrays[Mesh.ARRAY_CUSTOM0] = part.custom
	var mesh := ArrayMesh.new()
	var custom := Mesh.ARRAY_CUSTOM_R_FLOAT if part.kind == "fills" else Mesh.ARRAY_CUSTOM_RGBA_FLOAT
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays, [], {}, custom << Mesh.ARRAY_FORMAT_CUSTOM0_SHIFT)
	return mesh


func _upload_counties() -> void:
	_county_image.set_data(COUNTY_ROW, _county_image.get_height(), false, Image.FORMAT_RGBA8, _county_bytes)
	_county_texture.update(_county_image)


static func _set_pair(bytes: PackedByteArray, at: int, value: int) -> void:
	bytes[at] = value & 0xff
	bytes[at + 1] = value >> 8


static func _miller(lat: float) -> float:
	return 1.25 * log(tan(PI / 4.0 + 0.4 * deg_to_rad(lat)))
