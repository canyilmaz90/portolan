class_name Menu
extends Control
## The game's menus, over everything. The opening screen: Uccello's Battle of San Romano behind a column of vellum
## with the title and its entries (Continue, New Game, Load, Settings, Credits, Quit). New Game shows the world of 1490
## and lets the player pick a realm from the list or on the map, see what it is, and begin as it or watch. Load lists
## the saves; Settings sets full screen, the interface's scale and vsync; Credits names where the art came from. In a
## game, the game menu (Esc) resumes, saves, loads, sets, or goes back to the opening screen.

signal begin(nation: int)
signal load_pressed(file: String)
signal save_pressed
signal resume_pressed
signal main_menu_pressed
## The realm picked while choosing (the map lights it).
signal picked(nation: int)

const PAINTING := preload("res://ui/art/painting.jpg")
const CREDITS := ["res://ui/art/CREDITS.md", "res://ui/flags/CREDITS.md", "res://ui/icons/LICENSE.md", "res://data/map/ROADS-CREDITS.md"]

## Set by main.gd: the playable nations ([number, name, title]), a nation's whole picture (Hud.realm_of), and a
## nation's number from its id.
var playable: Array = []
var realm_of: Callable = func(_n: int) -> Dictionary: return {}
var number_of: Callable = func(_id: String) -> int: return 0
## Whether a game is under way (the game menu can resume it).
var in_game := false

var screen := ""
var _painting := TextureRect.new()
var _shade := ColorRect.new()
var _page: Control
var _chosen := 0
var _card: VBoxContainer


func _ready() -> void:
	theme = Style.theme()
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	# Under a CanvasLayer, the menu takes the screen's size itself.
	size = get_viewport_rect().size
	get_viewport().size_changed.connect(func(): size = get_viewport_rect().size)
	_painting.texture = PAINTING
	_painting.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	_painting.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_COVERED
	_painting.set_anchors_preset(Control.PRESET_FULL_RECT)
	_painting.mouse_filter = Control.MOUSE_FILTER_STOP
	add_child(_painting)
	_shade.color = Color(0, 0, 0, 0.45)
	_shade.set_anchors_preset(Control.PRESET_FULL_RECT)
	_shade.mouse_filter = Control.MOUSE_FILTER_STOP
	add_child(_shade)
	visible = false


## Opens a screen: "main", "new", "load", "settings", "credits" or "game"; "" closes the menus.
func open(which: String) -> void:
	screen = which
	visible = which != ""
	if _page:
		_page.queue_free()
		_page = null
	_painting.visible = which in ["main", "load", "settings", "credits"] and not in_game
	_shade.visible = which in ["game", "load", "settings", "credits"] and in_game
	_shade.color = Color(0, 0, 0, 0.45)
	match which:
		"main":
			_main()
		"new":
			_new()
		"load":
			_load()
		"settings":
			_settings()
		"credits":
			_credits()
		"game":
			_game()


func _main() -> void:
	var column := _sheet(Vector2(64, 36), Vector2(400, 0), true)
	var box := _box(column, 12)
	var rose := TextureRect.new()
	rose.texture = Style.ROSE
	rose.custom_minimum_size = Vector2(150, 150)
	rose.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	rose.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	box.add_child(rose)
	var title := Style.label("PORTOLAN", "heading", 54)
	title.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	box.add_child(title)
	var when := Style.label("the first of January, 1490", "date", 22)
	when.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	box.add_child(when)
	box.add_child(_rule())
	var saves := Saves.all()
	if saves.size():
		var last: Dictionary = saves[0]
		var cont := _button("Continue", func(): load_pressed.emit(last.file))
		cont.tooltip_text = "%s, %s (saved %s)" % [last.name, last.date, Saves.when(last.saved)]
		var n: int = number_of.call(last.nation)
		if n:
			cont.icon = Banners.of(n, 22)
			cont.expand_icon = false
		box.add_child(cont)
	box.add_child(_button("New Game", func(): open("new")))
	var load := _button("Load Game", func(): open("load"))
	load.disabled = saves.is_empty()
	box.add_child(load)
	box.add_child(_button("Settings", func(): open("settings")))
	box.add_child(_button("Credits", func(): open("credits")))
	if not OS.has_feature("mobile"):
		box.add_child(_button("Quit", func(): get_tree().quit()))


## Choosing a realm: the world of 1490 shows; the list on the left, the chosen realm's card below it.
func _new() -> void:
	var column := _sheet(Vector2(24, 24), Vector2(470, get_viewport_rect().size.y - 48), false)
	var box := _box(column, 8)
	var head := PanelContainer.new()
	head.add_theme_stylebox_override("panel", Style.band())
	head.add_child(Style.label("Choose your realm", "title", 22))
	box.add_child(head)
	box.add_child(Style.label("Pick one here, or click its land on the map.", "italic"))
	var scroll := ScrollContainer.new()
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	box.add_child(scroll)
	var list := VBoxContainer.new()
	list.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	list.add_theme_constant_override("separation", 4)
	scroll.add_child(list)
	for p in playable:
		var row := Button.new()
		row.flat = true
		row.focus_mode = Control.FOCUS_NONE
		row.alignment = HORIZONTAL_ALIGNMENT_LEFT
		row.icon = Banners.of(p[0], 26)
		row.text = "  %s" % p[1]
		row.tooltip_text = p[2]
		row.add_theme_font_override("font", Style.body_font)
		row.add_theme_font_size_override("font_size", 19)
		row.add_theme_color_override("font_color", Style.INK)
		row.add_theme_color_override("font_hover_color", Style.RUBRIC)
		row.add_theme_color_override("font_pressed_color", Style.RUBRIC)
		for state in ["normal", "focus", "disabled"]:
			row.add_theme_stylebox_override(state, StyleBoxEmpty.new())
		var lit := StyleBoxFlat.new()
		lit.bg_color = Color(Style.GOLD, 0.25)
		lit.set_corner_radius_all(3)
		row.add_theme_stylebox_override("hover", lit)
		row.add_theme_stylebox_override("pressed", lit)
		row.pressed.connect(choose.bind(p[0]))
		list.add_child(row)
	_card = VBoxContainer.new()
	_card.add_theme_constant_override("separation", 6)
	box.add_child(_card)
	var buttons := HBoxContainer.new()
	buttons.add_theme_constant_override("separation", 8)
	var back := _button("Back", func(): open("main"))
	back.custom_minimum_size.x = 120
	buttons.add_child(back)
	var watch := _button("Watch", func(): begin.emit(0))
	watch.tooltip_text = "Watch the world, every nation played by the game"
	watch.custom_minimum_size.x = 120
	buttons.add_child(watch)
	box.add_child(buttons)
	choose(_chosen if _chosen else (playable[0][0] if playable.size() else 0))


## The realm chosen while starting a game, from the list or the map.
func choose(nation: int) -> void:
	if screen != "new" or nation == 0:
		return
	_chosen = nation
	picked.emit(nation)
	for child in _card.get_children():
		child.queue_free()
	var info: Dictionary = realm_of.call(nation)
	if info.is_empty():
		return
	_card.add_child(Style.section("Your realm"))
	var head := HBoxContainer.new()
	head.add_theme_constant_override("separation", 12)
	head.add_child(Banners.rect(nation, 64, "", true))
	var words := VBoxContainer.new()
	words.add_child(Style.label(info.name, "heading", 21))
	var house: String = info.get("house", "")
	words.add_child(Style.label(info.title + (" of the House of %s" % house if house != "" and info.government != "republic" else ""), "italic"))
	head.add_child(words)
	_card.add_child(head)
	var facts := HFlowContainer.new()
	facts.add_theme_constant_override("h_separation", 14)
	facts.add_child(Style.chip(info.religion.get("icon", "prayer"), info.religion.get("name", ""), "State religion"))
	facts.add_child(Style.chip("person", info.culture.get("name", ""), "Its people"))
	facts.add_child(Style.chip("village", "%d provinces" % info.provinces, "Provinces"))
	facts.add_child(Style.chip("castle", "%d counties" % info.counties, "Counties"))
	facts.add_child(Style.chip("two-coins", "%d ducats" % (info.treasury / 100), "Treasury"))
	facts.add_child(Style.chip("rally-the-troops", "%d men" % info.men, "Men under arms"))
	_card.add_child(facts)
	if info.playable:
		var start := _button("Begin as %s" % info.name, func(): begin.emit(nation))
		_card.add_child(start)
	else:
		_card.add_child(Style.label("A lesser power: choose one of the great powers to play.", "italic"))


func _load() -> void:
	var sheet := _sheet(Vector2.ZERO, Vector2(560, 0), false)
	_center(sheet)
	var box := _box(sheet, 8)
	var head := PanelContainer.new()
	head.add_theme_stylebox_override("panel", Style.band())
	head.add_child(Style.label("Saved games", "title", 22))
	box.add_child(head)
	var scroll := ScrollContainer.new()
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	scroll.custom_minimum_size = Vector2(0, 420)
	box.add_child(scroll)
	var list := VBoxContainer.new()
	list.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	list.add_theme_constant_override("separation", 6)
	scroll.add_child(list)
	var saves := Saves.all()
	if saves.is_empty():
		list.add_child(Style.label("No game has been saved yet.", "italic"))
	for s in saves:
		var row := HBoxContainer.new()
		row.add_theme_constant_override("separation", 10)
		var n: int = number_of.call(s.nation)
		if n:
			row.add_child(Banners.rect(n, 34))
		var words := VBoxContainer.new()
		words.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		words.add_child(Style.label("%s, %s" % [s.name, s.date], "heading", 17))
		words.add_child(Style.label("%s · saved %s" % [s.file, Saves.when(s.saved)], "muted", 15))
		row.add_child(words)
		var go := Style.medallion("load", "Load this game", 46)
		go.pressed.connect(func(): load_pressed.emit(s.file))
		row.add_child(go)
		var drop := Style.medallion("trash-can", "Delete this save", 46)
		drop.pressed.connect(func():
			Saves.remove(s.file)
			open("load"))
		row.add_child(drop)
		list.add_child(row)
	box.add_child(_button("Back", func(): open("game" if in_game else "main")))


func _settings() -> void:
	var sheet := _sheet(Vector2.ZERO, Vector2(460, 0), false)
	_center(sheet)
	var box := _box(sheet, 10)
	var head := PanelContainer.new()
	head.add_theme_stylebox_override("panel", Style.band())
	head.add_child(Style.label("Settings", "title", 22))
	box.add_child(head)
	if not OS.has_feature("mobile"):
		var full := CheckBox.new()
		full.text = "Full screen"
		full.button_pressed = Settings.fullscreen
		full.toggled.connect(func(on: bool):
			Settings.fullscreen = on
			_settings_changed())
		box.add_child(full)
		var vsync := CheckBox.new()
		vsync.text = "Wait for the screen (vsync)"
		vsync.button_pressed = Settings.vsync
		vsync.toggled.connect(func(on: bool):
			Settings.vsync = on
			_settings_changed())
		box.add_child(vsync)
	box.add_child(Style.label("The interface's size", "heading", 16))
	var sizes := HBoxContainer.new()
	sizes.add_theme_constant_override("separation", 8)
	for scale in Settings.SCALES:
		var choice := CheckBox.new()
		choice.text = "%d%%" % roundi(scale * 100.0)
		choice.button_pressed = is_equal_approx(Settings.ui_scale, scale)
		choice.toggled.connect(func(on: bool):
			if on:
				Settings.ui_scale = scale
				_settings_changed()
				open("settings"))
		sizes.add_child(choice)
	box.add_child(sizes)
	box.add_child(_button("Back", func(): open("game" if in_game else "main")))


func _settings_changed() -> void:
	Settings.save()
	Settings.apply(get_tree())


func _credits() -> void:
	var sheet := _sheet(Vector2.ZERO, Vector2(760, 0), false)
	_center(sheet)
	var box := _box(sheet, 8)
	var head := PanelContainer.new()
	head.add_theme_stylebox_override("panel", Style.band())
	head.add_child(Style.label("Credits", "title", 22))
	box.add_child(head)
	var text := RichTextLabel.new()
	text.bbcode_enabled = true
	text.custom_minimum_size = Vector2(700, 460)
	text.add_theme_color_override("default_color", Style.INK)
	text.add_theme_font_size_override("normal_font_size", 15)
	var lines := ["[b]Portolan[/b]: a grand strategy game from 1490, made with Godot (MIT) and Rust.",
		"Fonts: Cinzel, EB Garamond and IM Fell English, under the SIL Open Font License.",
		"Settlements: Quaternius's Medieval Village MegaKit, CC0.",
		"The map: Natural Earth and geoBoundaries data; terrain from public elevation and land-cover data.", ""]
	for path in CREDITS:
		if FileAccess.file_exists(path):
			lines.append(FileAccess.get_file_as_string(path))
	text.text = "\n".join(lines)
	box.add_child(text)
	box.add_child(_button("Back", func(): open("game" if in_game else "main")))


## The game menu: over the game, paused.
func _game() -> void:
	var sheet := _sheet(Vector2.ZERO, Vector2(340, 0), true)
	_center(sheet)
	var box := _box(sheet, 10)
	var rose := TextureRect.new()
	rose.texture = Style.ROSE
	rose.custom_minimum_size = Vector2(90, 90)
	rose.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	rose.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	box.add_child(rose)
	box.add_child(_button("Resume", func(): resume_pressed.emit()))
	box.add_child(_button("Save Game", func(): save_pressed.emit()))
	box.add_child(_button("Load Game", func(): open("load")))
	box.add_child(_button("Settings", func(): open("settings")))
	box.add_child(_button("Main Menu", func(): main_menu_pressed.emit()))
	if not OS.has_feature("mobile"):
		box.add_child(_button("Quit", func(): get_tree().quit()))


func _sheet(at: Vector2, size: Vector2, chart: bool) -> Sheet:
	var sheet := Sheet.new()
	sheet.chart = chart
	sheet.position = at
	sheet.custom_minimum_size = size
	sheet.margin = 30.0
	add_child(sheet)
	_page = sheet
	return sheet


## Keeps a sheet in the middle of the screen as it takes its size.
func _center(sheet: Sheet) -> void:
	var place := func(): sheet.position = ((size - sheet.size) / 2.0).max(Vector2.ZERO)
	sheet.resized.connect(place)
	place.call_deferred()


func _box(sheet: Sheet, gap: int) -> VBoxContainer:
	var box := VBoxContainer.new()
	box.add_theme_constant_override("separation", gap)
	sheet.add_child(box)
	return box


func _rule() -> Control:
	var rule := ColorRect.new()
	rule.color = Color(Style.RUBRIC, 0.5)
	rule.custom_minimum_size = Vector2(0, 1)
	return rule


func _button(text: String, pressed: Callable) -> Button:
	var button := Button.new()
	button.text = text
	button.custom_minimum_size = Vector2(0, 54)
	button.focus_mode = Control.FOCUS_NONE
	button.pressed.connect(pressed)
	return button
