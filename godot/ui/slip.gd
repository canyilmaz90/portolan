class_name Slip
extends Container
## A slip of parchment, the look of the news at the foot of the screen and the ledger's tally: vellum drawn by
## ui/slip.gdshader (its edge torn, browned at the tear, a soft shadow under it), its content set a little inside that
## edge as a panel's would be. Each slip is torn its own way (`set_tear`).

## How far the vellum sits inside the slip's rect (the shader's shadow), and the ink's distance from its edge.
const EDGE := 7.0
const PAD := Vector2(13.0, 4.0)

var _back := ColorRect.new()


func _init() -> void:
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	_back.mouse_filter = Control.MOUSE_FILTER_IGNORE
	var material := ShaderMaterial.new()
	material.shader = Style.SLIP
	material.set_shader_parameter("paper", Style.PAPER_TEXTURE)
	_back.material = material
	add_child(_back, false, Node.INTERNAL_MODE_FRONT)


## Which tear this slip has, so no two are torn alike.
func set_tear(n: float) -> void:
	(_back.material as ShaderMaterial).set_shader_parameter("tear", n)


func _notification(what: int) -> void:
	if what == NOTIFICATION_SORT_CHILDREN:
		_back.position = Vector2.ZERO
		_back.size = size
		(_back.material as ShaderMaterial).set_shader_parameter("size", size)
		var inset := Vector2(EDGE + PAD.x, EDGE + PAD.y)
		for child in get_children():
			if child is Control and child.visible:
				fit_child_in_rect(child, Rect2(inset, size - inset * 2.0))


func _get_minimum_size() -> Vector2:
	var most := Vector2.ZERO
	for child in get_children():
		if child is Control and child.visible:
			most = most.max(child.get_combined_minimum_size())
	return most + Vector2(EDGE + PAD.x, EDGE + PAD.y) * 2.0
