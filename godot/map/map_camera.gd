class_name MapCamera
extends Camera3D
## Looks at a point of the map from a height above the ground there, straight down when far and tilted when near. Pans
## by dragging, with the keys or one finger; zooms toward the cursor with the wheel, or with two fingers. Wraps east and
## west. With the terrain's heights set, it finds the ground it sees on the relief rather than at sea level.

const MIN_HEIGHT := 25.0
const MAX_HEIGHT := 6500.0
## The tilt (degrees below the horizon) at the lowest height and from TILT_HEIGHT up.
const NEAR_PITCH := 52.0
const FAR_PITCH := 88.0
const TILT_HEIGHT := 2500.0
## Pan keys: WASD, by their place on the keyboard (so any layout), and the arrows.
const PAN_KEYS := {
	"pan_left": [KEY_A, KEY_LEFT], "pan_right": [KEY_D, KEY_RIGHT], "pan_up": [KEY_W, KEY_UP], "pan_down": [KEY_S, KEY_DOWN],
}

var map_size := Vector2(8192, 4096)
## The point looked at, in map pixels.
var focus := Vector2(4400, 1250)
var height := 2000.0
## The terrain's heights and how high they stand (world units a metre); the camera rises with the ground at its focus.
var heights: Heights
var height_scale := 0.0
var _ground := 0.0
var _target_height := height
## Where the wheel zoom heads, on screen.
var _zoom_anchor := Vector2.ZERO
## The map point held under the mouse or a finger while dragging.
var _grab = null
var _touches := {}
var _pinch_distance := 0.0


func _ready() -> void:
	for action in PAN_KEYS:
		if not InputMap.has_action(action):
			InputMap.add_action(action)
			for key in PAN_KEYS[action]:
				var event := InputEventKey.new()
				event.physical_keycode = key
				InputMap.action_add_event(action, event)
	fov = 30.0
	near = 1.0
	far = 40000.0
	_apply()


## Sets how high the terrain's ground stands (world units a metre), which the camera rises with.
func set_height_scale(scale: float) -> void:
	if scale != height_scale:
		height_scale = scale
		_apply()


func look_at_map(point: Vector2, new_height: float) -> void:
	focus = point
	height = clampf(new_height, MIN_HEIGHT, MAX_HEIGHT)
	_target_height = height
	_apply()


## Screen pixels per map pixel at the point looked at.
func pixels_per_map_pixel() -> float:
	var distance := position.distance_to(Vector3(focus.x, _ground, focus.y))
	return get_window().size.y / (2.0 * distance * tan(deg_to_rad(fov) / 2.0))


## The map point under a screen position, or null above the horizon.
func ground_at(screen: Vector2):
	var origin := project_ray_origin(screen)
	var dir := project_ray_normal(screen)
	if heights != null and height_scale > 0.0:
		var hit = heights.raycast(origin, dir, height_scale)
		return null if hit == null else Vector2(hit.x, hit.z)
	return _sea_level_at(origin, dir)


## The part of the map the camera sees, as a rectangle in map pixels (x may run past the map's edges), with a margin
## for ground that rises into view from beyond it.
func view_rect() -> Rect2:
	var size := get_viewport().get_visible_rect().size
	var rect := Rect2(focus, Vector2.ZERO)
	for corner in [Vector2.ZERO, Vector2(size.x, 0.0), Vector2(0.0, size.y), size]:
		var point = _sea_level_at(project_ray_origin(corner), project_ray_normal(corner))
		rect = rect.expand(point if point != null else focus + Vector2(0.0, -4.0 * height))
	return rect.grow(0.15 * height + 10.0)


## The ground's mean height in metres around a point, over an area that grows with the camera's height, so the camera
## glides over the relief rather than bobbing with every peak.
func _ground_near(point: Vector2) -> float:
	var reach := clampf(0.4 * height, 4.0, 80.0)
	var total := 0.0
	for dz in [-1.0, 0.0, 1.0]:
		for dx in [-1.0, 0.0, 1.0]:
			total += heights.surface_at(point.x + dx * reach, point.y + dz * reach)
	return total / 9.0


func _sea_level_at(origin: Vector3, dir: Vector3):
	if dir.y > -1e-4:
		return null
	var hit := origin + dir * (-origin.y / dir.y)
	return Vector2(hit.x, hit.z)


func _process(delta: float) -> void:
	var keys := Input.get_vector("pan_left", "pan_right", "pan_up", "pan_down")
	if keys != Vector2.ZERO:
		focus += keys * height * 0.9 * delta
		_apply()
	if absf(_target_height - height) > height * 0.001:
		var before = ground_at(_zoom_anchor)
		height = lerpf(height, _target_height, 1.0 - exp(-14.0 * delta))
		_apply()
		var after = ground_at(_zoom_anchor)
		if before != null and after != null:
			focus += before - after
			_apply()


func _unhandled_input(event: InputEvent) -> void:
	# Touch arrives as touch events; the mouse events Godot makes from it are ignored here. On Android every finger move
	# arrives only with disable_scroll_deadzone on (project.godot): without it Godot drops a pinch's moves until the
	# fingers' midpoint moves.
	if event is InputEventMouse and event.device == InputEvent.DEVICE_ID_EMULATION:
		return
	if event is InputEventMouseButton:
		match event.button_index:
			MOUSE_BUTTON_WHEEL_UP, MOUSE_BUTTON_WHEEL_DOWN:
				if event.pressed:
					var factor := 0.8 if event.button_index == MOUSE_BUTTON_WHEEL_UP else 1.25
					_target_height = clampf(_target_height * factor, MIN_HEIGHT, MAX_HEIGHT)
					_zoom_anchor = event.position
			MOUSE_BUTTON_LEFT, MOUSE_BUTTON_RIGHT, MOUSE_BUTTON_MIDDLE:
				_grab = ground_at(event.position) if event.pressed else null
	elif event is InputEventMouseMotion and _grab != null:
		_drag_to(event.position)
	elif event is InputEventScreenTouch:
		if event.pressed:
			_touches[event.index] = event.position
		else:
			_touches.erase(event.index)
		_start_touch_gesture()
	elif event is InputEventScreenDrag and _touches.has(event.index):
		_touches[event.index] = event.position
		if _touches.size() == 1 and _grab != null:
			_drag_to(event.position)
		elif _touches.size() == 2:
			_pinch()


func _start_touch_gesture() -> void:
	var points := _touches.values()
	_grab = ground_at(points[0]) if points.size() == 1 else null
	if points.size() == 2:
		_pinch_distance = points[0].distance_to(points[1])
		_grab = ground_at((points[0] + points[1]) / 2.0)


func _pinch() -> void:
	var points := _touches.values()
	var middle: Vector2 = (points[0] + points[1]) / 2.0
	var distance: float = points[0].distance_to(points[1])
	if _pinch_distance > 0.0 and distance > 0.0:
		height = clampf(height * _pinch_distance / distance, MIN_HEIGHT, MAX_HEIGHT)
		_target_height = height
	_pinch_distance = distance
	_apply()
	if _grab != null:
		_drag_to(middle)


## Moves the camera so the grabbed map point sits under `screen`.
func _drag_to(screen: Vector2) -> void:
	var now = ground_at(screen)
	if now == null:
		return
	focus += _grab - now
	_apply()


func _apply() -> void:
	var shift := floorf(focus.x / map_size.x) * map_size.x
	focus.x -= shift
	if _grab != null:
		_grab.x -= shift
	focus.y = clampf(focus.y, 0.0, map_size.y)
	_ground = _ground_near(focus) * height_scale if heights != null and height_scale > 0.0 else 0.0
	var t := clampf(inverse_lerp(MIN_HEIGHT, TILT_HEIGHT, height), 0.0, 1.0)
	var pitch := deg_to_rad(lerpf(NEAR_PITCH, FAR_PITCH, sqrt(t)))
	position = Vector3(focus.x, _ground + height, focus.y + height / tan(pitch))
	rotation = Vector3(-pitch, 0.0, 0.0)
