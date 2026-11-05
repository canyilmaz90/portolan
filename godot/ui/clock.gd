class_name Clock
extends Control
## The time piece in the top right corner: an astrolabe after Chaucer's plate, its months engraved in Latin around the
## rim, its rete and alidade turning with the year. A click on it pauses or plays the game (a pause mark sits in its
## middle while paused); the medallions at its foot slow or quicken time, and gems along its rim show the speed; the
## date is written on a ribbon beneath.

signal pause_pressed
signal speed_pressed(step: int)

const MATER := preload("res://ui/art/astrolabe.png")
const RETE := preload("res://ui/art/rete.png")
const ALIDADE := preload("res://ui/art/alidade.png")
const MONTHS := ["IAN", "FEB", "MAR", "APR", "MAI", "IVN", "IVL", "AVG", "SEP", "OCT", "NOV", "DEC"]
const ENGLISH := ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]
const DAYS_BEFORE := [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334]
## The disc's size, and where its centre and rim sit in it (the drawing's ring hangs above the disc).
const DISC := 196.0
const CENTRE := Vector2(98.0, 104.7)
const RADIUS := 87.0

var _year := 0.0
var _shown_year := 0.0
var _paused := true
var _speed := 0
var _speeds := 5
var _date: Label
var _glyph: TextureRect
var _slower: TextureButton
var _faster: TextureButton


func _ready() -> void:
	custom_minimum_size = Vector2(DISC, DISC + 74)
	mouse_filter = Control.MOUSE_FILTER_STOP
	_glyph = Style.gilt("pause-button", 54)
	_glyph.position = CENTRE - Vector2(27, 27)
	_glyph.size = Vector2(54, 54)
	_glyph.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(_glyph)
	_slower = Style.medallion("fast-backward-button", "Slower (−)", 40)
	_slower.position = Vector2(-6, DISC - 34)
	_slower.pressed.connect(func(): speed_pressed.emit(-1))
	add_child(_slower)
	_faster = Style.medallion("fast-forward-button", "Faster (+)", 40)
	_faster.position = Vector2(DISC - 34, DISC - 34)
	_faster.pressed.connect(func(): speed_pressed.emit(1))
	add_child(_faster)
	var ribbon := PanelContainer.new()
	ribbon.add_theme_stylebox_override("panel", Style.band())
	ribbon.position = Vector2(14, DISC + 8)
	ribbon.custom_minimum_size = Vector2(DISC - 28, 0)
	ribbon.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(ribbon)
	_date = Style.label("", "date", 21)
	_date.add_theme_color_override("font_color", Style.GOLD_BRIGHT)
	_date.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_date.mouse_filter = Control.MOUSE_FILTER_IGNORE
	ribbon.add_child(_date)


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
		tooltip_text = "Paused: click to play (space)" if paused else "Click to pause (space)"
		modulate = Color(0.86, 0.84, 0.8) if paused else Color.WHITE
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
	if press and event.position.distance_to(CENTRE) <= RADIUS + 6.0:
		pause_pressed.emit()
		accept_event()


func _draw() -> void:
	draw_texture_rect(MATER, Rect2(Vector2.ZERO, Vector2(DISC, DISC)), false)
	# The months, engraved around the limb, January at the top.
	var font := Style.title_font
	for m in 12:
		var a := -PI / 2.0 + (m + 0.5) / 12.0 * TAU
		var at := CENTRE + Vector2(cos(a), sin(a)) * (RADIUS - 9.0)
		draw_set_transform(at, a + PI / 2.0, Vector2.ONE)
		var w := font.get_string_size(MONTHS[m], HORIZONTAL_ALIGNMENT_LEFT, -1, 10).x
		draw_string(font, Vector2(-w / 2.0, 4.0), MONTHS[m], HORIZONTAL_ALIGNMENT_LEFT, -1, 10, Color(0.16, 0.09, 0.03, 0.9))
	# The rete turns against the year; the alidade points to the day.
	var turn := _shown_year * TAU
	draw_set_transform(CENTRE, -turn, Vector2.ONE)
	draw_texture_rect(RETE, Rect2(Vector2(-RADIUS, -RADIUS) * 1.02, Vector2(RADIUS, RADIUS) * 2.04), false)
	draw_set_transform(CENTRE, turn, Vector2.ONE)
	draw_texture_rect(ALIDADE, Rect2(Vector2(-RADIUS, -RADIUS) * 1.06, Vector2(RADIUS, RADIUS) * 2.12), false)
	draw_set_transform(Vector2.ZERO, 0.0, Vector2.ONE)
	# The speed: gems along the foot of the rim.
	for i in _speeds:
		var a := PI / 2.0 + (i - (_speeds - 1) / 2.0) * 0.17
		var at := CENTRE + Vector2(cos(a), sin(a)) * (RADIUS + 1.0)
		draw_circle(at, 5.5, Color(0.12, 0.07, 0.03))
		draw_circle(at, 4.0, Color(0.95, 0.3, 0.2) if i <= _speed else Color(0.3, 0.22, 0.16))
		if i <= _speed:
			draw_circle(at - Vector2(1.2, 1.2), 1.4, Color(1, 0.85, 0.75, 0.9))
