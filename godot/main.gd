extends Node3D
## The map of 1490 and the game running on the sim's own thread (the bridge's SimHost), the AI playing every nation
## but the player's. It opens on the menu (ui/menu.gd) over Uccello's painting, the world loaded behind it; a game
## begins (as a nation, or watching) or loads from a save, and the menu returns with Escape. Selecting goes country first: a click picks the nation holding the county (lit with its
## subjects), a second click on its land picks the province and the county; a click on a banner picks an army, and
## with one of the player's armies picked, a right-click on a county marches it there (on a touch screen, which has no
## right-click, a tap does); otherwise right-click, Escape or Android's back steps back. The C key hands 500 random counties to random nations, for the bench.
##
##   godot --path godot -- --bench <dir>
## saves screenshots into <dir>, times a pan with conquests, prints the result and quits;
##   godot --path godot -- --views <dir>
## only saves the screenshots (and prints the GPU's time in each mode);
##   godot --path godot -- --gpu
## only prints the GPU's time in each mode;
##   godot --path godot -- --war <dir>
## watches the AI play at top speed until the Ottomans fight a war and occupy land, then saves screenshots of it.

## Days per second at each speed.
const SPEEDS := [1, 3, 10, 30, 100]
const BATCH := 500
const CONTENT := "res://data/content.bin"
## The nation played at the start (the side panel's button plays another, or watches); `-- --watch` starts watching.
const PLAYER := "ottomans"
## The least time between rebuilding the side panel as days pass.
const PANEL_EVERY_MS := 1000
## The least time between placing names again after borders change.
const NAMES_EVERY_MS := 500
## How far a press may move and still count as a click (screen pixels), with the mouse and with a finger.
const CLICK_SLOP := 6.0
const TAP_SLOP := 20.0
## Whether the pointer over the map shows the county's name and holder: off for now (the user's call, 15 November),
## while the towns are being looked at.
const MAP_TIPS := false

@onready var map: WorldMap = $Map
@onready var terrain: Terrain = $Terrain
@onready var names: Names = $Names
var settlements := Settlements.new()
## The trees up close (forest.gd): the woods and the open land's, and those the towns place.
var forest := Forest.new()
var resource_icons := ResourceIcons.new()
var army_figures := ArmyFigures.new()
@onready var cam: MapCamera = $Camera
@onready var hud: Hud = $Hud/Ui

var sim := SimHost.new()
var player := 0
var speed := 2
var paused := true
var menu := Menu.new()
## Every tooltip: the controls' and the map's.
var tips := Tips.new()
## What the map shows (the keys 1, 2 and 3, or the buttons at the bottom right).
var mode := WorldMap.Mode.TERRAIN
var load_ms := 0
var names_ms := 0
var conquests := 0
var last_apply_ms := 0.0
## Recent frame times in ms, oldest first.
var frames := PackedFloat32Array()
## Whether this frame applied a batch (for the bench).
var applied_this_frame := false
## The last message from the sim.
var message := ""
var terrain_ms := 0
## What's selected and under the pointer (0 for nothing).
var selected_nation := 0
var selected_province := 0
var selected_county := 0
var selected_army := 0
## Where the selected army, if it's the player's, may march (SimHost.reach); empty otherwise.
var reach := PackedInt32Array()
## The county the tooltip last asked the sim about, and why the selected army can't march there ("" if it can).
var _problem_county := 0
var _problem := ""
var selected_war := 0
var hovered_county := 0
## The peace being drawn up in the selected war: the counties picked, and whether the enemy becomes a subject.
var peace_counties := {}
var peace_subjugate := false
var markers := ArmyMarkers.new()
## Days played.
var day := 0
## Each county's occupier (0 for none), county 1 first.
var occupiers := PackedInt32Array()
var _panel_at := 0
## Each province's name, province 1 at index 0.
var province_names := PackedStringArray()
## The camera's transform when the terrain's chunks were last picked.
var _picked_for := Transform3D()
## Realms and provinces whose land changed since their names were last placed, and when that was.
var _moved_realms := {}
var _moved_provinces := {}
var _names_at := 0
## Where a press started, for telling a click from a drag.
var _press_at = null
var _right_press_at = null
var _started := Time.get_ticks_msec()
var _still_clock := false
## The date of the last autosave.
var _autosaved := ""
## The realm lit on the map while choosing one to play.
var _choosing := 0
## Whether the tools' news view has put its sample tidings about the news and the ledger.
var _news_shown := false


func _ready() -> void:
	var start := Time.get_ticks_msec()
	var args := OS.get_cmdline_user_args()
	var tool := ["--gpu", "--war", "--bench", "--views", "--watch"].any(func(a): return args.has(a))
	if args.has("--date"):
		_season_override = _day_of_year(args[args.find("--date") + 1] if args.find("--date") + 1 < args.size() else "")
	_set_season()
	Settings.load_saved()
	Settings.apply(get_tree(), tool or DisplayServer.get_name() == "headless")
	map.load_map()
	var terrain_start := Time.get_ticks_msec()
	terrain.load_terrain(Vector2(map.width, map.height), map.lat_top)
	terrain_ms = Time.get_ticks_msec() - terrain_start
	map.set_ground(terrain)
	forest.setup(terrain, Vector2(map.width, map.height), map.lat_top, cam)
	add_child(forest)
	cam.heights = terrain.relief
	cam.map_size = Vector2(map.width, map.height)
	cam.look_at_map(map.project(18.0, 46.0), 1800.0)
	# The world of 1490 stands behind the menu, paused, until a game begins.
	var error := sim.start(FileAccess.get_file_as_bytes(CONTENT), 1483, SPEEDS[speed], true)
	if error:
		push_error(error)
	map.set_politics(sim.holders(), sim.province_numbers())
	map.set_overlords(sim.overlords())
	map.build_rivers(terrain.heights, Settlements.drawn_towns(map, sim.seats().seat))
	forest.share_rivers(map.river_material())
	for river in map.river_instances:
		forest.add_mask(river, Forest.Mask.RIVER)
	Banners.setup(sim.flags())
	var settlements_start := Time.get_ticks_msec()
	settlements.forest = forest
	settlements.build(map, sim, terrain)
	add_child(settlements)
	print("settlements: %d models placed in %d ms" % [settlements.houses, Time.get_ticks_msec() - settlements_start])
	markers.map = map
	markers.cam = cam
	markers.terrain = terrain
	markers.player = player
	$Hud.add_child(markers)
	$Hud.move_child(markers, 0)
	_setup_resources()
	army_figures.build(map, markers, terrain.relief_texture)
	add_child(army_figures)
	_update_field()

	var names_start := Time.get_ticks_msec()
	names.cam = cam
	names.relief = terrain.relief
	names.setup(map, terrain.relief_texture)
	var realms := {}
	for h in range(1, map.holders.size() + 1):
		realms[h] = map.holders[h - 1].name
	names.place(Names.Kind.REALM, sim.holders(), realms)
	province_names = sim.province_names()
	var provinces := {}
	for p in range(1, province_names.size() + 1):
		provinces[p] = province_names[p - 1]
	# Provinces' and counties' names come in over the first frames.
	names.update(Names.Kind.PROVINCE, sim.province_numbers(), provinces)
	var county_groups := PackedInt32Array()
	var counties := {}
	for c in range(1, map.counties.size() + 1):
		county_groups.append(c)
		counties[c] = map.counties[c - 1].name
	names.update(Names.Kind.COUNTY, county_groups, counties)
	names.place_towns(settlements.town_positions, settlements.town_names, settlements.town_sizes)
	names_ms = Time.get_ticks_msec() - names_start
	load_ms = Time.get_ticks_msec() - start
	RenderingServer.viewport_set_measure_render_time(get_viewport().get_viewport_rid(), true)

	hud.names = _nation_name
	hud.county_name = _county_name
	hud.war_name = _war_name
	hud.realm_of = _realm_info
	hud.menu_pressed.connect(_open_game_menu)
	hud.check = func(order: Dictionary) -> String: return sim.validate(player, order) if player else "you are watching"
	hud.pause_pressed.connect(_toggle_pause)
	hud.speed_pressed.connect(_change_speed)
	hud.nation_pressed.connect(_select_nation)
	hud.county_pressed.connect(_select_county)
	hud.war_pressed.connect(_select_war)
	hud.army_pressed.connect(_select_army)
	hud.close_pressed.connect(_clear_selection)
	hud.mode_pressed.connect(_set_mode)
	hud.play_pressed.connect(_play)
	hud.order_given.connect(_give)
	hud.peace_county_toggled.connect(func(county: int, on: bool):
		if on:
			peace_counties[county] = true
		else:
			peace_counties.erase(county)
		_show_selection())
	hud.peace_subjugate_toggled.connect(func(on: bool):
		peace_subjugate = on
		_show_selection())
	_set_mode(mode)

	var layer := CanvasLayer.new()
	layer.layer = 10
	add_child(layer)
	layer.add_child(menu)
	add_child(tips)
	menu.realm_of = _realm_info
	menu.number_of = func(id: String) -> int: return sim.nation_number(id)
	for n in range(1, map.holders.size() + 1):
		var info := sim.nation(n)
		if info.playable:
			menu.playable.append([n, info.name, info.title])
	menu.playable.sort_custom(func(a, b): return a[1] < b[1])
	menu.begin.connect(_begin_new)
	menu.load_pressed.connect(_begin_load)
	menu.save_pressed.connect(_save_game)
	menu.resume_pressed.connect(func(): menu.open(""))
	menu.main_menu_pressed.connect(func():
		_pause(true)
		menu.in_game = false
		hud.visible = false
		menu.open("main"))
	menu.picked.connect(func(n: int):
		_choosing = n
		var capital: int = sim.nation(n).get("capital", 0)
		if capital:
			cam.look_at_map(markers.county_point(capital), 1400.0))

	if tool:
		hud.dev_visible = true
		# The tools play the Ottomans (or watch) at once, without the menu.
		_begin(0 if args.has("--watch") else sim.nation_number(PLAYER))
		# Shooting views the clock stays at 1 Jan 1490 from the first frame (no days, news or alliances), and the water's
		# waves stand still (the shaders' `clock`), so a view is the same every run.
		_pause(args.has("--views"))
		_still_clock = args.has("--views")
		# Shooting views needs one good frame, not 120 a second while the towns arrive: capped, the GPU and the fans stay
		# quiet (the bench is left uncapped, so its GPU times compare).
		if args.has("--views"):
			Engine.max_fps = 20
	else:
		hud.visible = false
		_set_mode(WorldMap.Mode.POLITICAL)
		menu.open("main")
	if args.has("--gpu"):
		DisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_DISABLED)
		while names.busy():
			await get_tree().process_frame
		await _gpu_by_mode()
		get_tree().quit()
		return
	if args.has("--war"):
		var i := args.find("--war")
		_war_views(args[i + 1] if i + 1 < args.size() else "user://war")
		return
	for flag in ["--bench", "--views"]:
		if args.has(flag):
			var i := args.find(flag)
			_bench(args[i + 1] if i + 1 < args.size() else "user://bench", flag == "--views")


func _process(delta: float) -> void:
	frames.append(delta * 1000.0)
	RenderingServer.global_shader_parameter_set("clock", 0.0 if _still_clock else Time.get_ticks_msec() / 1000.0)
	if frames.size() > 240:
		frames = frames.slice(-240)
	var changes := sim.poll()
	var holder_pairs: PackedInt32Array = changes.holders
	var province_pairs: PackedInt32Array = changes.provinces
	applied_this_frame = holder_pairs.size() > 0 or province_pairs.size() > 0
	if applied_this_frame:
		var start := Time.get_ticks_usec()
		# The realms and provinces on both sides of each change, before it's applied.
		for i in range(0, holder_pairs.size(), 2):
			_moved_realms[map.holder_of(holder_pairs[i])] = true
			_moved_realms[holder_pairs[i + 1]] = true
		for i in range(0, province_pairs.size(), 2):
			_moved_provinces[map.province_of(province_pairs[i])] = true
			_moved_provinces[province_pairs[i + 1]] = true
		map.apply_changes(changes)
		last_apply_ms = (Time.get_ticks_usec() - start) / 1000.0
		conquests += holder_pairs.size() / 2
	if changes.occupiers:
		occupiers = sim.occupiers()
		map.set_occupiers(occupiers)
	if changes.overlords:
		map.set_overlords(sim.overlords())
	day += changes.days
	if changes.days > 0:
		_update_field()
		var now := Time.get_ticks_msec()
		var pressing := Input.is_mouse_button_pressed(MOUSE_BUTTON_LEFT)
		if (now - _panel_at >= PANEL_EVERY_MS and not pressing or applied_this_frame or changes.wars) and not hud.menu_open():
			_show_selection()
			hud.refresh()
		# A save each New Year's Day.
		var date := sim.date()
		if player and date.begins_with("1 Jan") and date != _autosaved and not menu.visible:
			_autosaved = date
			Saves.autosave(sim.save(), sim.nation(player).id, _nation_name(player), date)
	if player:
		hud.set_player(sim.nation(player))
	if (_moved_realms.size() or _moved_provinces.size()) and Time.get_ticks_msec() - _names_at >= NAMES_EVERY_MS:
		_place_names()
	names.process()
	for offer in sim.take_offers():
		hud.show_offer(offer, _nation_name, _county_name)
	for news in sim.take_messages():
		message = news.text
		hud.add_news(news)
	_update_view()
	map.show_level_for(cam.pixels_per_map_pixel())
	_show_hover()
	hud.set_status(sim.date(), paused, speed, SPEEDS.size())
	_set_season()
	_show_dev()


func _unhandled_input(event: InputEvent) -> void:
	if menu.visible and menu.screen != "new":
		return
	# Touch arrives as touch events; the mouse events Godot makes from them are left to the camera to ignore.
	if event is InputEventMouse and event.device == InputEvent.DEVICE_ID_EMULATION:
		return
	if event is InputEventScreenTouch:
		# A finger: a tap on a banner picks its army; with one of the player's armies picked, a tap elsewhere marches it.
		if event.pressed:
			_press_at = event.position if event.index == 0 else null
		elif _press_at != null and event.position.distance_to(_press_at) < TAP_SLOP:
			_press_at = null
			if markers.army_at(event.position, true) or not _march_to(event.position):
				_select_at(event.position, true)
	elif event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT:
		if event.pressed:
			_press_at = event.position
		elif _press_at != null and event.position.distance_to(_press_at) < CLICK_SLOP:
			_select_at(event.position)
			_press_at = null
	elif event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_RIGHT:
		# A right click (a right drag turns and tilts the camera).
		if event.pressed:
			_right_press_at = event.position
		elif _right_press_at != null and event.position.distance_to(_right_press_at) < CLICK_SLOP:
			_right_press_at = null
			if not _march_to(event.position):
				_step_back()


func _notification(what: int) -> void:
	# Android's back button or gesture (project.godot keeps it from quitting the game).
	if what == NOTIFICATION_WM_GO_BACK_REQUEST:
		_step_back()


func _unhandled_key_input(event: InputEvent) -> void:
	if not event.pressed or event.echo:
		return
	if menu.visible:
		if event.keycode == KEY_ESCAPE and menu.in_game:
			menu.open("" if menu.screen == "game" else "game")
		return
	match event.keycode:
		KEY_SPACE:
			_toggle_pause()
		KEY_EQUAL, KEY_KP_ADD:
			_change_speed(1)
		KEY_MINUS, KEY_KP_SUBTRACT:
			_change_speed(-1)
		KEY_1, KEY_2, KEY_3:
			_set_mode((event.keycode - KEY_1) as WorldMap.Mode)
		KEY_C:
			if event.shift_pressed:
				_conquer()
		KEY_F3:
			hud.dev_visible = not hud.dev_visible
		KEY_ESCAPE:
			_step_back()


## A banner picks its army. Otherwise country first: a county of another nation picks that nation; one of the picked
## nation's, or land no state holds, picks the province and the county.
func _select_at(screen: Vector2, finger := false) -> void:
	if menu.visible:
		# Choosing a realm: a click on its land picks it.
		var at = cam.ground_at(screen)
		var land := 0 if at == null else map.county_at(at)
		if land and map.holder_of(land):
			menu.choose(map.realm_of(map.holder_of(land)))
		return
	var army := markers.army_at(screen, finger)
	if army:
		_select_army(army)
		return
	var point = cam.ground_at(screen)
	var county := 0 if point == null else map.county_at(point)
	if county == 0:
		_clear_selection()
	elif map.holder_of(county) != 0 and map.holder_of(county) != selected_nation:
		_select_nation(map.holder_of(county))
	else:
		_select_county(county)


func _select_nation(nation: int) -> void:
	_clear_picks()
	selected_nation = nation
	_show_selection()


func _select_county(county: int) -> void:
	_clear_picks()
	selected_county = county
	selected_province = map.province_of(county)
	selected_nation = map.holder_of(county)
	_show_selection()


func _select_army(army: int) -> void:
	_clear_picks()
	selected_army = army
	_show_selection()


func _select_war(war: int) -> void:
	_clear_picks()
	selected_war = war
	_show_selection()


func _step_back() -> void:
	if menu.visible:
		if menu.in_game:
			menu.open("" if menu.screen == "game" else "game")
		elif menu.screen != "main":
			menu.open("main")
		return
	if selected_county and selected_nation:
		_select_nation(selected_nation)
	elif selected_nation or selected_army or selected_war or selected_county:
		_clear_selection()
	elif hud.ledger_open():
		hud.close_ledger()
	elif hud.realm_open():
		hud.close_realm()
	else:
		_open_game_menu()


func _clear_selection() -> void:
	_clear_picks()
	_show_selection()


func _clear_picks() -> void:
	selected_nation = 0
	selected_province = 0
	selected_county = 0
	selected_army = 0
	selected_war = 0
	peace_counties.clear()
	peace_subjugate = false


func _show_selection() -> void:
	_panel_at = Time.get_ticks_msec()
	markers.selected = selected_army
	markers.selected_path = PackedInt32Array()
	var army := sim.army(selected_army) if selected_army else {}
	if selected_army and army.is_empty():
		_clear_selection()
		return
	var new_reach := sim.reach(selected_army) if army and army.owner == player else PackedInt32Array()
	if new_reach != reach:
		reach = new_reach
		map.set_reach(reach)
		_problem_county = 0
	if selected_army:
		markers.selected_path = army.path
		var others := []
		var all := sim.armies()
		for i in all.id.size():
			if all.owner[i] == army.owner and all.county[i] == army.county and all.id[i] != army.id:
				others.append([all.id[i], all.men[i]])
		hud.show_army(army, _nation_name, _county_name, others, army.owner == player)
	elif selected_war:
		_show_war()
	elif selected_county:
		selected_province = map.province_of(selected_county)
		var province := sim.province(selected_province)
		var views := sim.county_views(province.get("counties", PackedInt32Array([selected_county])), player)
		hud.show_province(province, views, selected_county, sim.county(selected_county), _nation_name, player)
	elif selected_nation:
		var info := sim.nation(selected_nation)
		if player and player != selected_nation:
			info["claims"] = sim.claims_on(player, selected_nation)
			info["anger"] = sim.anger(selected_nation, player)
		hud.show_nation(info, _nation_name, _county_name, _war_name, player)
	else:
		hud.hide_panel()


## The selected war, with the peace the player could offer if they lead a side in it.
func _show_war() -> void:
	var war := sim.war(selected_war)
	if war.is_empty():
		_clear_selection()
		return
	var ours := []
	var theirs := []
	for side in [war.attackers, war.defenders]:
		if Array(side).has(player):
			ours = Array(side)
		else:
			theirs = Array(side)
	var take := []
	var give := []
	var value := {}
	if not ours.is_empty():
		for c in range(1, occupiers.size() + 1):
			var occupier := occupiers[c - 1]
			if occupier == 0:
				continue
			var holder := map.holder_of(c)
			if theirs.has(holder) and ours.has(occupier):
				take.append([c, _county_name(c)])
			elif ours.has(holder) and theirs.has(occupier):
				give.append([c, _county_name(c)])
		for c in peace_counties.keys():
			if not take.any(func(e): return e[0] == c) and not give.any(func(e): return e[0] == c):
				peace_counties.erase(c)
		value = sim.peace_value(player, selected_war, PackedInt32Array(peace_counties.keys()), peace_subjugate)
	hud.show_war(war, _nation_name, player, take, give, peace_counties, peace_subjugate, value)


func _war_name(war: int) -> String:
	return sim.war(war).get("name", "")


## Marches the selected army, if it's the player's, to the county under a screen point; false if there's none.
func _march_to(screen: Vector2) -> bool:
	if not selected_army or not player:
		return false
	var army := sim.army(selected_army)
	if army.is_empty() or army.owner != player:
		return false
	var point = cam.ground_at(screen)
	var county := 0 if point == null else map.county_at(point)
	if county == 0:
		return true
	_give({"type": "move_army", "army": selected_army, "to": county})
	return true


## Gives an order as the player; a refusal shows in the news at once.
func _give(order: Dictionary) -> void:
	var problem := sim.validate(player, order)
	if problem == "":
		problem = sim.submit(player, order)
	if problem:
		hud.add_news("Order refused: " + problem[0].to_upper() + problem.substr(1))
	if order.type == "make_peace":
		peace_counties.clear()
		peace_subjugate = false


## Plays a nation, or watches (0).
func _play(nation: int) -> void:
	player = nation
	sim.set_player(player)
	markers.player = player
	hud.set_player(sim.nation(player) if player else {})
	_show_selection()


## A new game from 1 January 1490, as `nation` (0: watching), paused.
func _begin_new(nation: int) -> void:
	var error := sim.start(FileAccess.get_file_as_bytes(CONTENT), 1483, SPEEDS[speed], true)
	if error:
		push_error(error)
	_begin(nation)


## A saved game, as its nation, paused.
func _begin_load(file: String) -> void:
	var meta := Saves.all().filter(func(s): return s.file == file)
	var error := sim.load_game(FileAccess.get_file_as_bytes(CONTENT), Saves.read(file), SPEEDS[speed], true)
	if error:
		hud.add_news("This save can't be loaded: " + error)
		return
	_autosaved = sim.date()
	_begin(sim.nation_number(meta[0].nation) if meta.size() else 0)


## Shows the game the sim now runs: the map's politics, names and armies as they stand, the player's realm, and no
## menu; paused.
func _begin(nation: int) -> void:
	paused = true
	sim.set_paused(true)
	menu.in_game = true
	menu.open("")
	hud.visible = true
	map.set_politics(sim.holders(), sim.province_numbers())
	map.set_overlords(sim.overlords())
	occupiers = sim.occupiers()
	map.set_occupiers(occupiers)
	var realms := {}
	for h in range(1, map.holders.size() + 1):
		realms[h] = map.holders[h - 1].name
	names.place(Names.Kind.REALM, sim.holders(), realms)
	province_names = sim.province_names()
	var provinces := {}
	for p in range(1, province_names.size() + 1):
		provinces[p] = province_names[p - 1]
	names.update(Names.Kind.PROVINCE, sim.province_numbers(), provinces)
	_update_field()
	_clear_picks()
	_play(nation)
	_set_mode(WorldMap.Mode.TERRAIN)
	if nation:
		cam.look_at_map(markers.county_point(sim.nation(nation).capital), 1500.0)


func _save_game() -> void:
	if not player:
		hud.add_news("Only a game played can be saved")
		menu.open("")
		return
	var date := sim.date()
	var problem := Saves.write("%s %s" % [_nation_name(player), date], sim.save(), sim.nation(player).id, _nation_name(player), date)
	menu.open("")
	hud.add_news(problem if problem else "Saved: %s, %s" % [_nation_name(player), date])


func _open_game_menu() -> void:
	_pause(true)
	menu.open("game")


## A nation's whole picture for the panes and the menu: SimHost.nation with what its land yields (SimHost.realm), its
## armies, and for another nation the player's claims on it and its anger.
func _realm_info(n: int) -> Dictionary:
	var info := sim.nation(n)
	if info.is_empty():
		return info
	info.merge(sim.realm(n), true)
	var armies := []
	var all := sim.armies()
	for i in all.id.size():
		if all.owner[i] == n:
			armies.append({"id": all.id[i], "men": all.men[i], "regiments": all.regiments[i], "morale": all.morale[i], "county": all.county[i]})
	info["armies"] = armies
	if player and player != n:
		info["claims"] = sim.claims_on(player, n)
		info["anger"] = sim.anger(n, player)
	return info


## Hands the markers the day's armies and sieges.
func _update_field() -> void:
	markers.armies = sim.armies()
	var sieges := sim.sieges()
	markers.sieges = {}
	for i in sieges.county.size():
		markers.sieges[sieges.county[i]] = [sieges.by[i], sieges.days[i], sieges.need[i]]


func _nation_name(nation: int) -> String:
	return map.holders[nation - 1].name if nation > 0 else ""


func _county_name(county: int) -> String:
	return map.counties[county - 1].name if county > 0 else ""


## Places again (over the next frames) the names of realms and provinces whose land changed.
func _place_names() -> void:
	var start := Time.get_ticks_msec()
	var realms := {}
	for h in _moved_realms:
		if h > 0:
			realms[h] = _nation_name(h)
	names.update(Names.Kind.REALM, sim.holders(), realms)
	province_names = sim.province_names()
	var provinces := {}
	for p in _moved_provinces:
		if p > 0:
			provinces[p] = province_names[p - 1] if p <= province_names.size() else ""
	names.update(Names.Kind.PROVINCE, sim.province_numbers(), provinces)
	_moved_realms.clear()
	_moved_provinces.clear()
	_names_at = Time.get_ticks_msec()
	names_ms = _names_at - start


## Shows the map in one of its modes.
## The resources mode: each county's land washed in its chief resource's color, and its symbol at the county's seat.
func _setup_resources() -> void:
	var resources := sim.resources()
	var colors := ResourceIcons.colors_of(resources)
	var chief: PackedInt32Array = resources.county
	map.set_resources(chief, colors)
	resource_icons.map = map
	resource_icons.cam = cam
	resource_icons.terrain = terrain
	resource_icons.setup(sim.seats(), resources, colors)
	resource_icons.visible = false
	$Hud.add_child(resource_icons)
	$Hud.move_child(resource_icons, 0)


## The days before each month begins in a year of 1490 (not a leap year) and the months' names.
const MONTH_DAYS := [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334]
const MONTHS := ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]
## The day of the year the views show instead of the game's (--date 1-Apr), or -1.
var _season_override := -1.0
var _season_set := -1.0


## The day of the year (0 on 1 January) of a date like "17 Feb 1490" or "1-Apr", or -1.
func _day_of_year(date: String) -> float:
	var parts := date.replace("-", " ").split(" ", false)
	if parts.size() < 2 or not parts[0].is_valid_int() or not parts[1].substr(0, 3) in MONTHS:
		return -1.0
	return float(MONTH_DAYS[MONTHS.find(parts[1].substr(0, 3))] + parts[0].to_int() - 1)


## Hands the land's shaders the day of the year, as the sim's date gives it (smoothly: the hour of the day is not kept).
func _set_season() -> void:
	var day := _season_override if _season_override >= 0.0 else _day_of_year(sim.date())
	if day >= 0.0 and day != _season_set:
		_season_set = day
		RenderingServer.global_shader_parameter_set("season_day", day)


func _set_mode(new_mode: WorldMap.Mode) -> void:
	mode = new_mode
	RenderingServer.global_shader_parameter_set("map_mode", mode)
	resource_icons.visible = mode == WorldMap.Mode.RESOURCES
	map.set_mode(mode)
	names.set_mode(mode)
	hud.set_mode(mode)
	_picked_for = Transform3D()


## Shows the terrain or the flat maps, and what stands on them, for where the camera is.
func _update_view() -> void:
	var flat := WorldMap.is_flat(mode)
	# The relief's own scale (terrain.json): its slopes are cut to what the camera can look over at that scale.
	var scale := 0.0 if flat else terrain.relief_scale
	terrain.visible = not flat
	terrain.set_height_scale(scale)
	forest.set_height_scale(scale)
	var ahead := -cam.global_transform.basis.z
	forest.update(cam.focus, cam.height, cam.position.y - cam.height, Vector2(ahead.x, ahead.z), not flat)
	names.set_view(cam.height, scale)
	settlements.set_view(cam.height, scale, flat)
	settlements.follow(cam.focus, cam.height)
	army_figures.update(cam.height, scale, flat)
	markers.height_scale = scale
	resource_icons.height_scale = scale
	map.set_stripes(10.0 / cam.pixels_per_map_pixel())
	map.set_view(scale)
	cam.set_height_scale(scale)
	if terrain.visible and cam.transform != _picked_for:
		terrain.update(cam.position, cam.view_rect())
		_picked_for = cam.transform


## Orders 500 random counties to random nations; carried out when the day runs.
func _conquer() -> void:
	var error := sim.submit(player, {"type": "debug_conquer", "count": BATCH})
	if error:
		message = error


func _toggle_pause() -> void:
	_pause(not paused)


func _pause(on: bool) -> void:
	paused = on
	sim.set_paused(paused)


func _change_speed(step: int) -> void:
	speed = clampi(speed + step, 0, SPEEDS.size() - 1)
	sim.set_days_per_second(SPEEDS[speed])


func _show_dev() -> void:
	var recent := frames.slice(-120)
	var worst := 0.0
	var total := 0.0
	for ms in recent:
		worst = maxf(worst, ms)
		total += ms
	var gpu := RenderingServer.viewport_get_measured_render_time_gpu(get_viewport().get_viewport_rid())
	hud.set_dev("%d fps · frame %.1f ms, worst %.1f · GPU %.2f ms · %s\n%d counties changed hands · batch %.2f ms · names %d ms · loaded in %d ms · detail %s%s%s" % [
		Engine.get_frames_per_second(), total / maxi(recent.size(), 1), worst, gpu, RenderingServer.get_video_adapter_name(),
		conquests, last_apply_ms, names_ms, load_ms, WorldMap.LEVELS[map.level],
		" · terrain %d chunks" % terrain.chunks if terrain.visible else "", "\n" + message if message else "",
	])


## The tooltip: the county under the pointer, its province and holder; the hovered province is lit.
func _show_hover() -> void:
	var mouse := get_viewport().get_mouse_position()
	var point = cam.ground_at(mouse) if get_viewport().gui_get_hovered_control() == null else null
	var county := 0 if point == null else map.county_at(point)
	hovered_county = county
	if menu.visible:
		map.set_highlight(_choosing if menu.screen == "new" else 0, 0, 0, 0)
	else:
		map.set_highlight(selected_nation, selected_province, map.province_of(county) if county else 0, selected_county)
	if county == 0 or not MAP_TIPS:
		tips.show_map("", mouse)
		return
	var holder := map.holder_of(county)
	var province := map.province_of(county)
	var text := _county_name(county)
	var province_name := province_names[province - 1] if province > 0 and province <= province_names.size() else ""
	if province_name != "" and province_name != text:
		text += " · " + province_name
	if holder:
		text += "\n" + _nation_name(holder)
		var overlord := map.overlords[holder]
		if overlord:
			text += ", subject of " + _nation_name(overlord)
	else:
		text += "\nNo state"
	var occupier: int = occupiers[county - 1] if county <= occupiers.size() else 0
	if occupier:
		text += "\nOccupied by " + _nation_name(occupier)
	if county <= reach.size():
		var days := reach[county - 1] - 1
		if days > 0:
			text += "\nYour army marches here in %d days" % days
		elif days < 0:
			if county != _problem_county:
				_problem_county = county
				_problem = sim.march_problem(selected_army, county)
			if _problem:
				text += "\nYour army can't march here:\n" + _problem[0].to_upper() + _problem.substr(1)
	tips.show_map(text, mouse, holder)


## The tools' news view: a few sample tidings through the HUD's own way, so the slips and the ledger's tally can be
## looked at (the sim is paused, so they stay). Near ones are of the Ottomans' known world, the far ones go to the ledger.
func _demo_news() -> void:
	var nation := func(id: String) -> int: return sim.nation_number(id)
	var at := "2 Jan 1490"
	hud.add_news({"text": "%s: Order refused: the way to Vienna crosses Kingdom of Hungary's land" % at,
		"icon": "tired-eye", "nation": nation.call("ottomans"), "near": true})
	hud.add_news({"text": "4 Jan 1490: The Mamluks declare war on the Ottomans",
		"icon": "crossed-swords", "nation": nation.call("mamluks"), "near": true})
	hud.add_news({"text": "6 Jan 1490: Venice and Florence ally",
		"icon": "shaking-hands", "nation": nation.call("venice"), "near": true})
	hud.add_news({"text": at + ": France and Castile ally", "icon": "shaking-hands",
		"nation": nation.call("france"), "near": false})
	hud.add_news({"text": at + ": Muscovy and Ryazan ally", "icon": "shaking-hands",
		"nation": nation.call("muscovy"), "near": false})
	hud.add_news({"text": "3 Jan 1490: Peace between England and Scotland: 2 counties change hands",
		"icon": "dove", "nation": nation.call("england"), "near": false})


func _bench(dir: String, views_only: bool) -> void:
	dir = ProjectSettings.globalize_path(dir)
	DirAccess.make_dir_recursive_absolute(dir)
	DisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_DISABLED)
	sim.set_paused(true)
	while names.busy():
		await get_tree().process_frame
	print("BENCH names ready %d ms after start" % (Time.get_ticks_msec() - _started))
	# Views in each mode, some as the reference pictures in docs/art frame theirs.
	var views := [
		["world", map.project(15.0, 22.0), 6500.0],
		["europe", map.project(16.0, 47.0), 1500.0],
		["anatolia", map.project(31.0, 39.5), 400.0],
		["istanbul", map.project(28.9, 41.0), 70.0],
		["alps", map.project(9.5, 46.3), 110.0],
		["rome", map.project(12.6, 42.0), 45.0],
		["ravenna", map.project(12.0, 44.6), 60.0],
		["britain", map.project(-2.5, 53.5), 700.0],
		["poland", map.project(19.5, 52.2), 220.0],
		["japan", map.project(136.0, 35.6), 260.0],
		["nile", map.project(31.0, 30.3), 160.0],
		# River mouths up close: the Axios and the Aliakmon into the Thermaic Gulf.
		["thermaic", map.project(22.75, 40.55), 30.0],
		# Where rivers went wrong before: the Yangtze by Huanggang, the Yellow River's mouth, the Mekong and the Salween
		# along the Shan states' borders, the Rhine through Lake Constance.
		["yangtze", map.project(114.9, 30.45), 25.0],
		["huanghe", map.project(118.9, 37.7), 30.0],
		["kengtung", map.project(99.8, 21.2), 90.0],
		["constance", map.project(9.3, 47.6), 30.0],
		# Rivers into lakes and the sea, and lakes that were no lakes in 1490: the Nile's delta, the lakes by Toropets,
		# the Dnieper at Cherkasy, Lake Burdur, the Euphrates by Ruha, Lakes Dongting and Hongze, the Yangtze by Anqing,
		# the Pearl River's delta.
		["nile-delta", map.project(31.3, 31.3), 40.0],
		["toropets", map.project(31.3, 56.4), 40.0],
		["cherkasy", map.project(32.2, 49.3), 40.0],
		["burdur", map.project(30.2, 37.7), 30.0],
		["ruha", map.project(38.3, 37.1), 40.0],
		["dongting", map.project(112.8, 29.3), 40.0],
		["hongze", map.project(118.6, 33.2), 40.0],
		["anqing", map.project(116.8, 30.3), 30.0],
		["pearl", map.project(113.4, 22.9), 40.0],
		# Italian lakes of 1490: the Fucine and Bientina drained in the nineteenth century, and Bolsena.
		["fucino", map.project(13.54, 41.99), 18.0],
		["bientina", map.project(10.665, 43.754), 12.0],
		["bolsena", map.project(11.93, 42.60), 15.0],
		# Bands on winding borders: Wallachia's with Transylvania and Moldavia, and its corner by the Iron Gates; where
		# Venice, Milan and the Empire's subjects meet in the mountains by Brescia; the Swiss among the Empire's subjects.
		["buzau", map.project(26.4, 45.5), 25.0],
		["iron-gates", map.project(22.6, 44.7), 25.0],
		["brescia", map.project(10.35, 45.85), 30.0],
		["swiss", map.project(8.6, 47.2), 70.0],
		# What changed by 1490: Granada down to its city, Vienna Matthias's, Tver and Vyatka Moscow's; and the Empire
		# with its neighbors, for the plainness of the borders.
		["granada", map.project(-3.6, 37.0), 110.0],
		["vienna", map.project(16.4, 47.8), 200.0],
		["moscow", map.project(42.0, 57.0), 500.0],
		["empire", map.project(12.0, 49.0), 600.0],
		# The closest zoom, where a pixel of the county image spans a hundred screen pixels: the coasts, borders and
		# colors must still agree.
		["krk", map.project(14.62, 45.08), 25.0],
		["chios", map.project(26.0, 38.4), 25.0],
		# The camera turned and tilted (degrees from north, and the tilt at the lowest height): the Alps from the
		# south-east at the flattest tilt, and the mountains by Brescia from the west.
		# The port city on trial: from above at the closest zoom, from over the sea with the camera low, and from
		# further up.
		["genoa", map.project(8.95, 44.43), 4.0],
		["genoa-low", map.project(8.95, 44.43), 4.0, 0.0, MapCamera.MIN_PITCH],
		["genoa-east", map.project(8.95, 44.43), 5.0, 70.0, 42.0],
		["genoa-far", map.project(8.93, 44.4), 25.0],
		["savona", map.project(8.48, 44.31), 4.0],
		["chiavari", map.project(9.33, 44.32), 4.0],
		["nice", map.project(7.27, 43.70), 4.0],
		["spezia", map.project(9.83, 44.10), 4.0],
		["milan", map.project(9.19, 45.46), 5.0],
		["pavia", map.project(9.16, 45.19), 4.0],
		["turin", map.project(7.69, 45.07), 4.0],
		["asti", map.project(8.21, 44.90), 4.0],
		["piacenza", map.project(9.70, 45.05), 4.0],
		["lodi", map.project(9.50, 45.31), 4.0],
		["crema", map.project(9.68, 45.36), 3.5],
		["vigevano", map.project(8.8545, 45.3140), 2.8, 0.0, 48.0],
		["verona", map.project(11.0, 45.44), 4.0],
		["florence", map.project(11.255, 43.773), 4.0],
		["florence-wide", map.project(11.255, 43.773), 9.0],
		# Small towns of 1490 (P-49): wide Tuscany (Florence to Siena), Val d'Elsa (Colle, Poggibonsi, San Gimignano),
		# Marche (Ancona, Fermo, Macerata), and hill towns up close (Montepulciano, Cortona).
		["tuscany", map.project(11.25, 43.54), 24.0],
		["val-d-elsa", map.project(11.1006, 43.4561), 6.5],
		["marche", map.project(13.50, 43.39), 24.0],
		["montepulciano", map.project(11.7870, 43.0998), 2.8, 20.0, 45.0],
		["cortona", map.project(11.9852, 43.2747), 2.8, 20.0, 45.0],
		# Up close: San Gimignano along its ridge, Montepulciano along its Corso; Vimercate, an open market town of the Po
		# plain (Vicus Mercati).
		["san-gimignano", map.project(11.0432, 43.4677), 2.2, 0.0, 45.0],
		["montepulciano-close", map.project(11.7870, 43.0998), 1.6, 20.0, 45.0],
		["vimercate", map.project(9.368, 45.6155), 2.2, 0.0, 48.0],
		["pisa", map.project(10.40, 43.72), 4.0],
		["bologna", map.project(11.343, 44.494), 4.0],
		["rome", map.project(12.48, 41.90), 6.0],
		["naples", map.project(14.25, 40.84), 5.0],
		["naples-close", map.project(14.255, 40.845), 2.2, 0.0, 45.0],
		["genoa-close", map.project(8.93, 44.41), 2.2, 0.0, 45.0],
		["palermo", map.project(13.36, 38.12), 5.0],
		["bari", map.project(16.87, 41.12), 4.0],
		["ancona", map.project(13.51, 43.62), 4.0],
		["urbino", map.project(12.64, 43.73), 4.0],
		["pesaro", map.project(12.91, 43.91), 4.0],
		["fermo", map.project(13.72, 43.16), 4.0],
		# Small towns, laid along their streets: Gubbio on its hillside, Varese.
		["gubbio", map.project(12.58, 43.35), 3.5, 0.0, 50.0],
		["varese", map.project(8.82, 45.82), 3.5, 0.0, 50.0],
		# The seats whose great buildings, harbours and banks come from landmarks-1490.json and harbours-1490.json (P-62):
		# inland seats, river towns, Adriatic and island ports; and two small towns, one under its rocca (Soncino), one
		# of noble towers (Sansepolcro).
		["lucca", map.project(10.505, 43.843), 4.0],
		["lucca-close", map.project(10.505, 43.843), 2.2, 0.0, 45.0],
		["siena", map.project(11.331, 43.318), 4.0],
		# Up close and low, as Florence's are seen: Lucca's heart from the south, Siena's Campo and Duomo.
		["lucca-low", map.project(10.505, 43.842), 1.3, 160.0, 40.0],
		["siena-low", map.project(11.331, 43.318), 1.3, 200.0, 40.0],
		["siena-close", map.project(11.331, 43.318), 2.2, 0.0, 45.0],
		# The towns at their sizes of 1490 (P-62 step 4, data/map/sizes-1490.json).
		["pisa-close", map.project(10.400, 43.718), 2.2, 0.0, 45.0],
		["verona-close", map.project(10.995, 45.441), 2.2, 0.0, 45.0],
		["pistoia", map.project(10.917, 43.933), 4.0],
		["volterra", map.project(10.861, 43.402), 4.0],
		["volterra-close", map.project(10.861, 43.402), 2.2, 0.0, 45.0],
		["figline", map.project(11.472, 43.620), 2.2, 0.0, 45.0],
		["legnano", map.project(8.915, 45.598), 2.2, 0.0, 45.0],
		# P-62's one-scale trial (5 December): Certaldo, Narni (a small see whose cathedral found no room), mid zooms.
		["certaldo", map.project(11.0392, 43.5477), 2.2, 0.0, 45.0],
		["certaldo-mid", map.project(11.0392, 43.5477), 4.0],
		["narni", map.project(12.5276, 42.5196), 2.2, 0.0, 45.0],
		["narni-mid", map.project(12.5276, 42.5196), 4.0],
		["legnano-mid", map.project(8.915, 45.598), 4.0],
		["figline-mid", map.project(11.472, 43.620), 4.0],
		["volterra-low", map.project(10.861, 43.402), 1.3, 160.0, 40.0],
		["certaldo-low", map.project(11.0392, 43.5477), 1.0, 160.0, 40.0],
		["narni-low", map.project(12.5276, 42.5196), 1.0, 160.0, 40.0],
		["legnano-low", map.project(8.915, 45.598), 1.0, 160.0, 40.0],
		["figline-low", map.project(11.472, 43.620), 1.3, 160.0, 40.0],
		["pisa-low", map.project(10.400, 43.718), 1.3, 160.0, 40.0],
		# P-62's k = 5 trial (5 December): Florence close at the old lowest height, open country in the Chianti with its
		# woods' edge, the Po by Cremona, and the new lowest camera over Siena, Florence and a small town (Certaldo, 2.6
		# hectares within its walls).
		["k5-florence-close", map.project(11.256, 43.771), 1.0, 160.0, 45.0],
		["k5-chianti", map.project(11.30, 43.47), 3.0, 30.0, 45.0],
		["k5-chianti-close", map.project(11.31, 43.475), 1.3, 30.0, 42.0],
		["k5-cremona", map.project(10.02, 45.12), 3.5, 0.0, 45.0],
		["k5-siena-lowest", map.project(11.331, 43.318), MapCamera.MIN_HEIGHT, 200.0, 40.0],
		["k5-florence-lowest", map.project(11.256, 43.771), MapCamera.MIN_HEIGHT, 160.0, 42.0],
		["k5-village-lowest", map.project(11.0392, 43.5477), MapCamera.MIN_HEIGHT, 20.0, 42.0],
		# P-62's road net rebuilt on the places of P-48 (5 December): the Arno from Florence to Pisa, the Via Aemilia
		# between Bologna and Modena, the Futa, the Chianti's villages close, the Po plain, Apulia, and Savoy beyond the
		# built region.
		["rd-arno", map.project(10.88, 43.70), 14.0, 0.0, 50.0],
		["rd-aemilia", map.project(11.13, 44.57), 8.0, 0.0, 50.0],
		["rd-futa", map.project(11.29, 44.09), 5.0, 0.0, 45.0],
		["rd-chianti", map.project(11.36, 43.50), 2.0, 30.0, 45.0],
		["rd-po", map.project(9.85, 45.10), 8.0, 0.0, 50.0],
		["rd-apulia", map.project(16.70, 41.08), 8.0, 0.0, 50.0],
		["rd-savoy", map.project(6.20, 45.60), 10.0, 0.0, 50.0],
		["rd-valais", map.project(7.25, 46.0), 12.0, 0.0, 50.0],
		["perugia", map.project(12.389, 43.111), 4.0],
		["ferrara", map.project(11.62, 44.836), 4.0],
		["ferrara-close", map.project(11.62, 44.836), 2.2, 0.0, 45.0],
		["mantua", map.project(10.794, 45.158), 4.0],
		["bergamo", map.project(9.67, 45.70), 4.0],
		["ravenna", map.project(12.199, 44.418), 4.0],
		["trani", map.project(16.418, 41.277), 4.0],
		["lecce", map.project(18.172, 40.352), 4.0],
		["messina", map.project(15.555, 38.19), 4.0],
		["cagliari", map.project(9.113, 39.217), 4.0],
		["trieste", map.project(13.77, 45.648), 4.0],
		["capodistria", map.project(13.73, 45.548), 4.0],
		["soncino", map.project(9.8705, 45.399), 2.2, 0.0, 45.0],
		["sansepolcro", map.project(12.141, 43.572), 2.2, 0.0, 45.0],
		["venice", map.project(12.32, 45.47), 6.0],
		["venice-low", map.project(12.345, 45.462), 4.0, 200.0, MapCamera.MIN_PITCH],
		["venice-close", map.project(12.352, 45.452), MapCamera.MIN_HEIGHT, 200.0, MapCamera.MIN_PITCH],
		["liguria-mid", map.project(9.2, 44.6), 40.0],
		["bergamo-close", map.project(9.665, 45.70), 2.5, 150.0, 40.0],
		["asti-close", map.project(8.21, 44.90), MapCamera.MIN_HEIGHT, 30.0, 45.0],
		["alps-mid", map.project(9.8, 46.3), 25.0, 0.0, 45.0],
		["apennine", map.project(10.6, 44.25), 10.0, 0.0, 45.0],
		# The Apennines between Bologna and Florence, over the Futa and the Raticosa.
		["apennine-pass", map.project(11.27, 44.15), 10.0, 0.0, 45.0],
		# Closer, the roads over two passes: from Genoa up the Polcevera to the Bocchetta, from the Mugello over the
		# main ridge.
		["genoa-pass", map.project(8.9, 44.5), 6.0, 0.0, 45.0],
		["mugello-pass", map.project(11.4, 44.08), 6.0, 0.0, 45.0],
		["siena-hill", map.project(11.33, 43.32), 4.0, 200.0, MapCamera.MIN_PITCH],
		["potenza-hill", map.project(15.8, 40.64), 4.0, 100.0, MapCamera.MIN_PITCH],
		["pistoia-slope", map.project(10.9134, 43.9284), MapCamera.MIN_HEIGHT, 0.0, 40.0],
		["pavia-close", map.project(9.16, 45.183), 2.0, 0.0, 50.0],
		["florence-close", map.project(11.256, 43.771), MapCamera.MIN_HEIGHT, 160.0, 45.0],
		# Towns on both banks of their rivers, turned: one wall over the water, its bridges from bank to bank.
		["verona-turned", map.project(11.0, 45.44), 3.0, 120.0, 40.0],
		["pavia-turned", map.project(9.16, 45.185), 3.0, 200.0, 40.0],
		["florence-turned", map.project(11.255, 43.773), 3.0, 300.0, 40.0],
		# Florence as the Pianta della Catena (c. 1471-82) draws it: from the hill of Monte Oliveto, west of the walls
		# over the Arno, looking up the river to the east, the Oltrarno on the right; and Milan's Duomo up close.
		["florence-catena", map.project(11.254, 43.770), 2.2, 290.0, MapCamera.MIN_PITCH],
		# Florence's Porta Romana up close, as the road from Siena comes to it (drawn 2.5 times its distance from the
		# Ponte Vecchio: towns-1490.json's `laid`).
		["porta-romana", map.project(11.2531, 43.768) + Vector2(-0.62, 0.60), MapCamera.MIN_HEIGHT, 20.0, 40.0],
		["milan-duomo", map.project(9.1915, 45.4640), MapCamera.MIN_HEIGHT, 20.0, 42.0],
		["verona-top", map.project(11.0, 45.44), 2.5, 0.0, 80.0],
		# The open country up close, away from any town, and a hill town's roads coming up to it.
		["country-close", map.project(9.33, 45.27), MapCamera.MIN_HEIGHT, 30.0, 45.0],
		["country-mid", map.project(9.33, 45.27), 8.0, 30.0, 45.0],
		# The net of roads over the Po plain between Milan, Pavia, Lodi and Piacenza, from mid height.
		["plain-net", map.project(9.42, 45.25), 18.0, 0.0, 55.0],
		# A braided gravel bed where an Alpine river comes out onto the plain: the Piave between Vidor and the Priula
		# (Natural Earth has no Tagliamento); and the Adige in its Alpine valley above Trento.
		["piave", map.project(12.15, 45.84), 8.0, 0.0, 50.0],
		["adige-valley", map.project(11.12, 46.1), 8.0, 0.0, 50.0],
		["siena-roads", map.project(11.33, 43.32), 2.5, 120.0, 40.0],
		# The walls over the Arno below Florence and over the Ticino above Pavia, low: the arches, the water gate.
		["florence-watergate", Vector2(4351.29, 1544.73), MapCamera.MIN_HEIGHT, 90.0, MapCamera.MIN_PITCH],
		["pavia-watergate", Vector2(4303.85, 1505.2), MapCamera.MIN_HEIGHT, 270.0, MapCamera.MIN_PITCH],
		["venice-mestre", map.project(12.285, 45.49), 4.0, 120.0, MapCamera.MIN_PITCH],
		["como", map.project(9.085, 45.81), 12.0],
		# Lago Maggiore (Natural Earth files it under Lake Como's name: the lake at 8.64 E, 45.98 N).
		["maggiore", map.project(8.64, 45.97), 16.0],
		["garda", map.project(10.69, 45.67), 22.0],
		["geneva", map.project(6.55, 46.45), 22.0],
		["lucerne", map.project(8.35, 47.0), 18.0],
		["balaton", map.project(17.75, 46.82), 35.0],
		["trasimeno", map.project(12.10, 43.15), 15.0],
		["bolsena", map.project(11.93, 42.60), 15.0],
		["fucino", map.project(13.55, 42.0), 18.0],
		["riviera", map.project(9.1, 44.45), 14.0, 0.0, MapCamera.MIN_PITCH],
		# The sea's own colours (P-37 part 4): the grey-green North Sea and its shelf, the deep blue Aegean.
		["north-sea", map.project(3.0, 55.5), 700.0],
		["aegean", map.project(25.0, 38.5), 500.0],
		["biscay", map.project(-4.5, 46.5), 550.0],
		# River mouths at the closest zoom, where the seam between a river and the water it runs into shows: the Mincio
		# out of Garda, Garda's north shore, the Ticino into Maggiore, the Zala into Balaton, the Arno and the Tiber.
		["mincio-mouth", map.project(10.705, 45.437), MapCamera.MIN_HEIGHT, 0.0, 45.0],
		["sarca-mouth", map.project(10.87, 45.88), MapCamera.MIN_HEIGHT, 0.0, 45.0],
		["maggiore-mouth", map.project(8.842, 46.165), MapCamera.MIN_HEIGHT, 0.0, 45.0],
		["balaton-mouth", map.project(17.259, 46.718), MapCamera.MIN_HEIGHT, 0.0, 45.0],
		["arno-mouth", map.project(10.273, 43.674), 6.0, 0.0, 45.0],
		["tiber-mouth", map.project(12.28, 41.75), 6.0, 0.0, 45.0],
		["roads", map.project(9.1, 44.85), 60.0],
		["alps-turned", map.project(9.5, 46.3), 110.0, 135.0, MapCamera.MIN_PITCH],
		["brescia-turned", map.project(10.35, 45.85), 30.0, -90.0, MapCamera.MIN_PITCH],
		# The news: the realm's own slips at the foot of the screen, the rest tallied on the ledger's slip over Venice,
		# where the audit saw five of the world's alliances piled up; and the ledger unrolled.
		["news", map.project(12.32, 45.47), 6.0],
		["ledger", map.project(12.32, 45.47), 6.0],
		# Frontier and ruled-border views (P-43): North America's plains and Mississippi, the Sahara and Sudan, the Aral,
		# and Italy (for checking that settled realms stay untouched).
		["north-america", map.project(-96.0, 36.0), 1400.0],
		["sahara", map.project(22.0, 21.0), 1600.0],
		["aral", map.project(60.0, 44.0), 900.0],
		["italy", map.project(12.0, 43.5), 450.0],
		# The woods (P-18): Florence, Fiesole and the Mugello at every zoom, turned and tilted; an Alpine valley low; the
		# Black Forest (woods outside Italy).
		["forest-far", map.project(11.30, 43.86), 46.0, 0.0, 52.0],
		["forest-mid", map.project(11.30, 43.82), 10.5, 0.0, 46.0],
		["forest-close", map.project(11.345, 43.840), 2.6, 25.0, 42.0],
		["forest-tilt", map.project(11.345, 43.835), 1.5, -55.0, MapCamera.MIN_PITCH],
		["forest-turned", map.project(11.40, 43.95), 4.0, 150.0, MapCamera.MIN_PITCH],
		["alps-low", map.project(11.12, 46.1), 3.0, 60.0, MapCamera.MIN_PITCH],
		["black-forest", map.project(8.2, 48.0), 4.0, 0.0, 45.0],
		# The woods of other biomes (P-18 step 4): Anatolia's pine hills, the Russian taiga, Ceylon's hills, Malabar's
		# Ghats, the Amazon's edge, the Yucatán, East Africa's savanna, Japan's mountains.
		["anatolia-pines", map.project(28.4, 37.15), 4.0, 0.0, 45.0],
		["taiga", map.project(46.0, 61.5), 4.0, 0.0, 45.0],
		["ceylon", map.project(80.75, 7.25), 4.0, 0.0, 45.0],
		["malabar", map.project(76.1, 11.6), 4.0, 0.0, 45.0],
		["amazon", map.project(-60.2, -2.9), 4.0, 0.0, 45.0],
		["yucatan", map.project(-89.6, 18.4), 4.0, 0.0, 45.0],
		["savanna", map.project(34.8, -2.4), 4.0, 0.0, 45.0],
		["japan", map.project(138.3, 35.9), 4.0, 0.0, 45.0],
		["taiga-mid", map.project(46.0, 61.5), 20.0, 0.0, 50.0],
		["ceylon-mid", map.project(80.75, 7.3), 20.0, 0.0, 50.0],
		# Historical starting walls outside Italy (P-61): HRE, France, Ming China, Ottomans, Maghreb.
		["lubeck", map.project(10.69, 53.87), 16.0],
		["la-rochelle", map.project(-1.15, 46.16), 16.0],
		["shangluo", map.project(109.94, 33.87), 16.0],
		["trabzon", map.project(39.72, 40.92), 20.0],
		["rabat", map.project(-6.8, 34.05), 16.0],
	]
	var bursa := 0
	for c in map.counties.size():
		if map.counties[c].id == "bursa":
			bursa = c + 1
	# --only a,b: just those views (in each mode), nothing else.
	var only := PackedStringArray()
	var args := OS.get_cmdline_user_args()
	if args.has("--only"):
		only = args[args.find("--only") + 1].split(",")
		views = views.filter(func(v: Array) -> bool: return v[0] in only)
	# --measure: in the terrain mode, how long the towns in each view take to stand, then the GPU's time there.
	if args.has("--measure"):
		await _measure(views)
		get_tree().quit()
		return
	for m in WorldMap.Mode.values():
		_set_mode(m)
		var prefix: String = WorldMap.Mode.keys()[m].to_lower() + "-"
		for view in views:
			cam.yaw = deg_to_rad(view[3]) if view.size() > 3 else 0.0
			cam.near_pitch = view[4] if view.size() > 4 else MapCamera.NEAR_PITCH
			cam.look_at_map(view[1], view[2])
			if view[0] in ["news", "ledger"] and not _news_shown:
				_news_shown = true
				_demo_news()
			if view[0] == "ledger":
				hud.open_ledger()
			await _shoot(dir, prefix + view[0])
			if view[0] == "ledger":
				hud.close_ledger()
		cam.yaw = 0.0
		cam.near_pitch = MapCamera.NEAR_PITCH
		if not only.is_empty():
			continue
		# Selecting: the Ottomans with their subjects, then one of their provinces.
		cam.look_at_map(map.project(27.0, 42.0), 1300.0)
		_select_nation(map.holder_of(bursa))
		await _shoot(dir, prefix + "selected-realm")
		cam.look_at_map(map.project(29.0, 40.2), 160.0)
		_select_county(bursa)
		await _shoot(dir, prefix + "selected-province")
		_clear_selection()
	if not only.is_empty():
		get_tree().quit()
		return
	await _gpu_by_mode()
	if views_only:
		get_tree().quit()
		return

	# A pan across Europe while the sim runs at 30 days a second and a batch of 500 is asked for every half second.
	cam.look_at_map(map.project(-8.0, 47.0), 1500.0)
	sim.set_days_per_second(30)
	sim.set_paused(false)
	var times := PackedFloat32Array()
	var gpu := PackedFloat32Array()
	var batch_times := PackedFloat32Array()
	var clock := Time.get_ticks_usec()
	var elapsed := 0.0
	var next_batch := 0.0
	var rid := get_viewport().get_viewport_rid()
	while elapsed < 10.0:
		await get_tree().process_frame
		var now := Time.get_ticks_usec()
		var ms := (now - clock) / 1000.0
		clock = now
		elapsed += ms / 1000.0
		times.append(ms)
		gpu.append(RenderingServer.viewport_get_measured_render_time_gpu(rid))
		if applied_this_frame:
			batch_times.append(ms)
		if elapsed >= next_batch:
			_conquer()
			next_batch += 0.5
		cam.look_at_map(map.project(-8.0 + elapsed * 5.0, 47.0), 1500.0)
	sim.set_paused(true)
	cam.look_at_map(map.project(16.0, 47.0), 1500.0)
	await _shoot(dir, "europe-after")

	times.sort()
	gpu.sort()
	print("BENCH %s · %dx%d · map loaded in %d ms (levels built in %s ms, terrain %d ms)" % [
		RenderingServer.get_video_adapter_name(), get_window().size.x, get_window().size.y, load_ms, map.build_ms, terrain_ms])
	print("BENCH %d frames in 10 s · frame median %.2f ms, p99 %.2f, max %.2f · GPU median %.2f ms, max %.2f" % [
		times.size(), times[times.size() / 2], times[int(times.size() * 0.99)], times[-1], gpu[gpu.size() / 2], gpu[-1]])
	print("BENCH %d frames applied a batch: max %.2f ms · %d counties changed hands, last batch applied in %.2f ms" % [
		batch_times.size(), Array(batch_times).max() if batch_times.size() else 0.0, conquests, last_apply_ms])
	get_tree().quit()


## Plays at top speed with the AI playing every nation until the Ottomans fight a war and occupy a few counties (or
## for twelve years), prints how fast the days went, then shoots the front in each mode with a war and an army picked.
func _war_views(dir: String) -> void:
	dir = ProjectSettings.globalize_path(dir)
	DirAccess.make_dir_recursive_absolute(dir)
	while names.busy():
		await get_tree().process_frame
	var ottomans := sim.nation_number(PLAYER)
	_play(0)
	sim.set_days_per_second(2000)
	sim.set_paused(false)
	var start := Time.get_ticks_msec()
	var fronts := 0
	while day < 365 * 12 and fronts < 4:
		await get_tree().process_frame
		fronts = 0
		for w in sim.nation(ottomans).wars:
			var war := sim.war(w)
			var side: Array = Array(war.attackers) if Array(war.attackers).has(ottomans) else Array(war.defenders)
			for c in occupiers.size():
				if occupiers[c] != 0 and side.has(occupiers[c]):
					fronts += 1
	sim.set_paused(true)
	var seconds := (Time.get_ticks_msec() - start) / 1000.0
	print("WAR %d days in %.1f s: %.0f days a second, at %s" % [day, seconds, day / seconds, sim.date()])
	await get_tree().process_frame
	var wars: PackedInt32Array = sim.nation(ottomans).wars
	# The front: the first occupied county of the Ottomans' first war, or Anatolia.
	var focus := map.project(28.0, 42.0)
	for c in occupiers.size():
		if occupiers[c] != 0 and (map.realm_of(map.holder_of(c + 1)) == ottomans or map.realm_of(occupiers[c]) == ottomans):
			focus = markers.county_point(c + 1)
			break
	var army := 0
	var all := sim.armies()
	for i in all.id.size():
		if all.owner[i] == ottomans and (army == 0 or all.men[i] > sim.army(army).men):
			army = all.id[i]
	# The army's shot plays the Ottomans, so it shows where the army may march; one refusal is printed.
	_play(ottomans)
	if army:
		var reach_now := sim.reach(army)
		for c in reach_now.size():
			if reach_now[c] < 0:
				print("WAR %s can't march to %s: %s" % [_nation_name(ottomans), _county_name(c + 1), sim.march_problem(army, c + 1)])
				break
	for m in WorldMap.Mode.values():
		_set_mode(m)
		var prefix: String = WorldMap.Mode.keys()[m].to_lower() + "-"
		if wars.size():
			_select_war(wars[0])
		cam.look_at_map(focus, 700.0)
		await _shoot(dir, prefix + "war")
		_select_nation(ottomans)
		cam.look_at_map(focus, 220.0)
		await _shoot(dir, prefix + "front")
		if army:
			_select_army(army)
			cam.look_at_map(markers.county_point(sim.army(army).county), 1100.0)
			await _shoot(dir, prefix + "army")
			var ids: PackedInt32Array = markers.armies.id
			var at := markers.county_point(sim.army(army).county)
			for i in ids.size():
				if ids[i] == army:
					at = markers.army_point(i)
			_clear_selection()
			cam.look_at_map(at, 90.0)
			await _shoot(dir, prefix + "army-close")
	# A peace offered to the Ottomans by their first war's enemy, as its box shows.
	if wars.size():
		var war := sim.war(wars[0])
		var enemy: int = war.defenders[0] if Array(war.attackers).has(ottomans) else war.attackers[0]
		hud.show_offer({"from": enemy, "war": wars[0], "take": PackedInt32Array(), "give": PackedInt32Array(),
			"counties": PackedInt32Array()}, _nation_name, _county_name)
		await _shoot(dir, "offer")
	# Hungary as the Ottomans see it: their claims and its anger.
	_select_nation(sim.nation_number("hungary"))
	cam.look_at_map(map.project(20.0, 46.0), 900.0)
	await _shoot(dir, "diplomacy")
	# Istanbul and its province, as the Ottomans see them.
	for c in map.counties.size():
		if map.counties[c].id == "istanbul":
			_select_county(c + 1)
			for m in [WorldMap.Mode.TERRAIN, WorldMap.Mode.POLITICAL]:
				_set_mode(m)
				for h in [40.0, 120.0, 250.0]:
					cam.look_at_map(markers.county_point(c + 1), h)
					await _shoot(dir, "county-%s-%d" % [WorldMap.Mode.keys()[m].to_lower(), h])
	get_tree().quit()


## Waits (up to 30 seconds) until the towns in view and the roads between them are built.
func _towns_built() -> void:
	var start := Time.get_ticks_msec()
	await get_tree().process_frame
	while settlements.building() and Time.get_ticks_msec() - start < 30000:
		await get_tree().process_frame


## Prints the GPU's time in each mode, over Europe from afar, over the Alps up close and over the port city on trial.
func _gpu_by_mode() -> void:
	var rid := get_viewport().get_viewport_rid()
	# Uncapped, so the GPU's clocks stay up and its time is its work's, not its idling's.
	Engine.max_fps = 0
	DisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_DISABLED)
	for view in [["europe", map.project(16.0, 47.0), 1500.0], ["alps", map.project(9.5, 46.3), 110.0], ["genoa", map.project(8.95, 44.43), 4.0], ["milan", map.project(9.19, 45.46), 5.0]]:
		cam.look_at_map(view[1], view[2])
		for m in WorldMap.Mode.values():
			_set_mode(m)
			await _towns_built()
			for i in 10:
				await get_tree().process_frame
			var samples := PackedFloat32Array()
			for i in 120:
				await get_tree().process_frame
				samples.append(RenderingServer.viewport_get_measured_render_time_gpu(rid))
			samples.sort()
			print("BENCH %s, %s mode: GPU median %.2f ms" % [view[0], WorldMap.Mode.keys()[m].to_lower(), samples[samples.size() / 2]])
	_set_mode(WorldMap.Mode.TERRAIN)
	# The woods up close, in the terrain mode (P-18): mid, close, low and tilted, turned, in the Alps and the Black Forest.
	for view in [["forest-mid", map.project(11.30, 43.82), 10.5, 0.0, 46.0], ["forest-close", map.project(11.345, 43.840), 2.6, 25.0, 42.0],
			["forest-tilt", map.project(11.345, 43.835), 1.5, -55.0, MapCamera.MIN_PITCH], ["forest-turned", map.project(11.40, 43.95), 4.0, 150.0, MapCamera.MIN_PITCH],
			["alps-low", map.project(11.12, 46.1), 3.0, 60.0, MapCamera.MIN_PITCH], ["black-forest", map.project(8.2, 48.0), 4.0, 0.0, 45.0],
			["taiga", map.project(46.0, 61.5), 4.0, 0.0, 45.0], ["ceylon", map.project(80.75, 7.25), 4.0, 0.0, 45.0],
			# P-62's one-scale trial: the towns up close and mid, and Tuscany wide.
			["town-florence-close", map.project(11.256, 43.771), MapCamera.MIN_HEIGHT, 160.0, 45.0],
			["town-florence", map.project(11.255, 43.773), 4.0, 0.0, 45.0], ["town-siena-close", map.project(11.331, 43.318), 2.2, 0.0, 45.0],
			["town-lucca-low", map.project(10.505, 43.842), 1.3, 160.0, 40.0], ["town-tuscany", map.project(11.25, 43.54), 24.0, 0.0, 45.0]]:
		cam.yaw = deg_to_rad(view[3])
		cam.near_pitch = view[4]
		cam.look_at_map(view[1], view[2])
		await _towns_built()
		for i in 60:
			await get_tree().process_frame
		var samples := PackedFloat32Array()
		for i in 300:
			await get_tree().process_frame
			samples.append(RenderingServer.viewport_get_measured_render_time_gpu(rid))
		samples.sort()
		print("BENCH %s, terrain mode: GPU median %.2f ms, p25 %.2f" % [view[0], samples[samples.size() / 2], samples[samples.size() / 4]])
	cam.yaw = 0.0
	cam.near_pitch = MapCamera.NEAR_PITCH


## The terrain mode's cost at each of `views`: the time its towns take to stand (from the camera's arrival), and the
## GPU's median and quartile over 300 frames, uncapped.
func _measure(views: Array) -> void:
	var rid := get_viewport().get_viewport_rid()
	Engine.max_fps = 0
	_set_mode(WorldMap.Mode.TERRAIN)
	for view in views:
		cam.yaw = deg_to_rad(view[3]) if view.size() > 3 else 0.0
		cam.near_pitch = view[4] if view.size() > 4 else MapCamera.NEAR_PITCH
		var start := Time.get_ticks_msec()
		cam.look_at_map(view[1], view[2])
		await _towns_built()
		var built := Time.get_ticks_msec() - start
		for i in 60:
			await get_tree().process_frame
		var samples := PackedFloat32Array()
		for i in 300:
			await get_tree().process_frame
			samples.append(RenderingServer.viewport_get_measured_render_time_gpu(rid))
		samples.sort()
		print("MEASURE %s · map loaded in %d ms · towns built in %d ms · GPU median %.2f ms, p25 %.2f, p90 %.2f" % [
			view[0], load_ms, built, samples[samples.size() / 2], samples[samples.size() / 4], samples[samples.size() * 9 / 10]])
		# Video memory as Godot counts it: all of it, its textures' and its buffers' (meshes), in MiB.
		print("MEMORY %s · video %.0f MiB · textures %.0f · buffers %.0f · objects drawn %d · primitives %d" % [view[0],
			RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_VIDEO_MEM_USED) / 1048576.0,
			RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_TEXTURE_MEM_USED) / 1048576.0,
			RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_BUFFER_MEM_USED) / 1048576.0,
			RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_TOTAL_OBJECTS_IN_FRAME),
			RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_TOTAL_PRIMITIVES_IN_FRAME)])
		print("STANDING %s · seats %d · small towns %d" % [view[0], settlements.standing_counts()[0], settlements.standing_counts()[1]])


func _shoot(dir: String, name: String) -> void:
	await _towns_built()
	# Whatever the towns hand over late (their level ground, in quarter seconds) has arrived once this much time passes.
	if _still_clock:
		await get_tree().create_timer(0.5).timeout
		await _towns_built()
	for i in 8:
		await get_tree().process_frame
	await RenderingServer.frame_post_draw
	get_viewport().get_texture().get_image().save_png(dir.path_join(name + ".png"))
