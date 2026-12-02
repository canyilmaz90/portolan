class_name Forest
extends Node3D
## The trees (P-18), in the terrain mode up close: the woods and the trees standing alone in the open land, as
## pictures of real trees turned to face the camera (forest_impostor.gdshader) with their shadows on the ground
## (forest_shadow.gdshader); from afar the canopy's texture alone (terrain.gdshader) draws the woods, and the trees
## fade into it as the camera rises (FADE).
##
## The woods and the open land's trees stand on a lattice of cells SPACING map pixels apart, about the camera: a grid
## of BLOCKS x BLOCKS blocks of BLOCK x BLOCK cells (each a MultiMesh of quads, the camera's view leaving out those
## it doesn't see), moved a whole block at a time as the camera goes; every cell's tree is its own hash's, so
## nothing moves or pops as the lattice follows. What each cell holds is worked out on the GPU once each time the
## lattice moves or the mask changes, one texel a cell (forest_bake.gdshader into a float SubViewport, `forest_trees`:
## the land cover, the heights, the coast and the mask read there), and the trees' vertices only read it; every
## quad but the trees' is of no area, so they cost the GPU little more than their vertices.
##
## No tree of the lattice stands on what the towns built, their fields and roads, the rivers or the houses: each of
## those (`add_mask`) is drawn again, from straight above, white on black, into the mask (a SubViewport of MASK_PX
## square over MASK_SIZE map pixels about the camera, its own layer MASK_LAYER, which the map's camera doesn't see),
## drawn again only when the camera has moved on or what it holds has changed. The towns place their own trees
## (`add_placed`: in and between their fields, along their borders and waters, round their villas), with the same
## pictures and shadows.

## Map pixels between the lattice's cells, the cells a block's side, the blocks a side, and its layers (the second
## fills in on steep slopes: forest_place.gdshaderinc).
const SPACING := 0.044
const BLOCK := 32
const BLOCKS := 11
const LAYERS := 2
## Camera heights over which the trees fade into the canopy's texture (higher, they are a few pixels across and the
## canopy draws the woods alone), and how far from the camera's focus (in camera heights, and at most in map pixels)
## they stand out to and are gone by.
const FADE := [7.0, 10.0]
const NEAR := [1.5, 1.8]
const NEAREST := [5.0, 7.0]
## Reference lattice tree size (world units, matching forest_place.gdshaderinc's LATTICE_REF) for CPU block LOD.
const LATTICE_REF := 0.055
## How far ahead of the camera's focus the lattice's middle lies (camera heights, and at most in map pixels): a tilted
## view sees further beyond its focus than before it.
const AHEAD := [0.25, 3.0]
## The mask: its side in map pixels and in texels, the layer it's drawn on, and how far the camera goes before it's
## drawn again.
const MASK_SIZE := 24.0
const MASK_PX := 1024
const MASK_LAYER := 20
const MASK_MOVE := 1.5
## What a mask's twin is drawn as (forest_mask.gdshader's `kind`).
enum Mask { SOLID, GROUND, HOUSES, RIVER, WAYS }

var _tree_mat := ShaderMaterial.new()
var _shadow_mat := ShaderMaterial.new()
var _placed_mat := ShaderMaterial.new()
var _placed_shadow_mat := ShaderMaterial.new()
var _mask_mats := {}
var _blocks: Array[MultiMeshInstance3D] = []
var _shadow_blocks: Array[MultiMeshInstance3D] = []
var _first_cell := Vector2i(-1000000000, 0)
var _mask_view := SubViewport.new()
var _mask_cam := Camera3D.new()
var _mask_at := Vector2(-1e9, -1e9)
var _mask_dirty := true
## The cells' bake (forest_bake.gdshader), and how many frames more to draw it (twice after the mask changes: the
## viewports' order in a frame is not ours to set).
var _bake_view := SubViewport.new()
var _bake_mat := ShaderMaterial.new()
var _bake_frames := 0
## The relief (terrain.gd's), to tell which blocks lie on slopes steep enough for the second layer.
var _relief: Heights
var _height_scale := 0.0
var _block_steep: Array[bool] = []
var _cam: Camera3D
var _shown := false
## Trees the towns placed, as drawn now.
var placed_trees := 0


func setup(terrain: Terrain, map_size: Vector2, lat_top: float, cam: Camera3D) -> void:
	_relief = terrain.relief
	_cam = cam
	visible = false
	_block_steep.resize(BLOCKS * BLOCKS)
	_block_steep.fill(false)
	var albedo := _texture("trees_albedo.png")
	var normal := _texture("trees_normal.png")
	var winter := _texture("trees_winter.png")
	var trees := load("res://map/forest_impostor.gdshader")
	var shadows := load("res://map/forest_shadow.gdshader")
	for m: ShaderMaterial in [_tree_mat, _placed_mat, _shadow_mat, _placed_shadow_mat]:
		m.shader = trees if m == _tree_mat or m == _placed_mat else shadows
		m.set_shader_parameter("trees_albedo", albedo)
		m.set_shader_parameter("trees_winter", winter)
		m.set_shader_parameter("cover", terrain.material.get_shader_parameter("cover"))
		m.set_shader_parameter("noise_map", terrain.noise_texture)
		m.set_shader_parameter("height_map", terrain.height_texture)
		m.set_shader_parameter("relief_map", terrain.relief_texture)
		m.set_shader_parameter("relief_cell", float(terrain.relief_cell))
		m.set_shader_parameter("height_cell", terrain.height_cell)
		m.set_shader_parameter("map_size", map_size)
		m.set_shader_parameter("lat_top", lat_top)
		m.set_shader_parameter("spacing", SPACING)
		terrain.share_coast(m)
	_bake_mat.shader = load("res://map/forest_bake.gdshader")
	_bake_mat.set_shader_parameter("ground", terrain.material.get_shader_parameter("ground"))
	for name in ["cover", "noise_map", "height_map", "relief_map", "relief_cell", "height_cell", "map_size", "lat_top", "spacing", "coast_map", "coast_size", "coast_zero", "coast_steps"]:
		_bake_mat.set_shader_parameter(name, _tree_mat.get_shader_parameter(name))
	for m: ShaderMaterial in [_tree_mat, _placed_mat]:
		m.set_shader_parameter("trees_normal", normal)
	for m: ShaderMaterial in [_placed_mat, _placed_shadow_mat]:
		m.set_shader_parameter("placed", true)
	# The trees before the ground in the opaque pass: the terrain's costly pixels behind them are then never shaded.
	_tree_mat.render_priority = -1
	_placed_mat.render_priority = -1
	# Over the rivers' water and the towns' ground, as the towns' shadows are (settlements.gd).
	_shadow_mat.render_priority = 7
	_placed_shadow_mat.render_priority = 7

	var card := _quad(true)
	var flat := _quad(false)
	var count := BLOCK * BLOCK * LAYERS
	var identity := PackedFloat32Array()
	identity.resize(count * 12)
	for i in count:
		identity[i * 12] = 1.0
		identity[i * 12 + 5] = 1.0
		identity[i * 12 + 10] = 1.0
	for b in BLOCKS * BLOCKS:
		for kind in 2:
			var mm := MultiMesh.new()
			mm.transform_format = MultiMesh.TRANSFORM_3D
			mm.mesh = card if kind == 0 else flat
			# The shadows only of the first layer's trees: the second's stand on steep slopes, among the first's shade.
			mm.instance_count = count if kind == 0 else BLOCK * BLOCK
			mm.buffer = identity if kind == 0 else identity.slice(0, BLOCK * BLOCK * 12)
			var instance := MultiMeshInstance3D.new()
			instance.multimesh = mm
			instance.material_override = _tree_mat if kind == 0 else _shadow_mat
			instance.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
			add_child(instance)
			(_blocks if kind == 0 else _shadow_blocks).append(instance)

	# The mask: drawn from straight above over MASK_SIZE about the camera, red where no tree may stand.
	_mask_view.size = Vector2i(MASK_PX, MASK_PX)
	_mask_view.transparent_bg = false
	_mask_view.render_target_update_mode = SubViewport.UPDATE_DISABLED
	_mask_view.msaa_3d = Viewport.MSAA_DISABLED
	_mask_view.positional_shadow_atlas_size = 0
	_mask_cam.projection = Camera3D.PROJECTION_ORTHOGONAL
	_mask_cam.size = MASK_SIZE
	_mask_cam.near = 1.0
	_mask_cam.far = 2000.0
	_mask_cam.cull_mask = 1 << (MASK_LAYER - 1)
	_mask_cam.rotation = Vector3(-PI / 2.0, 0.0, 0.0)
	var env := Environment.new()
	env.background_mode = Environment.BG_COLOR
	env.background_color = Color.BLACK
	env.tonemap_mode = Environment.TONE_MAPPER_LINEAR
	_mask_cam.environment = env
	_mask_view.add_child(_mask_cam)
	add_child(_mask_view)
	RenderingServer.global_shader_parameter_set("forest_mask", _mask_view.get_texture())
	# The cells' bake: one texel a cell, the second layer below the first, in floats.
	var cells := BLOCK * BLOCKS
	_bake_view.size = Vector2i(cells, cells * LAYERS)
	_bake_view.use_hdr_2d = true
	_bake_view.transparent_bg = true
	_bake_view.disable_3d = true
	_bake_view.render_target_update_mode = SubViewport.UPDATE_DISABLED
	_bake_view.canvas_item_default_texture_filter = Viewport.DEFAULT_CANVAS_ITEM_TEXTURE_FILTER_NEAREST
	var sheet := ColorRect.new()
	sheet.size = Vector2(_bake_view.size)
	sheet.material = _bake_mat
	_bake_view.add_child(sheet)
	add_child(_bake_view)
	RenderingServer.global_shader_parameter_set("forest_trees", _bake_view.get_texture())
	cam.cull_mask &= ~(1 << (MASK_LAYER - 1))
	var mask_shader := load("res://map/forest_mask.gdshader")
	for kind in Mask.values():
		var m := ShaderMaterial.new()
		m.shader = mask_shader
		m.set_shader_parameter("kind", kind)
		_mask_mats[kind] = m


## The rivers' widths as their strips are drawn with `rivers` (world_map.gd's river material), for their twins.
func share_rivers(rivers: ShaderMaterial) -> void:
	for name in ["least_width", "width_per_weight", "spring_length"]:
		var value: Variant = rivers.get_shader_parameter(name)
		if value != null:
			_mask_mats[Mask.RIVER].set_shader_parameter(name, value)


## What `source` draws (a mesh or a multimesh) kept clear of the lattice's trees: drawn again into the mask, as `kind`
## has it, for as long as `source` stands.
func add_mask(source: GeometryInstance3D, kind: Mask) -> void:
	var twin: GeometryInstance3D
	if source is MultiMeshInstance3D:
		twin = MultiMeshInstance3D.new()
		twin.multimesh = source.multimesh
	elif source is MeshInstance3D:
		twin = MeshInstance3D.new()
		twin.mesh = source.mesh
	else:
		return
	twin.material_override = _mask_mats[kind]
	twin.layers = 1 << (MASK_LAYER - 1)
	twin.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	twin.custom_aabb = source.custom_aabb
	source.add_child(twin)
	_mask_dirty = true
	twin.tree_exiting.connect(func(): _mask_dirty = true)


## Trees a town placed (crates/mapmesh's city, through the bridge: x, z, size, species, tone for each), drawn under
## `parent` with their shadows.
func add_placed(parent: Node3D, trees: PackedFloat32Array) -> void:
	var n := trees.size() / 5
	if n == 0:
		return
	var buffer := PackedFloat32Array()
	buffer.resize(n * 16)
	var low := Vector2(INF, INF)
	var high := Vector2(-INF, -INF)
	for i in n:
		var x := trees[i * 5]
		var z := trees[i * 5 + 1]
		var o := i * 16
		buffer[o] = 1.0
		buffer[o + 3] = x
		buffer[o + 5] = 1.0
		buffer[o + 10] = 1.0
		buffer[o + 11] = z
		buffer[o + 12] = trees[i * 5 + 2]
		buffer[o + 13] = trees[i * 5 + 3]
		buffer[o + 14] = trees[i * 5 + 4]
		buffer[o + 15] = 0.0
		low = Vector2(minf(low.x, x), minf(low.y, z))
		high = Vector2(maxf(high.x, x), maxf(high.y, z))
	var aabb := AABB(Vector3(low.x - 1.0, -1.0, low.y - 1.0), Vector3(high.x - low.x + 2.0, 40.0, high.y - low.y + 2.0))
	for kind in 2:
		var mm := MultiMesh.new()
		mm.transform_format = MultiMesh.TRANSFORM_3D
		mm.use_custom_data = true
		mm.mesh = _quad(kind == 0)
		mm.instance_count = n
		mm.buffer = buffer
		var instance := MultiMeshInstance3D.new()
		instance.multimesh = mm
		instance.material_override = _placed_mat if kind == 0 else _placed_shadow_mat
		instance.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		instance.custom_aabb = aabb
		parent.add_child(instance)
	placed_trees += n
	parent.tree_exiting.connect(func(): placed_trees -= n)


## The ground's raise (world units a metre), as the terrain's.
func set_height_scale(scale: float) -> void:
	if _bake_mat.get_shader_parameter("height_scale") != scale:
		_bake_frames = 2
		_first_cell = Vector2i(-1000000000, 0)
	_height_scale = scale
	for m: ShaderMaterial in [_tree_mat, _shadow_mat, _placed_mat, _placed_shadow_mat, _bake_mat]:
		m.set_shader_parameter("height_scale", scale)


## Follows the camera (its focus, how high it is over its ground there, `ground`, and the way it looks): the trees
## shown as it is low, about a point a little ahead of its focus; the lattice and the mask moved with it.
func update(focus: Vector2, height: float, ground: float, forward: Vector2, terrain_mode: bool) -> void:
	var fade := 1.0 - smoothstep(FADE[0], FADE[1], height)
	var shown := terrain_mode and fade > 0.0
	if shown != _shown:
		_shown = shown
		visible = shown
	RenderingServer.global_shader_parameter_set("forest_fade", fade if shown else 0.0)
	if not shown:
		return
	focus += forward.normalized() * minf(AHEAD[0] * height, AHEAD[1]) if forward.length() > 1e-4 else Vector2.ZERO
	var r0 := minf(NEAR[0] * height + 1.5, NEAREST[0])
	var r1 := minf(NEAR[1] * height + 2.5, NEAREST[1])
	RenderingServer.global_shader_parameter_set("forest_near", Vector4(focus.x, focus.y, r0, r1))
	RenderingServer.global_shader_parameter_set("forest_ground", ground)
	# Whole blocks at a time, the focus in the middle block, so the cells are baked again only every BLOCK cells.
	var first := (Vector2i(floori(focus.x / SPACING / BLOCK), floori(focus.y / SPACING / BLOCK)) - Vector2i.ONE * (BLOCKS / 2)) * BLOCK
	var span := BLOCK * SPACING
	if first != _first_cell:
		_first_cell = first
		_bake_frames = maxi(_bake_frames, 1)
		RenderingServer.global_shader_parameter_set("forest_lattice", Vector4(first.x, first.y, BLOCK * BLOCKS, 0.0))
		for b in _blocks.size():
			var cell := first + Vector2i(b % BLOCKS, b / BLOCKS) * BLOCK
			var at := Vector3(cell.x * SPACING, -1.0, cell.y * SPACING)
			var aabb := AABB(at - Vector3(0.3, 0.0, 0.3), Vector3(span + 0.6, 40.0, span + 0.6))
			for list in [_blocks, _shadow_blocks]:
				list[b].set_instance_shader_parameter("block_cell", Vector2(cell))
				list[b].custom_aabb = aabb
			_block_steep[b] = _steep(Vector2(cell) * SPACING, span)
	# A block wholly beyond where the trees are gone is not drawn at all, and far blocks drop to half density
	# (the interleaved checkerboard sub-grids in forest_place.gdshaderinc) or drop the steep-slope second layer once
	# those trees have faded out in the vertex shader.
	var eye := _cam.global_position if _cam else Vector3(focus.x, ground + height, focus.y)
	var vp_h := float(get_viewport().get_visible_rect().size.y) if get_viewport() else 1080.0
	var fov := _cam.fov if _cam else 30.0
	var pixels := vp_h * 0.5 / tan(deg_to_rad(fov * 0.5))
	var full_layer := BLOCK * BLOCK
	@warning_ignore("integer_division")
	var quarter_layer := full_layer / 4
	var half_layer := quarter_layer * 2
	var three_quarter_layer := quarter_layer * 3
	for b in _blocks.size():
		var cell := first + Vector2i(b % BLOCKS, b / BLOCKS) * BLOCK
		var low := Vector2(cell) * SPACING
		var high := low + Vector2(span, span)
		var nearest := focus.clamp(low, high)
		var d := nearest.distance_to(focus)
		var vis := d < r1
		var shadow_count := -1
		if vis:
			var near_cam := Vector2(eye.x, eye.z).clamp(low, high)
			var cam_dist := maxf(Vector3(near_cam.x - eye.x, ground - eye.y, near_cam.y - eye.z).length(), 0.01)
			var max_px := LATTICE_REF * pixels / cam_dist
			if max_px < 5.8:
				vis = false
			elif max_px < 9.3:
				_blocks[b].multimesh.visible_instance_count = quarter_layer
				shadow_count = quarter_layer
			elif max_px < 14.8:
				_blocks[b].multimesh.visible_instance_count = half_layer
				shadow_count = half_layer
			elif max_px < 18.2:
				_blocks[b].multimesh.visible_instance_count = three_quarter_layer
				shadow_count = three_quarter_layer
			elif not _block_steep[b]:
				_blocks[b].multimesh.visible_instance_count = full_layer
			else:
				_blocks[b].multimesh.visible_instance_count = -1
		_blocks[b].visible = vis
		# The shadows only nearer (forest_shadow.gdshader fades them out by 0.55 r1).
		_shadow_blocks[b].visible = vis and d < 0.56 * r1
		if _shadow_blocks[b].visible:
			_shadow_blocks[b].multimesh.visible_instance_count = shadow_count
	if _mask_dirty or focus.distance_to(_mask_at) > MASK_MOVE:
		_mask_dirty = false
		# On the mask's texel grid, so what it holds doesn't shimmer as it moves.
		var texel := MASK_SIZE / MASK_PX
		_mask_at = (focus / texel).round() * texel
		_mask_cam.position = Vector3(_mask_at.x, 1000.0, _mask_at.y)
		var corner := _mask_at - Vector2.ONE * MASK_SIZE / 2.0
		RenderingServer.global_shader_parameter_set("forest_mask_rect", Vector4(corner.x, corner.y, MASK_SIZE, 1.0 / MASK_SIZE))
		_mask_view.render_target_update_mode = SubViewport.UPDATE_ONCE
		_bake_frames = 2
	if _bake_frames > 0:
		_bake_frames -= 1
		_bake_view.render_target_update_mode = SubViewport.UPDATE_ONCE


## Whether the raised ground over the square from `low`, `span` wide, is anywhere steep enough for the lattice's second
## layer (forest_place.gdshaderinc: where it holds more surface than the map's grid).
func _steep(low: Vector2, span: float) -> bool:
	var n := 6
	var step := span / (n - 1)
	var prev_row := PackedFloat32Array()
	prev_row.resize(n)
	for j in n:
		var prev := 0.0
		for i in n:
			var h := _relief.surface_at(low.x + i * step, low.y + j * step) * _height_scale
			if i > 0 and absf(h - prev) / step > 0.38:
				return true
			if j > 0 and absf(h - prev_row[i]) / step > 0.38:
				return true
			prev = h
			prev_row[i] = h
	return false


## A tree's card (standing, facing the camera: forest_impostor.gdshader turns it) or its shadow's (lying flat).
static func _quad(standing: bool) -> ArrayMesh:
	var verts := PackedVector3Array()
	for p in [Vector2(-0.5, -0.5), Vector2(0.5, -0.5), Vector2(0.5, 0.5), Vector2(-0.5, 0.5)]:
		verts.append(Vector3(p.x, p.y, 0.0) if standing else Vector3(p.x, 0.0, p.y))
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = verts
	arrays[Mesh.ARRAY_TEX_UV] = PackedVector2Array([Vector2(0, 1), Vector2(1, 1), Vector2(1, 0), Vector2(0, 0)])
	arrays[Mesh.ARRAY_INDEX] = PackedInt32Array([0, 1, 2, 0, 2, 3])
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	return mesh


## One of the atlases (godot/map/art/forest), with its mipmaps.
static func _texture(file: String) -> ImageTexture:
	var path := "res://map/art/forest/" + file
	var image: Image = null
	if ResourceLoader.exists(path):
		var res: Resource = load(path)
		if res is Texture2D:
			image = res.get_image()
	if image == null:
		image = Image.load_from_file(ProjectSettings.globalize_path(path))
	if image.is_compressed():
		image.decompress()
	image.convert(Image.FORMAT_RGBA8)
	image.generate_mipmaps()
	return ImageTexture.create_from_image(image)
