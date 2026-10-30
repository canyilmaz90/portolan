class_name Hud
extends Control
## The interface over the map: a top bar (the player's nation and purse, the date, pause and speed), a side panel for
## what's selected (a nation, a war, an army, or a province and one of its counties), a tooltip for what's under the
## pointer, the news at the bottom left, the map's modes at the bottom right, and, for development, frame times. It
## shows what main.gd hands it and says what was pressed or ordered; it holds no game state. `check` says why an order
## can't be given now ("" if it can), so buttons grey out with the reason.

signal pause_pressed
signal speed_pressed(step: int)
signal nation_pressed(nation: int)
signal county_pressed(county: int)
signal town_pressed(town: int)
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

const PANEL_WIDTH := 380.0
## News lines kept, and how long each shows (seconds).
const NEWS_LINES := 6
const NEWS_SECONDS := 14.0
## The map's modes in WorldMap.Mode's order: name, key, what it shows.
const MODES := [
	["Terrain", "1", "The land as it lies, with each realm's border in its colors"],
	["Political", "2", "Each realm's land in its color"],
	["Portolan", "3", "A sea chart of the age"],
	["Resources", "4", "What each county's land yields, and each town's chief good"],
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
var _purse: Label
var _news: VBoxContainer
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
	_swatch = ColorRect.new()
	_swatch.custom_minimum_size = Vector2(22, 22)
	_swatch.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	row.add_child(_swatch)
	_player = Style.label("", "title", 20)
	row.add_child(_player)
	_purse = Style.label("", "body", 17)
	_purse.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	row.add_child(_purse)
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
	_news = VBoxContainer.new()
	_news.add_theme_constant_override("separation", 3)
	_news.set_anchors_preset(Control.PRESET_BOTTOM_LEFT)
	_news.grow_vertical = Control.GROW_DIRECTION_BEGIN
	_news.position += Vector2(14, -14)
	_news.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(_news)


func _process(_delta: float) -> void:
	# The panel stops above the screen's foot, scrolling what doesn't fit.
	var scroll: ScrollContainer = _panel.get_child(0)
	scroll.custom_minimum_size.y = minf(_rows.get_combined_minimum_size().y, get_viewport_rect().size.y - 140.0)
	var now := Time.get_ticks_msec() / 1000.0
	for line in _news.get_children():
		var age: float = now - line.get_meta("at")
		line.modulate.a = clampf((NEWS_SECONDS - age) / 3.0, 0.0, 1.0)
		if age > NEWS_SECONDS:
			line.queue_free()


## The nation played (info is SimHost.nation's), or watching when it's empty.
func set_player(info: Dictionary) -> void:
	if info.is_empty():
		_player.text = "Watching the world"
		_swatch.color = Style.MUTED
		_purse.text = ""
		return
	_player.text = info.name
	_swatch.color = info.color
	_purse.text = "   %s ducats (%s a month)  ·  %s men, %s to call up%s" % [
		_number(info.treasury / 100), _signed(info.balance / 100), _thousands(info.men), _thousands(info.manpower),
		"  ·  at war" if info.wars.size() else ""]


## A line of news at the foot of the screen, fading after a while.
func add_news(text: String) -> void:
	var line := PanelContainer.new()
	line.add_theme_stylebox_override("panel", _tip_box())
	line.mouse_filter = Control.MOUSE_FILTER_IGNORE
	line.add_child(Style.label(text, "body", 16))
	line.set_meta("at", Time.get_ticks_msec() / 1000.0)
	_news.add_child(line)
	while _news.get_child_count() > NEWS_LINES:
		var oldest := _news.get_child(0)
		_news.remove_child(oldest)
		oldest.queue_free()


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


## A nation's page: info is SimHost.nation's dictionary; names(n) gives a nation's name, county_name(c) a county's,
## war_name(w) a war's; player is the nation played (0 for none).
func show_nation(info: Dictionary, names: Callable, county_name: Callable, war_name: Callable, player: int) -> void:
	_clear()
	_title(info.name, info.color)
	var n: int = info.number
	if info.overlord:
		_link_row("Subject of", names.call(info.overlord), nation_pressed.emit.bind(info.overlord))
	_rows.add_child(Style.label("A great power of 1483" if info.playable else "A lesser power", "muted"))
	if player == 0 and info.playable:
		_rows.add_child(_button("Play this nation", play_pressed.emit.bind(n)))
	elif player == n:
		_rows.add_child(_button("Stop playing and watch", play_pressed.emit.bind(0)))
	elif player != 0:
		var actions := HFlowContainer.new()
		actions.add_theme_constant_override("h_separation", 6)
		actions.add_theme_constant_override("v_separation", 6)
		var allied: bool = Array(info.allies).has(player)
		# War for a claim, the most populous first; or with none, at a price.
		var claims: PackedInt32Array = info.get("claims", PackedInt32Array())
		for c in claims.slice(0, 3):
			actions.add_child(_order_button("Declare war for %s" % county_name.call(c), {"type": "declare_war", "target": n, "claim": c}))
		var no_claim := _order_button("Declare war without a claim", {"type": "declare_war", "target": n})
		if not no_claim.disabled:
			no_claim.tooltip_text = "You start 15% weary of war, and the land you take angers its neighbors twice as much."
		actions.add_child(no_claim)
		if allied:
			actions.add_child(_order_button("Break alliance", {"type": "break_alliance", "with": n}))
		else:
			actions.add_child(_order_button("Propose alliance", {"type": "propose_alliance", "with": n}))
		if Array(info.access_to).has(player):
			actions.add_child(_order_button("Give up access", {"type": "cancel_access", "with": n}))
		elif not allied:
			actions.add_child(_order_button("Ask for military access", {"type": "request_access", "from": n}))
		if Array(info.access_from).has(player):
			actions.add_child(_order_button("Close your land to them", {"type": "cancel_access", "with": n}))
		_rows.add_child(actions)
	if player != 0 and player != n:
		var claims: PackedInt32Array = info.get("claims", PackedInt32Array())
		if claims.size():
			var names_of := []
			for c in claims.slice(0, 6):
				names_of.append(county_name.call(c))
			var line := Style.label("Your claims on its land: %s%s" % [", ".join(names_of), "…" if claims.size() > 6 else ""], "muted")
			line.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			_rows.add_child(line)
		var anger: int = info.get("anger", 0)
		if anger >= 20:
			_rows.add_child(Style.label("Its anger at your conquests: %d%%%s" % [anger, " — it joins any war you declare" if anger >= 100 else ""], "muted"))
	if player == n and info.fabricating:
		_rows.add_child(Style.label("Fabricating a claim on %s until %s" % [county_name.call(info.fabricating), info.fabricated], "muted"))
	_rows.add_child(HSeparator.new())
	_rows.add_child(Style.label("%s counties in %s provinces" % [_number(info.counties), _number(info.provinces)]))
	_link_row("Capital", county_name.call(info.capital), county_pressed.emit.bind(info.capital))
	_rows.add_child(Style.label("Treasury %s ducats, %s a month" % [_number(info.treasury / 100), _signed(info.balance / 100)]))
	_rows.add_child(Style.label("  tax %s%s, goods %s, buildings %s" % [_number(info.tax / 100),
		(", tribute %s" % _signed((info.tribute_in - info.tribute_out) / 100)) if info.tribute_in or info.tribute_out else "",
		_number((info.sold + info.minted) / 100), _signed((info.income - info.building_upkeep) / 100)], "muted"))
	_rows.add_child(Style.label("  regiments' upkeep %s" % _number(info.upkeep / 100), "muted"))
	_rows.add_child(Style.label("%s men in %d regiments; %s of %s to call up" % [
		_thousands(info.men), info.regiments, _thousands(info.manpower), _thousands(info.manpower_cap)]))
	if info.exhaustion > 0:
		_rows.add_child(Style.label("War weariness %d%%" % (info.exhaustion / 100), "muted"))
	var wars: PackedInt32Array = info.wars
	if wars.size():
		_rows.add_child(Style.label("At war", "heading"))
		for w in wars:
			_rows.add_child(_link(war_name.call(w), war_pressed.emit.bind(w)))
	var allies: PackedInt32Array = info.allies
	if allies.size():
		_rows.add_child(Style.label("Allies", "heading"))
		for a in allies:
			_rows.add_child(_link(names.call(a), nation_pressed.emit.bind(a)))
	for group in [["Its armies may cross", info.access_from], ["Lets armies cross its land", info.access_to]]:
		if group[1].size():
			_rows.add_child(Style.label(group[0], "heading"))
			for a in group[1]:
				_rows.add_child(_link(names.call(a), nation_pressed.emit.bind(a)))
	var subjects: PackedInt32Array = info.subjects
	if subjects.size():
		_rows.add_child(Style.label("Subjects", "heading"))
		for s in subjects:
			_rows.add_child(_link(names.call(s), nation_pressed.emit.bind(s)))
	_panel.visible = true


## A war's page: war is SimHost.war's dictionary. If the player leads a side, the peace they'd offer: take and give
## are [county, name] lists of what can change hands, chosen the counties picked so far, value SimHost.peace_value's.
func show_war(war: Dictionary, names: Callable, player: int, take: Array, give: Array, chosen: Dictionary,
		subjugate: bool, value: Dictionary) -> void:
	_clear()
	_title(war.name, null)
	_rows.add_child(Style.label("Since %s" % war.start, "muted"))
	var score: float = war.score
	var ours := 0
	if player != 0:
		ours = 1 if Array(war.attackers).has(player) else (-1 if Array(war.defenders).has(player) else 0)
	var shown := score * (ours if ours != 0 else 1)
	_rows.add_child(Style.label("War score %s%%%s" % [_signed(roundi(shown)), " for you" if ours != 0 else " for the attackers"], "title", 18))
	for side in [["Attackers", war.attackers, war.losses[0]], ["Defenders", war.defenders, war.losses[1]]]:
		_rows.add_child(Style.label("%s · lost %s men" % [side[0], _thousands(side[2])], "heading"))
		for n in side[1]:
			_rows.add_child(_link(names.call(n), nation_pressed.emit.bind(n)))
	var leads: bool = ours != 0 and (war.attackers[0] == player or war.defenders[0] == player)
	if not leads:
		if ours != 0:
			_rows.add_child(Style.label("Your side's leader makes the peace.", "italic"))
		_panel.visible = true
		return
	_rows.add_child(HSeparator.new())
	_rows.add_child(Style.label("Peace", "heading"))
	for group in [["Take what you occupy", take], ["Give what they occupy", give]]:
		if group[1].is_empty():
			continue
		_rows.add_child(Style.label(group[0], "muted"))
		for entry in group[1]:
			var box := CheckBox.new()
			box.text = entry[1]
			box.focus_mode = Control.FOCUS_NONE
			box.button_pressed = chosen.has(entry[0])
			box.toggled.connect(func(on: bool): peace_county_toggled.emit(entry[0], on))
			_rows.add_child(box)
	var enemy: int = war.defenders[0] if ours == 1 else war.attackers[0]
	var vassal := CheckBox.new()
	vassal.text = "Make %s your subject" % names.call(enemy)
	vassal.focus_mode = Control.FOCUS_NONE
	vassal.button_pressed = subjugate
	vassal.toggled.connect(func(on: bool): peace_subjugate_toggled.emit(on))
	_rows.add_child(vassal)
	if not value.is_empty():
		_rows.add_child(Style.label("The terms are worth %d%%; they'd give %d%%" % [roundi(value.cost), roundi(value.acceptance)]))
	var order := {"type": "make_peace", "war": war.id, "counties": PackedInt32Array(chosen.keys()), "subjugate": subjugate}
	_rows.add_child(_order_button("Offer peace", order))
	_panel.visible = true


## An army's page: army is SimHost.army's dictionary; others are the [id, men] of its nation's other armies in the
## same county; mine whether the player commands it.
func show_army(army: Dictionary, names: Callable, county_name: Callable, others: Array, mine: bool) -> void:
	_clear()
	_title("Army of %s" % names.call(army.owner), null)
	_link_row("Of", names.call(army.owner), nation_pressed.emit.bind(army.owner))
	_rows.add_child(Style.label("%s men in %d regiments" % [_number(army.men), army.regiments]))
	for u in army.units:
		_rows.add_child(_icon_row(u.icon, "%d %s" % [u.regiments, u.name]))
	_rows.add_child(Style.label("Morale %d%% · marches at %d%% pace" % [roundi(army.morale * 100.0), army.speed], "muted"))
	_link_row("At", county_name.call(army.county), county_pressed.emit.bind(army.county))
	var path: PackedInt32Array = army.path
	if path.size():
		_link_row("Marching to", county_name.call(path[-1]), county_pressed.emit.bind(path[-1]))
	if army.battle:
		_rows.add_child(Style.label("In battle", "heading"))
	if not mine:
		_panel.visible = true
		return
	var how := "Tap" if OS.has_feature("mobile") else "Right-click"
	_rows.add_child(Style.label("%s a county to march there." % how, "italic"))
	var actions := HFlowContainer.new()
	actions.add_theme_constant_override("h_separation", 6)
	actions.add_theme_constant_override("v_separation", 6)
	if path.size():
		actions.add_child(_order_button("Halt", {"type": "move_army", "army": army.id, "to": army.county}))
	if army.regiments > 1:
		actions.add_child(_order_button("Split in two", {"type": "split_army", "army": army.id}))
	for other in others:
		actions.add_child(_order_button("Join the %s here" % _thousands(other[1]), {"type": "merge_armies", "into": army.id, "from": other[0]}))
	actions.add_child(_order_button("Disband", {"type": "disband_army", "army": army.id}))
	_rows.add_child(actions)
	_panel.visible = true


## A province's page with one of its counties (number `selected`): province and county are SimHost's dictionaries;
## player is the nation played (0 for none), who is pointed to its towns to build and train.
func show_province(province: Dictionary, selected: int, county: Dictionary, names: Callable, county_name: Callable,
		player: int) -> void:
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
	if county.occupier:
		_link_row("Occupied by", names.call(county.occupier), nation_pressed.emit.bind(county.occupier))
	var siege: Dictionary = county.siege
	if not siege.is_empty():
		_rows.add_child(Style.label("Besieged by %s: %d of %d days" % [names.call(siege.by), siege.days, siege.need]))
	if player != 0 and county.holder == player:
		_rows.add_child(Style.label("Pick a town to build or train regiments there.", "italic"))
	elif player != 0 and county.holder != 0:
		_rows.add_child(_order_button("Fabricate a claim · 100 ducats, a year", {"type": "fabricate_claim", "county": selected}))
	var towns: Array = county.towns
	if towns.size():
		_rows.add_child(Style.label("Towns", "heading"))
		for town in towns:
			_rows.add_child(_link("%s  ·  %s%s" % [town.name, _number(town.pop), "  ⚓" if town.port else ""],
				town_pressed.emit.bind(town.number)))
	var landmarks: PackedStringArray = county.landmarks
	if landmarks.size():
		_rows.add_child(Style.label("Landmarks", "heading"))
		for l in landmarks:
			_rows.add_child(Style.label(l, "italic"))
	_panel.visible = true


const WALLS := ["No walls", "Town walls", "Stone walls", "A citadel"]

var _offer: PanelContainer


## A peace offered to the player (SimHost.take_offers' dictionary), in a box at the top of the screen until answered:
## accepting gives the order that makes it.
func show_offer(offer: Dictionary, names: Callable, county_name: Callable) -> void:
	if _offer:
		_offer.queue_free()
	_offer = PanelContainer.new()
	_offer.add_theme_stylebox_override("panel", _tip_box())
	_offer.set_anchors_preset(Control.PRESET_CENTER_TOP)
	_offer.grow_horizontal = Control.GROW_DIRECTION_BOTH
	_offer.position.y = 70
	var box := VBoxContainer.new()
	box.add_theme_constant_override("separation", 8)
	_offer.add_child(box)
	box.add_child(Style.label("%s offers peace" % names.call(offer.from), "title", 20))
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
	text.custom_minimum_size.x = 420
	box.add_child(text)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 8)
	row.alignment = BoxContainer.ALIGNMENT_END
	var close := func():
		_offer.queue_free()
		_offer = null
	row.add_child(_button("Accept", func():
		order_given.emit({"type": "make_peace", "war": offer.war, "counties": offer.counties, "subjugate": false})
		close.call()))
	row.add_child(_button("Refuse", close))
	box.add_child(row)
	add_child(_offer)


## A row with a game-icons.net symbol (ui/icons/<name>.svg) before its text.
func _icon_row(icon: String, text: String) -> HBoxContainer:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 8)
	var path := "res://ui/icons/%s.svg" % icon
	if ResourceLoader.exists(path):
		var picture := TextureRect.new()
		picture.texture = load(path)
		picture.custom_minimum_size = Vector2(22, 22)
		picture.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
		picture.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
		picture.modulate = Style.GOLD
		row.add_child(picture)
	row.add_child(Style.label(text))
	return row


## A town's page: town is SimHost.town's dictionary; mine whether the player holds it.
func show_town(town: Dictionary, county_name: Callable, mine: bool) -> void:
	_clear()
	_title(town.name, null)
	_link_row("In", county_name.call(town.county), county_pressed.emit.bind(town.county))
	var grown: int = town.pop - town.pop_1483
	_rows.add_child(Style.label("%s people%s" % [_number(town.pop),
		"  (%s since 1483)" % _signed(grown) if grown != 0 else ""]))
	_rows.add_child(Style.label("%s%s · %d of %d slots built" % [WALLS[town.walls],
		", %s of %s men holding them" % [_number(town.garrison), _number(town.garrison_cap)] if town.walls else "",
		town.used, town.slots], "muted"))
	var resources: Array = town.resources
	if resources.size():
		_rows.add_child(Style.label("Its land", "heading"))
		var parts := []
		for r in resources:
			parts.append("%s %s" % [r.name, "●".repeat(r.richness)])
		var land := Style.label(" · ".join(parts))
		land.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		_rows.add_child(land)
	var output: Array = town.output
	if output.size():
		var parts := []
		for o in output:
			parts.append("%d %s" % [o.amount, o.name.to_lower()])
		var made := Style.label("Makes %s a month" % ", ".join(parts), "muted")
		made.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		_rows.add_child(made)
	var buildings: Array = town.buildings
	if buildings.size():
		_rows.add_child(Style.label("Built", "heading"))
		for b in buildings:
			_rows.add_child(Style.label(b.name))
	var building: Dictionary = town.building
	if not building.is_empty():
		_rows.add_child(Style.label("Building %s: %d of %d days left" % [building.name, building.days, building.total]))
		if mine:
			_rows.add_child(_order_button("Stop building", {"type": "cancel_build", "town": town.number}))
	var training: Dictionary = town.training
	if not training.is_empty():
		_rows.add_child(Style.label("Training %d %s: %d of %d days left" % [training.count, training.name.to_lower(), training.days, training.total]))
	if mine:
		_rows.add_child(Style.label("Train · up to %d regiments at once, 1,000 men each" % town.train_limit, "heading"))
		for u in town.units:
			var row := HBoxContainer.new()
			row.add_theme_constant_override("separation", 6)
			var label := _icon_row(u.icon, "%s · %s ducats, %s a month · %d days" % [u.name, _number(u.cost / 100), _number(u.upkeep / 100), u.days])
			label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			row.add_child(label)
			for count in [1, town.train_limit]:
				if count == 1 and town.train_limit == 1 and row.get_child_count() > 1:
					continue
				var button := _button("×%d" % count, func(): order_given.emit({"type": "train", "town": town.number, "unit": u.unit, "count": count}))
				if u.problem != "":
					button.disabled = true
					button.tooltip_text = u.problem[0].to_upper() + u.problem.substr(1)
				row.add_child(button)
			_rows.add_child(row)
		_rows.add_child(Style.label("Build", "heading"))
		for o in town.options:
			var button := _button("%s · %s ducats · %d days" % [o.name, _number(o.cost / 100), o.days],
				func(): order_given.emit({"type": "build", "town": town.number, "building": o.building}))
			button.alignment = HORIZONTAL_ALIGNMENT_LEFT
			if o.problem != "":
				button.disabled = true
				button.tooltip_text = o.problem[0].to_upper() + o.problem.substr(1)
			_rows.add_child(button)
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


## A button that gives an order, greyed out with the reason when it can't be given now.
func _order_button(text: String, order: Dictionary) -> Button:
	var button := _button(text, func(): order_given.emit(order))
	var problem: String = check.call(order)
	if problem != "":
		button.disabled = true
		button.tooltip_text = problem[0].to_upper() + problem.substr(1)
	return button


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
