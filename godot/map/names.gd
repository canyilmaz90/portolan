class_name Names
extends Node3D
## Names painted on the land (label.gdshader): realms' across their largest stretch of land in Cinzel, provinces' in
## EB Garamond italic, counties' in EB Garamond, each along the curve the bridge's MapLabels fits to the land
## (crates/mapmesh/src/labels.rs). A name's glyphs are quads of an MSDF font's atlas; each kind of name is one mesh
## per atlas page (three copies side by side for the wrap). Each kind shows over a band of camera heights (`heights`:
## fading in from the first to the second, out from the third to the fourth), and the shader hides a name whose
## letters are too small or too large on screen. Realms' and provinces' names are placed again when their land
## changes: the curves on a thread of the bridge's, the glyphs a few milliseconds a frame, so a batch of conquests
## doesn't stall the map. On the portolan chart, counties go unnamed and the ports are named instead, as the charts
## named them: square to the coast and running inland in IM Fell English, the great ones in red (place_ports), in three
## sizes of letters for three bands of camera heights.

enum Kind { REALM, PROVINCE, COUNTY, PORT_FAR, PORT_MID, PORT_NEAR }

const STYLE := {
	Kind.REALM: {font = "res://fonts/Cinzel.ttf", weight = 600, spacing = 0.18, fill = 0.55, max_height = 70.0,
		min_px = 8.0, max_px = 110.0, ink = Color(0.18, 0.12, 0.08), halo_alpha = 0.35,
		heights = [260.0, 420.0, INF, INF]},
	Kind.PROVINCE: {font = "res://fonts/EBGaramond-Italic.ttf", weight = 500, spacing = 0.04, fill = 0.5,
		max_height = 8.0, min_px = 11.0, max_px = 48.0, ink = Color(0.2, 0.14, 0.1), halo_alpha = 0.4,
		heights = [45.0, 80.0, 650.0, 1000.0]},
	Kind.COUNTY: {font = "res://fonts/EBGaramond.ttf", weight = 450, spacing = 0.03, fill = 0.45, max_height = 1.4,
		min_px = 10.0, max_px = 60.0, ink = Color(0.22, 0.16, 0.12), halo_alpha = 0.4,
		heights = [0.0, 0.0, 120.0, 210.0]},
	Kind.PORT_FAR: {font = "res://fonts/IMFellEnglish-Italic.ttf", weight = 500, spacing = 0.02, fill = 1.0,
		max_height = INF, min_px = 7.0, max_px = 60.0, ink = Color(0.2, 0.14, 0.1), halo_alpha = 0.0,
		heights = [340.0, 420.0, 3000.0, 3600.0], letters = 5.0},
	Kind.PORT_MID: {font = "res://fonts/IMFellEnglish-Italic.ttf", weight = 500, spacing = 0.02, fill = 1.0,
		max_height = INF, min_px = 7.0, max_px = 60.0, ink = Color(0.2, 0.14, 0.1), halo_alpha = 0.0,
		heights = [130.0, 170.0, 340.0, 420.0], letters = 2.0},
	Kind.PORT_NEAR: {font = "res://fonts/IMFellEnglish-Italic.ttf", weight = 500, spacing = 0.02, fill = 1.0,
		max_height = INF, min_px = 7.0, max_px = 60.0, ink = Color(0.2, 0.14, 0.1), halo_alpha = 0.0,
		heights = [0.0, 0.0, 130.0, 170.0], letters = 0.8},
}
## Kinds of names each mode shows (WorldMap.Mode's order).
const SHOWN := [
	[Kind.REALM, Kind.PROVINCE, Kind.COUNTY],
	[Kind.REALM, Kind.PROVINCE, Kind.COUNTY],
	[Kind.REALM, Kind.PROVINCE, Kind.PORT_FAR, Kind.PORT_MID, Kind.PORT_NEAR],
	[Kind.REALM, Kind.PROVINCE],
]
## Ports this big get their names in red.
const GREAT_PORT := 40000
## The MSDF fonts' glyph size and distance range, in atlas pixels.
const MSDF_SIZE := 48
const MSDF_RANGE := 8
## How long a frame may spend laying out names.
const BUDGET_USEC := 2500

var placer := MapLabels.new()
## Per kind: each group's glyph quads per atlas page ({page: [vertices, uvs, heights]}).
var _quads := {}
## Atlas pages by key ("font cache id:page", as a name's glyphs may come from a fallback font): [font RID, page].
var _pages := {}
## Per kind: shaped names ({text: [[font RID, glyph index, advance, offset], ...], width}) and glyph metrics
## ({font cache id: {glyph index: [page key, uv rect, offset, size], or [] for a blank}}).
var _shaped := {}
var _metrics := {}
## Placements asked of the bridge ({tag: [kind, {group: name}]}), curves waiting for their glyphs ([kind, label,
## name]), and the kinds to redraw once those are done.
var _asked := {}
var _next_tag := 0
var _waiting: Array = []
var _stale := {}
var _fonts := {}
var _materials := {}
var _nodes := {}
var _map_width := 0.0
var _ts: TextServer
var _mode := WorldMap.Mode.TERRAIN


func setup(map: WorldMap, height_texture: Texture2D) -> void:
	_ts = TextServerManager.get_primary_interface()
	for kind in Kind.values():
		_quads[kind] = {}
		_shaped[kind] = {}
		_metrics[kind] = {}
	_map_width = map.width
	var error := placer.load(map.ids, map.width, map.height, map.counties.size())
	if error:
		push_error("names: " + error)
	for kind in STYLE:
		var style: Dictionary = STYLE[kind]
		var file: FontFile = load(style.font).duplicate()
		file.multichannel_signed_distance_field = true
		file.msdf_size = MSDF_SIZE
		file.msdf_pixel_range = MSDF_RANGE
		var font := FontVariation.new()
		font.base_font = file
		font.variation_opentype = {TextServerManager.get_primary_interface().name_to_tag("wght"): style.weight}
		font.spacing_glyph = roundi(style.spacing * MSDF_SIZE)
		_fonts[kind] = font
		var material := ShaderMaterial.new()
		material.shader = preload("res://map/label.gdshader")
		material.set_shader_parameter("height_map", height_texture)
		material.set_shader_parameter("map_size", Vector2(map.width, map.height))
		material.set_shader_parameter("pixel_range", float(MSDF_RANGE))
		material.set_shader_parameter("min_px", style.min_px)
		material.set_shader_parameter("max_px", style.max_px)
		material.set_shader_parameter("ink", style.ink)
		material.set_shader_parameter("halo_alpha", style.halo_alpha)
		# Counties under provinces under realms.
		material.render_priority = 5 + (Kind.size() - kind)
		_materials[kind] = material
		var node := Node3D.new()
		node.name = Kind.keys()[kind].to_lower()
		add_child(node)
		_nodes[kind] = node


## Shows the kinds of names the map's mode calls for.
func set_mode(mode: WorldMap.Mode) -> void:
	_mode = mode


## Names the ports on the chart: each port town ({names, county, lon_lat, pop, port}, SimHost.towns) the coast field
## (`coast`, as Terrain reads it) has room for, at each of the three sizes.
func place_ports(map: WorldMap, towns: Dictionary, coast: PackedByteArray) -> void:
	var error := placer.load_coast(coast, map.width, map.height, Terrain.COAST_ZERO, Terrain.COAST_STEPS)
	if error:
		push_error("names: " + error)
		return
	var town_names: PackedStringArray = towns.names
	var pops: PackedInt32Array = towns.pop
	var ports: PackedInt32Array = towns.port
	var lon_lat: PackedVector2Array = towns.lon_lat
	var which := PackedInt32Array()
	var at := PackedVector2Array()
	var lengths := PackedFloat32Array()
	var weights := PackedFloat32Array()
	var cap: float = _fonts[Kind.PORT_NEAR].get_ascent(MSDF_SIZE) * 0.68
	for i in pops.size():
		if ports[i] == 0:
			continue
		which.append(i)
		at.append(map.project(lon_lat[i].x, lon_lat[i].y))
		lengths.append(_shape(Kind.PORT_NEAR, town_names[i])[1] / cap)
		weights.append(pops[i])
	for kind in [Kind.PORT_FAR, Kind.PORT_MID, Kind.PORT_NEAR]:
		var letters: float = STYLE[kind].letters
		for name in placer.ports(at, lengths, weights, letters):
			var town := which[name.port]
			var label := {origin = name.origin, axis = name.axis, bend = 0.0, slope = 0.0, length = INF,
				thickness = letters, red = 1.0 if pops[town] >= GREAT_PORT else 0.0}
			_set_quads(kind, town + 1, town_names[town], label)
		_rebuild(kind)


## Sets how high the ground stands, as for the terrain, and which kinds of names show from the camera's height.
func set_view(camera_height: float, scale: float) -> void:
	for kind in _nodes:
		var band: Array = STYLE[kind].heights
		var opacity := rise(band[0], band[1], camera_height) * (1.0 - rise(band[2], band[3], camera_height))
		if not SHOWN[_mode].has(kind):
			opacity = 0.0
		_nodes[kind].visible = opacity > 0.01
		for instance in _nodes[kind].get_children():
			var material: ShaderMaterial = instance.material_override
			material.set_shader_parameter("height_scale", scale)
			material.set_shader_parameter("opacity", 0.85 * opacity)


## 0 below `from`, 1 above `to`, smooth between (a step where they meet).
static func rise(from: float, to: float, x: float) -> float:
	return smoothstep(from, to, x) if to > from else (1.0 if x >= from else 0.0)


## Names the groups `names` lists ({group: name}) where `group_of[n - 1]` is county n's group, placing each now, and
## redraws that kind's names. Groups left out keep their names and places.
func place(kind: Kind, group_of: PackedInt32Array, names: Dictionary) -> void:
	var placed := {}
	for label in placer.place(group_of, PackedInt32Array(names.keys())):
		placed[label.group] = true
		_set_quads(kind, label.group, names[label.group], label)
	for group in names:
		if not placed.has(group):
			_quads[kind].erase(group)
	_rebuild(kind)


## As `place`, but over the next frames (`process` carries it on): the old names stay until the new are ready.
func update(kind: Kind, group_of: PackedInt32Array, names: Dictionary) -> void:
	_asked[_next_tag] = [kind, names]
	placer.request(_next_tag, group_of, PackedInt32Array(names.keys()))
	_next_tag += 1


## Carries on with updates: takes finished curves, lays out glyphs for a few milliseconds, and redraws when done.
func process() -> void:
	for done in placer.take():
		var kind: Kind = _asked[done.tag][0]
		var names: Dictionary = _asked[done.tag][1]
		_asked.erase(done.tag)
		var placed := {}
		for label in done.labels:
			placed[label.group] = true
			_waiting.append([kind, label, names[label.group]])
		for group in names:
			if not placed.has(group) and _quads[kind].erase(group):
				_stale[kind] = true
	var start := Time.get_ticks_usec()
	while _waiting.size() and Time.get_ticks_usec() - start < BUDGET_USEC:
		var job: Array = _waiting.pop_back()
		_set_quads(job[0], job[1].group, job[2], job[1])
		_stale[job[0]] = true
	if _waiting.is_empty() and _asked.is_empty():
		for kind in _stale:
			_rebuild(kind)
		_stale.clear()


## Whether names are still being placed or laid out.
func busy() -> bool:
	return _asked.size() > 0 or _waiting.size() > 0


func _set_quads(kind: Kind, group: int, name: String, label: Dictionary) -> void:
	if name == "":
		_quads[kind].erase(group)
	else:
		_quads[kind][group] = _lay_out(kind, name, label)


## A name's glyphs as the font shapes them: [[[font RID, glyph index, advance, offset], ...], width].
func _shape(kind: Kind, text: String) -> Array:
	var cached = _shaped[kind].get(text)
	if cached != null:
		return cached
	var shaped := _ts.create_shaped_text()
	_ts.shaped_text_add_string(shaped, text, _fonts[kind].get_rids(), MSDF_SIZE)
	var glyphs := []
	for g in _ts.shaped_text_get_glyphs(shaped):
		glyphs.append([g.font_rid, g.index, g.advance, g.offset])
	var out := [glyphs, _ts.shaped_text_get_width(shaped)]
	_ts.free_rid(shaped)
	_shaped[kind][text] = out
	return out


## A glyph's place in its atlas: [page key, uv rect (0 to 1), offset, size], or [] if it draws nothing.
func _metric(kind: Kind, rid: RID, index: int) -> Array:
	var by_index: Dictionary = _metrics[kind].get_or_add(rid.get_id(), {})
	var cached = by_index.get(index)
	if cached != null:
		return cached
	var out := []
	var size := Vector2i(MSDF_SIZE, 0)
	if rid.is_valid() and index != 0:
		_ts.font_render_glyph(rid, size, index)
		var texture_size := _ts.font_get_glyph_texture_size(rid, size, index)
		var glyph_size := _ts.font_get_glyph_size(rid, size, index)
		if glyph_size.x > 0.0 and texture_size.x > 0.0:
			var page := _ts.font_get_glyph_texture_idx(rid, size, index)
			var key := "%d:%d" % [rid.get_id(), page]
			_pages[key] = [rid, page]
			var uv := _ts.font_get_glyph_uv_rect(rid, size, index)
			out = [key, Rect2(uv.position / texture_size, uv.size / texture_size), _ts.font_get_glyph_offset(rid, size, index), glyph_size]
	by_index[index] = out
	return out


## A name's glyph quads along its curve: {page key: [vertices, uvs, heights]}.
func _lay_out(kind: Kind, text: String, label: Dictionary) -> Dictionary:
	var style: Dictionary = STYLE[kind]
	var shaped := _shape(kind, text)
	var advance: float = shaped[1]
	var cap: float = _fonts[kind].get_ascent(MSDF_SIZE) * 0.68
	# Map pixels a font pixel: the letters as large as the land's thickness allows, the name within its curve.
	var thickness: float = label.thickness
	var length: float = label.length
	var k := minf(style.fill * thickness / cap, 0.92 * length / maxf(advance, 1.0))
	k = minf(k, style.max_height / cap)
	var red: float = label.get("red", 0.0)
	var origin: Vector2 = label.origin
	var axis: Vector2 = label.axis
	var bend: float = label.bend
	var slope: float = label.slope
	var across := Vector2(-axis.y, axis.x)
	var out := {}
	var pen := -0.5 * advance
	for g in shaped[0]:
		var glyph_advance: float = g[2]
		var m := _metric(kind, g[0], g[1])
		if m.size():
			var offset: Vector2 = m[2] + g[3]
			var glyph_size: Vector2 = m[3]
			var uv: Rect2 = m[1]
			# The glyph's middle on the curve, turned along it; letters centered on the curve.
			var t := (pen + 0.5 * glyph_advance) * k
			var v := bend * t * t + slope * t
			var tangent := (axis + across * (2.0 * bend * t + slope)).normalized()
			var down := Vector2(-tangent.y, tangent.x)
			var middle := origin + axis * t + across * v + down * (0.5 * cap * k)
			var x0 := (offset.x - 0.5 * glyph_advance) * k
			var x1 := x0 + glyph_size.x * k
			var y0 := offset.y * k
			var y1 := y0 + glyph_size.y * k
			var a := middle + tangent * x0 + down * y0
			var b := middle + tangent * x1 + down * y0
			var c := middle + tangent * x1 + down * y1
			var d := middle + tangent * x0 + down * y1
			if not out.has(m[0]):
				out[m[0]] = [PackedVector3Array(), PackedVector2Array(), PackedFloat32Array()]
			var arrays: Array = out[m[0]]
			arrays[0].append_array([Vector3(a.x, 0.0, a.y), Vector3(b.x, 0.0, b.y), Vector3(c.x, 0.0, c.y),
				Vector3(a.x, 0.0, a.y), Vector3(c.x, 0.0, c.y), Vector3(d.x, 0.0, d.y)])
			arrays[1].append_array([uv.position, Vector2(uv.end.x, uv.position.y), uv.end,
				uv.position, uv.end, Vector2(uv.position.x, uv.end.y)])
			var h := cap * k
			for corner in 6:
				arrays[2].append_array([h, red, 0.0, 0.0])
		pen += glyph_advance
	return out


func _rebuild(kind: Kind) -> void:
	var node: Node3D = _nodes[kind]
	for child in node.get_children():
		child.queue_free()
	var pages := {}
	for group in _quads[kind]:
		var quads: Dictionary = _quads[kind][group]
		for page in quads:
			if not pages.has(page):
				pages[page] = [PackedVector3Array(), PackedVector2Array(), PackedFloat32Array()]
			for i in 3:
				pages[page][i].append_array(quads[page][i])
	for page in pages:
		var arrays := []
		arrays.resize(Mesh.ARRAY_MAX)
		arrays[Mesh.ARRAY_VERTEX] = pages[page][0]
		arrays[Mesh.ARRAY_TEX_UV] = pages[page][1]
		arrays[Mesh.ARRAY_CUSTOM0] = pages[page][2]
		var mesh := ArrayMesh.new()
		mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays, [], {},
			Mesh.ARRAY_CUSTOM_RGBA_FLOAT << Mesh.ARRAY_FORMAT_CUSTOM0_SHIFT)
		var material: ShaderMaterial = _materials[kind].duplicate()
		var atlas := ImageTexture.create_from_image(_ts.font_get_texture_image(_pages[page][0], Vector2i(MSDF_SIZE, 0), _pages[page][1]))
		material.set_shader_parameter("atlas", atlas)
		for copy in [-1, 0, 1]:
			var instance := MeshInstance3D.new()
			instance.mesh = mesh
			instance.material_override = material
			instance.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
			instance.position.x = copy * _map_width
			instance.extra_cull_margin = 200.0
			node.add_child(instance)
