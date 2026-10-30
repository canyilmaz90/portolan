extends Node3D
## The map of 1483 and the game running on the sim's own thread (the bridge's SimHost), the AI playing every nation
## but the player's. Selecting goes country first: a click picks the nation holding the county (lit with its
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
## How the ground rises with the camera's height (map pixels): from flat at RELIEF_FLAT to its full height at
## RELIEF_FULL. The portolan chart stays flat.
const RELIEF_FLAT := 2000.0
const RELIEF_FULL := 300.0
## World units a metre at full height: a map pixel is about 4.9 km at the equator, and heights stand 12 times taller.
const RELIEF_SCALE := 12.0 / 4900.0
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

@onready var map: WorldMap = $Map
@onready var terrain: Terrain = $Terrain
@onready var names: Names = $Names
@onready var marks: Marks = $Marks
var town_models := TownModels.new()
var resource_icons := ResourceIcons.new()
var army_figures := ArmyFigures.new()
@onready var cam: MapCamera = $Camera
@onready var hud: Hud = $Hud/Ui

var sim := SimHost.new()
var player := 0
var speed := 2
var paused := false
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
var selected_town := 0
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
var _started := Time.get_ticks_msec()


func _ready() -> void:
	var start := Time.get_ticks_msec()
	map.load_map()
	var terrain_start := Time.get_ticks_msec()
	terrain.load_terrain(Vector2(map.width, map.height), map.lat_top)
	terrain_ms = Time.get_ticks_msec() - terrain_start
	map.set_ground(terrain)
	cam.heights = terrain.heights
	cam.map_size = Vector2(map.width, map.height)
	cam.look_at_map(map.project(18.0, 46.0), 1800.0)
	var error := sim.start(FileAccess.get_file_as_bytes(CONTENT), 1483, SPEEDS[speed], paused)
	if error:
		push_error(error)
	map.set_politics(sim.holders(), sim.province_numbers())
	map.set_overlords(sim.overlords())
	if not OS.get_cmdline_user_args().has("--watch"):
		player = sim.nation_number(PLAYER)
	sim.set_player(player)
	var towns_start := Time.get_ticks_msec()
	town_models.build(map, sim, terrain.height_texture)
	add_child(town_models)
	print("towns: %d models placed in %d ms" % [town_models.houses, Time.get_ticks_msec() - towns_start])
	markers.map = map
	markers.cam = cam
	markers.terrain = terrain
	markers.player = player
	$Hud.add_child(markers)
	$Hud.move_child(markers, 0)
	_setup_resources()
	army_figures.build(map, markers, terrain.height_texture)
	add_child(army_figures)
	_update_field()

	var names_start := Time.get_ticks_msec()
	names.setup(map, terrain.height_texture)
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
	names_ms = Time.get_ticks_msec() - names_start
	load_ms = Time.get_ticks_msec() - start
	RenderingServer.viewport_set_measure_render_time(get_viewport().get_viewport_rid(), true)

	hud.set_player(sim.nation(player) if player else {})
	hud.check = func(order: Dictionary) -> String: return sim.validate(player, order) if player else "you are watching"
	hud.pause_pressed.connect(_toggle_pause)
	hud.speed_pressed.connect(_change_speed)
	hud.nation_pressed.connect(_select_nation)
	hud.county_pressed.connect(_select_county)
	hud.town_pressed.connect(_select_town)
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

	var args := OS.get_cmdline_user_args()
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
		if now - _panel_at >= PANEL_EVERY_MS and not pressing or applied_this_frame or changes.wars:
			_show_selection()
	if player:
		hud.set_player(sim.nation(player))
	if (_moved_realms.size() or _moved_provinces.size()) and Time.get_ticks_msec() - _names_at >= NAMES_EVERY_MS:
		_place_names()
	names.process()
	for offer in sim.take_offers():
		hud.show_offer(offer, _nation_name, _county_name)
	for line in sim.take_messages():
		message = line
		hud.add_news(line)
	_update_view()
	map.show_level_for(cam.pixels_per_map_pixel())
	_show_hover()
	hud.set_status(sim.date(), paused, speed, SPEEDS.size())
	_show_dev()


func _unhandled_input(event: InputEvent) -> void:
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
	elif event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_RIGHT and event.pressed:
		if not _march_to(event.position):
			_step_back()


func _notification(what: int) -> void:
	# Android's back button or gesture (project.godot keeps it from quitting the game).
	if what == NOTIFICATION_WM_GO_BACK_REQUEST:
		_step_back()


func _unhandled_key_input(event: InputEvent) -> void:
	if not event.pressed or event.echo:
		return
	match event.keycode:
		KEY_SPACE:
			_toggle_pause()
		KEY_EQUAL, KEY_KP_ADD:
			_change_speed(1)
		KEY_MINUS, KEY_KP_SUBTRACT:
			_change_speed(-1)
		KEY_1, KEY_2, KEY_3, KEY_4:
			_set_mode((event.keycode - KEY_1) as WorldMap.Mode)
		KEY_C:
			if event.shift_pressed:
				_conquer()
		KEY_ESCAPE:
			_step_back()


## A banner picks its army. Otherwise country first: a county of another nation picks that nation; one of the picked
## nation's, or land no state holds, picks the province and the county.
func _select_at(screen: Vector2, finger := false) -> void:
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


func _select_town(town: int) -> void:
	var county: int = sim.town(town, player).get("county", 0)
	_clear_picks()
	selected_town = town
	selected_county = county
	selected_province = map.province_of(county)
	selected_nation = map.holder_of(county)
	_show_selection()


func _select_war(war: int) -> void:
	_clear_picks()
	selected_war = war
	_show_selection()


func _step_back() -> void:
	if selected_town:
		_select_county(selected_county)
	elif selected_county and selected_nation:
		_select_nation(selected_nation)
	else:
		_clear_selection()


func _clear_selection() -> void:
	_clear_picks()
	_show_selection()


func _clear_picks() -> void:
	selected_nation = 0
	selected_province = 0
	selected_county = 0
	selected_army = 0
	selected_war = 0
	selected_town = 0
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
	elif selected_town:
		var town := sim.town(selected_town, player)
		hud.show_town(town, _county_name, player != 0 and map.holder_of(town.county) == player)
	elif selected_county:
		selected_province = map.province_of(selected_county)
		hud.show_province(sim.province(selected_province), selected_county, sim.county(selected_county), _nation_name, _county_name, player)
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
## The resources mode: each county's land washed in its chief resource's color (its biggest town's), and the towns'
## symbols.
func _setup_resources() -> void:
	var towns := sim.towns()
	var resources := sim.resources()
	var colors := ResourceIcons.colors_of(resources)
	var county_of: PackedInt32Array = towns.county
	var pops: PackedInt32Array = towns.pop
	var chief_of_town: PackedInt32Array = resources.town
	var chief := PackedInt32Array()
	chief.resize(map.counties.size())
	var biggest := PackedInt32Array()
	biggest.resize(map.counties.size())
	for i in pops.size():
		var c := county_of[i] - 1
		if chief_of_town[i] != 0 and pops[i] > biggest[c]:
			biggest[c] = pops[i]
			chief[c] = chief_of_town[i]
	map.set_resources(chief, colors)
	terrain.material.set_shader_parameter("resource_colors", map.resource_colors)
	resource_icons.map = map
	resource_icons.cam = cam
	resource_icons.terrain = terrain
	resource_icons.setup(towns, resources, colors)
	resource_icons.visible = false
	$Hud.add_child(resource_icons)
	$Hud.move_child(resource_icons, 0)


func _set_mode(new_mode: WorldMap.Mode) -> void:
	mode = new_mode
	RenderingServer.global_shader_parameter_set("map_mode", mode)
	var chart := mode == WorldMap.Mode.PORTOLAN
	if chart and not marks.built:
		# Built the first time the chart shows (about a second, mostly the ports' names).
		marks.build(terrain.heights, map, sim)
		names.place_ports(map, sim.towns(), terrain.coast_bytes)
	marks.visible = chart
	resource_icons.visible = mode == WorldMap.Mode.RESOURCES
	map.set_mode(mode)
	names.set_mode(mode)
	hud.set_mode(mode)
	_picked_for = Transform3D()


## The ground rises as the camera comes down, except on the chart.
func _update_view() -> void:
	var flat := mode == WorldMap.Mode.PORTOLAN
	var scale := 0.0 if flat else RELIEF_SCALE * (1.0 - smoothstep(RELIEF_FULL, RELIEF_FLAT, cam.height))
	terrain.visible = not flat
	terrain.set_height_scale(scale)
	names.set_view(cam.height, scale)
	marks.set_view(cam.height)
	town_models.set_view(cam.height, scale, flat)
	army_figures.update(cam.height, scale, flat)
	markers.height_scale = scale
	resource_icons.height_scale = scale
	terrain.material.set_shader_parameter("stripe_period", 10.0 / cam.pixels_per_map_pixel())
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
	paused = not paused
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
	map.set_highlight(selected_nation, selected_province, map.province_of(county) if county else 0)
	if county == 0:
		hud.show_tooltip("", mouse)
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
	hud.show_tooltip(text, mouse)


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
	]
	var bursa := 0
	for c in map.counties.size():
		if map.counties[c].id == "bursa":
			bursa = c + 1
	for m in WorldMap.Mode.values():
		_set_mode(m)
		var prefix: String = WorldMap.Mode.keys()[m].to_lower() + "-"
		for view in views:
			cam.look_at_map(view[1], view[2])
			await _shoot(dir, prefix + view[0])
		# Selecting: the Ottomans with their subjects, then one of their provinces.
		cam.look_at_map(map.project(27.0, 42.0), 1300.0)
		_select_nation(map.holder_of(bursa))
		await _shoot(dir, prefix + "selected-realm")
		cam.look_at_map(map.project(29.0, 40.2), 160.0)
		_select_county(bursa)
		await _shoot(dir, prefix + "selected-province")
		_clear_selection()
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
	# Hungary as the Ottomans see it: their claims and its anger.
	_select_nation(sim.nation_number("hungary"))
	cam.look_at_map(map.project(20.0, 46.0), 900.0)
	await _shoot(dir, "diplomacy")
	# Istanbul's town, as the Ottomans see it.
	for c in map.counties.size():
		if map.counties[c].id == "istanbul":
			_select_town(sim.county(c + 1).towns[0].number)
			for m in [WorldMap.Mode.TERRAIN, WorldMap.Mode.POLITICAL]:
				_set_mode(m)
				for h in [40.0, 120.0, 250.0]:
					cam.look_at_map(markers.county_point(c + 1), h)
					await _shoot(dir, "town-%s-%d" % [WorldMap.Mode.keys()[m].to_lower(), h])
	get_tree().quit()


## Prints the GPU's time in each mode, over Europe from afar and over the Alps up close.
func _gpu_by_mode() -> void:
	var rid := get_viewport().get_viewport_rid()
	for view in [["europe", map.project(16.0, 47.0), 1500.0], ["alps", map.project(9.5, 46.3), 110.0]]:
		cam.look_at_map(view[1], view[2])
		for m in WorldMap.Mode.values():
			_set_mode(m)
			for i in 10:
				await get_tree().process_frame
			var samples := PackedFloat32Array()
			for i in 60:
				await get_tree().process_frame
				samples.append(RenderingServer.viewport_get_measured_render_time_gpu(rid))
			samples.sort()
			print("BENCH %s, %s mode: GPU median %.2f ms" % [view[0], WorldMap.Mode.keys()[m].to_lower(), samples[samples.size() / 2]])
	_set_mode(WorldMap.Mode.TERRAIN)


func _shoot(dir: String, name: String) -> void:
	for i in 8:
		await get_tree().process_frame
	await RenderingServer.frame_post_draw
	get_viewport().get_texture().get_image().save_png(dir.path_join(name + ".png"))
