class_name ResourceIcons
extends Control
## The resources mode's symbols: each town's chief resource as its game-icons.net symbol on a disc of the resource's
## color, standing on the ground over the town. From afar only the biggest towns show, so the map never holds more
## than MOST symbols. Holds no game state: main.gd hands it the towns (SimHost.towns, SimHost.resources) once.

const SIZE := 26.0
const MOST := 260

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


func _ready() -> void:
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	set_anchors_preset(Control.PRESET_FULL_RECT)


func _process(_delta: float) -> void:
	if visible:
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
	var shown := 0
	var taken: Array[Rect2] = []
	for i in _at.size():
		if shown >= MOST:
			break
		var point := _at[i]
		point.x = cam.focus.x + wrapf(point.x - cam.focus.x, -map.width / 2.0, map.width / 2.0)
		if not view.has_point(point):
			continue
		var ground := terrain.heights.surface_at(posmod(point.x, map.width), point.y) * height_scale
		var world := Vector3(point.x, ground, point.y)
		if cam.is_position_behind(world):
			continue
		var screen := cam.unproject_position(world)
		var rect := Rect2(screen - Vector2(SIZE, SIZE) / 2.0, Vector2(SIZE, SIZE))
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
		var color := _colors[r - 1]
		draw_circle(screen, SIZE / 2.0 + 1.5, Color(0.08, 0.06, 0.04, 0.85))
		draw_circle(screen, SIZE / 2.0, color.darkened(0.25))
		draw_texture_rect(_icons[r - 1], rect.grow(-5.0), false, Color(1, 0.98, 0.92))


## A color for each resource by its kind: foods green to gold, other needs browns and greys, coin gold and silver,
## trade goods spread around the wheel.
static func colors_of(resources: Dictionary) -> PackedColorArray:
	var out := PackedColorArray()
	var kinds: PackedStringArray = resources.kinds
	var names: PackedStringArray = resources.names
	for r in kinds.size():
		var h := float(hash(names[r]) % 1000) / 1000.0
		match kinds[r]:
			"coin":
				out.append(Color(0.85, 0.7, 0.25) if names[r] == "Gold" else Color(0.72, 0.74, 0.78))
			"need":
				out.append(Color.from_hsv(0.12 + 0.2 * h, 0.55, 0.62))
			_:
				out.append(Color.from_hsv(h, 0.55, 0.7))
	return out
