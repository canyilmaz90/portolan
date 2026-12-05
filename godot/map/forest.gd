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
##
## Within the built region (Italy: crates/mapmesh's built.rs, where everything on the land stands at one scale, K times
## its size in life: P-62) a lattice of its own (FINE) holds the trees, each as large as its species stood, K times
## over, on cells as much finer, so the woods close as they did; it shows only as the camera comes as much nearer
## (its fade and reaches FINE_SCALE of the rest's). The other lattice leaves the region out; across its edge each
## cell's own number picks one or the other.

## Map pixels between the lattice's cells, the cells a block's side, the blocks a side, and its layers (the second
## fills in on steep slopes: forest_place.gdshaderinc).
const SPACING := 0.040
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
## How much smaller the built region's trees are drawn than the rest's (forest_place.gdshaderinc's FINE_SCALE): its
## lattice's spacing as much finer. Its trees show from FINE_FADE down (higher, a tree is a few pixels and the
## canopy's texture draws the woods), out to FINE_NEAREST from the camera's focus at most, on FINE_BLOCKS blocks a side
## (its cells being finer, more of them to reach as far).
const FINE_SCALE := 0.33
const FINE_FADE := [3.8, 5.5]
const FINE_NEAREST := [3.2, 4.0]
const FINE_BLOCKS := 19
## How large a tree of the built region's lattice is reckoned for its level of detail, as a share of the rest's
## (forest_place.gdshaderinc's FINE_LOD): larger than it is (FINE_SCALE), so its woods keep their closing trees as far
## as a few pixels a tree.
const FINE_LOD := 0.6
## The built region's image: its side in texels and the longitudes and latitudes it spans.
const REGION_PX := 512
const REGION_LON := Vector2(6.0, 19.0)
const REGION_LAT := Vector2(36.0, 47.0)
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

## A lattice of trees about the camera: its blocks and their shadows, its bake, and where it stands now.
class Lattice:
	## The built region's own (FINE_SCALE), or the rest's.
	var fine := false
	var scale := 1.0
	var tree_mat := ShaderMaterial.new()
	var shadow_mat := ShaderMaterial.new()
	var blocks: Array[MultiMeshInstance3D] = []
	var shadow_blocks: Array[MultiMeshInstance3D] = []
	var first_cell := Vector2i(-1000000000, 0)
	## The cells' bake (forest_bake.gdshader), and how many frames more to draw it (twice after the mask changes: the
	## viewports' order in a frame is not ours to set).
	var bake_view := SubViewport.new()
	var bake_mat := ShaderMaterial.new()
	var bake_frames := 0
	var shown := false

	var spacing := 0.04
	var side := 11
	var fade := [7.0, 10.0]
	var nearest := [5.0, 7.0]

	## Its global shader parameters' names (forest_place.gdshaderinc's).
	func global(name: String) -> String:
		return name.replace("forest_", "forest_fine_") if fine else name


var _lattices: Array[Lattice] = []
var _placed_mat := ShaderMaterial.new()
var _placed_shadow_mat := ShaderMaterial.new()
var _mask_mats := {}
var _mask_view := SubViewport.new()
var _mask_cam := Camera3D.new()
var _mask_at := Vector2(-1e9, -1e9)
var _mask_dirty := true
## The built region (`REGION_PX` square over `_region_rect`, map pixels), as the CPU reads it.
var _region: Image
var _region_rect := Rect2()
## The bake's height scale (for forest_bake.gdshader).
var _height_scale := 0.0
var _cam: Camera3D
var _shown := false
## Trees the towns placed, as drawn now.
var placed_trees := 0


func setup(terrain: Terrain, map_size: Vector2, lat_top: float, cam: Camera3D) -> void:
	_cam = cam
	visible = false
	var albedo := _texture("trees_albedo.png")
	var normal := _texture("trees_normal.png")
	var winter := _texture("trees_winter.png")
	var trees := load("res://map/forest_impostor.gdshader")
	var shadows := load("res://map/forest_shadow.gdshader")
	_region_setup(map_size, lat_top)
	for fine in [false, true]:
		var lattice := Lattice.new()
		lattice.fine = fine
		lattice.scale = FINE_SCALE if fine else 1.0
		lattice.spacing = SPACING * lattice.scale
		lattice.side = FINE_BLOCKS if fine else BLOCKS
		lattice.fade = FINE_FADE if fine else FADE
		lattice.nearest = FINE_NEAREST if fine else NEAREST
		_lattices.append(lattice)
	var mats: Array[ShaderMaterial] = [_placed_mat, _placed_shadow_mat]
	for lattice in _lattices:
		mats.append_array([lattice.tree_mat, lattice.shadow_mat])
	for m: ShaderMaterial in mats:
		var standing := m == _placed_mat or _lattices.any(func(l: Lattice): return l.tree_mat == m)
		m.shader = trees if standing else shadows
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
		if standing:
			m.set_shader_parameter("trees_normal", normal)
		terrain.share_coast(m)
	for lattice in _lattices:
		for m: ShaderMaterial in [lattice.tree_mat, lattice.shadow_mat, lattice.bake_mat]:
			m.set_shader_parameter("fine", lattice.fine)
		lattice.tree_mat.set_shader_parameter("spacing", lattice.spacing)
		lattice.shadow_mat.set_shader_parameter("spacing", lattice.spacing)
		lattice.bake_mat.shader = load("res://map/forest_bake.gdshader")
		lattice.bake_mat.set_shader_parameter("ground", terrain.material.get_shader_parameter("ground"))
		for name in ["cover", "noise_map", "height_map", "relief_map", "relief_cell", "height_cell", "map_size", "lat_top", "spacing", "coast_map", "coast_size", "coast_zero", "coast_steps"]:
			lattice.bake_mat.set_shader_parameter(name, lattice.tree_mat.get_shader_parameter(name))
		# The trees before the ground in the opaque pass: the terrain's costly pixels behind them are then never shaded.
		lattice.tree_mat.render_priority = -1
		# Over the rivers' water and the towns' ground, as the towns' shadows are (settlements.gd).
		lattice.shadow_mat.render_priority = 7
	# The towns' trees are the built region's: at its one scale, shown as its lattice's are.
	for m: ShaderMaterial in [_placed_mat, _placed_shadow_mat]:
		m.set_shader_parameter("placed", true)
		m.set_shader_parameter("fine", true)
	_placed_mat.render_priority = -1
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
	for lattice in _lattices:
		for b in lattice.side * lattice.side:
			for kind in 2:
				var mm := MultiMesh.new()
				mm.transform_format = MultiMesh.TRANSFORM_3D
				mm.mesh = card if kind == 0 else flat
				# The shadows only of the first layer's trees: the second's stand on steep slopes, among the first's shade.
				mm.instance_count = count if kind == 0 else BLOCK * BLOCK
				mm.buffer = identity if kind == 0 else identity.slice(0, BLOCK * BLOCK * 12)
				var instance := MultiMeshInstance3D.new()
				instance.multimesh = mm
				instance.material_override = lattice.tree_mat if kind == 0 else lattice.shadow_mat
				instance.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
				add_child(instance)
				(lattice.blocks if kind == 0 else lattice.shadow_blocks).append(instance)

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
	# Each lattice's cells' bake: one texel a cell, the second layer below the first, in floats.
	for lattice in _lattices:
		var cells := BLOCK * lattice.side
		var view := lattice.bake_view
		view.size = Vector2i(cells, cells * LAYERS)
		view.use_hdr_2d = true
		view.transparent_bg = true
		view.disable_3d = true
		view.render_target_update_mode = SubViewport.UPDATE_DISABLED
		view.canvas_item_default_texture_filter = Viewport.DEFAULT_CANVAS_ITEM_TEXTURE_FILTER_NEAREST
		var sheet := ColorRect.new()
		sheet.size = Vector2(view.size)
		sheet.material = lattice.bake_mat
		view.add_child(sheet)
		add_child(view)
		RenderingServer.global_shader_parameter_set(lattice.global("forest_trees"), view.get_texture())
	cam.cull_mask &= ~(1 << (MASK_LAYER - 1))
	var mask_shader := load("res://map/forest_mask.gdshader")
	for kind in Mask.values():
		var m := ShaderMaterial.new()
		m.shader = mask_shader
		m.set_shader_parameter("kind", kind)
		_mask_mats[kind] = m


## The built region (crates/mapmesh's built.rs, through the bridge), for the shaders (`built_region`, `built_rect`)
## and the lattices' blocks.
func _region_setup(map_size: Vector2, lat_top: float) -> void:
	var miller := func(lat: float) -> float: return 1.25 * log(tan(PI / 4.0 + 0.4 * deg_to_rad(lat)))
	var scale := map_size.x / TAU
	var corner := Vector2((REGION_LON.x + 180.0) / 360.0 * map_size.x, (miller.call(lat_top) - miller.call(REGION_LAT.y)) * scale)
	var far := Vector2((REGION_LON.y + 180.0) / 360.0 * map_size.x, (miller.call(lat_top) - miller.call(REGION_LAT.x)) * scale)
	_region_rect = Rect2(corner, far - corner)
	_region = Image.create_from_data(REGION_PX, REGION_PX, false, Image.FORMAT_L8, MapMeshes.built_region(REGION_PX, _region_rect, map_size.x))
	RenderingServer.global_shader_parameter_set("built_region", ImageTexture.create_from_image(_region))
	RenderingServer.global_shader_parameter_set("built_rect", Vector4(corner.x, corner.y, _region_rect.size.x, _region_rect.size.y))


## How much the built region holds at `p` (map pixels), as the shaders read it (nearest texel).
func _built(p: Vector2) -> float:
	if not _region_rect.has_point(p):
		return 0.0
	var uv := (p - _region_rect.position) / _region_rect.size
	return _region.get_pixel(clampi(int(uv.x * REGION_PX), 0, REGION_PX - 1), clampi(int(uv.y * REGION_PX), 0, REGION_PX - 1)).r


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
	_height_scale = scale
	for m: ShaderMaterial in [_placed_mat, _placed_shadow_mat]:
		m.set_shader_parameter("height_scale", scale)
	for lattice in _lattices:
		if lattice.bake_mat.get_shader_parameter("height_scale") != scale:
			lattice.bake_frames = 2
			lattice.first_cell = Vector2i(-1000000000, 0)
		for m: ShaderMaterial in [lattice.tree_mat, lattice.shadow_mat, lattice.bake_mat]:
			m.set_shader_parameter("height_scale", scale)


## Follows the camera (its focus, how high it is over its ground there, `ground`, and the way it looks): the trees
## shown as it is low, about a point a little ahead of its focus; the lattice and the mask moved with it.
func update(focus: Vector2, height: float, ground: float, forward: Vector2, terrain_mode: bool) -> void:
	var any_shown := false
	for lattice in _lattices:
		any_shown = _update_lattice(lattice, focus, height, ground, forward, terrain_mode) or any_shown
	if any_shown != _shown:
		_shown = any_shown
		visible = any_shown
	if not any_shown:
		return
	focus += forward.normalized() * minf(AHEAD[0] * height, AHEAD[1]) if forward.length() > 1e-4 else Vector2.ZERO
	if _mask_dirty or focus.distance_to(_mask_at) > MASK_MOVE:
		_mask_dirty = false
		# On the mask's texel grid, so what it holds doesn't shimmer as it moves.
		var texel := MASK_SIZE / MASK_PX
		_mask_at = (focus / texel).round() * texel
		_mask_cam.position = Vector3(_mask_at.x, 1000.0, _mask_at.y)
		var corner := _mask_at - Vector2.ONE * MASK_SIZE / 2.0
		RenderingServer.global_shader_parameter_set("forest_mask_rect", Vector4(corner.x, corner.y, MASK_SIZE, 1.0 / MASK_SIZE))
		_mask_view.render_target_update_mode = SubViewport.UPDATE_ONCE
		for lattice in _lattices:
			lattice.bake_frames = 2
	for lattice in _lattices:
		if lattice.bake_frames > 0:
			lattice.bake_frames -= 1
			lattice.bake_view.render_target_update_mode = SubViewport.UPDATE_ONCE


## One lattice following the camera (`update`); whether its trees show. A block wholly within the built region is left
## out of the rest's lattice, one wholly outside it out of the region's.
func _update_lattice(lattice: Lattice, focus: Vector2, height: float, ground: float, forward: Vector2, terrain_mode: bool) -> bool:
	var q := lattice.scale
	var fade := 1.0 - smoothstep(lattice.fade[0], lattice.fade[1], height)
	var shown := terrain_mode and fade > 0.0
	RenderingServer.global_shader_parameter_set(lattice.global("forest_fade"), fade if shown else 0.0)
	if shown != lattice.shown:
		lattice.shown = shown
		for list in [lattice.blocks, lattice.shadow_blocks]:
			for b: MultiMeshInstance3D in list:
				b.visible = shown
	if not shown:
		return false
	var spacing := lattice.spacing
	focus += forward.normalized() * minf(AHEAD[0] * height, AHEAD[1] * q) if forward.length() > 1e-4 else Vector2.ZERO
	var r0 := minf(NEAR[0] * height + 1.5 * q, lattice.nearest[0])
	var r1 := minf(NEAR[1] * height + 2.5 * q, lattice.nearest[1])
	RenderingServer.global_shader_parameter_set(lattice.global("forest_near"), Vector4(focus.x, focus.y, r0, r1))
	RenderingServer.global_shader_parameter_set("forest_ground", ground)
	# Whole blocks at a time, the focus in the middle block, so the cells are baked again only every BLOCK cells.
	var blocks := lattice.side
	var first := (Vector2i(floori(focus.x / spacing / BLOCK), floori(focus.y / spacing / BLOCK)) - Vector2i.ONE * (blocks / 2)) * BLOCK
	var span := BLOCK * spacing
	if first != lattice.first_cell:
		lattice.first_cell = first
		lattice.bake_frames = maxi(lattice.bake_frames, 1)
		RenderingServer.global_shader_parameter_set(lattice.global("forest_lattice"), Vector4(first.x, first.y, BLOCK * blocks, 0.0))
		for b in lattice.blocks.size():
			var cell := first + Vector2i(b % blocks, b / blocks) * BLOCK
			var at := Vector3(cell.x * spacing, -1.0, cell.y * spacing)
			var aabb := AABB(at - Vector3(0.3, 0.0, 0.3), Vector3(span + 0.6, 40.0, span + 0.6))
			for list in [lattice.blocks, lattice.shadow_blocks]:
				list[b].set_instance_shader_parameter("block_cell", Vector2(cell))
				list[b].custom_aabb = aabb
	# A block wholly beyond where the trees are gone is not drawn at all, and mid/far blocks step down through the
	# 8 interleaved 2x2 sub-grids (4 in layer 1, 4 in layer 0: forest_place.gdshaderinc) once those trees have faded
	# out in the vertex shader.
	var eye := _cam.global_position if _cam else Vector3(focus.x, ground + height, focus.y)
	var vp_h := float(get_viewport().get_visible_rect().size.y) if get_viewport() else 1080.0
	var fov := _cam.fov if _cam else 30.0
	var pixels := vp_h * 0.5 / tan(deg_to_rad(fov * 0.5))
	var full_layer := BLOCK * BLOCK
	@warning_ignore("integer_division")
	var quarter_layer := full_layer / 4
	var half_layer := quarter_layer * 2
	var three_quarter_layer := quarter_layer * 3
	for b in lattice.blocks.size():
		var cell := first + Vector2i(b % blocks, b / blocks) * BLOCK
		var low := Vector2(cell) * spacing
		var high := low + Vector2(span, span)
		var nearest := focus.clamp(low, high)
		var d := nearest.distance_to(focus)
		var vis := d < r1
		if vis:
			# Within the region or wholly outside it, by its corners and middle.
			var built := [_built(low), _built(high), _built(Vector2(low.x, high.y)), _built(Vector2(high.x, low.y)), _built(0.5 * (low + high))]
			vis = built.any(func(x: float): return x > 0.0) if lattice.fine else built.any(func(x: float): return x < 1.0)
		var shadow_count := -1
		if vis:
			var near_cam := Vector2(eye.x, eye.z).clamp(low, high)
			var cam_dist := maxf(Vector3(near_cam.x - eye.x, ground - eye.y, near_cam.y - eye.z).length(), 0.01)
			var max_px := LATTICE_REF * (FINE_LOD if lattice.fine else 1.0) * pixels / cam_dist
			if max_px < 5.8:
				vis = false
			elif max_px < 6.8:
				lattice.blocks[b].multimesh.visible_instance_count = quarter_layer
				shadow_count = quarter_layer
			elif max_px < 8.8:
				lattice.blocks[b].multimesh.visible_instance_count = half_layer
				shadow_count = half_layer
			elif max_px < 11.3:
				lattice.blocks[b].multimesh.visible_instance_count = three_quarter_layer
				shadow_count = three_quarter_layer
			elif max_px < 16.2:
				lattice.blocks[b].multimesh.visible_instance_count = full_layer
			elif max_px < 18.7:
				lattice.blocks[b].multimesh.visible_instance_count = full_layer + quarter_layer
			elif max_px < 21.2:
				lattice.blocks[b].multimesh.visible_instance_count = full_layer + half_layer
			elif max_px < 23.7:
				lattice.blocks[b].multimesh.visible_instance_count = full_layer + three_quarter_layer
			else:
				lattice.blocks[b].multimesh.visible_instance_count = -1
		lattice.blocks[b].visible = vis
		# The shadows only nearer (forest_shadow.gdshader fades them out by 0.55 r1).
		lattice.shadow_blocks[b].visible = vis and d < 0.56 * r1
		if lattice.shadow_blocks[b].visible:
			lattice.shadow_blocks[b].multimesh.visible_instance_count = shadow_count
	return true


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
