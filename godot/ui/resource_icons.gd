class_name ResourceIcons
extends Control
## The resources mode's symbols: each seat's chief resource in dark ink on a pale pigment roundel over the vellum.
## From afar only the largest, well-spaced seats show so symbols never crowd the map or its names, and the layout is
## redrawn only when the camera or visibility changes.

const MIN_SIZE := 18.0
const MAX_SIZE := 24.0
const MOST_NEAR := 200
const MOST_FAR := 44

## Period 1490 mineral, earth and vegetable pigments (after Cennini and Theophilus), muted to wash cleanly onto vellum.
const PIGMENTS := {
	"Grain": Color(0.80, 0.69, 0.42),
	"Rice": Color(0.76, 0.75, 0.56),
	"Maize": Color(0.82, 0.63, 0.30),
	"Fish": Color(0.43, 0.58, 0.63),
	"Livestock": Color(0.72, 0.56, 0.41),
	"Timber": Color(0.47, 0.55, 0.39),
	"Stone": Color(0.65, 0.63, 0.58),
	"Iron": Color(0.48, 0.48, 0.50),
	"Gold": Color(0.84, 0.69, 0.32),
	"Silver": Color(0.70, 0.72, 0.74),
	"Alum": Color(0.82, 0.78, 0.70),
	"Amber": Color(0.79, 0.56, 0.28),
	"Cocoa": Color(0.52, 0.38, 0.30),
	"Copper": Color(0.46, 0.63, 0.56),
	"Cotton": Color(0.85, 0.82, 0.74),
	"Dyes": Color(0.69, 0.38, 0.42),
	"Flax": Color(0.62, 0.64, 0.70),
	"Fruit": Color(0.78, 0.56, 0.42),
	"Furs": Color(0.56, 0.44, 0.35),
	"Gems": Color(0.43, 0.57, 0.60),
	"Horses": Color(0.67, 0.46, 0.35),
	"Incense": Color(0.77, 0.65, 0.47),
	"Ivory": Color(0.84, 0.79, 0.66),
	"Marble": Color(0.77, 0.75, 0.71),
	"Olive oil": Color(0.58, 0.62, 0.42),
	"Pearls": Color(0.73, 0.76, 0.77),
	"Salt": Color(0.83, 0.80, 0.76),
	"Silk": Color(0.64, 0.46, 0.55),
	"Spices": Color(0.70, 0.43, 0.32),
	"Sugar": Color(0.79, 0.71, 0.52),
	"Tea": Color(0.50, 0.61, 0.48),
	"Tin": Color(0.60, 0.62, 0.64),
	"Tobacco": Color(0.60, 0.48, 0.34),
	"Wine": Color(0.60, 0.38, 0.44),
	"Wool": Color(0.75, 0.70, 0.61),
	"Coffee": Color(0.49, 0.37, 0.29),
	"Saltpeter": Color(0.76, 0.73, 0.50),
	"Coal": Color(0.39, 0.38, 0.37),
	"Petroleum": Color(0.42, 0.39, 0.35),
	"Rubber": Color(0.62, 0.55, 0.47),
	"Bauxite": Color(0.71, 0.48, 0.39),
	"Uranium": Color(0.58, 0.64, 0.48),
}

var map: WorldMap
var cam: MapCamera
var terrain: Terrain
var height_scale := 0.0
## Each town's place on the map, its people and its chief resource's number (0 for none), the biggest towns first.
var _at := PackedVector2Array()
var _pop := PackedInt32Array()
var _chief := PackedInt32Array()
var _icons: Array[Texture2D] = []
var _colors := PackedColorArray()
var _last_cam := Transform3D()
var _last_scale := -1.0
var _was_visible := false


func _ready() -> void:
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	set_anchors_preset(Control.PRESET_FULL_RECT)


func _process(_delta: float) -> void:
	if not visible:
		_was_visible = false
		return
	if not _was_visible or cam.transform != _last_cam or height_scale != _last_scale:
		_was_visible = true
		_last_cam = cam.transform
		_last_scale = height_scale
		queue_redraw()


## The counties' seats (SimHost.seats) and resources from the bridge, and the resources' colors by number (1 first).
func setup(seats: Dictionary, resources: Dictionary, colors: PackedColorArray) -> void:
	_colors = colors
	for icon in resources.icons:
		_icons.append(load("res://ui/icons/%s.svg" % icon))
	var lon_lat: PackedVector2Array = seats.seat
	var pops: PackedInt32Array = seats.pop
	var chief: PackedInt32Array = resources.county
	var order := range(pops.size())
	order.sort_custom(func(a, b): return pops[a] > pops[b])
	for i in order:
		if chief[i] == 0:
			continue
		_at.append(map.project(lon_lat[i].x, lon_lat[i].y))
		_pop.append(pops[i])
		_chief.append(chief[i])


func _draw() -> void:
	var view := cam.view_rect().grow(4.0)
	var far := smoothstep(80.0, 1400.0, cam.height)
	var most := clampi(roundi(lerpf(MOST_NEAR, MOST_FAR, far)), MOST_FAR, MOST_NEAR)
	var sz := lerpf(MAX_SIZE, MIN_SIZE, far)
	var pad := lerpf(8.0, 38.0, far)
	var screen_bounds := Rect2(Vector2(-sz, -sz), get_viewport_rect().size + Vector2(sz, sz) * 2.0)
	var shown := 0
	var taken: Array[Rect2] = []
	for i in _at.size():
		if shown >= most:
			break
		var point := _at[i]
		point.x = cam.focus.x + wrapf(point.x - cam.focus.x, -map.width / 2.0, map.width / 2.0)
		if not view.has_point(point):
			continue
		var ground := 0.0 if height_scale == 0.0 else terrain.relief.surface_at(posmod(point.x, map.width), point.y) * height_scale
		var world := Vector3(point.x, ground, point.y)
		if cam.is_position_behind(world):
			continue
		var screen := cam.unproject_position(world)
		if not screen_bounds.has_point(screen):
			continue
		var rect := Rect2(screen - Vector2(sz, sz) * 0.5, Vector2(sz, sz))
		var padded := rect.grow(pad * 0.5)
		# Symbols don't crowd or overlap: a smaller county's gives way.
		var clear := true
		for other in taken:
			if other.intersects(padded):
				clear = false
				break
		if not clear:
			continue
		taken.append(padded)
		shown += 1
		var r := _chief[i]
		var color := _colors[r - 1]
		var roundel := Color(0.93, 0.88, 0.76, 0.90).lerp(Color(color.r, color.g, color.b, 0.90), 0.34)
		draw_circle(screen, sz * 0.5, roundel)
		draw_arc(screen, sz * 0.5, 0.0, TAU, 24, Color(0.22, 0.15, 0.10, 0.75), 1.15, true)
		draw_texture_rect(_icons[r - 1], rect.grow(-sz * 0.2), false, Color(0.18, 0.12, 0.08, 0.92))


## Period pigments for each resource (muted fallback for any unnamed good).
static func colors_of(resources: Dictionary) -> PackedColorArray:
	var out := PackedColorArray()
	var names: PackedStringArray = resources.names
	for r in names.size():
		var name := names[r]
		if PIGMENTS.has(name):
			out.append(PIGMENTS[name])
		else:
			var sum := 0
			for b in name.to_utf8_buffer():
				sum = (sum * 31 + b) & 0xffff
			out.append(Color.from_hsv(float(sum % 1000) / 1000.0, 0.28, 0.66))
	return out
