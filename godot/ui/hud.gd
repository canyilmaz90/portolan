class_name Hud
extends Control
## The interface over the map. In the top left corner, the realm's banner in a gilded frame: it opens the realm's
## pane, whose tabs (overview, government, economy, military, production, diplomacy, faith and culture) run down
## beneath the banner. On the right, a pane for what's picked on the map: a province and its counties, another nation,
## an army or a war. In the top right corner the astrolabe keeps the time; in the bottom right corner a medallion
## unfolds the map's modes, and in the bottom left one opens the game's menu. News comes as parchment slips at the foot
## of the screen, but only what touches the player's realm and its known world (its allies, its enemies and the realms
## along its borders); what happens beyond them is tallied on a slip there and kept in the ledger it opens.
## Everything clickable is a medallion or tile with a symbol, named on hover (ui/tips.gd; on a phone, by a long press).
##
## It shows what main.gd hands it and says what was pressed or ordered; it holds no game state. `check` says why an
## order can't be given now ("" if it can), so medallions grey out with the reason.

signal pause_pressed
signal speed_pressed(step: int)
signal nation_pressed(nation: int)
signal county_pressed(county: int)
signal war_pressed(war: int)
signal army_pressed(army: int)
signal close_pressed
signal mode_pressed(mode: WorldMap.Mode)
## Play a nation (0: watch, the AI playing every nation).
signal play_pressed(nation: int)
## An order for the sim, as SimHost.submit takes it.
signal order_given(order: Dictionary)
## The peace being drawn up: a county added or taken out, or making the enemy a subject or not.
signal peace_county_toggled(county: int, on: bool)
signal peace_subjugate_toggled(on: bool)
## The game's menu (save, load, settings, quit).
signal menu_pressed

const PANE_WIDTH := 470.0
## The realm's banner in its frame, top left, and the banner in it.
const EMBLEM := Vector2(144, 104)
const EMBLEM_FLAG := Vector2(120, 80)
## The map modes' medallion, bottom right, and the game menu's, bottom left.
const MODE_SIZE := 62.0
const MENU_SIZE := 52.0
## The least time between refreshing the realm's pane as days pass (ms).
const REFRESH_MS := 2000
const MARGIN := 12.0
## News slips kept, how long each shows (seconds), and the width of their column at the foot of the screen.
const NEWS_LINES := 3
const NEWS_SECONDS := 18.0
const NEWS_WIDTH := 520.0
## How many tidings the ledger keeps (the oldest fall away).
const LEDGER_MAX := 300
## The map's modes in WorldMap.Mode's order: name, key, symbol, what it shows.
const MODES := [
	["Terrain", "1", "mountains", "The land as it lies, with each realm's border in its colors"],
	["Political", "2", "flying-flag", "Each realm's land in its color, on a flat map"],
	["Resources", "3", "wheat", "What each county's land yields, and its chief good, on a flat map"],
]
## The realm's tabs: id, symbol, name.
const REALM_TABS := [
	["overview", "castle", "The realm at a glance"],
	["government", "crown", "Government"],
	["economy", "two-coins", "Economy and treasury"],
	["military", "crossed-swords", "Military"],
	["production", "anvil", "Production and resources"],
	["diplomacy", "shaking-hands", "Diplomacy"],
	["faith", "prayer", "Culture and religion"],
]
const PROVINCE_TABS := [
	["counties", "castle", "Its counties"],
	["buildings", "hammer-nails", "The county's buildings"],
	["military", "rally-the-troops", "The county's walls, levies and sieges"],
]
const WALLS := ["No walls", "Town walls", "Stone walls", "A citadel"]
const FORMS := {"monarchy": "Monarchy", "republic": "Republic", "theocracy": "Theocracy", "tribal": "Tribal confederation"}
## The war score's two sides.
const ATTACKERS := Color(0.68, 0.2, 0.15)
const DEFENDERS := Color(0.2, 0.33, 0.58)

## Why an order can't be given now, or "": set by main.gd.
var check: Callable = func(_order: Dictionary) -> String: return ""
## Set by main.gd: a nation's, county's and war's name; and a nation's whole picture for its pages (SimHost.nation
## with SimHost.realm's yields, its armies, and for another nation the player's claims on it and its anger).
var names: Callable = func(_n: int) -> String: return ""
var county_name: Callable = func(_c: int) -> String: return ""
var war_name: Callable = func(_w: int) -> String: return ""
var realm_of: Callable = func(_n: int) -> Dictionary: return {}
var player := 0

var _info := {}
var _emblem: Button
var _emblem_flag: TextureRect
var _war_badge: TextureButton
var _tabs := VBoxContainer.new()
var _realm: Pane
var _realm_tab := "overview"
## When the realm's pane was last refreshed, and a hash of what it showed.
var _realm_at := 0
var _realm_seen := 0
## Whether the realm's pane opened because the player's own land was picked on the map (closing it then unpicks it).
var _realm_by_pick := false
var _side: Pane
## What the side pane shows ("nation", "province", "army", "war" or ""), its tab, and how to show it again.
var _side_kind := ""
var _side_tab := ""
var _side_again := Callable()
var _clock: Clock
var _mode := 0
var _mode_button: TextureButton
var _mode_row := HBoxContainer.new()
var _news := VBoxContainer.new()
## The ledger's tally at the foot of the screen, and the sheet it opens.
var _ledger_slip: Slip
var _ledger_count: Label
var _ledger_sheet: Sheet
var _ledger_list: VBoxContainer
## What happened beyond the player's realm and its known world, newest first: {date, text, icon, nation}.
var _ledger: Array[Dictionary] = []
## How many tidings came since the ledger was last opened, and whether its sheet needs drawing again.
var _ledger_new := 0
var _ledger_dirty := false
## When the ledger's sheet was last written, so a stream of tidings doesn't rebuild it every frame.
var _ledger_at := 0
## Whether the game is paused: news doesn't fade while it is, so it can be read.
var _paused := true
var _dev: Label
var _offer: Sheet
var _popups: Array[PopupMenu] = []


func _ready() -> void:
	theme = Style.theme()
	set_anchors_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_IGNORE

	# The realm's banner in its gilded frame, and a badge while at war.
	_emblem = Button.new()
	_emblem.flat = true
	_emblem.focus_mode = Control.FOCUS_NONE
	_emblem.position = Vector2(MARGIN, MARGIN)
	_emblem.size = EMBLEM
	for state in ["normal", "hover", "pressed", "focus", "disabled"]:
		_emblem.add_theme_stylebox_override(state, StyleBoxEmpty.new())
	_emblem.pressed.connect(_toggle_realm)
	add_child(_emblem)
	_emblem_flag = TextureRect.new()
	_emblem_flag.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	_emblem_flag.stretch_mode = TextureRect.STRETCH_SCALE
	_emblem_flag.position = (EMBLEM - EMBLEM_FLAG) / 2.0
	_emblem_flag.size = EMBLEM_FLAG
	_emblem_flag.material = Banners.cloth(true)
	_emblem_flag.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_emblem.add_child(_emblem_flag)
	var frame := NinePatchRect.new()
	frame.texture = Style.FRAME_SMALL
	for side in [SIDE_LEFT, SIDE_TOP, SIDE_RIGHT, SIDE_BOTTOM]:
		frame.set_patch_margin(side, 38)
	frame.position = Vector2.ZERO
	frame.size = _emblem.size
	frame.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_emblem.add_child(frame)
	_war_badge = Style.medallion("crossed-swords", "", 40, true)
	_war_badge.position = Vector2(MARGIN, MARGIN) + EMBLEM - Vector2(28, 28)
	_war_badge.pressed.connect(func():
		var wars: PackedInt32Array = _info.get("wars", PackedInt32Array())
		if wars.size():
			war_pressed.emit(wars[0]))
	add_child(_war_badge)

	# The realm's tabs, down beneath its banner, shown with its pane.
	_tabs.position = Vector2(MARGIN + EMBLEM.x / 2.0 - 29, MARGIN + EMBLEM.y + 12)
	_tabs.add_theme_constant_override("separation", 6)
	_tabs.visible = false
	add_child(_tabs)

	_realm = Pane.new()
	_realm.position = Vector2(MARGIN + EMBLEM.x + 8, MARGIN)
	_realm.visible = false
	_realm.closed.connect(_close_realm)
	add_child(_realm)

	_side = Pane.new()
	_side.visible = false
	_side.closed.connect(func(): close_pressed.emit())
	_side.tab_pressed.connect(func(id: String):
		_side_tab = id
		if _side_again.is_valid():
			_side_again.call())
	add_child(_side)

	_clock = Clock.new()
	_clock.pause_pressed.connect(func(): pause_pressed.emit())
	_clock.speed_pressed.connect(func(step: int): speed_pressed.emit(step))
	add_child(_clock)
	var menu := Style.medallion("cog", "The game's menu: save, load, settings (Esc)", roundi(MENU_SIZE))
	menu.pressed.connect(func(): menu_pressed.emit())
	menu.name = "MenuMedallion"
	add_child(menu)

	# The map's modes: the current one's medallion, unfolding the others to its left.
	_mode_button = Style.medallion(MODES[0][2], "", roundi(MODE_SIZE))
	_mode_button.pressed.connect(func(): _mode_row.visible = not _mode_row.visible)
	add_child(_mode_button)
	_mode_row.add_theme_constant_override("separation", 4)
	_mode_row.visible = false
	add_child(_mode_row)

	_dev = Style.label("", "light", 13)
	_dev.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	_dev.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(_dev)

	_news.add_theme_constant_override("separation", 6)
	_news.alignment = BoxContainer.ALIGNMENT_END
	_news.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_news.grow_vertical = Control.GROW_DIRECTION_BEGIN
	add_child(_news)

	# The ledger's tally: a slip at the foot, its scroll medallion opening what happened beyond the known world.
	_ledger_slip = Slip.new()
	_ledger_slip.visible = false
	var tally := HBoxContainer.new()
	tally.add_theme_constant_override("separation", 8)
	var open := Style.medallion("scroll-quill", "The wider world: what happened beyond your realm", 30)
	open.pressed.connect(_toggle_ledger)
	tally.add_child(open)
	_ledger_count = Style.label("", "body", 15)
	_ledger_count.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_ledger_count.mouse_filter = Control.MOUSE_FILTER_IGNORE
	tally.add_child(_ledger_count)
	_ledger_slip.add_child(tally)
	add_child(_ledger_slip)

	set_mode(WorldMap.Mode.TERRAIN)
	_lay_out()
	get_viewport().size_changed.connect(_lay_out)


func _lay_out() -> void:
	var screen := get_viewport_rect().size
	_realm.size = Vector2(PANE_WIDTH, screen.y - MARGIN * 2.0)
	_clock.position = Vector2(screen.x - Clock.SIZE.x - MARGIN, MARGIN)
	var menu: Control = get_node("MenuMedallion")
	menu.position = Vector2(MARGIN, screen.y - MARGIN - MENU_SIZE)
	# The side pane stands at the right edge, from under the astrolabe down to above the modes.
	_side.position = _side_rect(screen).position
	_side.size = _side_rect(screen).size
	_mode_button.position = screen - Vector2(MODE_SIZE, MODE_SIZE) - Vector2(MARGIN, MARGIN)
	_mode_row.position = _mode_button.position + Vector2(-_mode_row.get_combined_minimum_size().x - 6, 6)
	_dev.size = _dev.get_combined_minimum_size()
	_dev.position = Vector2(screen.x - MARGIN - MODE_SIZE - 22 - _dev.size.x, screen.y - MARGIN - _dev.size.y)


## Where the side pane stands on a screen this size.
func _side_rect(screen: Vector2) -> Rect2:
	var top := MARGIN + Clock.SIZE.y + 10.0
	var bottom := screen.y - MARGIN - MODE_SIZE - 10.0
	return Rect2(screen.x - MARGIN - PANE_WIDTH, top, PANE_WIDTH, bottom - top)


func _process(_delta: float) -> void:
	var screen := get_viewport_rect().size
	# The panes keep their places: a page being rebuilt may stretch a pane for a moment, and a Control never shrinks
	# back by itself.
	var tall := screen.y - MARGIN * 2.0
	var side := _side_rect(screen)
	if _side.size != side.size:
		_side.size = side.size
	if _realm.size != Vector2(PANE_WIDTH, tall):
		_realm.size = Vector2(PANE_WIDTH, tall)
	# The news stands at the foot of the screen, right of the realm's pane when it's open, with the ledger's tally
	# beneath it and the ledger's sheet unrolled above.
	var left := MARGIN + EMBLEM.x + 8.0 + (PANE_WIDTH + MARGIN if _realm.visible else 0.0)
	var foot := screen.y - MARGIN
	if _ledger_slip.visible:
		_ledger_slip.size = Vector2(NEWS_WIDTH, _ledger_slip.get_combined_minimum_size().y)
		_ledger_slip.position = Vector2(left, foot - _ledger_slip.size.y)
		foot -= _ledger_slip.size.y + 6.0
	_news.position = Vector2(left, foot - _news.get_combined_minimum_size().y)
	_news.size.x = NEWS_WIDTH
	# The ledger, unrolled, takes the news' place: the slips wait behind it.
	_news.visible = not ledger_open()
	if _ledger_sheet:
		if _ledger_dirty and Time.get_ticks_msec() - _ledger_at > 400:
			_fill_ledger()
		if _ledger_sheet.visible:
			var unrolled := minf(540.0, screen.y - MARGIN * 2.0 - 120.0)
			_ledger_sheet.size = Vector2(520, unrolled)
			_ledger_sheet.position = Vector2(left, foot - unrolled - 8.0)
	var now := Time.get_ticks_msec() / 1000.0
	for line in _news.get_children():
		# Paused, the news waits to be read: it keeps the time it has left.
		if _paused:
			line.modulate.a = 1.0
			line.set_meta("at", now)
			continue
		var age: float = now - line.get_meta("at")
		line.modulate.a = clampf((NEWS_SECONDS - age) / 3.0, 0.0, 1.0)
		if age > NEWS_SECONDS:
			line.queue_free()


## The nation played (info is SimHost.nation's), or watching when it's empty: its banner, and a badge while at war.
func set_player(info: Dictionary) -> void:
	_info = info
	player = info.get("number", 0)
	_emblem.visible = not info.is_empty()
	if info.is_empty():
		_war_badge.visible = false
		_close_realm()
		return
	if _emblem_flag.get_meta("nation", 0) != player:
		_emblem_flag.set_meta("nation", player)
		_emblem_flag.texture = Banners.of(player, roundi(EMBLEM_FLAG.y))
	_emblem.tooltip_text = "%s: your realm" % info.name
	var wars: PackedInt32Array = info.wars
	_war_badge.visible = wars.size() > 0
	_war_badge.tooltip_text = "At war: %s" % ", ".join(Array(wars).map(func(w): return war_name.call(w)))


## Shows the realm's pane again with what the sim reports now (as days pass), if it's open: at most every
## REFRESH_MS, and only if what it shows has changed, since asking the sim and rebuilding the page take time.
func refresh() -> void:
	if not _realm.visible or not player or Time.get_ticks_msec() - _realm_at < REFRESH_MS:
		return
	_realm_at = Time.get_ticks_msec()
	var info: Dictionary = realm_of.call(player)
	var seen := info.hash() + _realm_tab.hash()
	if seen != _realm_seen:
		_show_realm(info)


## A tiding of the day: a parchment slip at the foot of the screen if it touches the player's realm or known world
## (fading after a while), else an entry in the ledger. Takes SimHost.take_messages' {text, icon, nation, near}, or text.
func add_news(item) -> void:
	var news: Dictionary = item if item is Dictionary else {"text": str(item), "icon": "", "nation": 0}
	if not news.get("near", true):
		_add_to_ledger(news)
		return
	var slip := Slip.new()
	slip.set_tear(float(absi(news.text.hash() % 997)) / 97.0)
	slip.size_flags_horizontal = Control.SIZE_FILL
	var banner: int = news.get("nation", 0)
	var symbol: String = news.get("icon", "")
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 8)
	if banner:
		row.add_child(Banners.rect(banner, 24))
	if symbol != "":
		row.add_child(Style.icon(symbol, 20, Style.RUBRIC))
	var parts := _tidings(news.text)
	if parts[0] != "":
		var day := Style.label(parts[0], "date", 15)
		day.add_theme_color_override("font_color", Style.INK_SOFT)
		day.custom_minimum_size.x = 74
		day.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
		day.mouse_filter = Control.MOUSE_FILTER_IGNORE
		row.add_child(day)
	var text := Style.label(parts[1], "body", 17)
	text.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	text.mouse_filter = Control.MOUSE_FILTER_IGNORE
	row.add_child(text)
	slip.add_child(row)
	slip.set_meta("at", Time.get_ticks_msec() / 1000.0)
	_news.add_child(slip)
	while _news.get_child_count() > NEWS_LINES:
		var oldest := _news.get_child(0)
		_news.remove_child(oldest)
		oldest.queue_free()


## A line of news as its date and its words ("2 Jan 1490: Florence and Milan ally" -> the date, "Florence and Milan
## ally"); a line with no date ("Saved: ...") keeps all its words.
func _tidings(text: String) -> Array:
	var at := text.find(": ")
	if at > 0 and text.substr(0, at).right(4).is_valid_int():
		return [text.substr(0, at), text.substr(at + 2)]
	return ["", text]


## Files a tiding that happened beyond the player's realm and its known world in the ledger, and tallies it on the
## slip at the foot of the screen.
func _add_to_ledger(news: Dictionary) -> void:
	var parts := _tidings(news.text)
	_ledger.push_front({"date": parts[0], "text": parts[1], "icon": news.get("icon", ""), "nation": news.get("nation", 0)})
	if _ledger.size() > LEDGER_MAX:
		_ledger.resize(LEDGER_MAX)
	_ledger_new += 1
	_ledger_slip.visible = true
	_set_ledger_count()
	if _ledger_sheet and _ledger_sheet.visible:
		_ledger_dirty = true


func _set_ledger_count() -> void:
	var count := _ledger.size()
	var words := "%d %s" % [count, "tiding" if count == 1 else "tidings"]
	if _ledger_new:
		words += " · %d new" % _ledger_new
	_ledger_count.text = words


## Whether the ledger's sheet is open (Escape closes it).
func ledger_open() -> bool:
	return _ledger_sheet != null and _ledger_sheet.visible


func close_ledger() -> void:
	if _ledger_sheet:
		_ledger_sheet.visible = false


## Opens the ledger's sheet if it's closed (the tools' screenshots open it).
func open_ledger() -> void:
	if not ledger_open():
		_toggle_ledger()


func _toggle_ledger() -> void:
	if ledger_open():
		close_ledger()
		return
	_build_ledger()
	_ledger_sheet.visible = true
	_ledger_new = 0
	_set_ledger_count()
	_process(0.0)


## Unrolls the ledger: a sheet headed as the interface's panes are, its tidings newest first, scrolled.
func _build_ledger() -> void:
	if _ledger_sheet:
		_ledger_sheet.queue_free()
	_ledger_sheet = Sheet.new()
	_ledger_sheet.custom_minimum_size.x = 520
	var column := VBoxContainer.new()
	column.add_theme_constant_override("separation", 8)
	var head := PanelContainer.new()
	head.add_theme_stylebox_override("panel", Style.band())
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 10)
	row.add_child(Style.icon("scroll-quill", 26, Style.GOLD_BRIGHT))
	row.add_child(Style.label("The wider world", "title", 21))
	head.add_child(row)
	column.add_child(head)
	var note := Style.label("What happened beyond your realm and its known world.", "italic", 16)
	column.add_child(note)
	var scroll := ScrollContainer.new()
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_ledger_list = VBoxContainer.new()
	_ledger_list.add_theme_constant_override("separation", 6)
	_ledger_list.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.add_child(_ledger_list)
	column.add_child(scroll)
	_ledger_sheet.add_child(column)
	add_child(_ledger_sheet)
	_fill_ledger()


## Writes the ledger's tidings on its sheet, newest first: each its date, its symbol and its words.
func _fill_ledger() -> void:
	_ledger_dirty = false
	_ledger_at = Time.get_ticks_msec()
	for child in _ledger_list.get_children():
		_ledger_list.remove_child(child)
		child.queue_free()
	if _ledger.is_empty():
		_ledger_list.add_child(Style.label("Nothing yet: the world beyond has been quiet.", "italic", 17))
		return
	for entry in _ledger:
		var row := HBoxContainer.new()
		row.add_theme_constant_override("separation", 8)
		var day := Style.label(entry.date, "date", 15)
		day.add_theme_color_override("font_color", Style.INK_SOFT)
		day.custom_minimum_size.x = 88
		row.add_child(day)
		if entry.icon != "":
			row.add_child(Style.icon(entry.icon, 17, Style.INK_SOFT))
		var words := Style.label(entry.text, "body", 17)
		words.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		words.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		row.add_child(words)
		_ledger_list.add_child(row)


func set_status(date: String, paused: bool, speed: int, speeds: int) -> void:
	_paused = paused
	_clock.set_status(date, paused, speed, speeds)


## Shows which of the map's modes is on, on the corner medallion and in the row it unfolds.
func set_mode(mode: WorldMap.Mode) -> void:
	_mode = mode
	_mode_button.get_meta("symbol").texture = load("res://ui/icons/%s.svg" % MODES[mode][2])
	_mode_button.tooltip_text = "Map: %s. Other maps" % MODES[mode][0]
	for child in _mode_row.get_children():
		child.queue_free()
	for i in MODES.size():
		var m: Array = MODES[i]
		var medallion := Style.medallion(m[2], "%s map (%s): %s" % [m[0], m[1], m[3]], 54, i == mode)
		medallion.pressed.connect(func():
			_mode_row.visible = false
			mode_pressed.emit(i as WorldMap.Mode))
		_mode_row.add_child(medallion)
	_lay_out.call_deferred()


## Whether the frame times show (F3).
var dev_visible := false


func set_dev(text: String) -> void:
	_dev.visible = dev_visible
	if text != _dev.text and dev_visible:
		_dev.text = text
		_lay_out()


## Hides the side pane (nothing picked), and the realm's pane if picking the player's own land opened it.
func hide_panel() -> void:
	if _realm_by_pick:
		_realm_by_pick = false
		_realm.visible = false
		_tabs.visible = false
	_side.visible = false
	_side_kind = ""
	_side_again = Callable()


## Whether a menu of orders is open: the panes aren't redrawn under it.
func menu_open() -> bool:
	for popup in _popups:
		if is_instance_valid(popup) and popup.visible:
			return true
	return false


## Whether the realm's pane is open (Escape closes it).
func realm_open() -> bool:
	return _realm.visible


func close_realm() -> void:
	_close_realm()


# ---- The realm's pane and another nation's ----


func _toggle_realm() -> void:
	if _realm.visible:
		_close_realm()
	elif player:
		_realm.visible = true
		_tabs.visible = true
		_show_realm()


func _close_realm() -> void:
	_realm.visible = false
	_tabs.visible = false
	if _realm_by_pick:
		_realm_by_pick = false
		close_pressed.emit()


func _show_realm(info := {}) -> void:
	if info.is_empty():
		info = realm_of.call(player)
	if info.is_empty():
		return
	_realm_seen = info.hash() + _realm_tab.hash()
	# The tabs are drawn again only when another is chosen (or the realm changes).
	var tabs_for := "%d %s" % [player, _realm_tab]
	if _tabs.get_meta("for", "") != tabs_for:
		_tabs.set_meta("for", tabs_for)
		for child in _tabs.get_children():
			child.queue_free()
		for t in REALM_TABS:
			var symbol: String = info.religion.get("icon", t[1]) if t[0] == "faith" else t[1]
			var medallion := Style.medallion(symbol, t[2], 58, t[0] == _realm_tab)
			medallion.pressed.connect(func():
				_realm_tab = t[0]
				_show_realm())
			_tabs.add_child(medallion)
	_realm.set_head(player, info.name, _standing(info))
	_realm.set_tabs([], "")
	_realm.clear(_realm.get_meta("tab", "") == _realm_tab)
	_realm.set_meta("tab", _realm_tab)
	_nation_page(_realm.body, info, _realm_tab, true)


## A nation's page: info is SimHost.nation's dictionary. The player's own opens their realm's pane; another nation
## shows in the side pane with the same tabs, and the player's dealings with it under Diplomacy.
func show_nation(info: Dictionary, _names: Callable, _county_name: Callable, _war_name: Callable, played: int) -> void:
	var n: int = info.number
	if played != 0 and n == played:
		hide_panel()
		if not _realm.visible:
			_toggle_realm()
			_realm_by_pick = true
		return
	var full: Dictionary = realm_of.call(n)
	full.merge(info, true)
	if _side_kind != "nation" or _side.get_meta("nation", 0) != n:
		_side_tab = "overview"
	_side_kind = "nation"
	_side.set_meta("nation", n)
	_side_again = show_nation.bind(info, _names, _county_name, _war_name, played)
	_side.set_head(n, full.name, _standing(full))
	_side.set_tabs(REALM_TABS.map(func(t): return [t[0], full.religion.get("icon", t[1]) if t[0] == "faith" else t[1], t[2]]), _side_tab)
	_side.clear(_side.get_meta("tab", "") == _side_tab)
	_side.set_meta("tab", _side_tab)
	_nation_page(_side.body, full, _side_tab, false)
	_side.visible = true


## The line under a nation's name: its title and house, or whose subject it is.
func _standing(info: Dictionary) -> String:
	var title: String = info.get("title", "")
	var house: String = info.get("house", "")
	var line := title + (" of the House of %s" % house if house != "" and info.government != "republic" else "")
	if info.overlord:
		line += " · subject of %s" % names.call(info.overlord)
	return line


func _nation_page(body: VBoxContainer, info: Dictionary, tab: String, own: bool) -> void:
	match tab:
		"overview":
			_overview(body, info, own)
		"government":
			_government(body, info, own)
		"economy":
			_economy(body, info)
		"military":
			_military(body, info, own)
		"production":
			_production(body, info)
		"diplomacy":
			_diplomacy(body, info, own)
		"faith":
			_faith(body, info)


func _overview(body: VBoxContainer, info: Dictionary, own: bool) -> void:
	var n: int = info.number
	var chips := _flow(14)
	chips.add_child(Style.chip("village", "%s provinces" % _number(info.provinces), "Provinces it runs"))
	chips.add_child(Style.chip("castle", "%s counties" % _number(info.counties), "Counties it holds"))
	chips.add_child(Style.chip("person", _thousands(info.get("people", 0)), "%s people" % _number(info.get("people", 0))))
	body.add_child(chips)
	_link_row(body, "crown", "Capital", county_name.call(info.capital), county_pressed.emit.bind(info.capital))
	if player == 0 and info.playable:
		var play := Style.medallion("crown", "Play %s" % info.name, 52, true)
		play.pressed.connect(play_pressed.emit.bind(n))
		body.add_child(play)
	var go := func(t: String): return func(): _go_to(t, own)
	var house: String = info.get("house", "")
	body.add_child(_card("crown", "Government", ["%s · %s" % [info.title, FORMS.get(info.government, "")],
		("The House of %s" % house) if house != "" else ("Subject of %s" % names.call(info.overlord) if info.overlord else "Independent")], go.call("government")))
	var balance: int = info.balance / 100
	body.add_child(_card("two-coins", "Treasury", ["%s ducats" % _number(info.treasury / 100),
		"%s a month" % _signed(balance)], go.call("economy"), [Style.INK, Style.INK_GREEN if balance >= 0 else Style.INK_RED]))
	var military := _card("crossed-swords", "Military", ["%s men in %d regiments" % [_number(info.men), info.regiments]], go.call("military"))
	var cap: int = maxi(info.manpower_cap, 1)
	military.get_meta("lines").add_child(Style.bar(float(info.manpower) / cap, Color(0.35, 0.5, 0.3), "Manpower %s of %s" % [_thousands(info.manpower), _thousands(info.manpower_cap)]))
	body.add_child(military)
	var yields := _card("anvil", "Production", ["%d kinds of goods · %d buildings" % [info.get("resources", []).size(),
		info.get("buildings", []).reduce(func(sum, b): return sum + b.count, 0)]], go.call("production"))
	var goods := HBoxContainer.new()
	goods.add_theme_constant_override("separation", 4)
	for r in info.get("resources", []).slice(0, 8):
		goods.add_child(Style.icon(r.icon, 22, Style.INK_SOFT, "%s in %d counties" % [r.name, r.counties]))
	yields.get_meta("lines").add_child(goods)
	body.add_child(yields)
	var wars: PackedInt32Array = info.wars
	var peace := "At war: %s" % ", ".join(Array(wars).map(func(w): return war_name.call(w))) if wars.size() else "At peace"
	body.add_child(_card("shaking-hands", "Diplomacy", ["%d allies · %d subjects" % [info.allies.size(), info.subjects.size()], peace],
		go.call("diplomacy"), [Style.INK, Style.INK_RED if wars.size() else Style.INK_SOFT]))
	body.add_child(_card(info.religion.get("icon", "prayer"), "Faith and culture", ["%s · %s" % [info.religion.get("name", ""),
		info.religion.get("group", "")], "%s, of the %s peoples" % [info.culture.get("name", ""), info.culture.get("group", "")]], go.call("faith")))


func _go_to(tab: String, own: bool) -> void:
	if own:
		_realm_tab = tab
		_show_realm()
	else:
		_side_tab = tab
		if _side_again.is_valid():
			_side_again.call()


func _government(body: VBoxContainer, info: Dictionary, own: bool) -> void:
	body.add_child(Style.section("The state"))
	_fact(body, "Form", FORMS.get(info.government, ""))
	_fact(body, "Title", info.title)
	var house: String = info.get("house", "")
	_fact(body, "Ruling house", house if house != "" else ("None: it is a republic" if info.government == "republic" else "Not known"))
	if info.overlord:
		body.add_child(_nation_row(info.overlord, "Subject of"))
	else:
		_fact(body, "Standing", "Independent" + (", a great power" if info.playable else ""))
	_link_row(body, "crown", "Capital", county_name.call(info.capital), county_pressed.emit.bind(info.capital))
	body.add_child(Style.section("The realm"))
	var chips := _flow(14)
	chips.add_child(Style.chip("village", "%s provinces" % _number(info.provinces), "Provinces it runs"))
	chips.add_child(Style.chip("castle", "%s counties" % _number(info.counties), "Counties it holds"))
	chips.add_child(Style.chip("stone-wall", "%d walled" % info.get("walled", 0), "Counties with walls"))
	chips.add_child(Style.chip("person", _thousands(info.get("people", 0)), "%s people" % _number(info.get("people", 0))))
	body.add_child(chips)
	if info.subjects.size():
		body.add_child(Style.section("Its subjects"))
		for s in info.subjects:
			body.add_child(_nation_row(s))
	if own and info.fabricating:
		body.add_child(Style.section("Claims"))
		body.add_child(_wrapped("Fabricating a claim on %s until %s" % [county_name.call(info.fabricating), info.fabricated], "italic"))


func _economy(body: VBoxContainer, info: Dictionary) -> void:
	body.add_child(Style.section("Treasury"))
	var balance: int = info.balance / 100
	var purse := HBoxContainer.new()
	purse.add_theme_constant_override("separation", 10)
	purse.add_child(Style.icon("two-coins", 34, Style.INK_SOFT))
	purse.add_child(Style.label("%s ducats" % _number(info.treasury / 100), "heading", 22))
	var change := Style.label("%s a month" % _signed(balance), "body", 19)
	change.add_theme_color_override("font_color", Style.INK_GREEN if balance >= 0 else Style.INK_RED)
	purse.add_child(change)
	body.add_child(purse)
	var money := [["receive-money", "Tax", info.tax], ["coins", "Goods sold and coin minted", info.sold + info.minted],
		["hammer-nails", "Buildings' earnings less upkeep", info.income - info.building_upkeep],
		["pay-money", "Tribute received", info.tribute_in], ["pay-money", "Tribute paid", -info.tribute_out],
		["rally-the-troops", "Regiments' upkeep", -info.upkeep]]
	var most := 1
	for m in money:
		most = maxi(most, absi(m[2]))
	body.add_child(Style.section("This month"))
	for m in money:
		if m[2] == 0 and m[1].begins_with("Tribute"):
			continue
		var row := HBoxContainer.new()
		row.add_theme_constant_override("separation", 8)
		row.add_child(Style.icon(m[0], 20, Style.INK_SOFT))
		var words := Style.label(m[1], "body", 16)
		words.custom_minimum_size.x = 190
		row.add_child(words)
		var bar := Style.bar(absf(m[2]) / most, Color(0.36, 0.52, 0.3) if m[2] >= 0 else Color(0.66, 0.25, 0.2))
		bar.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		row.add_child(bar)
		var value := Style.label(_signed(m[2] / 100), "body", 16)
		value.custom_minimum_size.x = 64
		value.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
		value.add_theme_color_override("font_color", Style.INK_GREEN if m[2] > 0 else (Style.INK_RED if m[2] < 0 else Style.INK_SOFT))
		row.add_child(value)
		body.add_child(row)


func _military(body: VBoxContainer, info: Dictionary, own: bool) -> void:
	body.add_child(Style.section("Men under arms"))
	var chips := _flow(14)
	chips.add_child(Style.chip("rally-the-troops", _number(info.men), "Men under arms"))
	chips.add_child(Style.chip("knight-banner", "%d regiments" % info.regiments, "Regiments of 1,000 men"))
	if info.exhaustion > 0:
		chips.add_child(Style.chip("tired-eye", "%d%% weary" % (info.exhaustion / 100), "War weariness", Style.INK_RED))
	body.add_child(chips)
	var cap: int = maxi(info.manpower_cap, 1)
	body.add_child(Style.bar(float(info.manpower) / cap, Color(0.35, 0.5, 0.3), "Manpower %s of %s" % [_thousands(info.manpower), _thousands(info.manpower_cap)]))
	var armies: Array = info.get("armies", [])
	body.add_child(Style.section("Its armies" if not own else "Your armies"))
	if armies.is_empty():
		body.add_child(Style.label("No army stands in the field.", "italic"))
	for a in armies:
		var card := _card("knight-banner", "%s men" % _number(a.men), ["%d regiments · at %s" % [a.regiments, county_name.call(a.county)]],
			army_pressed.emit.bind(a.id))
		card.get_meta("lines").add_child(Style.bar(a.morale, Color(0.35, 0.5, 0.3) if a.morale > 0.5 else Color(0.66, 0.25, 0.2), "Morale %d%%" % roundi(a.morale * 100.0)))
		body.add_child(card)


func _production(body: VBoxContainer, info: Dictionary) -> void:
	body.add_child(Style.section("What its land yields"))
	var goods := _flow(6)
	for r in info.get("resources", []):
		var cell := VBoxContainer.new()
		cell.add_theme_constant_override("separation", 0)
		cell.add_child(Style.tile(r.icon, "%s: in %d counties, richness %d in all" % [r.name, r.counties, r.richness], "normal", 50))
		var count := Style.label("×%d" % r.counties, "muted", 14)
		count.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		cell.add_child(count)
		goods.add_child(cell)
	body.add_child(goods)
	body.add_child(Style.section("What it has built"))
	var built: Array = info.get("buildings", [])
	if built.is_empty():
		body.add_child(Style.label("Nothing yet.", "italic"))
	var tiles := _flow(6)
	for b in built:
		var cell := VBoxContainer.new()
		cell.add_theme_constant_override("separation", 0)
		cell.add_child(Style.tile(b.icon, "%s: %d" % [b.name, b.count], "normal", 50))
		var count := Style.label("×%d" % b.count, "muted", 14)
		count.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		cell.add_child(count)
		tiles.add_child(cell)
	body.add_child(tiles)


func _diplomacy(body: VBoxContainer, info: Dictionary, own: bool) -> void:
	var n: int = info.number
	if not own and player != 0:
		body.add_child(Style.section("Your dealings with it"))
		var actions := _flow(8)
		var allied: bool = Array(info.allies).has(player)
		var claims: PackedInt32Array = info.get("claims", PackedInt32Array())
		for c in claims.slice(0, 3):
			actions.add_child(_order("crossed-swords", "Declare war for %s, which you claim" % county_name.call(c), {"type": "declare_war", "target": n, "claim": c}))
		actions.add_child(_order("sword-clash", "Declare war without a claim: you start 15% weary of war, and the land you take angers its neighbors twice as much",
			{"type": "declare_war", "target": n}))
		if allied:
			actions.add_child(_order("broken-shield", "Break your alliance", {"type": "break_alliance", "with": n}))
		else:
			actions.add_child(_order("shaking-hands", "Propose an alliance", {"type": "propose_alliance", "with": n}))
		if Array(info.access_to).has(player):
			actions.add_child(_order("walking-boot", "Give up military access to its land", {"type": "cancel_access", "with": n}))
		elif not allied:
			actions.add_child(_order("walking-boot", "Ask for military access to its land", {"type": "request_access", "from": n}))
		if Array(info.access_from).has(player):
			actions.add_child(_order("stone-wall", "Close your land to its armies", {"type": "cancel_access", "with": n}))
		body.add_child(actions)
		if claims.size():
			var list := Array(claims.slice(0, 6)).map(func(c): return county_name.call(c))
			body.add_child(_wrapped("Your claims on its land: %s%s" % [", ".join(list), "…" if claims.size() > 6 else ""], "italic"))
		var anger: int = info.get("anger", 0)
		if anger >= 20:
			body.add_child(Style.bar(anger / 100.0, Color(0.66, 0.25, 0.2), "Its anger at your conquests: %d%%%s" % [anger, ", it joins any war you declare" if anger >= 100 else ""]))
	var wars: PackedInt32Array = info.wars
	if wars.size():
		body.add_child(Style.section("At war"))
		for w in wars:
			var row := HBoxContainer.new()
			row.add_theme_constant_override("separation", 8)
			row.add_child(Style.icon("crossed-swords", 20, Style.INK_RED))
			row.add_child(_link(war_name.call(w), war_pressed.emit.bind(w)))
			body.add_child(row)
	if info.overlord:
		body.add_child(Style.section("Its overlord"))
		body.add_child(_nation_row(info.overlord))
	for group in [["Allies", info.allies], ["Subjects", info.subjects], ["Its armies may cross", info.access_from],
			["Lets armies cross its land", info.access_to]]:
		var list: PackedInt32Array = group[1]
		if list.size():
			body.add_child(Style.section(group[0]))
			for a in list:
				body.add_child(_nation_row(a))
	if not wars.size() and not info.overlord and info.allies.size() + info.subjects.size() + info.access_from.size() + info.access_to.size() == 0:
		body.add_child(Style.label("It stands alone, at peace.", "italic"))


func _faith(body: VBoxContainer, info: Dictionary) -> void:
	body.add_child(Style.section("State religion"))
	var faith := HBoxContainer.new()
	faith.add_theme_constant_override("separation", 14)
	faith.add_child(Style.icon(info.religion.get("icon", "prayer"), 64, info.religion.get("color", Style.INK)))
	var words := VBoxContainer.new()
	words.add_child(Style.label(info.religion.get("name", ""), "heading", 22))
	words.add_child(Style.label("Of the %s faiths" % info.religion.get("group", ""), "italic"))
	faith.add_child(words)
	body.add_child(faith)
	body.add_child(Style.section("Its people"))
	var folk := HBoxContainer.new()
	folk.add_theme_constant_override("separation", 14)
	folk.add_child(Style.icon("person", 64, Style.INK_SOFT))
	var who := VBoxContainer.new()
	who.add_child(Style.label(info.culture.get("name", ""), "heading", 22))
	who.add_child(Style.label("Of the %s peoples" % info.culture.get("group", ""), "italic"))
	folk.add_child(who)
	body.add_child(folk)


# ---- A war ----


## A war's pages: war is SimHost.war's dictionary. If the player leads a side, a page for the peace they'd offer:
## take and give are [county, name] lists of what can change hands, chosen the counties picked so far, value
## SimHost.peace_value's.
func show_war(war: Dictionary, _names: Callable, played: int, take: Array, give: Array, chosen: Dictionary,
		subjugate: bool, value: Dictionary) -> void:
	var ours := 0
	if played != 0:
		ours = 1 if Array(war.attackers).has(played) else (-1 if Array(war.defenders).has(played) else 0)
	var leads: bool = ours != 0 and (war.attackers[0] == played or war.defenders[0] == played)
	if _side_kind != "war" or _side.get_meta("war", 0) != war.id:
		_side_tab = "war"
	_side_kind = "war"
	_side.set_meta("war", war.id)
	_side_again = show_war.bind(war, _names, played, take, give, chosen, subjugate, value)
	_side.set_head(war.attackers[0], war.name, "Since %s" % war.start)
	_side.set_tabs([["war", "crossed-swords", "The war"], ["peace", "dove", "Make peace"]] if leads else [], _side_tab)
	_side.clear(_side.get_meta("tab", "") == _side_tab)
	_side.set_meta("tab", _side_tab)
	var body := _side.body
	var score: float = war.score
	var shown := score * (ours if ours != 0 else 1)
	body.add_child(Style.bar((score + 100.0) / 200.0, ATTACKERS, "War score %s%%%s" % [_signed(roundi(shown)),
		" for you" if ours != 0 else " for the attackers"], DEFENDERS))
	if _side_tab == "war" or not leads:
		var sides := HBoxContainer.new()
		sides.add_theme_constant_override("separation", 12)
		for side in [["Attackers", war.attackers, war.losses[0], ATTACKERS], ["Defenders", war.defenders, war.losses[1], DEFENDERS]]:
			var column := VBoxContainer.new()
			column.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			var heading := Style.label(side[0].to_upper(), "heading", 15)
			heading.add_theme_color_override("font_color", side[3])
			column.add_child(heading)
			column.add_child(Style.label("lost %s men" % _thousands(side[2]), "italic", 15))
			for n in side[1]:
				column.add_child(_nation_row(n))
			sides.add_child(column)
		body.add_child(sides)
		if ours != 0 and not leads:
			body.add_child(Style.label("Your side's leader makes the peace.", "italic"))
		_side.visible = true
		return
	for group in [["Take what you occupy", take], ["Give what they occupy", give]]:
		if group[1].is_empty():
			continue
		body.add_child(Style.section(group[0]))
		var boxes := _flow()
		for entry in group[1]:
			var box := CheckBox.new()
			box.text = entry[1]
			box.focus_mode = Control.FOCUS_NONE
			box.button_pressed = chosen.has(entry[0])
			box.toggled.connect(func(on: bool): peace_county_toggled.emit(entry[0], on))
			boxes.add_child(box)
		body.add_child(boxes)
	var enemy: int = war.defenders[0] if ours == 1 else war.attackers[0]
	var vassal := CheckBox.new()
	vassal.text = "Make %s your subject" % names.call(enemy)
	vassal.focus_mode = Control.FOCUS_NONE
	vassal.button_pressed = subjugate
	vassal.toggled.connect(func(on: bool): peace_subjugate_toggled.emit(on))
	body.add_child(vassal)
	if not value.is_empty():
		var accept: float = value.acceptance
		body.add_child(Style.bar(accept / 100.0, Color(0.35, 0.5, 0.3) if accept >= 100.0 else Color(0.66, 0.25, 0.2),
			"Worth %d%% of the score · they'd give %d%%" % [roundi(value.cost), roundi(accept)]))
	var order := {"type": "make_peace", "war": war.id, "counties": PackedInt32Array(chosen.keys()), "subjugate": subjugate}
	var offer := _order("dove", "Offer this peace", order)
	offer.custom_minimum_size = Vector2(64, 64)
	body.add_child(offer)
	_side.visible = true


# ---- An army ----


## An army's page: army is SimHost.army's dictionary; others are the [id, men] of its nation's other armies in the
## same county; mine whether the player commands it.
func show_army(army: Dictionary, _names: Callable, _county_name: Callable, others: Array, mine: bool) -> void:
	_side_kind = "army"
	_side_again = show_army.bind(army, _names, _county_name, others, mine)
	_side.set_head(army.owner, "Army of %s" % _the(names.call(army.owner)), "In battle!" if army.battle else "At %s" % county_name.call(army.county))
	_side.set_tabs([], "")
	_side.clear()
	var body := _side.body
	var chips := _flow(14)
	chips.add_child(Style.chip("rally-the-troops", _number(army.men), "Men"))
	chips.add_child(Style.chip("knight-banner", "%d regiments" % army.regiments, "Regiments of 1,000 men"))
	chips.add_child(Style.chip("walking-boot", "%d%% pace" % army.speed, "It marches at its slowest unit's pace"))
	body.add_child(chips)
	var morale: float = army.morale
	body.add_child(Style.bar(morale, Color(0.35, 0.5, 0.3) if morale > 0.5 else Color(0.66, 0.25, 0.2), "Morale %d%%" % roundi(morale * 100.0)))
	body.add_child(Style.section("Regiments"))
	var units := _flow(8)
	for u in army.units:
		var cell := VBoxContainer.new()
		cell.add_theme_constant_override("separation", 0)
		cell.add_child(Style.tile(u.icon, "%d regiments of %s" % [u.regiments, u.name], "normal", 54))
		var count := Style.label("×%d" % u.regiments, "muted", 14)
		count.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		cell.add_child(count)
		units.add_child(cell)
	body.add_child(units)
	body.add_child(Style.section("Where"))
	_link_row(body, "castle", "At", county_name.call(army.county), county_pressed.emit.bind(army.county))
	var path: PackedInt32Array = army.path
	if path.size():
		_link_row(body, "walking-boot", "Marching to", county_name.call(path[-1]), county_pressed.emit.bind(path[-1]))
	if not mine:
		_side.visible = true
		return
	body.add_child(Style.section("Orders"))
	var how := "Tap" if OS.has_feature("mobile") else "Right-click"
	body.add_child(Style.label("%s a county to march there." % how, "italic"))
	var actions := _flow(8)
	if path.size():
		actions.add_child(_order("hand", "Halt where it stands", {"type": "move_army", "army": army.id, "to": army.county}))
	if army.regiments > 1:
		actions.add_child(_order("split-arrows", "Split it in two", {"type": "split_army", "army": army.id}))
	for other in others:
		actions.add_child(_order("knight-banner", "Join the army of %s men here to it" % _thousands(other[1]), {"type": "merge_armies", "into": army.id, "from": other[0]}))
	actions.add_child(_order("camping-tent", "Disband it, its men going home", {"type": "disband_army", "army": army.id}))
	body.add_child(actions)
	_side.visible = true


# ---- A province and its counties ----


## A province's pages, where its counties are run: province is SimHost.province's dictionary, views SimHost.county_views'
## for its counties, and county SimHost.county's for the one picked (number `selected`); played is the nation played.
func show_province(province: Dictionary, views: Array, selected: int, county: Dictionary, _names: Callable,
		played: int) -> void:
	var holder: int = county.holder
	var province_id: String = province.get("name", county.name)
	if _side_kind != "province" or _side.get_meta("province", "") != province_id:
		_side_tab = "counties"
	_side_kind = "province"
	_side.set_meta("province", province_id)
	_side_again = show_province.bind(province, views, selected, county, _names, played)
	var subtitle := ("Province of %s" % _the(names.call(holder))) if holder else ("No state holds it" + (": the land of the %s" % county.people if county.people else ""))
	_side.set_head(holder, province.get("name", county.name), subtitle)
	_side.set_tabs(PROVINCE_TABS.map(func(t): return [t[0], t[1], t[2] if t[0] == "counties" else "%s: %s" % [county.name, t[2].to_lower()]]), _side_tab)
	_side.clear(_side.get_meta("tab", "") == _side_tab)
	_side.set_meta("tab", _side_tab)
	var mine: bool = played != 0 and holder == played
	_drop_popups()
	var picked := {}
	for v in views:
		if v.number == selected:
			picked = v
	match _side_tab:
		"counties":
			_counties_page(_side.body, province, views, selected)
		"buildings":
			if not picked.is_empty():
				_buildings_page(_side.body, picked, mine)
		"military":
			if not picked.is_empty():
				_county_military(_side.body, picked, county, mine, played, selected)
	_side.visible = true


func _drop_popups() -> void:
	for popup in _popups:
		if is_instance_valid(popup):
			popup.queue_free()
	_popups.clear()


func _counties_page(body: VBoxContainer, province: Dictionary, views: Array, selected: int) -> void:
	var people := 0
	var tax := 0
	var men := 0
	var walled := 0
	var whole := []
	for v in views:
		people += v.pop
		tax += v.tax
		men += v.manpower
		walled += 1 if v.walls > 0 else 0
		for b in v.buildings:
			if b.province:
				whole.append(b.name)
	var chips := _flow(14)
	chips.add_child(Style.chip("person", _thousands(people), "%s people" % _number(people)))
	chips.add_child(Style.chip("castle", "%d" % views.size(), "%d counties" % views.size()))
	chips.add_child(Style.chip("receive-money", "%s a month" % _number(tax / 100), "Tax a month, for its holder"))
	chips.add_child(Style.chip("backup", _thousands(men), "Men it gives at most"))
	chips.add_child(Style.chip("stone-wall", "%d walled" % walled, "Counties with walls"))
	body.add_child(chips)
	if whole.size():
		body.add_child(_wrapped("For the whole province: %s" % ", ".join(whole), "italic"))
	# The capital first, then the most populous.
	var capital: int = province.get("capital", 0)
	views = views.duplicate()
	views.sort_custom(func(a, b):
		if (a.number == capital) != (b.number == capital):
			return a.number == capital
		return a.pop > b.pop)
	for v in views:
		var tip := "%s people" % _number(v.pop)
		if v.walls > 0:
			tip += " · %s, %s men" % [WALLS[v.walls], _number(v.garrison)]
		var card := _card("crown" if v.number == capital else "castle", v.name, [], county_pressed.emit.bind(v.number), [], v.number == selected)
		card.tooltip_text = tip
		var row := HBoxContainer.new()
		row.add_theme_constant_override("separation", 5)
		row.add_child(Style.label(_thousands(v.pop) if v.pop >= 1000 else str(v.pop), "muted", 15))
		if v.port:
			row.add_child(Style.icon("anchor", 17, Style.INK_SOFT, "A harbor on the sea"))
		for i in v.walls:
			row.add_child(Style.icon("stone-wall", 16, Style.INK_SOFT, WALLS[v.walls]))
		var spacer := Control.new()
		spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		row.add_child(spacer)
		for r in v.resources.slice(0, 5):
			row.add_child(Style.icon(r.icon, 20, Style.INK_SOFT, "%s %s" % [r.name, "●".repeat(r.richness)]))
		# Its slots in small: what's built, what's under way, room for more.
		var slots := HBoxContainer.new()
		slots.add_theme_constant_override("separation", 2)
		for b in v.buildings:
			if b.level == 0 and not b.province:
				slots.add_child(Style.tile(b.icon, b.name, "normal", 26))
		if not v.building.is_empty():
			slots.add_child(Style.tile(_icon_of_option(v, v.building.name), "Building %s" % v.building.name, "empty", 26))
		for i in maxi(v.slots - v.used - (0 if v.building.is_empty() else 1), 0):
			slots.add_child(Style.tile("", "A free slot", "empty", 26))
		card.get_meta("lines").add_child(row)
		card.get_meta("lines").add_child(slots)
		body.add_child(card)


## The picked county's buildings: its slots as tiles (a free one opens the Build menu for the player), what's under
## way, its land and output.
func _buildings_page(body: VBoxContainer, v: Dictionary, mine: bool) -> void:
	body.add_child(Style.section(v.name))
	var chips := _flow(14)
	var grown: int = v.pop - v.pop_start
	chips.add_child(Style.chip("person", _number(v.pop), "%s people%s" % [_number(v.pop), " (%s since 1490)" % _signed(grown) if grown != 0 else ""]))
	chips.add_child(Style.chip("hammer-nails", "%d of %d slots" % [v.used, v.slots], "Slots built of its slots"))
	if v.tax or v.manpower:
		chips.add_child(Style.chip("receive-money", "%s a month" % _number(v.tax / 100), "Tax a month"))
	body.add_child(chips)
	var build := _build_menu(v) if mine else null
	var tiles := _flow(6)
	for b in v.buildings:
		if b.level == 0 and not b.province:
			tiles.add_child(Style.tile(b.icon, b.name, "normal", 60))
	if not v.building.is_empty():
		var done: float = 1.0 - float(v.building.days) / maxf(v.building.total, 1)
		var cell := VBoxContainer.new()
		cell.add_theme_constant_override("separation", 2)
		cell.add_child(Style.tile(_icon_of_option(v, v.building.name), "Building %s: %d of %d days left" % [v.building.name, v.building.days, v.building.total], "empty", 60))
		var bar := Style.bar(done, Style.GOLD)
		bar.custom_minimum_size = Vector2(56, 6)
		cell.add_child(bar)
		tiles.add_child(cell)
	for i in maxi(v.slots - v.used, 0):
		var slot := Style.tile("", "A free slot: build here" if build else "A free slot", "empty", 60)
		if build:
			slot.pressed.connect(func(): build.popup(Rect2i(Vector2i(slot.get_screen_position() + Vector2(0, slot.size.y)), Vector2i.ZERO)))
		else:
			slot.disabled = true
		tiles.add_child(slot)
	body.add_child(tiles)
	if mine and not v.building.is_empty():
		body.add_child(_order("hand", "Stop building %s" % v.building.name, {"type": "cancel_build", "county": v.number}))
	if v.resources.size():
		body.add_child(Style.section("Its land"))
		var land := _flow(8)
		for r in v.resources:
			land.add_child(Style.chip(r.icon, "●".repeat(r.richness), r.name))
		body.add_child(land)
	if v.output.size():
		var parts := []
		for o in v.output:
			parts.append("%d %s" % [o.amount, o.name.to_lower()])
		body.add_child(_wrapped("Makes %s a month" % ", ".join(parts), "italic"))
	var whole := []
	for b in v.buildings:
		if b.province:
			whole.append(b.name)
	if whole.size():
		body.add_child(_wrapped("For the whole province: %s" % ", ".join(whole), "italic"))


## The picked county's walls, levies and place in the war: who occupies or besieges it, regiments to train, a claim
## to make, its landmarks.
func _county_military(body: VBoxContainer, v: Dictionary, county: Dictionary, mine: bool, played: int, selected: int) -> void:
	body.add_child(Style.section(v.name))
	var chips := _flow(14)
	chips.add_child(Style.chip("stone-wall", WALLS[v.walls], "Its walls"))
	if v.walls > 0:
		chips.add_child(Style.chip("guards", _number(v.garrison), "Men holding its walls"))
	if v.manpower:
		chips.add_child(Style.chip("backup", _thousands(v.manpower), "Men it gives at most"))
	body.add_child(chips)
	if county.occupier:
		body.add_child(_nation_row(county.occupier, "Occupied by"))
	var siege: Dictionary = county.siege
	if not siege.is_empty():
		body.add_child(Style.bar(float(siege.days) / maxf(siege.need, 1), Color(0.66, 0.25, 0.2), "Besieged by %s: %d of %d days" % [names.call(siege.by), siege.days, siege.need]))
	if not v.training.is_empty():
		var done: float = 1.0 - float(v.training.days) / maxf(v.training.total, 1)
		body.add_child(Style.bar(done, Style.GOLD, "Training %d %s: %d days left" % [v.training.count, v.training.name.to_lower(), v.training.days]))
	if mine:
		body.add_child(Style.section("Raise regiments"))
		var units := _flow(8)
		for u in v.units:
			for count in ([1] if v.train_limit == 1 else [1, v.train_limit]):
				var order := {"type": "train", "county": v.number, "unit": u.unit, "count": count}
				var problem: String = u.problem if count == 1 else check.call(order)
				var tile := Style.tile(u.icon, "Train %d %s · %s ducats · %d days" % [count, u.name, _number(count * u.cost / 100), u.days], "normal", 54)
				if problem != "":
					Style.disable(tile, "Train %d %s: %s" % [count, u.name, problem])
				else:
					tile.pressed.connect(func(): order_given.emit(order))
				var cell := VBoxContainer.new()
				cell.add_theme_constant_override("separation", 0)
				cell.add_child(tile)
				var label := Style.label("×%d" % count, "muted", 14)
				label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
				cell.add_child(label)
				units.add_child(cell)
		body.add_child(units)
	if played != 0 and county.holder != 0 and county.holder != played:
		body.add_child(Style.section("Claims"))
		body.add_child(_order("scales", "Fabricate a claim on %s: 100 ducats, a year" % v.name, {"type": "fabricate_claim", "county": selected}))
	var landmarks: PackedStringArray = county.landmarks
	if landmarks.size():
		body.add_child(Style.section("Landmarks"))
		body.add_child(_wrapped(", ".join(landmarks), "italic"))


## The Build menu of a county: what its land allows, greyed with the reason where it can't be built now.
func _build_menu(v: Dictionary) -> PopupMenu:
	var items := []
	for o in v.options:
		var text := "%s · %s ducats · %d days" % [o.name, _number(o.cost / 100), o.days]
		items.append([text, o.icon, {"type": "build", "county": v.number, "building": o.building}, o.problem])
	return _popup(items)


## The symbol of the building of this name among a county's options, for the one under way.
static func _icon_of_option(v: Dictionary, name: String) -> String:
	for o in v.options:
		if o.name == name:
			return o.icon
	return "hammer-nails"


## A menu of orders that drops from a tile: items are [text, icon, order, problem]; one with a problem is greyed, the
## problem after it. The panes' earlier menus go when a page is drawn again.
func _popup(items: Array) -> PopupMenu:
	var popup := PopupMenu.new()
	for i in items.size():
		var item: Array = items[i]
		var problem: String = item[3]
		var label: String = item[0] if problem == "" else "%s — %s" % [item[0], problem]
		var path := "res://ui/icons/%s.svg" % item[1]
		if ResourceLoader.exists(path):
			popup.add_icon_item(load(path), label, i)
			popup.set_item_icon_max_width(i, 22)
			popup.set_item_icon_modulate(i, Style.INK_SOFT)
		else:
			popup.add_item(label, i)
		popup.set_item_disabled(i, problem != "")
	popup.id_pressed.connect(func(id: int): order_given.emit(items[id][2]))
	add_child(popup)
	_popups.append(popup)
	return popup


# ---- A peace offered ----


## A peace offered to the player (SimHost.take_offers' dictionary), on a sheet at the top of the screen until answered:
## accepting gives the order that makes it.
func show_offer(offer: Dictionary, _names: Callable, _county_name: Callable) -> void:
	if _offer:
		_offer.queue_free()
	_offer = Sheet.new()
	_offer.set_anchors_preset(Control.PRESET_CENTER_TOP)
	_offer.grow_horizontal = Control.GROW_DIRECTION_BOTH
	_offer.position.y = 40
	_offer.custom_minimum_size.x = 560
	var box := VBoxContainer.new()
	box.add_theme_constant_override("separation", 10)
	_offer.add_child(box)
	var head := PanelContainer.new()
	head.add_theme_stylebox_override("panel", Style.band())
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 12)
	row.add_child(Banners.rect(offer.from, 44))
	row.add_child(Style.label("%s offers peace" % names.call(offer.from), "title", 21))
	head.add_child(row)
	box.add_child(head)
	var lines := []
	for part in [["You would take", offer.take], ["You would give", offer.give]]:
		if part[1].size():
			lines.append("%s %s." % [part[0], ", ".join(Array(part[1]).map(func(c): return county_name.call(c)))])
	if lines.is_empty():
		lines.append("Neither side gives anything: a white peace.")
	var text := Style.label("\n".join(lines), "body", 18)
	text.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	text.custom_minimum_size.x = 440
	box.add_child(text)
	var answers := HBoxContainer.new()
	answers.add_theme_constant_override("separation", 16)
	answers.alignment = BoxContainer.ALIGNMENT_CENTER
	var close := func():
		_offer.queue_free()
		_offer = null
	var accept := Style.medallion("dove", "Accept the peace", 60, true)
	accept.pressed.connect(func():
		order_given.emit({"type": "make_peace", "war": offer.war, "counties": offer.counties, "subjugate": false})
		close.call())
	answers.add_child(accept)
	var refuse := Style.medallion("crossed-swords", "Refuse, and fight on", 60)
	refuse.pressed.connect(close)
	answers.add_child(refuse)
	box.add_child(answers)
	add_child(_offer)


# ---- Pieces ----


## A card on the vellum: a symbol, a heading and lines of ink; clicking it runs `pressed`. Its lines' box is in its
## meta "lines" for more.
func _card(symbol: String, heading: String, lines: Array, pressed := Callable(), tints := [], lit := false) -> PanelContainer:
	var card := PanelContainer.new()
	var style := StyleBoxFlat.new()
	style.bg_color = Color(Style.GOLD, 0.16) if lit else Color(Style.INK, 0.05)
	style.border_color = Color(Style.RUBRIC, 0.7) if lit else Color(Style.INK, 0.28)
	style.set_border_width_all(1)
	style.set_corner_radius_all(4)
	style.content_margin_left = 10
	style.content_margin_right = 10
	style.content_margin_top = 7
	style.content_margin_bottom = 7
	card.add_theme_stylebox_override("panel", style)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 10)
	row.mouse_filter = Control.MOUSE_FILTER_IGNORE
	card.add_child(row)
	var picture := Style.icon(symbol, 34, Style.INK_SOFT)
	picture.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	row.add_child(picture)
	var words := VBoxContainer.new()
	words.add_theme_constant_override("separation", 1)
	words.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	words.mouse_filter = Control.MOUSE_FILTER_IGNORE
	words.add_child(Style.label(heading, "heading", 17))
	for i in lines.size():
		var line := Style.label(lines[i], "body", 16)
		line.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		if i < tints.size():
			line.add_theme_color_override("font_color", tints[i])
		words.add_child(line)
	row.add_child(words)
	card.set_meta("lines", words)
	if pressed.is_valid():
		card.mouse_filter = Control.MOUSE_FILTER_STOP
		card.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
		card.gui_input.connect(func(event: InputEvent):
			if event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT and not event.pressed:
				pressed.call())
		var hover := style.duplicate() as StyleBoxFlat
		hover.bg_color = Color(Style.GOLD, 0.22)
		card.mouse_entered.connect(func(): card.add_theme_stylebox_override("panel", hover))
		card.mouse_exited.connect(func(): card.add_theme_stylebox_override("panel", style))
	return card


## A line of fact: what it is in faded ink, then its value.
func _fact(body: VBoxContainer, what: String, value: String) -> void:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 8)
	var label := Style.label(what, "muted", 16)
	label.custom_minimum_size.x = 120
	row.add_child(label)
	var text := Style.label(value, "body", 17)
	text.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	row.add_child(text)
	body.add_child(row)


## A nation's line: its small banner and its name as a link, after `what` ("Subject of").
func _nation_row(n: int, what := "") -> HBoxContainer:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 8)
	if what != "":
		var label := Style.label(what, "muted")
		label.custom_minimum_size.x = 120 if what.length() > 3 else 0
		row.add_child(label)
	row.add_child(Banners.rect(n, 22))
	row.add_child(_link(names.call(n), nation_pressed.emit.bind(n)))
	return row


func _link_row(body: VBoxContainer, symbol: String, what: String, name: String, pressed: Callable) -> void:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 8)
	row.add_child(Style.icon(symbol, 18, Style.INK_SOFT))
	var label := Style.label(what, "muted")
	label.custom_minimum_size.x = 92
	row.add_child(label)
	row.add_child(_link(name, pressed))
	body.add_child(row)


func _link(text: String, pressed: Callable) -> LinkButton:
	var link := LinkButton.new()
	link.text = text
	link.underline = LinkButton.UNDERLINE_MODE_ON_HOVER
	link.add_theme_font_size_override("font_size", 18)
	link.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	link.focus_mode = Control.FOCUS_NONE
	link.pressed.connect(pressed)
	return link


func _wrapped(text: String, style := "body") -> Label:
	var label := Style.label(text, style)
	label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	return label


## A medallion that gives an order, greyed with the reason when it can't be given now.
func _order(symbol: String, tip: String, order: Dictionary) -> TextureButton:
	var medallion := Style.medallion(symbol, tip, 56)
	var problem: String = check.call(order)
	if problem != "":
		Style.disable(medallion, "%s: %s" % [tip, problem])
	else:
		medallion.pressed.connect(func(): order_given.emit(order))
	return medallion


func _flow(gap := 6) -> HFlowContainer:
	var flow := HFlowContainer.new()
	flow.add_theme_constant_override("h_separation", gap)
	flow.add_theme_constant_override("v_separation", gap)
	return flow


## A realm's name after "of": "the Ottoman Empire", "the Kingdom of Hungary", but "Moghulistan".
static func _the(name: String) -> String:
	return "the " + name if " " in name else name


static func _signed(n: int) -> String:
	return ("+" if n > 0 else "") + _number(n)


static func _thousands(men: int) -> String:
	if men >= 1000000:
		return "%.1fM" % (men / 1000000.0)
	return "%.1fk" % (men / 1000.0) if men < 100000 else "%dk" % (men / 1000)


static func _number(n: int) -> String:
	var digits := str(absi(n))
	var out := ""
	while digits.length() > 3:
		out = "," + digits.right(3) + out
		digits = digits.left(digits.length() - 3)
	return ("-" if n < 0 else "") + digits + out
