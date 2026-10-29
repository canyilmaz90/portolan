extends Node3D
## The map of 1483 and the game running on the sim's own thread (the bridge's SimHost). Selecting goes country first:
## a click picks the nation holding the county (lit with its subjects), a second click on its land picks the province
## and the county; right-click or Escape steps back. Until war exists (step 5), the conquest button hands 500 random
## counties to random nations, through the same orders queue as any command.
##
##   godot --path godot -- --bench <dir>
## saves screenshots into <dir>, times a pan with conquests, prints the result and quits;
##   godot --path godot -- --views <dir>
## only saves the screenshots (and prints the GPU's time in each mode);
##   godot --path godot -- --gpu
## only prints the GPU's time in each mode.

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
## Whose orders the buttons give, until a nation can be chosen.
const PLAYER := "ottomans"
## The least time between placing names again after borders change.
const NAMES_EVERY_MS := 500
## How far a press may move and still count as a click (screen pixels).
const CLICK_SLOP := 6.0

@onready var map: WorldMap = $Map
@onready var terrain: Terrain = $Terrain
@onready var names: Names = $Names
@onready var marks: Marks = $Marks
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
var hovered_county := 0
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
	player = sim.nation_number(PLAYER)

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

	var me := sim.nation(player)
	hud.set_player(me.name, me.color)
	hud.pause_pressed.connect(_toggle_pause)
	hud.speed_pressed.connect(_change_speed)
	hud.conquer_pressed.connect(_conquer)
	hud.nation_pressed.connect(_select_nation)
	hud.county_pressed.connect(_select_county)
	hud.close_pressed.connect(_clear_selection)
	hud.mode_pressed.connect(_set_mode)
	_set_mode(mode)

	var args := OS.get_cmdline_user_args()
	if args.has("--gpu"):
		DisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_DISABLED)
		while names.busy():
			await get_tree().process_frame
		await _gpu_by_mode()
		get_tree().quit()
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
		if selected_nation or selected_county:
			_show_selection()
	if (_moved_realms.size() or _moved_provinces.size()) and Time.get_ticks_msec() - _names_at >= NAMES_EVERY_MS:
		_place_names()
	names.process()
	for line in sim.take_messages():
		message = line
		print(line)
	_update_view()
	map.show_level_for(cam.pixels_per_map_pixel())
	_show_hover()
	hud.set_status(sim.date(), paused, speed, SPEEDS.size())
	_show_dev()


func _unhandled_input(event: InputEvent) -> void:
	# Touch arrives as touch events; the mouse events Godot makes from them are left to the camera to ignore.
	if event is InputEventMouse and event.device == InputEvent.DEVICE_ID_EMULATION:
		return
	if event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT or event is InputEventScreenTouch:
		if event.pressed:
			_press_at = event.position
		elif _press_at != null and event.position.distance_to(_press_at) < CLICK_SLOP:
			_select_at(event.position)
			_press_at = null
	elif event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_RIGHT and event.pressed:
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
		KEY_1, KEY_2, KEY_3:
			_set_mode((event.keycode - KEY_1) as WorldMap.Mode)
		KEY_C:
			_conquer()
		KEY_ESCAPE:
			_step_back()


## Country first: a county of another nation picks that nation; one of the picked nation's, or land no state holds,
## picks the province and the county.
func _select_at(screen: Vector2) -> void:
	var point = cam.ground_at(screen)
	var county := 0 if point == null else map.county_at(point)
	if county == 0:
		_clear_selection()
	elif map.holder_of(county) != 0 and map.holder_of(county) != selected_nation:
		_select_nation(map.holder_of(county))
	else:
		_select_county(county)


func _select_nation(nation: int) -> void:
	selected_nation = nation
	selected_province = 0
	selected_county = 0
	_show_selection()


func _select_county(county: int) -> void:
	selected_county = county
	selected_province = map.province_of(county)
	selected_nation = map.holder_of(county)
	_show_selection()


func _step_back() -> void:
	if selected_county and selected_nation:
		_select_nation(selected_nation)
	else:
		_clear_selection()


func _clear_selection() -> void:
	selected_nation = 0
	selected_province = 0
	selected_county = 0
	_show_selection()


func _show_selection() -> void:
	if selected_county:
		selected_province = map.province_of(selected_county)
		hud.show_province(sim.province(selected_province), selected_county, sim.county(selected_county), _nation_name, _county_name)
	elif selected_nation:
		hud.show_nation(sim.nation(selected_nation), _nation_name, _county_name)
	else:
		hud.hide_panel()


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
func _set_mode(new_mode: WorldMap.Mode) -> void:
	mode = new_mode
	RenderingServer.global_shader_parameter_set("map_mode", mode)
	var chart := mode == WorldMap.Mode.PORTOLAN
	if chart and not marks.built:
		# Built the first time the chart shows (about a second, mostly the ports' names).
		marks.build(terrain.heights, map, sim)
		names.place_ports(map, sim.towns(), terrain.coast_bytes)
	marks.visible = chart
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
