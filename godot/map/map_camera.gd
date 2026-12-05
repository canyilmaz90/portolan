class_name MapCamera
extends Camera3D
## Looks at a point of the map from a height above the ground there, straight down when far and tilted when near. Pans
## by dragging, with the keys or one finger; zooms toward the cursor with the wheel, or with two fingers. Turns around
## the point looked at and tilts by dragging with the right button (sideways turns, up and down tilts), or with two
## fingers (twisting turns; dragging both up or down tilts); Home brings back north and the tilt it started with, and
## a view turned only a little from north settles on north. Wraps east and west. With the terrain's heights set, it
## finds the ground it sees on the relief rather than at sea level.

## The lowest the camera comes (the user, 16 November: "Can we add more zoom, at least twice?", then "Let's try
## more, like 1.75 -> 1.00"; 5 December, with the towns at one scale, K = 5: "Try 2-3x more zoom": some 1.2 km over
## the ground).
const MIN_HEIGHT := 0.35
## The near plane, as a share of the camera's height, within NEAR_PLANE (world units): close enough that a low view's
## nearest ground is drawn, far enough that the depth keeps its precision.
const NEAR_SHARE := 0.07
const NEAR_PLANE := Vector2(0.02, 0.07)
const MAX_HEIGHT := 6500.0
## The tilt (degrees below the horizon) at the lowest height and from TILT_HEIGHT up.
const NEAR_PITCH := 52.0
const FAR_PITCH := 88.0
const TILT_HEIGHT := 2500.0
## The least and most tilt the player may set at the lowest height. No flatter: the ground hides nothing drawn on it
## (lines, bands, rivers and names are drawn without asking), which holds while the view is steeper than the slopes.
const MIN_PITCH := 35.0
const MAX_PITCH := 80.0
## Degrees turned and tilted for a screen pixel dragged with the right button (a finger's pixel tilts as much).
const TURN_PER_PX := 0.25
const TILT_PER_PX := 0.2
## A right drag turns the view once it has moved this far, so a right click doesn't.
const TURN_SLOP := 6.0
## A view left within this many degrees of north settles on north.
const NORTH_SNAP := 8.0
## Two fingers twist this many degrees before the view turns with them, so a pinch doesn't turn it.
const TWIST_FREE := 10.0
## Two fingers show what they are doing (pinching or tilting) once they have moved this share of the screen's
## shorter side.
const DECIDE_SHARE := 0.015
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

## What two fingers are doing: pinching (zooming, turning and panning) or tilting.
enum Two { UNDECIDED, PINCH, TILT }

## How far the view is turned from north (radians, counter-clockwise seen from above).
var yaw := 0.0
## The tilt at the lowest height (degrees below the horizon); it eases to FAR_PITCH with the height.
var near_pitch := NEAR_PITCH
## Where the right button went down, and whether the drag has begun to turn the view.
var _turn_from = null
var _turning := false
## Home was pressed: north and the first tilt are on their way back.
var _homing := false
var _two := Two.UNDECIDED
## The two fingers' places when the second came down, the angle of the line between them, the twist not yet turned
## into a turn (degrees; past TWIST_FREE the view turns with the fingers), and their mean height on screen.
var _two_start: Array = []
var _pinch_angle := 0.0
var _twist := 0.0
var _tilt_y := 0.0


func _ready() -> void:
	for action in PAN_KEYS:
		if not InputMap.has_action(action):
			InputMap.add_action(action)
			for key in PAN_KEYS[action]:
				var event := InputEventKey.new()
				event.physical_keycode = key
				InputMap.action_add_event(action, event)
	fov = 30.0
	near = 0.07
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
		rect = rect.expand(point if point != null else focus - Vector2(sin(yaw), cos(yaw)) * 4.0 * height)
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
		focus += keys.rotated(-yaw) * height * 0.9 * delta
		_apply()
	# North again: on Home, or when the view is left turned only a little.
	var held := _turning or _touches.size() >= 2
	if _homing or (not held and yaw != 0.0 and absf(yaw) < deg_to_rad(NORTH_SNAP)):
		var ease := 1.0 - exp(-10.0 * delta)
		yaw = lerpf(yaw, 0.0, ease)
		if absf(yaw) < 0.002:
			yaw = 0.0
		if _homing:
			near_pitch = lerpf(near_pitch, NEAR_PITCH, ease)
			if absf(near_pitch - NEAR_PITCH) < 0.05:
				near_pitch = NEAR_PITCH
			_homing = yaw != 0.0 or near_pitch != NEAR_PITCH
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
			MOUSE_BUTTON_LEFT, MOUSE_BUTTON_MIDDLE:
				_grab = ground_at(event.position) if event.pressed else null
			MOUSE_BUTTON_RIGHT:
				_turn_from = event.position if event.pressed else null
				_turning = false
	elif event is InputEventMouseMotion and _turn_from != null:
		if not _turning and event.position.distance_to(_turn_from) > TURN_SLOP:
			_turning = true
		if _turning:
			_homing = false
			yaw = wrapf(yaw - deg_to_rad(event.relative.x * TURN_PER_PX), -PI, PI)
			_tilt_by(event.relative.y * TILT_PER_PX)
			_apply()
	elif event is InputEventMouseMotion and _grab != null:
		_drag_to(event.position)
	elif event is InputEventKey and event.pressed and not event.echo and event.keycode == KEY_HOME:
		_homing = true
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
			_two_fingers()


func _start_touch_gesture() -> void:
	var points := _touches.values()
	_grab = ground_at(points[0]) if points.size() == 1 else null
	if points.size() == 2:
		_two = Two.UNDECIDED
		_two_start = points.duplicate()
		_pinch_distance = points[0].distance_to(points[1])
		_pinch_angle = (points[1] - points[0]).angle()
		_twist = 0.0
		_grab = ground_at((points[0] + points[1]) / 2.0)


## Two fingers moved: once they have shown what they are doing, they pinch (zoom by their distance, turn by their
## twist, pan by their middle) or tilt (both dragged up or down together).
func _two_fingers() -> void:
	var points := _touches.values()
	var middle: Vector2 = (points[0] + points[1]) / 2.0
	if _two == Two.UNDECIDED:
		var moves: Array[Vector2] = [points[0] - _two_start[0], points[1] - _two_start[1]]
		var least := minf(moves[0].length(), moves[1].length())
		var most := maxf(moves[0].length(), moves[1].length())
		var size := get_viewport().get_visible_rect().size
		var decide := DECIDE_SHARE * minf(size.x, size.y)
		var upright := moves.all(func(m: Vector2) -> bool: return absf(m.y) > 2.0 * absf(m.x))
		var spread := absf(points[0].distance_to(points[1]) - _two_start[0].distance_to(_two_start[1]))
		if least > decide and upright and moves[0].y * moves[1].y > 0.0 and spread < least:
			_two = Two.TILT
			_tilt_y = middle.y
		elif least > decide or most > 2.0 * decide:
			_two = Two.PINCH
		else:
			return
	_homing = false
	if _two == Two.TILT:
		_tilt_by((middle.y - _tilt_y) * TILT_PER_PX)
		_tilt_y = middle.y
		_apply()
		return
	var distance: float = points[0].distance_to(points[1])
	if _pinch_distance > 0.0 and distance > 0.0:
		height = clampf(height * _pinch_distance / distance, MIN_HEIGHT, MAX_HEIGHT)
		_target_height = height
	_pinch_distance = distance
	# On screen y runs down, so a growing angle is a clockwise twist, and the map turns with the fingers.
	var angle: float = (points[1] - points[0]).angle()
	var twisted := rad_to_deg(wrapf(angle - _pinch_angle, -PI, PI))
	_pinch_angle = angle
	if absf(_twist) < TWIST_FREE:
		_twist += twisted
	else:
		yaw = wrapf(yaw + deg_to_rad(twisted), -PI, PI)
	_apply()
	if _grab != null:
		_drag_to(middle)


## Tilts the view by `degrees` (less is flatter) at the height it is at: the tilt at the lowest height is set to what
## gives it, within its limits. From far up the view looks straight down whatever is set.
func _tilt_by(degrees: float) -> void:
	var eased := sqrt(clampf(inverse_lerp(MIN_HEIGHT, TILT_HEIGHT, height), 0.0, 1.0))
	if eased > 0.95:
		return
	var pitch := lerpf(near_pitch, FAR_PITCH, eased) + degrees
	near_pitch = clampf((pitch - FAR_PITCH * eased) / (1.0 - eased), MIN_PITCH, MAX_PITCH)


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
	var t := clampf(inverse_lerp(MIN_HEIGHT, TILT_HEIGHT, height), 0.0, 1.0)
	var pitch := deg_to_rad(lerpf(near_pitch, FAR_PITCH, sqrt(t)))
	var back := height / tan(pitch)
	_ground = 0.0
	if heights != null and height_scale > 0.0:
		# Over the ground about the focus, but never lower over a peak at the focus or under the camera than its
		# height over the ground there (in a valley among mountains the mean lies low).
		var under := focus + Vector2(sin(yaw), cos(yaw)) * back
		var highest := maxf(heights.surface_at(focus.x, focus.y), heights.surface_at(posmod(under.x, map_size.x), under.y))
		_ground = maxf(_ground_near(focus), highest) * height_scale
	position = Vector3(focus.x + sin(yaw) * back, _ground + height, focus.y + cos(yaw) * back)
	rotation = Vector3(-pitch, yaw, 0.0)
	near = clampf(NEAR_SHARE * height, NEAR_PLANE.x, NEAR_PLANE.y)
