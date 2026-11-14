class_name Clock
extends Control
## The time piece in the top right corner, one instrument: an astrolabe after Chaucer's plate, its rete and alidade
## turning with the year. A click on it pauses or plays the game (a pause mark sits in its middle while paused). Two
## small gilt pushers at its sides slow and quicken time, and between them the speed shows as gems around the foot of
## its rim, the slowest on the left (a click on a gem sets that speed). The date is on a banderole hung beneath it.

signal pause_pressed
signal speed_pressed(step: int)

const MATER := preload("res://ui/art/astrolabe.png")
const RETE := preload("res://ui/art/rete.png")
const ALIDADE := preload("res://ui/art/alidade.png")
const ENGLISH := ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]
const DAYS_BEFORE := [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334]
## The whole instrument's size, and the disc's in it, centred at the top.
const SIZE := Vector2(124, 120)
const DISC := 84.0
const DISC_AT := Vector2((SIZE.x - DISC) / 2.0, 0)
## Where the disc's centre and rim sit (the drawing's throne and ring hang above the disc; the art is 512 pixels, its
## disc 228 around (255.5, 273.5)).
const CENTRE := DISC_AT + Vector2(255.5, 273.5) / 512.0 * DISC
const RADIUS := 228.0 / 512.0 * DISC
## The pushers: their size, and how far round the rim they sit from its foot (radians).
const PUSHER := 26.0
const PUSHER_TURN := 1.05
## The speed gems: how far out from the rim, and the turn between two.
const GEM_OUT := 6.0
const GEM_STEP := 0.3
## The banderole: its top, size, and the date's size on it.
const BANDEROLE := Rect2(16, 95, 92, 20)
const DATE_SIZE := 15
const LEATHER := Color(0.36, 0.09, 0.07)
const LEATHER_DARK := Color(0.2, 0.05, 0.04)

var _year := 0.0
var _shown_year := 0.0
var _paused := true
var _speed := 0
var _speeds := 5
var _date := ""
var _glyph: TextureRect


func _ready() -> void:
	custom_minimum_size = SIZE
	size = SIZE
	mouse_filter = Control.MOUSE_FILTER_STOP
	# The art is drawn large: mipmaps keep its fine lines from shimmering as the rete turns.
	texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR_WITH_MIPMAPS
	_glyph = Style.gilt("pause-button", 24)
	_glyph.position = CENTRE - Vector2(12, 12)
	_glyph.size = Vector2(24, 24)
	_glyph.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_glyph.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR
	add_child(_glyph)
	for side in [-1, 1]:
		var pusher := Style.medallion("fast-backward-button" if side < 0 else "fast-forward-button",
			"Slower (−)" if side < 0 else "Faster (+)", roundi(PUSHER))
		var at := CENTRE + Vector2.DOWN.rotated(-side * PUSHER_TURN) * (RADIUS + PUSHER / 2.0 - 4.0)
		pusher.position = at - Vector2(PUSHER, PUSHER) / 2.0
		pusher.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR
		pusher.pressed.connect(func(): speed_pressed.emit(side))
		add_child(pusher)


## The date as SimHost.date gives it ("6 Jan 1490"), whether paused, and the speed out of `speeds`.
func set_status(date: String, paused: bool, speed: int, speeds: int) -> void:
	if date != _date:
		_date = date
		var parts := date.split(" ")
		if parts.size() >= 2:
			var month := ENGLISH.find(parts[1].left(3))
			_year = (DAYS_BEFORE[maxi(month, 0)] + parts[0].to_int() - 1) / 365.0
		queue_redraw()
	if paused != _paused or speed != _speed or speeds != _speeds:
		_paused = paused
		_speed = speed
		_speeds = speeds
		_glyph.visible = paused
		queue_redraw()


func _process(delta: float) -> void:
	# The rete and alidade ease toward the date, so they turn smoothly as days pass, and the new year doesn't spin back.
	var target := _year
	if target < _shown_year - 0.5:
		_shown_year -= 1.0
	var step := clampf(delta * 6.0, 0.0, 1.0)
	var next := lerpf(_shown_year, target, step)
	if absf(next - _shown_year) > 0.00005:
		_shown_year = next
		queue_redraw()


func _gui_input(event: InputEvent) -> void:
	var press: bool = (event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT and event.pressed) or \
		(event is InputEventScreenTouch and event.pressed)
	if not press:
		return
	if _on_disc(event.position):
		pause_pressed.emit()
		accept_event()
		return
	var gem := _gem_at(event.position)
	if gem >= 0:
		if gem != _speed:
			speed_pressed.emit(gem - _speed)
		accept_event()


func _get_tooltip(at: Vector2) -> String:
	if _on_disc(at):
		return "Paused: click to play (space)" if _paused else "Click to pause (space)"
	var gem := _gem_at(at)
	if gem >= 0:
		return "Speed %d of %d%s" % [gem + 1, _speeds, "" if gem == _speed else ": click to set"]
	return ""


func _on_disc(at: Vector2) -> bool:
	return at.distance_to(CENTRE) <= RADIUS + 3.0


## Where speed gem i sits around the foot of the rim, the slowest on the left.
func _gem(i: int) -> Vector2:
	var turn := ((_speeds - 1) / 2.0 - i) * GEM_STEP
	return CENTRE + Vector2.DOWN.rotated(turn) * (RADIUS + GEM_OUT)


func _gem_at(at: Vector2) -> int:
	for i in _speeds:
		if at.distance_to(_gem(i)) <= 7.0:
			return i
	return -1


func _draw() -> void:
	_draw_banderole()
	draw_texture_rect(MATER, Rect2(DISC_AT, Vector2(DISC, DISC)), false)
	# The rete turns against the year; the alidade points to the day.
	var turn := _shown_year * TAU
	draw_set_transform(CENTRE, -turn, Vector2.ONE)
	draw_texture_rect(RETE, Rect2(Vector2(-RADIUS, -RADIUS) * 1.02, Vector2(RADIUS, RADIUS) * 2.04), false)
	draw_set_transform(CENTRE, turn, Vector2.ONE)
	draw_texture_rect(ALIDADE, Rect2(Vector2(-RADIUS, -RADIUS) * 1.06, Vector2(RADIUS, RADIUS) * 2.12), false)
	draw_set_transform(Vector2.ZERO, 0.0, Vector2.ONE)
	if _paused:
		draw_circle(CENTRE, 15.0, Color(0.1, 0.06, 0.03, 0.55), true, -1.0, true)
	# The speed: a gem set in gold for each, lit up to the speed now.
	for i in _speeds:
		var at := _gem(i)
		var lit := i <= _speed
		draw_circle(at, 4.8, Style.GOLD.darkened(0.35), true, -1.0, true)
		draw_circle(at, 3.6, Color(0.95, 0.3, 0.2) if lit else Color(0.24, 0.17, 0.12), true, -1.0, true)
		if lit:
			draw_circle(at - Vector2(1.0, 1.0), 1.1, Color(1, 0.85, 0.75, 0.9), true, -1.0, true)


## The banderole the date is written on: a band of red leather edged in gold, its swallow-tailed ends folded back.
func _draw_banderole() -> void:
	var r := BANDEROLE
	var fold := 4.0
	for side in [-1, 1]:
		var x: float = r.position.x if side < 0 else r.end.x
		var out: float = x + side * 11.0
		var top := r.position.y + fold
		var bottom := r.end.y + fold
		var tail := PackedVector2Array([Vector2(x - side * 4.0, top), Vector2(out, top),
			Vector2(out - side * 5.0, (top + bottom) / 2.0), Vector2(out, bottom), Vector2(x - side * 4.0, bottom)])
		draw_colored_polygon(tail, LEATHER_DARK)
		tail.append(tail[0])
		draw_polyline(tail, Style.GOLD.darkened(0.3), 1.0, true)
	draw_rect(r, LEATHER)
	draw_rect(Rect2(r.position, Vector2(r.size.x, r.size.y * 0.45)), Color(1, 0.8, 0.6, 0.07))
	for y in [r.position.y + 1.5, r.end.y - 1.5]:
		draw_line(Vector2(r.position.x, y), Vector2(r.end.x, y), Style.GOLD, 1.2, true)
	if _date != "":
		var font := Style.fell_font
		var baseline := r.position.y + (r.size.y + font.get_ascent(DATE_SIZE) - font.get_descent(DATE_SIZE)) / 2.0
		draw_string(font, Vector2(r.position.x, baseline), _date, HORIZONTAL_ALIGNMENT_CENTER, r.size.x, DATE_SIZE,
			Style.GOLD_BRIGHT)
