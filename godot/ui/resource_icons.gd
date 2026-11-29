class_name ResourceIcons
extends Control
## The resources mode's symbols: each town's chief resource as its game-icons.net symbol, in ink on a small roundel
## of the resource's period pigment, standing on the ground over the town. From afar only the biggest towns show, so
## the map never holds more than MOST symbols, and the symbols are smaller and fewer the further out the camera is;
## up close they grow and every town in view gets one. Holds no game state: main.gd hands it the towns (SimHost.towns,
## SimHost.resources) once.

## The roundel's size on screen at the closest zoom, its least size from afar; how many symbols show up close and at
## the farthest view; and the camera heights (map pixels) over which they thin out.
const SIZE := 34.0
const SMALLEST := 0.55
const MOST := 260
const FEWEST := 16
const NEAR_HEIGHT := 120.0
const FAR_HEIGHT := 1300.0
## The vellum roundel's color, the ring's and the symbol's ink, and how much of the resource's pigment the roundel takes.
const VELLUM := Color(0.93, 0.88, 0.75)
const INK := Color(0.19, 0.14, 0.09)
const RING := Color(0.35, 0.27, 0.18)
const PIGMENT_SHARE := 0.5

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
## The camera's place when the symbols were last laid out (they only move with the camera), and whether the mode
## showed them a frame ago (so they are laid out again the moment it does).
var _last := Transform3D()
var _was_visible := false


func _ready() -> void:
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	set_anchors_preset(Control.PRESET_FULL_RECT)


func _process(_delta: float) -> void:
	var showing := visible and cam != null
	if showing and (not _was_visible or cam.transform != _last):
		_last = cam.transform
		queue_redraw()
	_was_visible = showing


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
	# How close the camera is (1 up close, 0 far out): the symbols thin out and shrink as it draws back.
	var close := 1.0 - smoothstep(NEAR_HEIGHT, FAR_HEIGHT, cam.height)
	var most := roundi(lerpf(FEWEST, MOST, close * close))
	var diameter := SIZE * lerpf(SMALLEST, 1.0, close)
	var shown := 0
	var taken: Array[Rect2] = []
	for i in _at.size():
		if shown >= most:
			break
		var point := _at[i]
		point.x = cam.focus.x + wrapf(point.x - cam.focus.x, -map.width / 2.0, map.width / 2.0)
		if not view.has_point(point):
			continue
		var ground := terrain.relief.surface_at(posmod(point.x, map.width), point.y) * height_scale
		var world := Vector3(point.x, ground, point.y)
		if cam.is_position_behind(world):
			continue
		var screen := cam.unproject_position(world)
		var side := Vector2(diameter, diameter)
		var rect := Rect2(screen - side / 2.0, side)
		# Symbols don't overlap: a smaller county's gives way.
		var clear := true
		for other in taken:
			if other.intersects(rect):
				clear = false
				break
		if not clear:
			continue
		taken.append(rect)
		shown += 1
		var r := _chief[i]
		var pigment: Color = _colors[r - 1]
		var roundel := VELLUM.lerp(pigment, PIGMENT_SHARE)
		var radius := diameter / 2.0
		# A small roundel painted on the map: the pigment washed over the paper, a drawn ring, the symbol in ink.
		draw_circle(screen, radius + 1.5, Color(INK, 0.18))
		draw_circle(screen, radius, roundel)
		draw_arc(screen, radius, 0.0, TAU, 24, pigment.darkened(0.35).lerp(RING, 0.45), maxf(1.0, diameter / 18.0), true)
		draw_texture_rect(_icons[r - 1], rect.grow(-radius * 0.3), false, INK)


## A color for each resource by its kind, from the pigments a 1490 colourman had: earths and ochres, verdigris,
## madder and kermes, woad, lead white. Muted, so the map reads as a wash on the vellum rather than as a modern chart.
static func colors_of(resources: Dictionary) -> PackedColorArray:
	var out := PackedColorArray()
	var kinds: PackedStringArray = resources.kinds
	var names: PackedStringArray = resources.names
	for r in kinds.size():
		if PIGMENTS.has(names[r]):
			out.append(PIGMENTS[names[r]])
			continue
		# A good the palette doesn't name: an earth of its kind, its hue from its name, low in saturation.
		var h := float(hash(names[r]) % 1000) / 1000.0
		match kinds[r]:
			"coin":
				out.append(Color(0.78, 0.62, 0.3) if names[r] == "Gold" else Color(0.66, 0.67, 0.64))
			"need":
				out.append(Color.from_hsv(0.08 + 0.12 * h, 0.34, 0.6))
			_:
				out.append(Color.from_hsv(h, 0.3, 0.62))
	return out


## The period pigments each good is washed in: foods in ochres and greens, minerals in their own earths and metals,
## trade goods by the stuff they are (madder for dyes, verdigris for copper, cream for ivory).
const PIGMENTS := {
	"Grain": Color(0.76, 0.61, 0.31),
	"Rice": Color(0.71, 0.69, 0.47),
	"Maize": Color(0.78, 0.62, 0.3),
	"Fish": Color(0.41, 0.53, 0.54),
	"Livestock": Color(0.55, 0.41, 0.29),
	"Timber": Color(0.4, 0.38, 0.24),
	"Stone": Color(0.55, 0.52, 0.46),
	"Iron": Color(0.42, 0.39, 0.36),
	"Coal": Color(0.3, 0.29, 0.28),
	"Gold": Color(0.8, 0.63, 0.28),
	"Silver": Color(0.64, 0.65, 0.62),
	"Alum": Color(0.7, 0.68, 0.6),
	"Amber": Color(0.67, 0.47, 0.19),
	"Cocoa": Color(0.4, 0.27, 0.2),
	"Copper": Color(0.4, 0.52, 0.41),
	"Cotton": Color(0.78, 0.75, 0.65),
	"Dyes": Color(0.53, 0.23, 0.24),
	"Flax": Color(0.73, 0.68, 0.51),
	"Fruit": Color(0.64, 0.35, 0.24),
	"Furs": Color(0.45, 0.33, 0.23),
	"Gems": Color(0.31, 0.48, 0.47),
	"Horses": Color(0.52, 0.35, 0.22),
	"Incense": Color(0.51, 0.45, 0.5),
	"Ivory": Color(0.79, 0.74, 0.62),
	"Marble": Color(0.68, 0.66, 0.62),
	"Olive oil": Color(0.44, 0.45, 0.25),
	"Pearls": Color(0.69, 0.63, 0.6),
	"Salt": Color(0.72, 0.71, 0.67),
	"Silk": Color(0.68, 0.48, 0.45),
	"Spices": Color(0.57, 0.34, 0.2),
	"Sugar": Color(0.74, 0.68, 0.52),
	"Tea": Color(0.46, 0.51, 0.31),
	"Tin": Color(0.53, 0.54, 0.51),
	"Tobacco": Color(0.45, 0.38, 0.25),
	"Wine": Color(0.45, 0.22, 0.26),
	"Wool": Color(0.73, 0.68, 0.57),
	"Coffee": Color(0.38, 0.27, 0.19),
	"Saltpeter": Color(0.69, 0.68, 0.61),
	"Petroleum": Color(0.29, 0.26, 0.22),
	"Rubber": Color(0.33, 0.3, 0.25),
	"Bauxite": Color(0.58, 0.35, 0.23),
	"Uranium": Color(0.44, 0.51, 0.29),
}
