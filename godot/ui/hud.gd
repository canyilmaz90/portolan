class_name Hud
extends Control
## The interface over the map: a top bar (the player's nation, the date, pause and speed), a side panel for what's
## selected (a nation, or a province and one of its counties), a tooltip for what's under the pointer, the map's modes
## at the bottom right, and, for development, frame times and the conquest button. It shows what main.gd hands it and says what was pressed; it
## holds no game state.

signal pause_pressed
signal speed_pressed(step: int)
signal conquer_pressed
signal nation_pressed(nation: int)
signal county_pressed(county: int)
signal close_pressed
signal mode_pressed(mode: WorldMap.Mode)

const PANEL_WIDTH := 380.0
## The map's modes in WorldMap.Mode's order: name, key, what it shows.
const MODES := [
	["Terrain", "1", "The land as it lies, with each realm's border in its colors"],
	["Political", "2", "Each realm's land in its color"],
	["Portolan", "3", "A sea chart of the age"],
]

var _player: Label
var _swatch: ColorRect
var _date: Label
var _speed: Label
var _pause: Button
var _panel: PanelContainer
var _rows: VBoxContainer
var _tooltip: PanelContainer
var _tip: Label
var _dev: Label
var _modes: Array[Button] = []


func _ready() -> void:
	theme = Style.theme()
	set_anchors_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_IGNORE

	var bar := PanelContainer.new()
	bar.set_anchors_preset(Control.PRESET_TOP_WIDE)
	bar.add_theme_stylebox_override("panel", _bar_box())
	add_child(bar)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 12)
	bar.add_child(row)
	_swatch = ColorRect.new()
	_swatch.custom_minimum_size = Vector2(22, 22)
	_swatch.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	row.add_child(_swatch)
	_player = Style.label("", "title", 20)
	row.add_child(_player)
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	row.add_child(spacer)
	_date = Style.label("", "title", 18)
	_date.add_theme_color_override("font_color", Style.TEXT)
	row.add_child(_date)
	_speed = Style.label("", "heading", 16)
	row.add_child(_speed)
	_pause = _button("Pause", func(): pause_pressed.emit())
	_pause.custom_minimum_size.x = 90
	row.add_child(_pause)
	row.add_child(_button("−", func(): speed_pressed.emit(-1)))
	row.add_child(_button("+", func(): speed_pressed.emit(1)))

	_panel = PanelContainer.new()
	_panel.position = Vector2(12, 62)
	_panel.custom_minimum_size = Vector2(PANEL_WIDTH, 0)
	_panel.visible = false
	add_child(_panel)
	var scroll := ScrollContainer.new()
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	scroll.custom_minimum_size = Vector2(PANEL_WIDTH - 28, 0)
	_panel.add_child(scroll)
	_rows = VBoxContainer.new()
	_rows.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_rows.add_theme_constant_override("separation", 4)
	scroll.add_child(_rows)

	_tooltip = PanelContainer.new()
	_tooltip.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_tooltip.add_theme_stylebox_override("panel", _tip_box())
	_tooltip.visible = false
	add_child(_tooltip)
	_tip = Style.label("", "body", 17)
	_tooltip.add_child(_tip)

	var corner := VBoxContainer.new()
	corner.set_anchors_preset(Control.PRESET_BOTTOM_RIGHT)
	corner.grow_horizontal = Control.GROW_DIRECTION_BEGIN
	corner.grow_vertical = Control.GROW_DIRECTION_BEGIN
	corner.alignment = BoxContainer.ALIGNMENT_END
	corner.position -= Vector2(12, 12)
	corner.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(corner)
	_dev = Style.label("", "muted", 13)
	_dev.add_theme_constant_override("outline_size", 4)
	_dev.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	corner.add_child(_dev)
	var modes := HBoxContainer.new()
	modes.alignment = BoxContainer.ALIGNMENT_END
	modes.add_theme_constant_override("separation", 6)
	corner.add_child(modes)
	var group := ButtonGroup.new()
	for i in MODES.size():
		var button := _button(MODES[i][0], func(): mode_pressed.emit(i as WorldMap.Mode))
		button.toggle_mode = true
		button.button_group = group
		button.tooltip_text = "%s (%s)" % [MODES[i][2], MODES[i][1]]
		button.custom_minimum_size.x = 104
		modes.add_child(button)
		_modes.append(button)
	var conquer := _button("500 conquests", func(): conquer_pressed.emit())
	conquer.set_anchors_preset(Control.PRESET_BOTTOM_LEFT)
	conquer.grow_vertical = Control.GROW_DIRECTION_BEGIN
	conquer.position += Vector2(12, -12)
	add_child(conquer)


func _process(_delta: float) -> void:
	# The panel stops above the screen's foot, scrolling what doesn't fit.
	var scroll: ScrollContainer = _panel.get_child(0)
	scroll.custom_minimum_size.y = minf(_rows.get_combined_minimum_size().y, get_viewport_rect().size.y - 140.0)


func set_player(name: String, color: Color) -> void:
	_player.text = name
	_swatch.color = color


func set_status(date: String, paused: bool, speed: int, speeds: int) -> void:
	_date.text = date
	_speed.text = "▮".repeat(speed + 1) + "▯".repeat(speeds - speed - 1)
	_pause.text = "Play" if paused else "Pause"


## Shows which of the map's modes is on.
func set_mode(mode: WorldMap.Mode) -> void:
	for i in _modes.size():
		_modes[i].set_pressed_no_signal(i == mode)


func set_dev(text: String) -> void:
	_dev.text = text


## Shows `text` beside the pointer at `at`, or hides the tooltip for "".
func show_tooltip(text: String, at: Vector2) -> void:
	_tooltip.visible = text != ""
	if text == "":
		return
	_tip.text = text
	_tooltip.reset_size()
	var size := get_viewport_rect().size
	_tooltip.position = (at + Vector2(18, 20)).min(size - _tooltip.size - Vector2(4, 4))


func hide_panel() -> void:
	_panel.visible = false


## A nation's page: info is SimHost.nation's dictionary; names(n) gives a nation's name, county_name(c) a county's.
func show_nation(info: Dictionary, names: Callable, county_name: Callable) -> void:
	_clear()
	_title(info.name, info.color)
	if info.overlord:
		_link_row("Subject of", names.call(info.overlord), nation_pressed.emit.bind(info.overlord))
	_rows.add_child(Style.label("A great power of 1483" if info.playable else "A lesser power", "muted"))
	_rows.add_child(HSeparator.new())
	_rows.add_child(Style.label("%s counties in %s provinces" % [_number(info.counties), _number(info.provinces)]))
	_link_row("Capital", county_name.call(info.capital), county_pressed.emit.bind(info.capital))
	var subjects: PackedInt32Array = info.subjects
	if subjects.size():
		_rows.add_child(HSeparator.new())
		_rows.add_child(Style.label("Subjects", "heading"))
		for s in subjects:
			_rows.add_child(_link(names.call(s), nation_pressed.emit.bind(s)))
	_panel.visible = true


## A province's page with one of its counties (number `selected`): province and county are SimHost's dictionaries.
func show_province(province: Dictionary, selected: int, county: Dictionary, names: Callable, county_name: Callable) -> void:
	_clear()
	_title(province.get("name", county.name), null)
	if county.holder:
		_link_row("Held by", names.call(county.holder), nation_pressed.emit.bind(county.holder))
	else:
		_rows.add_child(Style.label("No state holds it" + (": the land of the %s" % county.people if county.people else ""), "italic"))
	var counties: PackedInt32Array = province.get("counties", PackedInt32Array())
	if counties.size() > 1:
		_rows.add_child(HSeparator.new())
		_rows.add_child(Style.label("%d counties" % counties.size(), "heading"))
		for c in counties:
			var link := _link(county_name.call(c), county_pressed.emit.bind(c))
			if c == province.get("capital", 0):
				link.text += "  ★"
			if c == selected:
				link.add_theme_color_override("font_color", Style.GOLD_BRIGHT)
			_rows.add_child(link)
	_rows.add_child(HSeparator.new())
	_rows.add_child(Style.label(county.name, "title", 20))
	_rows.add_child(Style.label("%s · %s people" % [county.terrain.capitalize(), _number(county.pop)], "muted"))
	var towns: Array = county.towns
	if towns.size():
		_rows.add_child(Style.label("Towns", "heading"))
		for town in towns.slice(0, 10):
			_rows.add_child(Style.label("%s  ·  %s%s" % [town.name, _number(town.pop), "  ⚓" if town.port else ""]))
		if towns.size() > 10:
			_rows.add_child(Style.label("and %d more" % (towns.size() - 10), "muted"))
	var landmarks: PackedStringArray = county.landmarks
	if landmarks.size():
		_rows.add_child(Style.label("Landmarks", "heading"))
		for l in landmarks:
			_rows.add_child(Style.label(l, "italic"))
	_panel.visible = true


func _clear() -> void:
	for child in _rows.get_children():
		child.queue_free()


func _title(text: String, color) -> void:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 10)
	if color != null:
		var swatch := ColorRect.new()
		swatch.color = color
		swatch.custom_minimum_size = Vector2(26, 26)
		swatch.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		row.add_child(swatch)
	var title := Style.label(text, "title")
	title.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	row.add_child(title)
	var close := _button("×", func(): close_pressed.emit())
	close.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	row.add_child(close)
	_rows.add_child(row)


func _link_row(what: String, name: String, pressed: Callable) -> void:
	var row := HBoxContainer.new()
	row.add_child(Style.label(what, "muted"))
	row.add_child(_link(name, pressed))
	_rows.add_child(row)


func _link(text: String, pressed: Callable) -> LinkButton:
	var link := LinkButton.new()
	link.text = text
	link.underline = LinkButton.UNDERLINE_MODE_ON_HOVER
	link.add_theme_color_override("font_color", Style.GOLD)
	link.add_theme_color_override("font_hover_color", Style.GOLD_BRIGHT)
	link.add_theme_font_size_override("font_size", 18)
	link.pressed.connect(pressed)
	return link


func _button(text: String, pressed: Callable) -> Button:
	var button := Button.new()
	button.text = text
	button.custom_minimum_size = Vector2(40, 34)
	button.focus_mode = Control.FOCUS_NONE
	button.pressed.connect(pressed)
	return button


func _bar_box() -> StyleBoxFlat:
	var box := Style.panel(Style.PANEL, 0)
	box.border_width_bottom = 2
	box.set_corner_radius_all(0)
	box.content_margin_top = 6
	box.content_margin_bottom = 6
	return box


func _tip_box() -> StyleBoxFlat:
	var box := Style.panel(Color(Style.PANEL, 0.92), 1)
	box.content_margin_left = 10
	box.content_margin_right = 10
	box.content_margin_top = 5
	box.content_margin_bottom = 5
	return box


static func _number(n: int) -> String:
	var digits := str(absi(n))
	var out := ""
	while digits.length() > 3:
		out = "," + digits.right(3) + out
		digits = digits.left(digits.length() - 3)
	return ("-" if n < 0 else "") + digits + out
