extends Node3D
## Close-up 3D tree impostors (P-18, Candidate C) scoped strictly to the Florence / Fiesole / Mugello study zone.
## Builds lightweight 4x4 frustum-culled MultiMesh grids in ~2 ms (0 CPU cover decompression); the vertex shader
## reads cover.webp, coast_map, town_flats, height_map and relief_map directly from VRAM to place multi-species
## trees on forested hillsides, ragged edges, and pioneer copses while degenerating non-forest slots at zero fragment cost.

const STUDY_MIN := Vector2(4345.0, 1535.0)
const STUDY_SIZE := Vector2(16.0, 16.0)
const CHUNKS_X := 4
const CHUNKS_Z := 4
const SPACING := 0.086
## Camera heights over which close-up 3D impostors fade smoothly into Candidate A's canopy texture.
const FADE_START := 10.0
const FADE_END := 20.0

var _tree_mat := ShaderMaterial.new()
var _shadow_mat := ShaderMaterial.new()
var _enabled := false
var _built := false
var total_trees := 0


func setup(terrain: Terrain, map_size: Vector2, lat_top: float) -> void:
	if _built:
		return
	_built = true
	var albedo_tex := _load_tex("res://map/art/forest/trees_albedo.png")
	var normal_tex := _load_tex("res://map/art/forest/trees_normal.png")
	var winter_tex := _load_tex("res://map/art/forest/trees_winter.png")
	var cover_tex: Texture2D = terrain.material.get_shader_parameter("cover")

	_tree_mat.shader = load("res://map/forest_impostor.gdshader")
	_tree_mat.set_shader_parameter("trees_albedo", albedo_tex)
	_tree_mat.set_shader_parameter("trees_normal", normal_tex)
	_tree_mat.set_shader_parameter("trees_winter", winter_tex)
	_tree_mat.set_shader_parameter("cover", cover_tex)
	_tree_mat.set_shader_parameter("noise_map", terrain.noise_texture)
	_tree_mat.set_shader_parameter("height_map", terrain.height_texture)
	_tree_mat.set_shader_parameter("relief_map", terrain.relief_texture)
	_tree_mat.set_shader_parameter("relief_cell", float(terrain.relief_cell))
	_tree_mat.set_shader_parameter("height_cell", terrain.height_cell)
	_tree_mat.set_shader_parameter("height_scale", terrain.relief_scale)
	_tree_mat.set_shader_parameter("map_size", map_size)
	_tree_mat.set_shader_parameter("lat_top", lat_top)
	_tree_mat.set_shader_parameter("impostor_fade", 1.0)
	terrain.share_coast(_tree_mat)

	_shadow_mat.shader = load("res://map/forest_shadow.gdshader")
	_shadow_mat.render_priority = 1
	_shadow_mat.set_shader_parameter("trees_albedo", albedo_tex)
	_shadow_mat.set_shader_parameter("trees_winter", winter_tex)
	_shadow_mat.set_shader_parameter("cover", cover_tex)
	_shadow_mat.set_shader_parameter("noise_map", terrain.noise_texture)
	_shadow_mat.set_shader_parameter("height_map", terrain.height_texture)
	_shadow_mat.set_shader_parameter("relief_map", terrain.relief_texture)
	_shadow_mat.set_shader_parameter("relief_cell", float(terrain.relief_cell))
	_shadow_mat.set_shader_parameter("height_cell", terrain.height_cell)
	_shadow_mat.set_shader_parameter("height_scale", terrain.relief_scale)
	_shadow_mat.set_shader_parameter("map_size", map_size)
	_shadow_mat.set_shader_parameter("impostor_fade", 1.0)
	terrain.share_coast(_shadow_mat)

	var quad := _make_card_mesh()
	var shadow_quad := _make_shadow_mesh()

	var cell_w := STUDY_SIZE.x / float(CHUNKS_X)
	var cell_z := STUDY_SIZE.y / float(CHUNKS_Z)
	var nx := int(cell_w / SPACING)
	var nz := int(cell_z / SPACING)
	var per_block := nx * nz

	for cz in CHUNKS_Z:
		for cx in CHUNKS_X:
			var x0 := STUDY_MIN.x + cx * cell_w
			var z0 := STUDY_MIN.y + cz * cell_z
			# Conservative relief AABB (Tuscany/Apennines 0..1800 m -> 0..8.5 world units).
			var aabb := AABB(Vector3(x0 - 0.3, -0.5, z0 - 0.3), Vector3(cell_w + 0.6, 12.0, cell_z + 0.6))

			var mm := MultiMesh.new()
			mm.transform_format = MultiMesh.TRANSFORM_3D
			mm.use_custom_data = true
			mm.mesh = quad
			mm.instance_count = per_block

			var smm := MultiMesh.new()
			smm.transform_format = MultiMesh.TRANSFORM_3D
			smm.use_custom_data = true
			smm.mesh = shadow_quad
			smm.instance_count = per_block

			var k := 0
			for j in nz:
				for i in nx:
					var h1 := _hash2(x0 + i * 1.13, z0 + j * 1.71, 17.0)
					var h2 := _hash2(x0 + i * 2.31, z0 + j * 0.89, 53.0)
					var h3 := _hash2(x0 + i * 3.17, z0 + j * 2.43, 97.0)
					var h4 := _hash2(x0 + i * 4.09, z0 + j * 1.37, 151.0)
					var px := x0 + (float(i) + 0.12 + 0.76 * h1) * SPACING
					var pz := z0 + (float(j) + 0.12 + 0.76 * h2) * SPACING
					var t := Transform3D(Basis.IDENTITY, Vector3(px, 0.0, pz))
					var c := Color(h1, h2, h3, h4)
					mm.set_instance_transform(k, t)
					mm.set_instance_custom_data(k, c)
					smm.set_instance_transform(k, t)
					smm.set_instance_custom_data(k, c)
					k += 1

			total_trees += per_block
			var block := Node3D.new()
			block.name = "ForestBlock_%d_%d" % [cx, cz]

			var ti := MultiMeshInstance3D.new()
			ti.multimesh = mm
			ti.material_override = _tree_mat
			ti.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
			ti.custom_aabb = aabb
			block.add_child(ti)

			var si := MultiMeshInstance3D.new()
			si.multimesh = smm
			si.material_override = _shadow_mat
			si.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
			si.custom_aabb = aabb
			block.add_child(si)

			add_child(block)


func set_enabled(on: bool) -> void:
	_enabled = on
	visible = on


func set_height_scale(scale: float) -> void:
	_tree_mat.set_shader_parameter("height_scale", scale)
	_shadow_mat.set_shader_parameter("height_scale", scale)


func update_camera(cam_height: float, is_terrain_mode: bool) -> void:
	if not _enabled or not is_terrain_mode or cam_height >= FADE_END:
		visible = false
		return
	visible = true
	var fade := clampf((FADE_END - cam_height) / (FADE_END - FADE_START), 0.0, 1.0)
	fade = fade * fade * (3.0 - 2.0 * fade)
	_tree_mat.set_shader_parameter("impostor_fade", fade)
	_shadow_mat.set_shader_parameter("impostor_fade", fade)


static func _make_card_mesh() -> ArrayMesh:
	var verts := PackedVector3Array([
		Vector3(-0.5, -0.5, 0.0), Vector3(0.5, -0.5, 0.0),
		Vector3(0.5, 0.5, 0.0), Vector3(-0.5, 0.5, 0.0),
	])
	var uvs := PackedVector2Array([
		Vector2(0.0, 1.0), Vector2(1.0, 1.0),
		Vector2(1.0, 0.0), Vector2(0.0, 0.0),
	])
	var idx := PackedInt32Array([0, 1, 2, 0, 2, 3])
	var arr := []
	arr.resize(Mesh.ARRAY_MAX)
	arr[Mesh.ARRAY_VERTEX] = verts
	arr[Mesh.ARRAY_TEX_UV] = uvs
	arr[Mesh.ARRAY_INDEX] = idx
	var m := ArrayMesh.new()
	m.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arr)
	return m


static func _make_shadow_mesh() -> ArrayMesh:
	var verts := PackedVector3Array([
		Vector3(-0.5, 0.0, -0.5), Vector3(0.5, 0.0, -0.5),
		Vector3(0.5, 0.0, 0.5), Vector3(-0.5, 0.0, 0.5),
	])
	var uvs := PackedVector2Array([
		Vector2(0.0, 0.0), Vector2(1.0, 0.0),
		Vector2(1.0, 1.0), Vector2(0.0, 1.0),
	])
	var idx := PackedInt32Array([0, 1, 2, 0, 2, 3])
	var arr := []
	arr.resize(Mesh.ARRAY_MAX)
	arr[Mesh.ARRAY_VERTEX] = verts
	arr[Mesh.ARRAY_TEX_UV] = uvs
	arr[Mesh.ARRAY_INDEX] = idx
	var m := ArrayMesh.new()
	m.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arr)
	return m


static func _load_tex(res_path: String) -> ImageTexture:
	var img: Image
	if ResourceLoader.exists(res_path):
		var res := load(res_path)
		if res is Texture2D:
			img = res.get_image()
	if img == null:
		img = Image.load_from_file(ProjectSettings.globalize_path(res_path))
	if img.is_compressed():
		img.decompress()
	img.convert(Image.FORMAT_RGBA8)
	img.generate_mipmaps()
	return ImageTexture.create_from_image(img)


static func _hash2(x: float, z: float, salt: float) -> float:
	var n := sin(x * 127.1 + z * 311.7 + salt * 74.7) * 43758.5453123
	return n - floor(n)
