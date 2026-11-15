class_name ArmyMarkers
extends Control
## The armies on the map, drawn over it as banners: each a plate in its nation's color with its men in thousands and
## a bar of its morale, standing over its county (or along the way to the next) on the ground. Armies in battle are
## marked with crossed swords, and a siege shows its progress under the county's banners. The selected army's path is
## drawn ahead of it. Holds no game state: main.gd hands it the bridge's armies and sieges each day.

const PLATE := Vector2(54, 24)
## Banners hide from this camera height, except the player's and those in battle.
const CROWD_HEIGHT := 2600.0

var map: WorldMap
var cam: MapCamera
var terrain: Terrain
## The ground's height scale (world units a metre), as the terrain stands.
var height_scale := 0.0
## The bridge's armies (SimHost.armies) as of the last day.
var armies := {}
## Sieges by county: [by, days, need].
var sieges := {}
var selected := 0
## The counties still ahead of the selected army (SimHost.army's path).
var selected_path := PackedInt32Array()
var player := 0
## Where each army's banner was drawn last frame, by its id, for picking.
var _drawn := {}
var _font: Font


## Off for now (the user's call, 15 November: with the army figures, until the armies' own step): no banners, so
## no army can be picked on the map.
const SHOWN := false


func _ready() -> void:
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	set_anchors_preset(Control.PRESET_FULL_RECT)
	_font = Style.title_font


func _process(_delta: float) -> void:
	queue_redraw()


## The army whose banner is under a screen point, or 0; a finger gets a wider margin than the mouse.
func army_at(screen: Vector2, finger := false) -> int:
	for id in _drawn:
		if Rect2(_drawn[id] - Vector2(PLATE.x / 2.0, PLATE.y), PLATE).grow(10.0 if finger else 3.0).has_point(screen):
			return id
	return 0


## Where county n stands on the map, in its pixels.
func county_point(county: int) -> Vector2:
	var label: Array = map.counties[county - 1].label
	return Vector2(label[0], label[1])


func _draw() -> void:
	_drawn.clear()
	if not SHOWN or armies.is_empty() or map == null:
		return
	var ids: PackedInt32Array = armies.id
	var crowded := cam.height > CROWD_HEIGHT
	# Banners in the same county stand side by side.
	var in_county := {}
	var order := []
	for i in ids.size():
		var owner: int = armies.owner[i]
		if crowded and owner != player and armies.battle[i] == 0 and ids[i] != selected:
			continue
		var at := _where(i)
		var key: int = armies.county[i] if armies.next[i] == 0 else -ids[i]
		var slot: int = in_county.get(key, 0)
		in_county[key] = slot + 1
		order.append([i, at, slot, key])
	for entry in order:
		var i: int = entry[0]
		var screen = _screen(entry[1])
		if screen == null:
			continue
		var count: int = in_county[entry[3]]
		screen.x += (entry[2] - (count - 1) / 2.0) * (PLATE.x + 4.0)
		if ids[i] == selected:
			_draw_path(screen)
		_draw_banner(i, screen)
		_drawn[ids[i]] = screen
	for county in sieges:
		var screen = _screen(county_point(county))
		if screen != null:
			_draw_siege(screen, sieges[county])


## Army i's place on the map (an index into `armies`): its county's, or part way to the next.
func army_point(i: int) -> Vector2:
	return _where(i)


## An army's place on the map: its county's, or part way to the next.
func _where(i: int) -> Vector2:
	var from := county_point(armies.county[i])
	if armies.next[i] == 0:
		return from
	var to := county_point(armies.next[i])
	# The shorter way round the wrap.
	to.x = from.x + wrapf(to.x - from.x, -map.width / 2.0, map.width / 2.0)
	return from.lerp(to, armies.along[i])


## A map point on screen, on the ground, taking the copy of the map nearest the camera; null if behind it.
func _screen(point: Vector2):
	point.x = cam.focus.x + wrapf(point.x - cam.focus.x, -map.width / 2.0, map.width / 2.0)
	var ground := terrain.relief.surface_at(posmod(point.x, map.width), point.y) * height_scale if terrain else 0.0
	var world := Vector3(point.x, ground, point.y)
	if cam.is_position_behind(world):
		return null
	var screen := cam.unproject_position(world)
	if not get_viewport_rect().grow(60.0).has_point(screen):
		return null
	return screen


func _draw_banner(i: int, foot: Vector2) -> void:
	var owner: int = armies.owner[i]
	var color := Color.html(map.holders[owner - 1].color)
	var rect := Rect2(foot - Vector2(PLATE.x / 2.0, PLATE.y + 6.0), PLATE)
	var mine := owner == player
	var chosen: bool = armies.id[i] == selected
	# The staff down to the ground.
	draw_line(foot - Vector2(0, 6), foot, Color(0.1, 0.08, 0.05, 0.9), 2.0)
	draw_rect(rect.grow(2.0), Style.GOLD_BRIGHT if chosen else (Style.GOLD if mine else Color(0.08, 0.07, 0.05, 0.95)))
	draw_rect(rect, color.darkened(0.15))
	var text := _thousands(armies.men[i])
	var light := color.get_luminance() > 0.55
	var size := 15
	var width := _font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, size).x
	var at := Vector2(rect.position.x + (rect.size.x - width) / 2.0, rect.position.y + 17.0)
	draw_string_outline(_font, at, text, HORIZONTAL_ALIGNMENT_LEFT, -1, size, 3, Color(1, 1, 1, 0.6) if light else Color(0, 0, 0, 0.7))
	draw_string(_font, at, text, HORIZONTAL_ALIGNMENT_LEFT, -1, size, Color(0.08, 0.06, 0.04) if light else Color(1, 0.97, 0.9))
	# Morale under the plate.
	var bar := Rect2(rect.position + Vector2(0, rect.size.y + 1.0), Vector2(rect.size.x, 3.0))
	draw_rect(bar, Color(0.05, 0.05, 0.05, 0.85))
	draw_rect(Rect2(bar.position, Vector2(bar.size.x * clampf(armies.morale[i], 0.0, 1.0), bar.size.y)), Color(0.85, 0.72, 0.3))
	if armies.battle[i] == 1:
		var c := rect.position + Vector2(-9, 4)
		draw_circle(c, 9.0, Color(0.6, 0.1, 0.08))
		draw_line(c + Vector2(-5, -5), c + Vector2(5, 5), Color.WHITE, 2.0)
		draw_line(c + Vector2(5, -5), c + Vector2(-5, 5), Color.WHITE, 2.0)


func _draw_path(start: Vector2) -> void:
	var points := PackedVector2Array([start])
	for county in selected_path:
		var screen = _screen(county_point(county))
		if screen == null:
			break
		points.append(screen)
	if points.size() < 2:
		return
	draw_polyline(points, Color(0.05, 0.04, 0.02, 0.6), 5.0, true)
	draw_polyline(points, Style.GOLD_BRIGHT, 2.5, true)
	var end := points[-1]
	draw_circle(end, 6.0, Style.GOLD_BRIGHT)


func _draw_siege(foot: Vector2, siege: Array) -> void:
	var share := clampf(float(siege[1]) / maxf(siege[2], 1.0), 0.0, 1.0)
	var rect := Rect2(foot + Vector2(-27, 6), Vector2(54, 6))
	draw_rect(rect.grow(1.0), Color(0.05, 0.04, 0.03, 0.9))
	draw_rect(Rect2(rect.position, Vector2(rect.size.x * share, rect.size.y)), Color.html(map.holders[siege[0] - 1].color).lightened(0.15))


static func _thousands(men: int) -> String:
	if men >= 100000:
		return "%dk" % (men / 1000)
	return "%.1fk" % (men / 1000.0)
