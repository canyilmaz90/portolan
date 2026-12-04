class_name Names
extends Node3D
## Names painted on the land (label.gdshader): realms' across their largest stretch of land in Cinzel, provinces' in
## EB Garamond italic, counties' in EB Garamond, each along the curve the bridge's MapLabels fits to the land
## (crates/mapmesh/src/labels.rs). A name's glyphs are quads of an MSDF font's atlas; each kind of name is one mesh
## per atlas page (three copies side by side for the wrap). Each kind shows over a band of camera heights (`heights`:
## fading in from the first to the second, out from the third to the fourth), and the shader hides a name whose
## letters are too small or too large on screen. Realms' and provinces' names are placed again when their land
## changes: the curves on a thread of the bridge's, the glyphs a few milliseconds a frame, so a batch of conquests
## doesn't stall the map. The resources map leaves counties unnamed, for their goods' symbols.

enum Kind { REALM, PROVINCE, COUNTY, TOWN }

const STYLE := {
	Kind.REALM: {font = "res://fonts/Cinzel.ttf", weight = 600, spacing = 0.18, fill = 0.55, max_height = 70.0,
		min_px = 8.0, max_px = 110.0, clamp_px = 0.0, ink = Color(0.18, 0.12, 0.08), halo_alpha = 0.35,
		heights = [260.0, 420.0, INF, INF]},
	Kind.PROVINCE: {font = "res://fonts/EBGaramond-Italic.ttf", weight = 500, spacing = 0.04, fill = 0.45,
		max_height = 2.35, min_px = 9.5, max_px = 50.0, clamp_px = 0.0, ink = Color(0.2, 0.14, 0.1), halo_alpha = 0.4,
		heights = [45.0, 80.0, 480.0, 680.0]},
	Kind.COUNTY: {font = "res://fonts/EBGaramond.ttf", weight = 450, spacing = 0.03, fill = 0.42, max_height = 0.88,
		min_px = 8.5, max_px = 90.0, clamp_px = 56.0, ink = Color(0.22, 0.16, 0.12), halo_alpha = 0.4,
		heights = [0.0, 0.0, 120.0, 175.0]},
	Kind.TOWN: {font = "res://fonts/EBGaramond.ttf", weight = 400, spacing = 0.02, fill = 0.40, max_height = 0.24,
		min_px = 9.0, max_px = 50.0, clamp_px = 24.0, ink = Color(0.24, 0.17, 0.12), halo_alpha = 0.45,
		heights = [0.0, 0.0, 12.0, 18.0]},
}
## Kinds of names each mode shows (WorldMap.Mode's order).
const SHOWN := [
	[Kind.REALM, Kind.PROVINCE, Kind.COUNTY, Kind.TOWN],
	[Kind.REALM, Kind.PROVINCE, Kind.COUNTY, Kind.TOWN],
	[Kind.REALM, Kind.PROVINCE],
]
## The MSDF fonts' glyph size and distance range, in atlas pixels.
const MSDF_SIZE := 48
const MSDF_RANGE := 8
## How long a frame may spend laying out names.
const BUDGET_USEC := 2500
## Visibility lookup texture dimensions (128 * 64 = 8192 slots >= 4650 counties) and spatial bucket size.
const SLOT_W := 128
const SLOT_H := 64
const BUCKET_SIZE := 256.0

var cam: MapCamera
var relief: Heights
var placer := MapLabels.new()
## Per kind: each group's glyph quads per atlas page ({page: [vertices, uvs, custom0, uv2]}), and collision metadata.
var _quads := {}
var _meta := {}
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
var _visible_imgs := {}
var _visible_tex := {}
var _slot_data := {}
var _buckets := {}
var _map_width := 0.0
var _map_height := 0.0
var _ts: TextServer
var _mode := WorldMap.Mode.TERRAIN
var _last_cam := Transform3D()
var _last_scale := -1.0
var _last_mode := -1
var _visibility_dirty := true


func setup(map: WorldMap, relief_texture: Texture2D) -> void:
	_ts = TextServerManager.get_primary_interface()
	for kind in Kind.values():
		_quads[kind] = {}
		_meta[kind] = {}
		_shaped[kind] = {}
		_metrics[kind] = {}
		_slot_data[kind] = []
		_buckets[kind] = {}
	_map_width = map.width
	_map_height = map.height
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
		var img := Image.create_empty(SLOT_W, SLOT_H, false, Image.FORMAT_R8)
		img.fill(Color(1.0, 0.0, 0.0, 1.0))
		var tex := ImageTexture.create_from_image(img)
		_visible_imgs[kind] = img
		_visible_tex[kind] = tex
		var material := ShaderMaterial.new()
		material.shader = preload("res://map/label.gdshader")
		material.set_shader_parameter("relief_map", relief_texture)
		material.set_shader_parameter("map_size", Vector2(map.width, map.height))
		material.set_shader_parameter("pixel_range", float(MSDF_RANGE))
		material.set_shader_parameter("clamp_px", style.clamp_px)
		material.set_shader_parameter("visible_labels", tex)
		material.set_shader_parameter("min_px", style.min_px)
		material.set_shader_parameter("max_px", style.max_px)
		material.set_shader_parameter("ink", style.ink)
		material.set_shader_parameter("halo_alpha", style.halo_alpha)
		# Counties under provinces under realms, all over the towns' shadows (7: settlements.gd).
		material.render_priority = 7 + (Kind.size() - kind)
		_materials[kind] = material
		var node := Node3D.new()
		node.name = Kind.keys()[kind].to_lower()
		add_child(node)
		_nodes[kind] = node


## Shows the kinds of names the map's mode calls for.
func set_mode(mode: WorldMap.Mode) -> void:
	_mode = mode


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
	if cam != null and (_visibility_dirty or cam.transform != _last_cam or scale != _last_scale or _mode != _last_mode):
		_update_visibility(scale)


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
			_meta[kind].erase(group)
	_rebuild(kind)


## Names the small towns of `places.bin` at close zoom only, set straight just below each town's walls.
## (`sizes`: each town's hectares in 1490, the greater's name kept where two would overlap.)
func place_towns(positions: PackedVector2Array, town_names: PackedStringArray, sizes: PackedFloat32Array) -> void:
	_quads[Kind.TOWN].clear()
	_meta[Kind.TOWN].clear()
	for i in positions.size():
		var text: String = town_names[i]
		if text == "":
			continue
		var label := {
			origin = positions[i] + Vector2(0.0, 0.46),
			axis = Vector2(1.0, 0.0),
			bend = 0.0,
			slope = 0.0,
			thickness = 0.7,
			length = 8.0,
			red = 0.0,
		}
		var built := _lay_out(Kind.TOWN, text, label)
		built[1].importance = sizes[i] if i < sizes.size() else 0.0
		_quads[Kind.TOWN][i] = built[0]
		_meta[Kind.TOWN][i] = built[1]
	_rebuild(Kind.TOWN)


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
				_meta[kind].erase(group)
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
		_meta[kind].erase(group)
	else:
		var built := _lay_out(kind, name, label)
		_quads[kind][group] = built[0]
		_meta[kind][group] = built[1]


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


## A name's glyph quads along its curve: [{page key: [vertices, uvs, custom0, uv2]}, metadata].
func _lay_out(kind: Kind, text: String, label: Dictionary) -> Array:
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
	var letter_h := cap * k
	var text_w := advance * k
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
			var middle := origin + axis * t + across * v + down * (0.5 * letter_h)
			var x0 := (offset.x - 0.5 * glyph_advance) * k
			var x1 := x0 + glyph_size.x * k
			var y0 := offset.y * k
			var y1 := y0 + glyph_size.y * k
			var a := middle + tangent * x0 + down * y0
			var b := middle + tangent * x1 + down * y0
			var c := middle + tangent * x1 + down * y1
			var d := middle + tangent * x0 + down * y1
			if not out.has(m[0]):
				out[m[0]] = [PackedVector3Array(), PackedVector2Array(), PackedFloat32Array(), PackedVector2Array()]
			var arrays: Array = out[m[0]]
			arrays[0].append_array([Vector3(a.x, 0.0, a.y), Vector3(b.x, 0.0, b.y), Vector3(c.x, 0.0, c.y),
				Vector3(a.x, 0.0, a.y), Vector3(c.x, 0.0, c.y), Vector3(d.x, 0.0, d.y)])
			arrays[1].append_array([uv.position, Vector2(uv.end.x, uv.position.y), uv.end,
				uv.position, uv.end, Vector2(uv.position.x, uv.end.y)])
			for corner in 6:
				arrays[2].append_array([letter_h, red, 0.0, 0.0])
				arrays[3].append(origin)
		pen += glyph_advance
	var n_samples := clampi(ceili(text_w / maxf(letter_h * 1.25, 0.01)), 2, 11)
	var samples := PackedVector2Array()
	for s in n_samples:
		var frac := 0.0 if n_samples == 1 else (float(s) / float(n_samples - 1) - 0.5)
		var t := frac * maxf(text_w - letter_h * 0.1, 0.0)
		var v := bend * t * t + slope * t
		samples.append(origin + axis * t + across * v)
	var meta := {
		origin = origin,
		letter_h = letter_h,
		importance = length * thickness * (1.15 if red > 0.5 else 1.0),
		samples = samples,
	}
	return [out, meta]


func _rebuild(kind: Kind) -> void:
	var node: Node3D = _nodes[kind]
	for child in node.get_children():
		child.queue_free()
	var pages := {}
	var entries: Array = []
	var buckets := {}
	var cols := ceili(_map_width / BUCKET_SIZE)
	var slot := 0
	for group in _quads[kind]:
		var quads: Dictionary = _quads[kind][group]
		var meta: Dictionary = _meta[kind][group]
		var idx := entries.size()
		entries.append({
			slot = slot,
			origin = meta.origin,
			letter_h = meta.letter_h,
			importance = meta.importance,
			samples = meta.samples,
		})
		var min_bx := 1000000
		var max_bx := -1000000
		var min_by := 1000000
		var max_by := -1000000
		for sp: Vector2 in meta.samples:
			min_bx = mini(min_bx, floori(sp.x / BUCKET_SIZE))
			max_bx = maxi(max_bx, floori(sp.x / BUCKET_SIZE))
			min_by = mini(min_by, floori(sp.y / BUCKET_SIZE))
			max_by = maxi(max_by, floori(sp.y / BUCKET_SIZE))
		for by in range(min_by, max_by + 1):
			for bx in range(min_bx, max_bx + 1):
				var key := Vector2i(posmod(bx, cols), by)
				if not buckets.has(key):
					buckets[key] = PackedInt32Array()
				buckets[key].append(idx)
		for page in quads:
			if not pages.has(page):
				pages[page] = [PackedVector3Array(), PackedVector2Array(), PackedFloat32Array(), PackedVector2Array()]
			pages[page][0].append_array(quads[page][0])
			pages[page][1].append_array(quads[page][1])
			var custom := PackedFloat32Array(quads[page][2])
			for v_idx in range(2, custom.size(), 4):
				custom[v_idx] = float(slot)
			pages[page][2].append_array(custom)
			pages[page][3].append_array(quads[page][3])
		slot += 1
	_slot_data[kind] = entries
	_buckets[kind] = buckets
	_visibility_dirty = true
	for page in pages:
		var arrays := []
		arrays.resize(Mesh.ARRAY_MAX)
		arrays[Mesh.ARRAY_VERTEX] = pages[page][0]
		arrays[Mesh.ARRAY_TEX_UV] = pages[page][1]
		arrays[Mesh.ARRAY_CUSTOM0] = pages[page][2]
		arrays[Mesh.ARRAY_TEX_UV2] = pages[page][3]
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


## Screen-space collision culling: realms first, then provinces, then counties, largest territory first within each level.
func _update_visibility(scale: float) -> void:
	_last_cam = cam.transform
	_last_scale = scale
	_last_mode = _mode
	_visibility_dirty = false
	var view := cam.view_rect().grow(120.0)
	var vp := get_viewport().get_visible_rect().size
	var screen_bounds := Rect2(Vector2(-240.0, -240.0), vp + Vector2(480.0, 480.0))
	var cols := ceili(_map_width / BUCKET_SIZE)
	var rows := ceili(_map_height / BUCKET_SIZE)
	var x0 := floori(view.position.x / BUCKET_SIZE)
	var x1 := floori(view.end.x / BUCKET_SIZE)
	var y0 := maxi(0, floori(view.position.y / BUCKET_SIZE))
	var y1 := mini(rows - 1, floori(view.end.y / BUCKET_SIZE))
	var taken: Array = []
	for kind in [Kind.REALM, Kind.PROVINCE, Kind.COUNTY, Kind.TOWN]:
		if not _nodes[kind].visible:
			continue
		var entries: Array = _slot_data[kind]
		var buckets: Dictionary = _buckets[kind]
		var img: Image = _visible_imgs[kind]
		img.fill(Color(0.0, 0.0, 0.0, 1.0))
		var seen := {}
		var candidates: Array = []
		for by in range(y0, y1 + 1):
			for bx in range(x0, x1 + 1):
				var key := Vector2i(posmod(bx, cols), by)
				if not buckets.has(key):
					continue
				for idx in buckets[key]:
					if not seen.has(idx):
						seen[idx] = true
						candidates.append(entries[idx])
		candidates.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.importance > b.importance)
		var style: Dictionary = STYLE[kind]
		var clamp_px: float = style.clamp_px
		for entry: Dictionary in candidates:
			var origin: Vector2 = entry.origin
			var shift_x := roundf((cam.focus.x - origin.x) / _map_width) * _map_width
			var ox := origin.x + shift_x
			var oy := origin.y
			var gz := 0.0 if (scale == 0.0 or relief == null) else relief.surface_at(posmod(ox, _map_width), oy) * scale
			var origin_w := Vector3(ox, gz, oy)
			if cam.is_position_behind(origin_w):
				continue
			var screen_o := cam.unproject_position(origin_w)
			var screen_r := cam.unproject_position(origin_w + cam.global_basis.x * 0.1)
			var px_per_mp := screen_o.distance_to(screen_r) * 10.0
			var screen_h: float = entry.letter_h * px_per_mp
			var s := 1.0
			if clamp_px > 0.0 and screen_h > clamp_px:
				s = clamp_px / screen_h
				screen_h = clamp_px
			if screen_h < style.min_px * 0.9 or screen_h > style.max_px * 0.96:
				continue
			var rad := screen_h * 0.62 + 5.0
			var circles: Array = []
			var bbox := Rect2()
			var behind := false
			for sp: Vector2 in entry.samples:
				var p := origin + (sp - origin) * s
				var px := p.x + shift_x
				var py := p.y
				var pz := 0.0 if (scale == 0.0 or relief == null) else relief.surface_at(posmod(px, _map_width), py) * scale
				var w := Vector3(px, pz, py)
				if cam.is_position_behind(w):
					behind = true
					break
				var sc := cam.unproject_position(w)
				var c_rect := Rect2(sc - Vector2(rad, rad), Vector2(rad * 2.0, rad * 2.0))
				bbox = c_rect if circles.is_empty() else bbox.merge(c_rect)
				circles.append([sc, rad])
			if behind or circles.is_empty() or not screen_bounds.intersects(bbox):
				continue
			var collides := false
			for other in taken:
				if not bbox.intersects(other[0]):
					continue
				for c1 in circles:
					for c2 in other[1]:
						var rr: float = c1[1] + c2[1]
						if c1[0].distance_squared_to(c2[0]) < rr * rr:
							collides = true
							break
					if collides:
						break
				if collides:
					break
			if collides:
				continue
			taken.append([bbox, circles])
			var slot: int = entry.slot
			img.set_pixel(slot % SLOT_W, slot / SLOT_W, Color(1.0, 0.0, 0.0, 1.0))
		_visible_tex[kind].update(img)
