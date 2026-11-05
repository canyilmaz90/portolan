class_name Sheet
extends Container
## A sheet of vellum in a gilded frame, the look of every panel: the parchment (parchment.gdshader) under its
## content, the frame (ui/art/frame.png, a nine-patch) over its edges. Its children are laid out inside its margins,
## one over another, as a PanelContainer does.

const MARGIN := 30.0

var _back := ColorRect.new()
var _frame := NinePatchRect.new()
var margin := MARGIN
## Whether the rhumb lines and the wind rose show.
var chart := true:
	set(on):
		chart = on
		if _back.material:
			(_back.material as ShaderMaterial).set_shader_parameter("lines", 1.0 if on else 0.0)


func _init() -> void:
	_back.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_back.material = Style.parchment_material()
	_frame.texture = Style.FRAME
	for side in [SIDE_LEFT, SIDE_TOP, SIDE_RIGHT, SIDE_BOTTOM]:
		_frame.set_patch_margin(side, Style.FRAME_MARGIN)
	_frame.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(_back, false, Node.INTERNAL_MODE_FRONT)
	add_child(_frame, false, Node.INTERNAL_MODE_BACK)
	mouse_filter = Control.MOUSE_FILTER_STOP


func _notification(what: int) -> void:
	if what == NOTIFICATION_SORT_CHILDREN:
		var inner := Rect2(Vector2(margin, margin), size - Vector2(margin, margin) * 2.0)
		# The vellum sits inside the frame's moulding; the frame covers the whole rect.
		_back.position = Vector2(6, 6)
		_back.size = size - Vector2(12, 12)
		(_back.material as ShaderMaterial).set_shader_parameter("size", _back.size)
		_frame.position = Vector2.ZERO
		_frame.size = size
		for child in get_children():
			if child is Control and child.visible:
				fit_child_in_rect(child, inner)


func _get_minimum_size() -> Vector2:
	var most := Vector2.ZERO
	for child in get_children():
		if child is Control and child.visible:
			most = most.max(child.get_combined_minimum_size())
	return most + Vector2(margin, margin) * 2.0
