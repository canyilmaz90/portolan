class_name Tips
extends CanvasLayer
## Every tooltip, on a slip of vellum by the pointer: a control's tooltip_text when the mouse rests on it (or, on a
## phone, when a finger rests on it: the slip then stands above the finger), and otherwise what main.gd says of the
## map under the pointer (show_map). A tooltip of several lines takes its first as a heading.
##
## Godot's own tooltips are off (project.godot's gui/timers/tooltip_delay_sec): each is a window of its own hung on
## its control, and a control freed under one (a pane redrawn as days pass) crashed the game, or on other machines
## filled the log with "Attempt to disconnect a nonexistent connection" errors.

## How long the mouse or a finger rests before a control's tooltip shows (seconds).
const DELAY := 0.5
const HOLD := 0.45
## How far the mouse or a finger may stray and still be resting (UI units).
const STRAY := 5.0
const FINGER_STRAY := 12.0
## The widest a slip grows before its lines wrap.
const WIDTH := 380.0

var _slip := PanelContainer.new()
var _rows := VBoxContainer.new()
## What the slip shows ("" when hidden), with whose banner, and whether it's a control's tooltip.
var _shown := ""
var _shown_nation := 0
var _shown_control := false
## The tooltip of the control under the mouse, where the mouse came to rest on it, and how long it has rested.
var _tip := ""
var _rest_at := Vector2.ZERO
var _rested := 0.0
## A tooltip clicked away: it stays hidden until the mouse moves to another.
var _dismissed := ""
## The map's tooltip, as main.gd last gave it.
var _map_text := ""
var _map_at := Vector2.ZERO
var _map_nation := 0
## Whether the pointer is a finger, which can't hover; where it rests while down, and for how long.
var _touch := false
var _finger = null
var _held := 0.0


func _init() -> void:
	layer = 20


func _ready() -> void:
	_slip.theme = Style.theme()
	_slip.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_slip.add_theme_stylebox_override("panel", Style.slip())
	_slip.visible = false
	add_child(_slip)
	_rows.add_theme_constant_override("separation", 1)
	_rows.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_slip.add_child(_rows)


## What's under the pointer on the map, `at` the pointer: its first line a heading, `nation`'s banner beside it; ""
## for nothing. A control's tooltip comes first.
func show_map(text: String, at: Vector2, nation := 0) -> void:
	_map_text = text
	_map_at = at
	_map_nation = nation


func _input(event: InputEvent) -> void:
	if event is InputEventScreenTouch:
		_touch = true
		if event.pressed and event.index == 0:
			_finger = event.position
			_held = 0.0
		elif not event.pressed:
			_finger = null
	elif event is InputEventScreenDrag:
		if _finger != null and event.position.distance_to(_finger) > FINGER_STRAY:
			_finger = null
	elif event is InputEventMouse and event.device != InputEvent.DEVICE_ID_EMULATION:
		_touch = false
		if event is InputEventMouseButton and event.pressed:
			_dismissed = _tip
			_rested = 0.0


func _process(delta: float) -> void:
	var viewport := get_viewport()
	var hovered := viewport.gui_get_hovered_control()
	if _touch:
		if _finger != null:
			_held += delta
			var tip := _tip_of(hovered, _finger) if _held >= HOLD else ""
			if tip != "":
				_show(tip, 0, true, _finger - Vector2(0, 40), true)
				return
		_show_map_or_hide()
		return
	var at := viewport.get_mouse_position()
	var tip := _tip_of(hovered, at)
	if tip != _dismissed:
		_dismissed = ""
	if tip == "" or tip == _dismissed:
		_tip = tip
		_rested = 0.0
		_show_map_or_hide()
		return
	# Running the mouse along a row of medallions, each names itself at once while a slip is up.
	var warm := _shown != "" and _shown_control
	if tip != _tip:
		_tip = tip
		_rest_at = at
		_rested = DELAY if warm else 0.0
	elif not warm and at.distance_to(_rest_at) > STRAY:
		_rest_at = at
		_rested = 0.0
	_rested += delta
	if _rested >= DELAY:
		_show(tip, 0, true, _rest_at + Vector2(16, 22))
	else:
		_show_map_or_hide()


## The tooltip of control c at `at` (the viewport's coordinates), or of the nearest of its parents that has one, as
## Godot finds them: a control that stops the mouse, or stands on its own, ends the search.
static func _tip_of(c: Control, at: Vector2) -> String:
	while c != null:
		if not c.is_visible_in_tree():
			return ""
		var tip := c.get_tooltip(c.get_global_transform_with_canvas().affine_inverse() * at).strip_edges()
		if tip != "":
			return tip
		if c.mouse_filter == Control.MOUSE_FILTER_STOP or c.top_level:
			return ""
		c = c.get_parent_control()
	return ""


func _show_map_or_hide() -> void:
	if _map_text != "":
		_show(_map_text, _map_nation, false, _map_at + Vector2(18, 20))
	else:
		_slip.visible = false
		_shown = ""


## Shows `text` on the slip at `at` (its top left corner, or with `above` the middle of its foot), kept on screen.
func _show(text: String, nation: int, control: bool, at: Vector2, above := false) -> void:
	_shown_control = control
	if text != _shown or nation != _shown_nation:
		_shown = text
		_shown_nation = nation
		for child in _rows.get_children():
			_rows.remove_child(child)
			child.queue_free()
		var lines := text.split("\n")
		var head := HBoxContainer.new()
		head.add_theme_constant_override("separation", 8)
		if nation:
			head.add_child(Banners.rect(nation, 22))
		head.add_child(_line(lines[0], "heading" if lines.size() > 1 else "body", 17))
		_rows.add_child(head)
		for line in lines.slice(1):
			_rows.add_child(_line(line, "body", 16))
		_slip.size = Vector2.ZERO
		_slip.reset_size()
	_slip.visible = true
	var screen := _slip.get_viewport_rect().size
	var corner := at - Vector2(_slip.size.x / 2.0, _slip.size.y) if above else at
	_slip.position = corner.clamp(Vector2(4, 4), (screen - _slip.size - Vector2(4, 4)).max(Vector2(4, 4)))


## A line of the slip, wrapping past WIDTH.
static func _line(text: String, kind: String, size: int) -> Label:
	var label := Style.label(text, kind, size)
	label.mouse_filter = Control.MOUSE_FILTER_IGNORE
	var font := Style.title_font if kind == "heading" else Style.body_font
	var wide := font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, size).x
	if wide > WIDTH:
		label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		label.custom_minimum_size.x = WIDTH
	return label
