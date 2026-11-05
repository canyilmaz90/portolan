class_name Pane
extends Sheet
## A panel: a sheet of vellum in its gilded frame, headed by a band of tooled leather (a nation's banner, a title, a
## line under it, and a close medallion), a row of medallion tabs if it has any, and its body, scrolling what doesn't
## fit. Hud fills the body; the tabs say which page to fill it with.

signal tab_pressed(id: String)
signal closed

var body := VBoxContainer.new()
var _head := PanelContainer.new()
var _flag := HBoxContainer.new()
var _title: Label
var _subtitle: Label
var _tabs := HBoxContainer.new()
var _scroll := ScrollContainer.new()
var _tab := ""


func _init() -> void:
	super()
	var column := VBoxContainer.new()
	column.add_theme_constant_override("separation", 8)
	add_child(column)
	_head.add_theme_stylebox_override("panel", Style.band())
	column.add_child(_head)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 12)
	_head.add_child(row)
	row.add_child(_flag)
	var words := VBoxContainer.new()
	words.add_theme_constant_override("separation", -2)
	words.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	words.alignment = BoxContainer.ALIGNMENT_CENTER
	_title = Style.label("", "title", 22)
	_title.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	words.add_child(_title)
	_subtitle = Style.label("", "italic", 16)
	_subtitle.add_theme_color_override("font_color", Color(Style.GOLD_BRIGHT, 0.8))
	_subtitle.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	words.add_child(_subtitle)
	row.add_child(words)
	var close := Style.medallion("cancel", "Close (Esc)", 38)
	close.pressed.connect(func(): closed.emit())
	row.add_child(close)
	_tabs.add_theme_constant_override("separation", 6)
	_tabs.alignment = BoxContainer.ALIGNMENT_CENTER
	column.add_child(_tabs)
	_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	column.add_child(_scroll)
	body.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation", 8)
	_scroll.add_child(body)


## The head: `nation`'s banner (none for 0), a title and the line under it.
func set_head(nation: int, title: String, subtitle := "") -> void:
	for child in _flag.get_children():
		child.queue_free()
	if nation > 0:
		_flag.add_child(Banners.rect(nation, 46))
	_title.text = title
	_subtitle.text = subtitle
	_subtitle.visible = subtitle != ""


## The tabs as [id, symbol, name] (none hides the row), `current` lit.
func set_tabs(tabs: Array, current: String) -> void:
	_tab = current
	for child in _tabs.get_children():
		child.queue_free()
	_tabs.visible = not tabs.is_empty()
	for t in tabs:
		var medallion := Style.medallion(t[1], t[2], 50, t[0] == current)
		medallion.pressed.connect(func(): tab_pressed.emit(t[0]))
		_tabs.add_child(medallion)


## Empties the body for a page, keeping where it was scrolled to if it's the same page again.
func clear(keep_scroll := true) -> void:
	var at := _scroll.scroll_vertical
	for child in body.get_children():
		body.remove_child(child)
		child.queue_free()
	if keep_scroll:
		_scroll.set_deferred("scroll_vertical", at)
	else:
		_scroll.scroll_vertical = 0
