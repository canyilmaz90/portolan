class_name Hud
extends Control
## The interface over the map, in the manner of EU5: a top bar (the player's banner, its purse, men and wars as
## symbols with their change, the date, pause and speed), a framed side panel for what's selected (a nation, a war, an
## army, or a province with its counties), a tooltip for what's under the pointer, and at the bottom right the news,
## frame times for development, and the map's modes. Nations show their banners (banners.gd)
## wherever they're named. It shows what main.gd hands it and says what was pressed or ordered; it holds no game
## state. `check` says why an order can't be given now ("" if it can), so buttons grey out with the reason.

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

const PANEL_WIDTH := 420.0
## News lines kept, and how long each shows (seconds).
const NEWS_LINES := 6
const NEWS_SECONDS := 14.0
## The map's modes in WorldMap.Mode's order: name, key, symbol, what it shows.
const MODES := [
	["Terrain", "1", "mountains", "The land as it lies, with each realm's border in its colors"],
	["Political", "2", "flying-flag", "Each realm's land in its color"],
	["Portolan", "3", "compass", "A sea chart of the age"],
	["Resources", "4", "wheat", "What each county's land yields, and its chief good"],
]
const WALLS := ["No walls", "Town walls", "Stone walls", "A citadel"]
const GREEN := Color(0.56, 0.82, 0.46)
const RED := Color(0.93, 0.47, 0.4)
## The war score's two sides.
const ATTACKERS := Color(0.78, 0.36, 0.28)
const DEFENDERS := Color(0.3, 0.45, 0.7)

var _banner: TextureRect
var _player: Label
var _readouts: HBoxContainer
## The top bar's readouts by name: {box, value, change}.
var _shown := {}
var _war_button: Button
var _wars := PackedInt32Array()
var _date: Label
var _speed: Label
var _pause: Button
var _panel: PanelContainer
var _rows: VBoxContainer
var _tooltip: PanelContainer
var _tip_rows: VBoxContainer
var _dev: Label
var _modes: Array[Button] = []
var _news: VBoxContainer
var _menus: Array[MenuButton] = []
var _offer: PanelContainer
## Why an order can't be given now, or "": set by main.gd.
var check: Callable = func(_order: Dictionary) -> String: return ""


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
	_banner = TextureRect.new()
	_banner.custom_minimum_size = Vector2(45, 30)
	_banner.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	_banner.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	_banner.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	row.add_child(_banner)
	_player = Style.label("", "title", 20)
	_player.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	row.add_child(_player)
	_readouts = HBoxContainer.new()
	_readouts.add_theme_constant_override("separation", 18)
	row.add_child(_readouts)
	for r in [["treasury", "two-coins"], ["manpower", "backup"], ["army", "rally-the-troops"], ["weariness", "tired-eye"]]:
		_shown[r[0]] = _readout(r[1])
	_war_button = _button("", func():
		if _wars.size():
			war_pressed.emit(_wars[0]))
	_war_button.flat = true
	_set_icon(_war_button, "crossed-swords", RED)
	_readouts.add_child(_war_button)
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	row.add_child(spacer)
	_date = Style.label("", "title", 19)
	_date.add_theme_color_override("font_color", Style.TEXT)
	_date.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	row.add_child(_date)
	_speed = Style.label("", "heading", 16)
	_speed.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	row.add_child(_speed)
	_pause = _button("", func(): pause_pressed.emit())
	_pause.custom_minimum_size.x = 48
	row.add_child(_pause)
	row.add_child(_button("−", func(): speed_pressed.emit(-1)))
	row.add_child(_button("+", func(): speed_pressed.emit(1)))

	_panel = PanelContainer.new()
	_panel.position = Vector2(12, 66)
	_panel.custom_minimum_size = Vector2(PANEL_WIDTH, 0)
	_panel.add_theme_stylebox_override("panel", Style.frame())
	_panel.visible = false
	add_child(_panel)
	var scroll := ScrollContainer.new()
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	scroll.custom_minimum_size = Vector2(PANEL_WIDTH - 32, 0)
	_panel.add_child(scroll)
	_rows = VBoxContainer.new()
	_rows.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_rows.add_theme_constant_override("separation", 7)
	scroll.add_child(_rows)

	_tooltip = PanelContainer.new()
	_tooltip.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_tooltip.add_theme_stylebox_override("panel", _tip_box())
	_tooltip.visible = false
	add_child(_tooltip)
	_tip_rows = VBoxContainer.new()
	_tip_rows.add_theme_constant_override("separation", 2)
	_tip_rows.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_tooltip.add_child(_tip_rows)

	var corner := VBoxContainer.new()
	corner.set_anchors_preset(Control.PRESET_BOTTOM_RIGHT)
	corner.grow_horizontal = Control.GROW_DIRECTION_BEGIN
	corner.grow_vertical = Control.GROW_DIRECTION_BEGIN
	corner.alignment = BoxContainer.ALIGNMENT_END
	corner.position -= Vector2(12, 12)
	corner.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(corner)
	# The news, as EU5 keeps its log, at the bottom right over the map's modes.
	_news = VBoxContainer.new()
	_news.add_theme_constant_override("separation", 3)
	_news.alignment = BoxContainer.ALIGNMENT_END
	_news.mouse_filter = Control.MOUSE_FILTER_IGNORE
	corner.add_child(_news)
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
		_set_icon(button, MODES[i][2], Style.GOLD)
		button.toggle_mode = true
		button.button_group = group
		button.tooltip_text = "%s (%s)" % [MODES[i][3], MODES[i][1]]
		button.custom_minimum_size.x = 120
		modes.add_child(button)
		_modes.append(button)


func _process(_delta: float) -> void:
	# The panel stops above the screen's foot, scrolling what doesn't fit.
	var scroll: ScrollContainer = _panel.get_child(0)
	scroll.custom_minimum_size.y = minf(_rows.get_combined_minimum_size().y, get_viewport_rect().size.y - 150.0)
	var now := Time.get_ticks_msec() / 1000.0
	for line in _news.get_children():
		var age: float = now - line.get_meta("at")
		line.modulate.a = clampf((NEWS_SECONDS - age) / 3.0, 0.0, 1.0)
		if age > NEWS_SECONDS:
			line.queue_free()


## The nation played (info is SimHost.nation's), or watching when it's empty: its banner, name, and its purse, men
## and wars as readouts with their tooltips.
func set_player(info: Dictionary) -> void:
	_readouts.visible = not info.is_empty()
	if info.is_empty():
		_player.text = "Watching the world"
		_banner.texture = null
		_banner.visible = false
		return
	_banner.visible = true
	_banner.texture = Banners.of(info.number, 30)
	_player.text = info.name
	var balance: int = info.balance / 100
	_set_readout("treasury", _number(info.treasury / 100), _signed(balance), GREEN if balance >= 0 else RED,
		"Treasury: %s ducats\nThis month %s: tax %s, goods %s, buildings %s, regiments %s" % [_number(info.treasury / 100),
		_signed(balance), _number(info.tax / 100), _number((info.sold + info.minted) / 100),
		_signed((info.income - info.building_upkeep) / 100), _signed(-info.upkeep / 100)])
	_set_readout("manpower", _thousands(info.manpower), "/ %s" % _thousands(info.manpower_cap), Style.MUTED,
		"Manpower: %s men to call up, of %s at most" % [_number(info.manpower), _number(info.manpower_cap)])
	_set_readout("army", _thousands(info.men), "%d reg." % info.regiments, Style.MUTED,
		"%s men under arms in %d regiments" % [_number(info.men), info.regiments])
	var weary: int = info.exhaustion / 100
	_shown.weariness.box.visible = weary > 0
	_set_readout("weariness", "%d%%" % weary, "", Style.MUTED, "War weariness: %d%%" % weary)
	_wars = info.wars
	_war_button.visible = _wars.size() > 0
	_war_button.text = str(_wars.size())
	_war_button.tooltip_text = "At war: %d %s. Open the first" % [_wars.size(), "war" if _wars.size() == 1 else "wars"]


## A line of news at the foot of the screen, fading after a while: SimHost.take_messages' {text, icon, nation}, or
## plain text.
func add_news(item) -> void:
	var news: Dictionary = item if item is Dictionary else {"text": str(item), "icon": "", "nation": 0}
	var line := PanelContainer.new()
	line.add_theme_stylebox_override("panel", _tip_box())
	line.mouse_filter = Control.MOUSE_FILTER_IGNORE
	line.size_flags_horizontal = Control.SIZE_SHRINK_END
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 8)
	if news.nation:
		row.add_child(Banners.rect(news.nation, 18))
	if news.icon != "":
		row.add_child(Style.icon(news.icon, 18))
	row.add_child(Style.label(news.text, "body", 16))
	line.add_child(row)
	line.set_meta("at", Time.get_ticks_msec() / 1000.0)
	_news.add_child(line)
	while _news.get_child_count() > NEWS_LINES:
		var oldest := _news.get_child(0)
		_news.remove_child(oldest)
		oldest.queue_free()


func set_status(date: String, paused: bool, speed: int, speeds: int) -> void:
	_date.text = date
	_speed.text = "▮".repeat(speed + 1) + "▯".repeat(speeds - speed - 1)
	_set_icon(_pause, "play-button" if paused else "pause-button", Style.GOLD_BRIGHT)
	_pause.tooltip_text = "Play (space)" if paused else "Pause (space)"


## Shows which of the map's modes is on.
func set_mode(mode: WorldMap.Mode) -> void:
	for i in _modes.size():
		_modes[i].set_pressed_no_signal(i == mode)


func set_dev(text: String) -> void:
	_dev.text = text


## Shows `text` beside the pointer at `at` (its first line as a title, `nation`'s banner beside it), or hides the
## tooltip for "".
func show_tooltip(text: String, at: Vector2, nation := 0) -> void:
	_tooltip.visible = text != ""
	if text == "":
		return
	var lines := text.split("\n")
	if _tooltip.get_meta("text", "") != text:
		_tooltip.set_meta("text", text)
		for child in _tip_rows.get_children():
			_tip_rows.remove_child(child)
			child.queue_free()
		var head := HBoxContainer.new()
		head.add_theme_constant_override("separation", 8)
		if nation:
			head.add_child(Banners.rect(nation, 20))
		head.add_child(Style.label(lines[0], "title", 17))
		_tip_rows.add_child(head)
		for line in lines.slice(1):
			_tip_rows.add_child(Style.label(line, "body", 16))
		_tooltip.size = Vector2.ZERO
		_tooltip.reset_size()
	var size := get_viewport_rect().size
	_tooltip.position = (at + Vector2(18, 20)).min(size - _tooltip.size - Vector2(4, 4))


func hide_panel() -> void:
	_panel.visible = false


## Whether a menu of orders is open: the panel isn't redrawn under it.
func menu_open() -> bool:
	for menu in _menus:
		if is_instance_valid(menu) and menu.get_popup().visible:
			return true
	return false


## A nation's page: info is SimHost.nation's dictionary; names(n) gives a nation's name, county_name(c) a county's,
## war_name(w) a war's; player is the nation played (0 for none).
func show_nation(info: Dictionary, names: Callable, county_name: Callable, war_name: Callable, player: int) -> void:
	_clear()
	var n: int = info.number
	var subtitle := "A great power of 1483" if info.playable else "A lesser power"
	_header(n, info.name, subtitle if not info.overlord else "")
	if info.overlord:
		_rows.add_child(_nation_row(info.overlord, names, "Subject of"))
	if player == 0 and info.playable:
		_rows.add_child(_icon_button("Play this nation", "crown", play_pressed.emit.bind(n)))
	elif player == n:
		_rows.add_child(_icon_button("Stop playing and watch", "tired-eye", play_pressed.emit.bind(0)))
	elif player != 0:
		_rows.add_child(Style.section("Diplomacy"))
		var actions := _flow()
		var allied: bool = Array(info.allies).has(player)
		# War for a claim, the most populous first; or with none, at a price.
		var claims: PackedInt32Array = info.get("claims", PackedInt32Array())
		for c in claims.slice(0, 3):
			actions.add_child(_order_button("War for %s" % county_name.call(c), {"type": "declare_war", "target": n, "claim": c}, "crossed-swords"))
		var no_claim := _order_button("War without a claim", {"type": "declare_war", "target": n}, "crossed-swords")
		if not no_claim.disabled:
			no_claim.tooltip_text = "You start 15% weary of war, and the land you take angers its neighbors twice as much."
		actions.add_child(no_claim)
		if allied:
			actions.add_child(_order_button("Break alliance", {"type": "break_alliance", "with": n}, "shaking-hands"))
		else:
			actions.add_child(_order_button("Propose alliance", {"type": "propose_alliance", "with": n}, "shaking-hands"))
		if Array(info.access_to).has(player):
			actions.add_child(_order_button("Give up access", {"type": "cancel_access", "with": n}, "walking-boot"))
		elif not allied:
			actions.add_child(_order_button("Ask for military access", {"type": "request_access", "from": n}, "walking-boot"))
		if Array(info.access_from).has(player):
			actions.add_child(_order_button("Close your land to them", {"type": "cancel_access", "with": n}, "walking-boot"))
		_rows.add_child(actions)
		if claims.size():
			var names_of := []
			for c in claims.slice(0, 6):
				names_of.append(county_name.call(c))
			_rows.add_child(_wrapped("Your claims on its land: %s%s" % [", ".join(names_of), "…" if claims.size() > 6 else ""], "muted"))
		var anger: int = info.get("anger", 0)
		if anger >= 20:
			_rows.add_child(Style.bar(anger / 100.0, RED, "Its anger at your conquests: %d%%%s" % [anger, " — it joins any war you declare" if anger >= 100 else ""]))
	if player == n and info.fabricating:
		_rows.add_child(_wrapped("Fabricating a claim on %s until %s" % [county_name.call(info.fabricating), info.fabricated], "muted"))

	_rows.add_child(Style.section("Realm"))
	var realm := _flow()
	realm.add_child(Style.chip("castle", "%s counties" % _number(info.counties), "Counties it holds"))
	realm.add_child(Style.chip("village", "%s provinces" % _number(info.provinces), "Provinces it runs"))
	_rows.add_child(realm)
	_link_row("Capital", county_name.call(info.capital), county_pressed.emit.bind(info.capital), "crown")

	_rows.add_child(Style.section("Treasury"))
	var balance: int = info.balance / 100
	var purse := HBoxContainer.new()
	purse.add_theme_constant_override("separation", 10)
	purse.add_child(Style.icon("two-coins", 28))
	purse.add_child(Style.label("%s ducats" % _number(info.treasury / 100), "title", 20))
	var change := Style.label("%s a month" % _signed(balance), "body", 18)
	change.add_theme_color_override("font_color", GREEN if balance >= 0 else RED)
	purse.add_child(change)
	_rows.add_child(purse)
	var money := [["receive-money", "Tax", info.tax], ["coins", "Goods sold and coin minted", info.sold + info.minted],
		["hammer-nails", "Buildings' earnings less upkeep", info.income - info.building_upkeep]]
	if info.tribute_in or info.tribute_out:
		money.append(["pay-money", "Tribute", info.tribute_in - info.tribute_out])
	money.append(["rally-the-troops", "Regiments' upkeep", -info.upkeep])
	for m in money:
		_rows.add_child(_money_row(m[0], m[1], m[2]))

	_rows.add_child(Style.section("Army"))
	var army := _flow()
	army.add_child(Style.chip("rally-the-troops", _thousands(info.men), "%s men under arms" % _number(info.men)))
	army.add_child(Style.chip("knight-banner", "%d regiments" % info.regiments, "Regiments of 1,000 men"))
	if info.exhaustion > 0:
		army.add_child(Style.chip("tired-eye", "%d%%" % (info.exhaustion / 100), "War weariness", RED))
	_rows.add_child(army)
	var cap: int = maxi(info.manpower_cap, 1)
	_rows.add_child(Style.bar(float(info.manpower) / cap, Color(0.45, 0.62, 0.38), "Manpower %s of %s" % [_thousands(info.manpower), _thousands(info.manpower_cap)]))

	var wars: PackedInt32Array = info.wars
	if wars.size():
		_rows.add_child(Style.section("At war"))
		for w in wars:
			var row := HBoxContainer.new()
			row.add_theme_constant_override("separation", 8)
			row.add_child(Style.icon("crossed-swords", 20, RED))
			row.add_child(_link(war_name.call(w), war_pressed.emit.bind(w)))
			_rows.add_child(row)
	for group in [["Allies", info.allies], ["Subjects", info.subjects], ["Its armies may cross", info.access_from],
			["Lets armies cross its land", info.access_to]]:
		var list: PackedInt32Array = group[1]
		if list.size():
			_rows.add_child(Style.section(group[0]))
			for a in list:
				_rows.add_child(_nation_row(a, names))
	_panel.visible = true


## A war's page: war is SimHost.war's dictionary. If the player leads a side, the peace they'd offer: take and give
## are [county, name] lists of what can change hands, chosen the counties picked so far, value SimHost.peace_value's.
func show_war(war: Dictionary, names: Callable, player: int, take: Array, give: Array, chosen: Dictionary,
		subjugate: bool, value: Dictionary) -> void:
	_clear()
	_header(war.attackers[0], war.name, "Since %s" % war.start)
	var score: float = war.score
	var ours := 0
	if player != 0:
		ours = 1 if Array(war.attackers).has(player) else (-1 if Array(war.defenders).has(player) else 0)
	var shown := score * (ours if ours != 0 else 1)
	_rows.add_child(Style.bar((score + 100.0) / 200.0, ATTACKERS, "War score %s%%%s" % [_signed(roundi(shown)),
		" for you" if ours != 0 else " for the attackers"], DEFENDERS))
	var sides := HBoxContainer.new()
	sides.add_theme_constant_override("separation", 12)
	for side in [["Attackers", war.attackers, war.losses[0], ATTACKERS], ["Defenders", war.defenders, war.losses[1], DEFENDERS]]:
		var column := VBoxContainer.new()
		column.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		var heading := Style.label(side[0].to_upper(), "heading", 14)
		heading.add_theme_color_override("font_color", side[3].lightened(0.3))
		column.add_child(heading)
		column.add_child(Style.label("lost %s men" % _thousands(side[2]), "muted", 15))
		for n in side[1]:
			column.add_child(_nation_row(n, names))
		sides.add_child(column)
	_rows.add_child(sides)
	var leads: bool = ours != 0 and (war.attackers[0] == player or war.defenders[0] == player)
	if not leads:
		if ours != 0:
			_rows.add_child(Style.label("Your side's leader makes the peace.", "italic"))
		_panel.visible = true
		return
	_rows.add_child(Style.section("Peace"))
	for group in [["Take what you occupy", take], ["Give what they occupy", give]]:
		if group[1].is_empty():
			continue
		_rows.add_child(Style.label(group[0], "muted"))
		var boxes := _flow()
		for entry in group[1]:
			var box := CheckBox.new()
			box.text = entry[1]
			box.focus_mode = Control.FOCUS_NONE
			box.button_pressed = chosen.has(entry[0])
			box.toggled.connect(func(on: bool): peace_county_toggled.emit(entry[0], on))
			boxes.add_child(box)
		_rows.add_child(boxes)
	var enemy: int = war.defenders[0] if ours == 1 else war.attackers[0]
	var vassal := CheckBox.new()
	vassal.text = "Make %s your subject" % names.call(enemy)
	vassal.focus_mode = Control.FOCUS_NONE
	vassal.button_pressed = subjugate
	vassal.toggled.connect(func(on: bool): peace_subjugate_toggled.emit(on))
	_rows.add_child(vassal)
	if not value.is_empty():
		var accept: float = value.acceptance
		_rows.add_child(Style.bar(accept / 100.0, GREEN if accept >= 100.0 else RED,
			"Worth %d%% of the score · they'd give %d%%" % [roundi(value.cost), roundi(accept)]))
	var order := {"type": "make_peace", "war": war.id, "counties": PackedInt32Array(chosen.keys()), "subjugate": subjugate}
	_rows.add_child(_order_button("Offer peace", order, "dove"))
	_panel.visible = true


## An army's page: army is SimHost.army's dictionary; others are the [id, men] of its nation's other armies in the
## same county; mine whether the player commands it.
func show_army(army: Dictionary, names: Callable, county_name: Callable, others: Array, mine: bool) -> void:
	_clear()
	_header(army.owner, "Army of %s" % names.call(army.owner), "In battle" if army.battle else "")
	var chips := _flow()
	chips.add_child(Style.chip("rally-the-troops", _number(army.men), "Men"))
	chips.add_child(Style.chip("knight-banner", "%d regiments" % army.regiments, "Regiments of 1,000 men"))
	chips.add_child(Style.chip("walking-boot", "%d%% pace" % army.speed, "It marches at its slowest unit's pace"))
	_rows.add_child(chips)
	var morale: float = army.morale
	_rows.add_child(Style.bar(morale, GREEN if morale > 0.5 else RED, "Morale %d%%" % roundi(morale * 100.0)))
	_rows.add_child(Style.section("Regiments"))
	var units := _flow()
	for u in army.units:
		var card := PanelContainer.new()
		card.add_theme_stylebox_override("panel", Style.card())
		var row := HBoxContainer.new()
		row.add_theme_constant_override("separation", 6)
		row.add_child(Style.icon(u.icon, 24))
		row.add_child(Style.label("%d %s" % [u.regiments, u.name], "body", 16))
		card.add_child(row)
		units.add_child(card)
	_rows.add_child(units)
	_link_row("At", county_name.call(army.county), county_pressed.emit.bind(army.county), "castle")
	var path: PackedInt32Array = army.path
	if path.size():
		_link_row("Marching to", county_name.call(path[-1]), county_pressed.emit.bind(path[-1]), "walking-boot")
	if not mine:
		_panel.visible = true
		return
	var how := "Tap" if OS.has_feature("mobile") else "Right-click"
	_rows.add_child(Style.label("%s a county to march there." % how, "italic"))
	var actions := _flow()
	if path.size():
		actions.add_child(_order_button("Halt", {"type": "move_army", "army": army.id, "to": army.county}, "hand"))
	if army.regiments > 1:
		actions.add_child(_order_button("Split in two", {"type": "split_army", "army": army.id}, "split-arrows"))
	for other in others:
		actions.add_child(_order_button("Join the %s here" % _thousands(other[1]), {"type": "merge_armies", "into": army.id, "from": other[0]}, "knight-banner"))
	actions.add_child(_order_button("Disband", {"type": "disband_army", "army": army.id}, "camping-tent"))
	_rows.add_child(actions)
	_panel.visible = true


## A province's page, where its counties are run: province is SimHost.province's dictionary, views SimHost.county_views'
## for its counties, and county SimHost.county's for the one picked (number `selected`), which unfolds with its
## orders; player is the nation played (0 for none).
func show_province(province: Dictionary, views: Array, selected: int, county: Dictionary, names: Callable,
		player: int) -> void:
	_clear()
	var holder: int = county.holder
	var subtitle := ("Province of %s" % names.call(holder)) if holder else ("No state holds it" + (": the land of the %s" % county.people if county.people else ""))
	_header(holder, province.get("name", county.name), subtitle)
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
	var chips := _flow()
	chips.add_child(Style.chip("person", _thousands(people), "%s people" % _number(people)))
	chips.add_child(Style.chip("castle", "%d" % views.size(), "%d counties" % views.size()))
	if holder:
		chips.add_child(Style.chip("receive-money", "%s / month" % _number(tax / 100), "Tax a month, for its holder"))
		chips.add_child(Style.chip("backup", _thousands(men), "Men it gives at most"))
	chips.add_child(Style.chip("stone-wall", "%d walled" % walled, "Counties with walls"))
	_rows.add_child(chips)
	if whole.size():
		_rows.add_child(_wrapped("For the whole province: %s" % ", ".join(whole), "muted"))
	var mine: bool = player != 0 and holder == player
	# The capital first, then the most populous.
	var capital: int = province.get("capital", 0)
	views = views.duplicate()
	views.sort_custom(func(a, b):
		if (a.number == capital) != (b.number == capital):
			return a.number == capital
		return a.pop > b.pop)
	for v in views:
		var open: bool = v.number == selected
		var card := PanelContainer.new()
		card.add_theme_stylebox_override("panel", Style.card(open))
		var inside := VBoxContainer.new()
		inside.add_theme_constant_override("separation", 6)
		card.add_child(inside)
		_county_card(inside, v, open, v.number == capital, mine)
		if open:
			_county_status(inside, county, names, player, selected)
		_rows.add_child(card)
	_panel.visible = true


## A county's card: a line to pick it with its people, harbor, walls and resources; its slots as tiles; and, when
## it's the one picked, its land, output and orders (mine: the player holds it).
func _county_card(inside: VBoxContainer, v: Dictionary, open: bool, capital: bool, mine: bool) -> void:
	var head := HBoxContainer.new()
	head.add_theme_constant_override("separation", 6)
	if capital:
		head.add_child(Style.icon("crown", 18, Style.GOLD_BRIGHT, "The province's capital"))
	var link := _link(v.name, county_pressed.emit.bind(v.number))
	link.add_theme_font_override("font", Style.title_font)
	link.add_theme_font_size_override("font_size", 19 if open else 17)
	if open:
		link.add_theme_color_override("font_color", Style.GOLD_BRIGHT)
	head.add_child(link)
	head.add_child(Style.label(_thousands(v.pop) if v.pop >= 1000 else str(v.pop), "muted", 15))
	if v.port:
		head.add_child(Style.icon("anchor", 16, Style.MUTED, "A harbor on the sea"))
	for i in v.walls:
		head.add_child(Style.icon("stone-wall", 15, Style.GOLD, "%s, %s men holding them" % [WALLS[v.walls], _number(v.garrison)]))
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	head.add_child(spacer)
	for r in v.resources.slice(0, 4):
		head.add_child(Style.icon(r.icon, 20, Style.GOLD, "%s %s" % [r.name, "●".repeat(r.richness)]))
	inside.add_child(head)

	# The slots: what's built, what's under way, and room for more; walls take none.
	# The Build menu belongs to the picked county's card; a free slot on another card picks that county.
	var build := _build_menu(v) if mine and open else null
	var tiles := _flow(4)
	for b in v.buildings:
		if b.level == 0 and not b.province:
			tiles.add_child(_tile(b.icon, b.name, 1.0))
	if not v.building.is_empty():
		var done: float = 1.0 - float(v.building.days) / maxf(v.building.total, 1)
		tiles.add_child(_tile("", "Building %s: %d of %d days left" % [v.building.name, v.building.days, v.building.total], done, _icon_of_option(v, v.building.name)))
	for i in maxi(v.slots - v.used, 0):
		tiles.add_child(_empty_tile(build, v.number if mine else 0))
	inside.add_child(tiles)
	if not v.training.is_empty():
		var done: float = 1.0 - float(v.training.days) / maxf(v.training.total, 1)
		inside.add_child(Style.bar(done, Style.GOLD, "Training %d %s: %d days left" % [v.training.count, v.training.name.to_lower(), v.training.days]))
	if not open:
		return
	var chips := _flow()
	var grown: int = v.pop - v.pop_1483
	chips.add_child(Style.chip("person", _number(v.pop), "%s people%s" % [_number(v.pop), " (%s since 1483)" % _signed(grown) if grown != 0 else ""]))
	chips.add_child(Style.chip("hammer-nails", "%d / %d slots" % [v.used, v.slots], "Slots built of its slots"))
	if v.tax or v.manpower:
		chips.add_child(Style.chip("receive-money", "%s / month" % _number(v.tax / 100), "Tax a month"))
		chips.add_child(Style.chip("backup", _thousands(v.manpower), "Men it gives at most"))
	inside.add_child(chips)
	if v.resources.size():
		var parts := []
		for r in v.resources:
			parts.append("%s %s" % [r.name, "●".repeat(r.richness)])
		inside.add_child(_wrapped("Its land: " + " · ".join(parts)))
	if v.output.size():
		var parts := []
		for o in v.output:
			parts.append("%d %s" % [o.amount, o.name.to_lower()])
		inside.add_child(_wrapped("Makes %s a month" % ", ".join(parts), "muted"))
	if not mine:
		return
	var actions := _flow()
	actions.add_child(build)
	var train := []
	for u in v.units:
		for count in ([1] if v.train_limit == 1 else [1, v.train_limit]):
			var order := {"type": "train", "county": v.number, "unit": u.unit, "count": count}
			var text := "%d %s · %s ducats · %d days" % [count, u.name, _number(count * u.cost / 100), u.days]
			train.append([text, u.icon, order, u.problem if count == 1 else check.call(order)])
	actions.add_child(_menu("Train", "rally-the-troops", train))
	if not v.building.is_empty():
		actions.add_child(_order_button("Stop building", {"type": "cancel_build", "county": v.number}, "hand"))
	inside.add_child(actions)


## The picked county's place in the war and the world: who occupies or besieges it, a claim to make, its landmarks.
func _county_status(inside: VBoxContainer, county: Dictionary, names: Callable, player: int, selected: int) -> void:
	if county.occupier:
		inside.add_child(_nation_row(county.occupier, names, "Occupied by"))
	var siege: Dictionary = county.siege
	if not siege.is_empty():
		inside.add_child(Style.bar(float(siege.days) / maxf(siege.need, 1), RED, "Besieged by %s: %d of %d days" % [names.call(siege.by), siege.days, siege.need]))
	if player != 0 and county.holder != 0 and county.holder != player:
		inside.add_child(_order_button("Fabricate a claim · 100 ducats, a year", {"type": "fabricate_claim", "county": selected}, "scales"))
	var landmarks: PackedStringArray = county.landmarks
	if landmarks.size():
		inside.add_child(_wrapped("Landmarks: " + ", ".join(landmarks), "italic"))


## A peace offered to the player (SimHost.take_offers' dictionary), in a framed box at the top of the screen until
## answered: accepting gives the order that makes it.
func show_offer(offer: Dictionary, names: Callable, county_name: Callable) -> void:
	if _offer:
		_offer.queue_free()
	_offer = PanelContainer.new()
	_offer.add_theme_stylebox_override("panel", Style.frame())
	_offer.set_anchors_preset(Control.PRESET_CENTER_TOP)
	_offer.grow_horizontal = Control.GROW_DIRECTION_BOTH
	_offer.position.y = 72
	var box := VBoxContainer.new()
	box.add_theme_constant_override("separation", 10)
	_offer.add_child(box)
	var head := HBoxContainer.new()
	head.add_theme_constant_override("separation", 12)
	head.add_child(Banners.rect(offer.from, 36))
	head.add_child(Style.label("%s offers peace" % names.call(offer.from), "title", 21))
	box.add_child(head)
	var lines := []
	for part in [["You would take", offer.take], ["You would give", offer.give]]:
		if part[1].size():
			var list := []
			for c in part[1]:
				list.append(county_name.call(c))
			lines.append("%s %s." % [part[0], ", ".join(list)])
	if lines.is_empty():
		lines.append("Neither side gives anything: a white peace.")
	var text := Style.label("\n".join(lines))
	text.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	text.custom_minimum_size.x = 440
	box.add_child(text)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 8)
	row.alignment = BoxContainer.ALIGNMENT_END
	var close := func():
		_offer.queue_free()
		_offer = null
	row.add_child(_icon_button("Accept", "dove", func():
		order_given.emit({"type": "make_peace", "war": offer.war, "counties": offer.counties, "subjugate": false})
		close.call()))
	row.add_child(_icon_button("Refuse", "crossed-swords", close))
	box.add_child(row)
	add_child(_offer)


## The page's head: the nation's banner, a title, a subtitle, and the close button.
func _header(nation: int, title: String, subtitle: String) -> void:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 12)
	if nation > 0:
		row.add_child(Banners.rect(nation, 40))
	var words := VBoxContainer.new()
	words.add_theme_constant_override("separation", 0)
	words.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var name := Style.label(title, "title", 23)
	name.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	words.add_child(name)
	if subtitle != "":
		words.add_child(Style.label(subtitle, "muted", 15))
	row.add_child(words)
	var close := _button("×", func(): close_pressed.emit())
	close.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	row.add_child(close)
	_rows.add_child(row)


## A nation's line: its small banner and its name as a link, after `what` ("Subject of").
func _nation_row(n: int, names: Callable, what := "") -> HBoxContainer:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 8)
	if what != "":
		row.add_child(Style.label(what, "muted"))
	row.add_child(Banners.rect(n, 20))
	row.add_child(_link(names.call(n), nation_pressed.emit.bind(n)))
	return row


## A line of the treasury: a symbol, what it is, and its amount a month in green or red.
func _money_row(icon: String, what: String, amount: int) -> HBoxContainer:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 8)
	row.add_child(Style.icon(icon, 18, Style.MUTED))
	var words := Style.label(what, "muted", 16)
	words.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	row.add_child(words)
	var value := Style.label(_signed(amount / 100), "body", 16)
	value.add_theme_color_override("font_color", GREEN if amount > 0 else (RED if amount < 0 else Style.MUTED))
	row.add_child(value)
	return row


## A built slot (`done` 1) or one under way (its share done), with its building's symbol and name on hover.
func _tile(icon: String, tip: String, done: float, under_way_icon := "") -> Control:
	var box := PanelContainer.new()
	var style := StyleBoxFlat.new()
	style.bg_color = Color(0.05, 0.07, 0.11, 0.95)
	style.border_color = Color(Style.GOLD, 0.75 if done >= 1.0 else 0.4)
	style.set_border_width_all(1)
	style.set_corner_radius_all(4)
	style.set_content_margin_all(4)
	box.add_theme_stylebox_override("panel", style)
	box.custom_minimum_size = Vector2(40, 40)
	box.tooltip_text = tip
	var stack := VBoxContainer.new()
	stack.add_theme_constant_override("separation", 1)
	stack.mouse_filter = Control.MOUSE_FILTER_IGNORE
	var picture := Style.icon(icon if icon != "" else under_way_icon, 26, Style.GOLD if done >= 1.0 else Color(Style.GOLD, 0.5))
	picture.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
	picture.mouse_filter = Control.MOUSE_FILTER_IGNORE
	stack.add_child(picture)
	if done < 1.0:
		var bar := Style.bar(done, Style.GOLD_BRIGHT)
		bar.custom_minimum_size = Vector2(28, 4)
		bar.mouse_filter = Control.MOUSE_FILTER_IGNORE
		stack.add_child(bar)
	box.add_child(stack)
	return box


## A free slot: for the player, a button that opens the Build menu, or picks its county (`county`) to show one.
func _empty_tile(build: MenuButton, county: int) -> Control:
	var button := Button.new()
	button.custom_minimum_size = Vector2(40, 40)
	button.focus_mode = Control.FOCUS_NONE
	var style := StyleBoxFlat.new()
	style.bg_color = Color(0.03, 0.04, 0.07, 0.5)
	style.border_color = Color(Style.GOLD, 0.25)
	style.set_border_width_all(1)
	style.set_corner_radius_all(4)
	for state in ["normal", "disabled", "focus"]:
		button.add_theme_stylebox_override(state, style)
	var lit := style.duplicate() as StyleBoxFlat
	lit.border_color = Style.GOLD_BRIGHT
	lit.bg_color = Color(0.14, 0.12, 0.08, 0.8)
	button.add_theme_stylebox_override("hover", lit)
	button.add_theme_stylebox_override("pressed", lit)
	if build:
		button.text = "+"
		button.tooltip_text = "A free slot: build here"
		button.pressed.connect(func():
			build.show_popup())
	elif county:
		button.text = "+"
		button.tooltip_text = "A free slot: pick this county to build"
		button.pressed.connect(county_pressed.emit.bind(county))
	else:
		button.disabled = true
		button.tooltip_text = "A free slot"
	return button


## The Build menu of a county: what its land allows, greyed with the reason where it can't be built now.
func _build_menu(v: Dictionary) -> MenuButton:
	var items := []
	for o in v.options:
		var text := "%s · %s ducats · %d days" % [o.name, _number(o.cost / 100), o.days]
		items.append([text, o.icon, {"type": "build", "county": v.number, "building": o.building}, o.problem])
	return _menu("Build", "hammer-nails", items)


## The symbol of the building of this name among a county's options, for the one under way.
static func _icon_of_option(v: Dictionary, name: String) -> String:
	for o in v.options:
		if o.name == name:
			return o.icon
	return "hammer-nails"


## A menu of orders: items are [text, icon, order, problem]; one with a problem is greyed, the problem after it.
func _menu(text: String, icon: String, items: Array) -> MenuButton:
	var menu := MenuButton.new()
	menu.text = text + " ▾"
	menu.flat = false
	menu.focus_mode = Control.FOCUS_NONE
	menu.custom_minimum_size = Vector2(104, 34)
	_set_icon(menu, icon, Style.GOLD)
	var popup := menu.get_popup()
	popup.add_theme_font_size_override("font_size", 17)
	for i in items.size():
		var item: Array = items[i]
		var problem: String = item[3]
		var label: String = item[0] if problem == "" else "%s — %s" % [item[0], problem]
		var path := "res://ui/icons/%s.svg" % item[1]
		if ResourceLoader.exists(path):
			popup.add_icon_item(load(path), label, i)
			popup.set_item_icon_max_width(i, 20)
			popup.set_item_icon_modulate(i, Style.GOLD)
		else:
			popup.add_item(label, i)
		popup.set_item_disabled(i, problem != "")
	popup.id_pressed.connect(func(id: int): order_given.emit(items[id][2]))
	menu.disabled = items.is_empty()
	_menus.append(menu)
	return menu


## A top-bar readout: a symbol, a value and its change.
func _readout(icon: String) -> Dictionary:
	var box := HBoxContainer.new()
	box.add_theme_constant_override("separation", 5)
	box.mouse_filter = Control.MOUSE_FILTER_PASS
	box.add_child(Style.icon(icon, 22))
	var value := Style.label("", "body", 18)
	value.mouse_filter = Control.MOUSE_FILTER_IGNORE
	box.add_child(value)
	var change := Style.label("", "body", 15)
	change.mouse_filter = Control.MOUSE_FILTER_IGNORE
	box.add_child(change)
	_readouts.add_child(box)
	return {"box": box, "value": value, "change": change}


func _set_readout(name: String, value: String, change: String, tint: Color, tip: String) -> void:
	var r: Dictionary = _shown[name]
	r.value.text = value
	r.change.text = change
	r.change.add_theme_color_override("font_color", tint)
	r.box.tooltip_text = tip


func _clear() -> void:
	for child in _rows.get_children():
		child.queue_free()
	_menus.clear()


func _flow(gap := 6) -> HFlowContainer:
	var flow := HFlowContainer.new()
	flow.add_theme_constant_override("h_separation", gap)
	flow.add_theme_constant_override("v_separation", gap)
	return flow


func _link_row(what: String, name: String, pressed: Callable, icon := "") -> void:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 8)
	if icon != "":
		row.add_child(Style.icon(icon, 18, Style.MUTED))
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
	link.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	link.pressed.connect(pressed)
	return link


func _wrapped(text: String, style := "body") -> Label:
	var label := Style.label(text, style)
	label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	return label


## A button that gives an order, with a symbol, greyed out with the reason when it can't be given now.
func _order_button(text: String, order: Dictionary, icon := "") -> Button:
	var button := _icon_button(text, icon, func(): order_given.emit(order))
	var problem: String = check.call(order)
	if problem != "":
		button.disabled = true
		button.tooltip_text = problem[0].to_upper() + problem.substr(1)
	return button


func _icon_button(text: String, icon: String, pressed: Callable) -> Button:
	var button := _button(text, pressed)
	if icon != "":
		_set_icon(button, icon, Style.GOLD)
	return button


func _button(text: String, pressed: Callable) -> Button:
	var button := Button.new()
	button.text = text
	button.custom_minimum_size = Vector2(40, 34)
	button.focus_mode = Control.FOCUS_NONE
	button.pressed.connect(pressed)
	return button


## Gives a button a game-icons.net symbol before its text, tinted.
func _set_icon(button: Button, icon: String, tint: Color) -> void:
	var path := "res://ui/icons/%s.svg" % icon
	if not ResourceLoader.exists(path):
		return
	button.icon = load(path)
	button.add_theme_constant_override("icon_max_width", 20)
	for state in ["icon_normal_color", "icon_hover_color", "icon_pressed_color", "icon_hover_pressed_color", "icon_focus_color"]:
		button.add_theme_color_override(state, tint)
	button.add_theme_color_override("icon_disabled_color", Color(tint, 0.35))


func _bar_box() -> StyleBoxFlat:
	var box := StyleBoxFlat.new()
	box.bg_color = Color(0.05, 0.075, 0.12, 0.96)
	box.border_color = Style.GOLD
	box.border_width_bottom = 2
	box.content_margin_left = 14
	box.content_margin_right = 14
	box.content_margin_top = 7
	box.content_margin_bottom = 7
	box.shadow_color = Color(0, 0, 0, 0.4)
	box.shadow_size = 6
	return box


func _tip_box() -> StyleBoxFlat:
	var box := Style.panel(Color(Style.PANEL, 0.94), 1)
	box.content_margin_left = 10
	box.content_margin_right = 10
	box.content_margin_top = 5
	box.content_margin_bottom = 5
	return box


static func _signed(n: int) -> String:
	return ("+" if n > 0 else "") + _number(n)


static func _thousands(men: int) -> String:
	return "%.1fk" % (men / 1000.0) if men < 100000 else "%dk" % (men / 1000)


static func _number(n: int) -> String:
	var digits := str(absi(n))
	var out := ""
	while digits.length() > 3:
		out = "," + digits.right(3) + out
		digits = digits.left(digits.length() - 3)
	return ("-" if n < 0 else "") + digits + out
