class_name Clock
extends Control
## The time piece in the top right corner: an astrolabe after Chaucer's plate, its rete and alidade turning with the
## year. A click on it pauses or plays the game (a pause mark sits in its middle while paused). To its left the date
## on a ribbon, and under the ribbon the speed: gems from the slowest on the left to the fastest on the right, between
## the medallions that slow and quicken time; a click on a gem sets that speed.

signal pause_pressed
signal speed_pressed(step: int)

const MATER := preload("res://ui/art/astrolabe.png")
const RETE := preload("res://ui/art/rete.png")
const ALIDADE := preload("res://ui/art/alidade.png")
const ENGLISH := ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]
const DAYS_BEFORE := [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334]
## The disc's size, and where its centre and rim sit in it (the drawing's throne and ring hang above the disc; the
## art is 512 pixels, its disc 228 around (255.5, 273.5)).
const DISC := 84.0
const CENTRE := Vector2(255.5, 273.5) / 512.0 * DISC
const RADIUS := 228.0 / 512.0 * DISC
## The ribbon and the speed row to the disc's left, and the medallions at the row's ends.
const SIDE := 150.0
const GAP := 6.0
const KNOB := 32.0
const ROW_Y := 46.0
const SIZE := Vector2(SIDE + GAP + DISC, DISC)

var _year := 0.0
var _shown_year := 0.0
var _paused := true
var _speed := 0
var _speeds := 5
var _date: Label
var _glyph: TextureRect


func _ready() -> void:
	custom_minimum_size = SIZE
	size = SIZE
	mouse_filter = Control.MOUSE_FILTER_STOP
	# The art is drawn large: mipmaps keep its fine lines from shimmering as the rete turns.
	texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR_WITH_MIPMAPS
	_glyph = Style.gilt("pause-button", 26)
	_glyph.position = _disc_at() + CENTRE - Vector2(13, 13)
	_glyph.size = Vector2(26, 26)
	_glyph.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_glyph.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR
	add_child(_glyph)
	var ribbon := PanelContainer.new()
	ribbon.add_theme_stylebox_override("panel", Style.band())
	ribbon.position = Vector2(0, 4)
	ribbon.custom_minimum_size = Vector2(SIDE, 0)
	ribbon.mouse_filter = Control.MOUSE_FILTER_IGNORE
	ribbon.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR
	add_child(ribbon)
	_date = Style.label("", "date", 18)
	_date.add_theme_color_override("font_color", Style.GOLD_BRIGHT)
	_date.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_date.mouse_filter = Control.MOUSE_FILTER_IGNORE
	ribbon.add_child(_date)
	var slower := Style.medallion("fast-backward-button", "Slower (−)", roundi(KNOB))
	slower.position = Vector2(0, ROW_Y)
	slower.pressed.connect(func(): speed_pressed.emit(-1))
	add_child(slower)
	var faster := Style.medallion("fast-forward-button", "Faster (+)", roundi(KNOB))
	faster.position = Vector2(SIDE - KNOB, ROW_Y)
	faster.pressed.connect(func(): speed_pressed.emit(1))
	add_child(faster)
	for knob in [slower, faster]:
		knob.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR


## The date as SimHost.date gives it ("6 Jan 1483"), whether paused, and the speed out of `speeds`.
func set_status(date: String, paused: bool, speed: int, speeds: int) -> void:
	if date != _date.text:
		_date.text = date
		var parts := date.split(" ")
		if parts.size() >= 2:
			var month := ENGLISH.find(parts[1].left(3))
			_year = (DAYS_BEFORE[maxi(month, 0)] + parts[0].to_int() - 1) / 365.0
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


func _disc_at() -> Vector2:
	return Vector2(SIDE + GAP, 0)


func _on_disc(at: Vector2) -> bool:
	return at.distance_to(_disc_at() + CENTRE) <= RADIUS + 3.0


## Where speed gem i sits, the slowest on the left.
func _gem(i: int) -> Vector2:
	var from := KNOB + 9.0
	var span := SIDE - 2.0 * from
	return Vector2(from + span * i / maxf(_speeds - 1, 1), ROW_Y + KNOB / 2.0)


func _gem_at(at: Vector2) -> int:
	for i in _speeds:
		if at.distance_to(_gem(i)) <= 9.0:
			return i
	return -1


func _draw() -> void:
	var disc := _disc_at()
	draw_texture_rect(MATER, Rect2(disc, Vector2(DISC, DISC)), false)
	# The rete turns against the year; the alidade points to the day.
	var turn := _shown_year * TAU
	draw_set_transform(disc + CENTRE, -turn, Vector2.ONE)
	draw_texture_rect(RETE, Rect2(Vector2(-RADIUS, -RADIUS) * 1.02, Vector2(RADIUS, RADIUS) * 2.04), false)
	draw_set_transform(disc + CENTRE, turn, Vector2.ONE)
	draw_texture_rect(ALIDADE, Rect2(Vector2(-RADIUS, -RADIUS) * 1.06, Vector2(RADIUS, RADIUS) * 2.12), false)
	draw_set_transform(Vector2.ZERO, 0.0, Vector2.ONE)
	if _paused:
		draw_circle(disc + CENTRE, 16.0, Color(0.1, 0.06, 0.03, 0.55))
	# The speed: a gem for each, lit up to the speed now.
	for i in _speeds:
		var at := _gem(i)
		var lit := i <= _speed
		draw_circle(at, 6.5, Color(0.12, 0.07, 0.03))
		draw_circle(at, 5.0, Color(0.95, 0.3, 0.2) if lit else Color(0.3, 0.22, 0.16))
		if lit:
			draw_circle(at - Vector2(1.4, 1.4), 1.6, Color(1, 0.85, 0.75, 0.9))
