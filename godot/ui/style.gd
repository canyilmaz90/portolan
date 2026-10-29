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
