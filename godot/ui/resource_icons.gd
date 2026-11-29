class_name ResourceIcons
extends Control
## The resources mode's symbols: each seat's chief resource in dark ink on a pale pigment roundel over the vellum.
## From afar only the largest, well-spaced seats show so symbols never crowd the map or its names, and the layout is
## redrawn only when the camera or visibility changes.

const MIN_SIZE := 25.0
const MAX_SIZE := 31.0
const MOST_NEAR := 200
const MOST_FAR := 40

## Period 1490 pigments from Cennini's full palette (azurite/woad blues, verdigris/terre verte greens, vermilion/madder
## reds, orpiment/giallorino yellows, ochres, umber, lead white, bone black), grouped by family so neighbours read apart.
const PIGMENTS := {
	# Grains & sweet crops: ochres and giallorino yellows
	"Grain": Color(0.84, 0.64, 0.22),
	"Rice": Color(0.88, 0.78, 0.40),
	"Maize": Color(0.90, 0.56, 0.14),
	"Sugar": Color(0.85, 0.68, 0.34),
	# Livestock & animal goods: raw and burnt umbers, sienna, ivory
	"Livestock": Color(0.54, 0.35, 0.22),
	"Horses": Color(0.64, 0.33, 0.18),
	"Furs": Color(0.42, 0.27, 0.18),
	"Cocoa": Color(0.38, 0.24, 0.15),
	"Coffee": Color(0.46, 0.29, 0.18),
	"Tobacco": Color(0.58, 0.40, 0.22),
	"Ivory": Color(0.88, 0.83, 0.68),
	# Cloth & dyes: madder, kermes, woad, lead white
	"Wool": Color(0.76, 0.44, 0.48),
	"Flax": Color(0.34, 0.49, 0.70),
	"Silk": Color(0.58, 0.24, 0.50),
	"Cotton": Color(0.90, 0.88, 0.82),
	"Dyes": Color(0.28, 0.36, 0.64),
	# Wine, spices & orchard goods: madder reds, vermilion, sinopia
	"Wine": Color(0.64, 0.18, 0.24),
	"Fruit": Color(0.82, 0.42, 0.22),
	"Spices": Color(0.80, 0.24, 0.18),
	"Incense": Color(0.76, 0.52, 0.26),
	# Timber & woodland goods: terre verte and malachite greens
	"Timber": Color(0.28, 0.48, 0.28),
	"Olive oil": Color(0.48, 0.58, 0.32),
	"Tea": Color(0.32, 0.56, 0.40),
	"Rubber": Color(0.36, 0.44, 0.30),
	"Uranium": Color(0.38, 0.64, 0.42),
	# Sea goods: azurite-verdigris blue-greens, amber, salt
	"Fish": Color(0.22, 0.52, 0.62),
	"Pearls": Color(0.52, 0.74, 0.76),
	"Amber": Color(0.84, 0.54, 0.16),
	"Salt": Color(0.91, 0.90, 0.87),
	# Metals, stone & minerals: slate, bone black, lead, verdigris, orpiment, azurite
	"Iron": Color(0.34, 0.36, 0.40),
	"Coal": Color(0.24, 0.24, 0.25),
	"Petroleum": Color(0.28, 0.26, 0.24),
	"Tin": Color(0.56, 0.60, 0.65),
	"Silver": Color(0.74, 0.77, 0.81),
	"Stone": Color(0.62, 0.60, 0.55),
	"Marble": Color(0.84, 0.83, 0.80),
	"Alum": Color(0.75, 0.72, 0.78),
	"Saltpeter": Color(0.78, 0.76, 0.40),
	"Copper": Color(0.26, 0.60, 0.50),
	"Gold": Color(0.92, 0.72, 0.16),
	"Gems": Color(0.24, 0.42, 0.72),
	"Bauxite": Color(0.70, 0.36, 0.24),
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
	var pad := lerpf(8.0, 40.0, far)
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
		var roundel := Color(0.95, 0.91, 0.80, 0.92).lerp(Color(color.r, color.g, color.b, 0.92), 0.28)
		draw_circle(screen, sz * 0.5, roundel)
		draw_arc(screen, sz * 0.5, 0.0, TAU, 24, Color(0.20, 0.14, 0.09, 0.80), 1.25, true)
		draw_texture_rect(_icons[r - 1], rect.grow(-sz * 0.18), false, Color(0.14, 0.09, 0.06, 0.95))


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
