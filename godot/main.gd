extends Node3D
## The map of 1483 and the game running on the sim's own thread (the bridge's SimHost), with frame times on screen.
## Until war exists (step 5), the conquest button hands 500 random counties to random nations, through the same
## orders queue as any command.
##
##   godot --path godot -- --bench <dir>
## saves screenshots into <dir>, times a pan with conquests, prints the result and quits.

## Days per second at each speed.
const SPEEDS := [1, 3, 10, 30, 100]
const BATCH := 500
const CONTENT := "res://data/content.bin"
## Whose orders the buttons give, until a nation can be chosen.
const PLAYER := "ottomans"

@onready var map: WorldMap = $Map
@onready var cam: MapCamera = $Camera
@onready var info: Label = $Hud/Info
@onready var hover: Label = $Hud/Hover

var sim := SimHost.new()
var player := 0
var speed := 2
var paused := false
var load_ms := 0
var conquests := 0
var last_apply_ms := 0.0
## Recent frame times in ms, oldest first.
var frames := PackedFloat32Array()
## Whether this frame applied a batch (for the bench).
var applied_this_frame := false
## The last message from the sim, for the HUD.
var message := ""


func _ready() -> void:
	var start := Time.get_ticks_msec()
	map.load_map()
	cam.map_size = Vector2(map.width, map.height)
	cam.look_at_map(map.project(18.0, 46.0), 1800.0)
	var error := sim.start(FileAccess.get_file_as_bytes(CONTENT), 1483, SPEEDS[speed], paused)
	if error:
		push_error(error)
	map.set_holders(sim.holders())
	player = sim.nation_number(PLAYER)
	load_ms = Time.get_ticks_msec() - start
	RenderingServer.viewport_set_measure_render_time(get_viewport().get_viewport_rid(), true)

	$Hud/Buttons/Pause.pressed.connect(_toggle_pause)
	$Hud/Buttons/Slower.pressed.connect(_change_speed.bind(-1))
	$Hud/Buttons/Faster.pressed.connect(_change_speed.bind(1))
	$Hud/Buttons/Conquer.pressed.connect(_conquer)

	var args := OS.get_cmdline_user_args()
	if args.has("--bench"):
		var i := args.find("--bench")
		_bench(args[i + 1] if i + 1 < args.size() else "user://bench")


func _process(delta: float) -> void:
	frames.append(delta * 1000.0)
	if frames.size() > 240:
		frames = frames.slice(-240)
	var changes := sim.poll()
	applied_this_frame = not changes.is_empty()
	if applied_this_frame:
		var start := Time.get_ticks_usec()
		map.apply_changes(changes)
		last_apply_ms = (Time.get_ticks_usec() - start) / 1000.0
		conquests += changes.size() / 2
	for line in sim.take_messages():
		message = line
		print(line)
	map.show_level_for(cam.pixels_per_map_pixel())
	_show_info()
	_show_hover()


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
		KEY_C:
			_conquer()


## Orders 500 random counties to random nations; carried out when the day runs.
func _conquer() -> void:
	var error := sim.submit(player, {"type": "debug_conquer", "count": BATCH})
	if error:
		message = error


func _toggle_pause() -> void:
	paused = not paused
	sim.set_paused(paused)
	$Hud/Buttons/Pause.text = "Play" if paused else "Pause"


func _change_speed(step: int) -> void:
	speed = clampi(speed + step, 0, SPEEDS.size() - 1)
	sim.set_days_per_second(SPEEDS[speed])


func _show_info() -> void:
	var recent := frames.slice(-120)
	var worst := 0.0
	var total := 0.0
	for ms in recent:
		worst = maxf(worst, ms)
		total += ms
	var gpu := RenderingServer.viewport_get_measured_render_time_gpu(get_viewport().get_viewport_rid())
	info.text = "%s · %s · %d days/s\n%d fps · frame %.1f ms, worst %.1f (last 2 s) · GPU %.2f ms · %s\n%d counties changed hands · last batch applied in %.2f ms · map loaded in %d ms · detail %s%s" % [
		sim.date(), "paused" if paused else "running", SPEEDS[speed],
		Engine.get_frames_per_second(), total / maxi(recent.size(), 1), worst, gpu, RenderingServer.get_video_adapter_name(),
		conquests, last_apply_ms, load_ms, WorldMap.LEVELS[map.level], "\n" + message if message else "",
	]


func _show_hover() -> void:
	var point = cam.ground_at(get_viewport().get_mouse_position())
	var county := 0 if point == null else map.county_at(point)
	if county == 0:
		hover.text = ""
		return
	var holder := map.holder_of(county)
	hover.text = "%s (%s) · %s" % [
		map.counties[county - 1].name, map.counties[county - 1].province,
		map.holders[holder - 1].name if holder > 0 else "no state",
	]


func _bench(dir: String) -> void:
	dir = ProjectSettings.globalize_path(dir)
	DirAccess.make_dir_recursive_absolute(dir)
	DisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_DISABLED)
	sim.set_paused(true)
	var views := [
		["world", map.project(15.0, 22.0), 6500.0],
		["europe", map.project(16.0, 47.0), 1500.0],
		["anatolia", map.project(31.0, 39.5), 400.0],
		["istanbul", map.project(28.9, 41.0), 70.0],
	]
	for view in views:
		cam.look_at_map(view[1], view[2])
		await _shoot(dir, view[0])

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
	print("BENCH %s · %dx%d · map loaded in %d ms (levels built in %s ms)" % [
		RenderingServer.get_video_adapter_name(), get_window().size.x, get_window().size.y, load_ms, map.build_ms])
	print("BENCH %d frames in 10 s · frame median %.2f ms, p99 %.2f, max %.2f · GPU median %.2f ms, max %.2f" % [
		times.size(), times[times.size() / 2], times[int(times.size() * 0.99)], times[-1], gpu[gpu.size() / 2], gpu[-1]])
	print("BENCH %d frames applied a batch: max %.2f ms · %d counties changed hands, last batch applied in %.2f ms" % [
		batch_times.size(), Array(batch_times).max() if batch_times.size() else 0.0, conquests, last_apply_ms])
	get_tree().quit()


func _shoot(dir: String, name: String) -> void:
	for i in 8:
		await get_tree().process_frame
	await RenderingServer.frame_post_draw
	get_viewport().get_texture().get_image().save_png(dir.path_join(name + ".png"))
