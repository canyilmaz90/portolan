class_name Style
## The interface's look (design.md, art direction): dark navy panels with gold edges, Cinzel for titles and EB
## Garamond for the rest.

const PANEL := Color(0.07, 0.1, 0.16, 0.94)
const PANEL_LIGHT := Color(0.11, 0.15, 0.23, 0.96)
const GOLD := Color(0.78, 0.63, 0.33)
const GOLD_BRIGHT := Color(0.93, 0.8, 0.5)
const TEXT := Color(0.92, 0.88, 0.78)
const MUTED := Color(0.66, 0.62, 0.53)

static var title_font: Font
static var body_font: Font
static var italic_font: Font


static func theme() -> Theme:
	title_font = _font("res://fonts/Cinzel.ttf", 600)
	body_font = _font("res://fonts/EBGaramond.ttf", 450)
	italic_font = _font("res://fonts/EBGaramond-Italic.ttf", 450)
	var t := Theme.new()
	t.default_font = body_font
	t.default_font_size = 18
	t.set_color("font_color", "Label", TEXT)
	t.set_color("font_outline_color", "Label", Color(0, 0, 0, 0.6))
	t.set_stylebox("panel", "PanelContainer", panel(PANEL))
	t.set_stylebox("panel", "Panel", panel(PANEL))
	for state in ["normal", "hover", "pressed", "hover_pressed", "disabled", "focus"]:
		var box := panel({"normal": PANEL_LIGHT, "hover": Color(0.16, 0.2, 0.3), "pressed": Color(0.2, 0.17, 0.1),
			"hover_pressed": Color(0.25, 0.21, 0.12), "disabled": PANEL, "focus": PANEL_LIGHT}[state], 1)
		box.content_margin_left = 10
		box.content_margin_right = 10
		box.content_margin_top = 4
		box.content_margin_bottom = 4
		if state == "focus":
			box.draw_center = false
		t.set_stylebox(state, "Button", box)
	t.set_color("font_color", "Button", TEXT)
	t.set_color("font_hover_color", "Button", GOLD_BRIGHT)
	t.set_color("font_pressed_color", "Button", GOLD_BRIGHT)
	t.set_color("font_hover_pressed_color", "Button", GOLD_BRIGHT)
	t.set_font("font", "Button", title_font)
	t.set_font_size("font_size", "Button", 16)
	t.set_stylebox("separator", "HSeparator", _line())
	t.set_constant("separation", "HSeparator", 10)
	return t


## A panel's box: a fill with a gold edge.
static func panel(fill: Color, border := 2) -> StyleBoxFlat:
	var box := StyleBoxFlat.new()
	box.bg_color = fill
	box.border_color = GOLD
	box.set_border_width_all(border)
	box.set_corner_radius_all(3)
	box.content_margin_left = 14
	box.content_margin_right = 14
	box.content_margin_top = 10
	box.content_margin_bottom = 10
	box.shadow_color = Color(0, 0, 0, 0.35)
	box.shadow_size = 6
	return box


## A label in one of the interface's styles: "title", "heading", "body", "muted" or "italic".
static func label(text: String, kind := "body", size := 0) -> Label:
	var l := Label.new()
	l.text = text
	match kind:
		"title":
			l.add_theme_font_override("font", title_font)
			l.add_theme_font_size_override("font_size", size if size else 24)
			l.add_theme_color_override("font_color", GOLD_BRIGHT)
		"heading":
			l.add_theme_font_override("font", title_font)
			l.add_theme_font_size_override("font_size", size if size else 16)
			l.add_theme_color_override("font_color", GOLD)
		"muted":
			l.add_theme_font_size_override("font_size", size if size else 16)
			l.add_theme_color_override("font_color", MUTED)
		"italic":
			l.add_theme_font_override("font", italic_font)
			l.add_theme_font_size_override("font_size", size if size else 18)
		_:
			if size:
				l.add_theme_font_size_override("font_size", size)
	return l


## A framed box for the large panels: a navy gradient with fine grain, a gold double rule and gold corners, painted
## once into a nine-patch.
static func frame() -> StyleBox:
	if _frame:
		return _frame
	var size := 96
	var image := Image.create_empty(size, size, false, Image.FORMAT_RGBA8)
	var rng := RandomNumberGenerator.new()
	rng.seed = 1483
	var top := Color(0.1, 0.13, 0.2, 0.96)
	var bottom := Color(0.05, 0.075, 0.12, 0.96)
	for y in size:
		for x in size:
			var c := top.lerp(bottom, float(y) / size)
			var grain := rng.randf_range(-0.012, 0.012)
			image.set_pixel(x, y, Color(c.r + grain, c.g + grain, c.b + grain * 1.4, c.a))
	var gold := GOLD
	var dim := Color(GOLD, 0.45)
	for i in size:
		for edge in [[i, 0], [i, size - 1], [0, i], [size - 1, i]]:
			image.set_pixel(edge[0], edge[1], gold)
		for edge in [[i, 3], [i, size - 4], [3, i], [size - 4, i]]:
			if i >= 3 and i <= size - 4:
				image.set_pixel(edge[0], edge[1], dim)
	# A gold diamond at each corner, over the rules.
	for corner: Vector2i in [Vector2i(3, 3), Vector2i(size - 4, 3), Vector2i(3, size - 4), Vector2i(size - 4, size - 4)]:
		for dy in range(-4, 5):
			for dx in range(-4, 5):
				if absi(dx) + absi(dy) <= 4:
					var p := corner + Vector2i(dx, dy)
					if p.x >= 0 and p.y >= 0 and p.x < size and p.y < size:
						image.set_pixel(p.x, p.y, GOLD_BRIGHT if absi(dx) + absi(dy) <= 2 else gold)
	var box := StyleBoxTexture.new()
	box.texture = ImageTexture.create_from_image(image)
	for side in [SIDE_LEFT, SIDE_TOP, SIDE_RIGHT, SIDE_BOTTOM]:
		box.set_texture_margin(side, 10)
		box.set_content_margin(side, 16)
	box.axis_stretch_horizontal = StyleBoxTexture.AXIS_STRETCH_MODE_STRETCH
	box.axis_stretch_vertical = StyleBoxTexture.AXIS_STRETCH_MODE_STRETCH
	_frame = box
	return box


static var _frame: StyleBox


## A card: a lighter rounded box that a row of a list sits in.
static func card(lit := false) -> StyleBoxFlat:
	var box := StyleBoxFlat.new()
	box.bg_color = Color(0.15, 0.19, 0.28, 0.9) if lit else Color(0.11, 0.14, 0.21, 0.85)
	box.border_color = Color(GOLD, 0.8) if lit else Color(GOLD, 0.22)
	box.set_border_width_all(1)
	box.set_corner_radius_all(4)
	box.content_margin_left = 10
	box.content_margin_right = 10
	box.content_margin_top = 7
	box.content_margin_bottom = 7
	return box


## A game-icons.net symbol (ui/icons/<name>.svg), `size` pixels, tinted; an empty box if there's no such symbol.
static func icon(name: String, size := 20, tint := GOLD, tip := "") -> TextureRect:
	var picture := TextureRect.new()
	var path := "res://ui/icons/%s.svg" % name
	if name != "" and ResourceLoader.exists(path):
		picture.texture = load(path)
	picture.custom_minimum_size = Vector2(size, size)
	picture.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	picture.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	picture.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	picture.modulate = tint
	picture.tooltip_text = tip
	picture.mouse_filter = Control.MOUSE_FILTER_PASS if tip else Control.MOUSE_FILTER_IGNORE
	return picture


## A chip: a small rounded box with a symbol and a value, its tooltip saying what it is.
static func chip(icon_name: String, value: String, tip := "", tint := TEXT) -> PanelContainer:
	var box := PanelContainer.new()
	var style := StyleBoxFlat.new()
	style.bg_color = Color(0.04, 0.06, 0.1, 0.7)
	style.border_color = Color(GOLD, 0.3)
	style.set_border_width_all(1)
	style.set_corner_radius_all(10)
	style.content_margin_left = 7
	style.content_margin_right = 9
	style.content_margin_top = 2
	style.content_margin_bottom = 2
	box.add_theme_stylebox_override("panel", style)
	box.tooltip_text = tip
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 5)
	row.mouse_filter = Control.MOUSE_FILTER_IGNORE
	row.add_child(icon(icon_name, 18))
	var text := label(value, "body", 16)
	text.add_theme_color_override("font_color", tint)
	text.mouse_filter = Control.MOUSE_FILTER_IGNORE
	row.add_child(text)
	box.add_child(row)
	return box


## A section's heading: its title between two thin gold rules.
static func section(title: String) -> HBoxContainer:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 8)
	for i in 2:
		var rule := HSeparator.new()
		rule.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		rule.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		if i == 0:
			rule.custom_minimum_size.x = 14
			rule.size_flags_horizontal = Control.SIZE_FILL
		row.add_child(rule)
		if i == 0:
			row.add_child(label(title.to_upper(), "heading", 14))
	return row


## A thin framed bar filled to `fraction` in `color`, with `text` over it; `split` colors the rest instead of
## leaving it dark (a war score's two sides).
static func bar(fraction: float, color: Color, text := "", split := Color(0, 0, 0, 0)) -> Control:
	var bar := ProgressBar.new()
	bar.min_value = 0.0
	bar.max_value = 1.0
	bar.value = clampf(fraction, 0.0, 1.0)
	bar.show_percentage = false
	bar.custom_minimum_size = Vector2(0, 18 if text else 8)
	bar.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var back := StyleBoxFlat.new()
	back.bg_color = split if split.a > 0.0 else Color(0.03, 0.04, 0.07, 0.9)
	back.border_color = Color(GOLD, 0.45)
	back.set_border_width_all(1)
	back.set_corner_radius_all(3)
	var fill := StyleBoxFlat.new()
	fill.bg_color = color
	fill.set_corner_radius_all(3)
	bar.add_theme_stylebox_override("background", back)
	bar.add_theme_stylebox_override("fill", fill)
	if text:
		var words := label(text, "body", 14)
		words.set_anchors_preset(Control.PRESET_FULL_RECT)
		words.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		words.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
		words.add_theme_constant_override("outline_size", 6)
		words.add_theme_color_override("font_outline_color", Color(0, 0, 0, 0.85))
		bar.add_child(words)
	return bar


static func _font(path: String, weight: int) -> Font:
	var font := FontVariation.new()
	font.base_font = load(path)
	font.variation_opentype = {TextServerManager.get_primary_interface().name_to_tag("wght"): weight}
	return font


static func _line() -> StyleBoxLine:
	var line := StyleBoxLine.new()
	line.color = Color(GOLD, 0.45)
	line.thickness = 1
	return line
