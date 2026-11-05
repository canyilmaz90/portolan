class_name Style
## The interface's look (design.md, art direction): panels are sheets of vellum in gilded frames, written in dark ink
## with red rubrics as the charts and books of the age were; titles in Cinzel on tooled leather; everything clickable a
## gilt medallion or tile with its symbol in relief, named on hover. The art is drawn by `npm run ui:build` into
## ui/art/; symbols are game-icons.net's (ui/icons/).

const INK := Color(0.17, 0.11, 0.06)
const INK_SOFT := Color(0.38, 0.29, 0.19)
const RUBRIC := Color(0.56, 0.13, 0.1)
const INK_GREEN := Color(0.16, 0.4, 0.18)
const INK_RED := Color(0.62, 0.14, 0.11)
const PAPER := Color(0.91, 0.85, 0.71)
const GOLD := Color(0.78, 0.63, 0.33)
const GOLD_BRIGHT := Color(0.96, 0.84, 0.52)
## Light text over the map (the date, the news' shadows).
const TEXT := Color(0.95, 0.91, 0.8)

const FRAME := preload("res://ui/art/frame.png")
const FRAME_MARGIN := 72
const FRAME_SMALL := preload("res://ui/art/frame_small.png")
const BAND := preload("res://ui/art/band.png")
const PAPER_TEXTURE := preload("res://ui/art/parchment.jpg")
const ROSE := preload("res://ui/art/rose.png")
const MEDALLIONS := {
	"normal": preload("res://ui/art/medallion.png"),
	"hover": preload("res://ui/art/medallion_hover.png"),
	"pressed": preload("res://ui/art/medallion_pressed.png"),
	"lit": preload("res://ui/art/medallion_lit.png"),
	"disabled": preload("res://ui/art/medallion_disabled.png"),
}
const TILES := {
	"normal": preload("res://ui/art/tile.png"),
	"hover": preload("res://ui/art/tile_hover.png"),
	"empty": preload("res://ui/art/tile_empty.png"),
	"disabled": preload("res://ui/art/tile_disabled.png"),
}
const PARCHMENT := preload("res://ui/parchment.gdshader")
const GILT := preload("res://ui/gilt.gdshader")

static var title_font: Font
static var body_font: Font
static var italic_font: Font
static var fell_font: Font


static func theme() -> Theme:
	title_font = _font("res://fonts/Cinzel.ttf", 600)
	body_font = _font("res://fonts/EBGaramond.ttf", 500)
	italic_font = _font("res://fonts/EBGaramond-Italic.ttf", 500)
	fell_font = load("res://fonts/IMFellEnglish-Italic.ttf")
	var t := Theme.new()
	t.default_font = body_font
	t.default_font_size = 18
	t.set_color("font_color", "Label", INK)
	# Tooltips: a slip of vellum with a thin gold edge, in ink.
	t.set_stylebox("panel", "TooltipPanel", slip())
	t.set_color("font_color", "TooltipLabel", INK)
	t.set_font("font", "TooltipLabel", body_font)
	t.set_font_size("font_size", "TooltipLabel", 17)
	# Menus that drop from a tile or medallion: vellum, ink, a gold edge; greyed items in faded ink.
	var menu := slip()
	menu.content_margin_top = 6
	menu.content_margin_bottom = 6
	t.set_stylebox("panel", "PopupMenu", menu)
	var lit := StyleBoxFlat.new()
	lit.bg_color = Color(GOLD, 0.35)
	lit.set_corner_radius_all(2)
	t.set_stylebox("hover", "PopupMenu", lit)
	t.set_color("font_color", "PopupMenu", INK)
	t.set_color("font_hover_color", "PopupMenu", INK)
	t.set_color("font_disabled_color", "PopupMenu", Color(INK_SOFT, 0.6))
	t.set_font("font", "PopupMenu", body_font)
	t.set_font_size("font_size", "PopupMenu", 18)
	t.set_constant("v_separation", "PopupMenu", 8)
	# Text buttons, only in the menus (the opening screen, the game menu): tooled leather with gold letters.
	for state in ["normal", "hover", "pressed", "hover_pressed", "disabled", "focus"]:
		var box := band()
		box.modulate_color = {"normal": Color.WHITE, "hover": Color(1.25, 1.18, 1.1), "pressed": Color(0.8, 0.75, 0.72),
			"hover_pressed": Color(1.1, 1.05, 1.0), "disabled": Color(0.6, 0.6, 0.6), "focus": Color.WHITE}[state]
		if state == "focus":
			box.draw_center = false
		t.set_stylebox(state, "Button", box)
	t.set_color("font_color", "Button", GOLD_BRIGHT)
	t.set_color("font_hover_color", "Button", Color(1.0, 0.94, 0.74))
	t.set_color("font_pressed_color", "Button", GOLD)
	t.set_color("font_disabled_color", "Button", Color(GOLD, 0.45))
	t.set_font("font", "Button", title_font)
	t.set_font_size("font_size", "Button", 18)
	# Check boxes in ink.
	t.set_color("font_color", "CheckBox", INK)
	t.set_color("font_hover_color", "CheckBox", RUBRIC)
	t.set_color("font_pressed_color", "CheckBox", INK)
	t.set_color("font_hover_pressed_color", "CheckBox", RUBRIC)
	for state in ["normal", "hover", "pressed", "hover_pressed", "focus"]:
		t.set_stylebox(state, "CheckBox", StyleBoxEmpty.new())
	t.set_color("font_color", "LinkButton", RUBRIC)
	t.set_color("font_hover_color", "LinkButton", INK_RED.lightened(0.15))
	# A thin gilt scroll bar.
	var grabber := StyleBoxFlat.new()
	grabber.bg_color = Color(GOLD, 0.8)
	grabber.set_corner_radius_all(3)
	grabber.content_margin_left = 3
	grabber.content_margin_right = 3
	var track := StyleBoxFlat.new()
	track.bg_color = Color(INK, 0.08)
	track.set_corner_radius_all(3)
	track.content_margin_left = 3
	track.content_margin_right = 3
	for state in ["grabber", "grabber_highlight", "grabber_pressed"]:
		t.set_stylebox(state, "VScrollBar", grabber)
	t.set_stylebox("scroll", "VScrollBar", track)
	t.set_stylebox("scroll_focus", "VScrollBar", track)
	return t


## A slip of vellum: tooltips, news, menus.
static func slip() -> StyleBoxFlat:
	var box := StyleBoxFlat.new()
	box.bg_color = Color(PAPER, 0.97)
	box.border_color = Color(GOLD.darkened(0.15), 0.95)
	box.set_border_width_all(2)
	box.set_corner_radius_all(3)
	box.content_margin_left = 12
	box.content_margin_right = 12
	box.content_margin_top = 6
	box.content_margin_bottom = 6
	box.shadow_color = Color(0, 0, 0, 0.4)
	box.shadow_size = 6
	box.shadow_offset = Vector2(1, 3)
	return box


## The tooled leather band titles are set on.
static func band() -> StyleBoxTexture:
	var box := StyleBoxTexture.new()
	box.texture = BAND
	box.texture_margin_left = 26
	box.texture_margin_right = 26
	box.texture_margin_top = 14
	box.texture_margin_bottom = 14
	box.content_margin_left = 16
	box.content_margin_right = 12
	box.content_margin_top = 10
	box.content_margin_bottom = 10
	return box


## The parchment's material: its own, since each sheet tells it its size.
static func parchment_material() -> ShaderMaterial:
	var m := ShaderMaterial.new()
	m.shader = PARCHMENT
	m.set_shader_parameter("paper", PAPER_TEXTURE)
	m.set_shader_parameter("rose", ROSE)
	return m


## A label in one of the interface's styles: "title" (Cinzel, gold, on leather), "heading" (Cinzel, red ink), "body"
## (ink), "muted" (faded ink), "italic", "date" (IM Fell, for the age's hand) or "light" (light, over the map).
static func label(text: String, kind := "body", size := 0) -> Label:
	var l := Label.new()
	l.text = text
	match kind:
		"title":
			l.add_theme_font_override("font", title_font)
			l.add_theme_font_size_override("font_size", size if size else 23)
			l.add_theme_color_override("font_color", GOLD_BRIGHT)
			l.add_theme_color_override("font_shadow_color", Color(0, 0, 0, 0.6))
			l.add_theme_constant_override("shadow_offset_y", 2)
		"heading":
			l.add_theme_font_override("font", title_font)
			l.add_theme_font_size_override("font_size", size if size else 15)
			l.add_theme_color_override("font_color", RUBRIC)
		"muted":
			l.add_theme_font_size_override("font_size", size if size else 16)
			l.add_theme_color_override("font_color", INK_SOFT)
		"italic":
			l.add_theme_font_override("font", italic_font)
			l.add_theme_font_size_override("font_size", size if size else 17)
			l.add_theme_color_override("font_color", INK_SOFT)
		"date":
			l.add_theme_font_override("font", fell_font)
			l.add_theme_font_size_override("font_size", size if size else 20)
			l.add_theme_color_override("font_color", INK)
		"light":
			l.add_theme_font_size_override("font_size", size if size else 16)
			l.add_theme_color_override("font_color", TEXT)
			l.add_theme_color_override("font_outline_color", Color(0, 0, 0, 0.75))
			l.add_theme_constant_override("outline_size", 5)
		_:
			if size:
				l.add_theme_font_size_override("font_size", size)
	return l


## A symbol in ink (ui/icons/<name>.svg), `size` pixels; empty if there's no such symbol.
static func icon(name: String, size := 20, tint := INK, tip := "") -> TextureRect:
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


## A symbol in gilt relief (gilt.gdshader), for medallions and tiles.
static func gilt(name: String, size := 28) -> TextureRect:
	var picture := icon(name, size, Color.WHITE)
	var m := ShaderMaterial.new()
	m.shader = GILT
	picture.material = m
	return picture


## A medallion: a gilt-rimmed enamel button with a symbol in relief, named by `tip` on hover (and, on a phone, by a
## long press). `lit` marks the chosen one of a row (a tab). Disabled, it greys, and `tip` says why.
static func medallion(name: String, tip: String, size := 56, lit := false) -> TextureButton:
	var button := TextureButton.new()
	button.texture_normal = MEDALLIONS.lit if lit else MEDALLIONS.normal
	button.texture_hover = MEDALLIONS.lit if lit else MEDALLIONS.hover
	button.texture_pressed = MEDALLIONS.pressed
	button.texture_disabled = MEDALLIONS.disabled
	button.ignore_texture_size = true
	button.stretch_mode = TextureButton.STRETCH_KEEP_ASPECT_CENTERED
	button.custom_minimum_size = Vector2(size, size)
	button.focus_mode = Control.FOCUS_NONE
	button.tooltip_text = tip
	button.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
	button.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	var symbol := gilt(name, roundi(size * 0.5))
	symbol.set_anchors_preset(Control.PRESET_FULL_RECT)
	symbol.offset_left = size * 0.24
	symbol.offset_top = size * 0.24
	symbol.offset_right = -size * 0.24
	symbol.offset_bottom = -size * 0.24
	button.add_child(symbol)
	var m: ShaderMaterial = symbol.material
	button.mouse_entered.connect(func(): m.set_shader_parameter("shine", 1.25))
	button.mouse_exited.connect(func(): m.set_shader_parameter("shine", 1.0))
	button.set_meta("symbol", symbol)
	return button


## Greys a medallion or tile and says why.
static func disable(button: BaseButton, why: String) -> void:
	button.disabled = true
	button.tooltip_text = why
	var symbol: TextureRect = button.get_meta("symbol", null)
	if symbol:
		(symbol.material as ShaderMaterial).set_shader_parameter("grey", 0.9)
		(symbol.material as ShaderMaterial).set_shader_parameter("shine", 0.8)


## A square slot: "normal" (a building or unit in it), "empty" (a free slot, dashed) or "disabled", with a symbol.
static func tile(name: String, tip: String, state := "normal", size := 52) -> TextureButton:
	var button := TextureButton.new()
	button.texture_normal = TILES.get(state, TILES.normal)
	button.texture_hover = TILES.hover if state == "normal" else TILES.get(state, TILES.normal)
	button.texture_disabled = TILES.disabled
	button.ignore_texture_size = true
	button.stretch_mode = TextureButton.STRETCH_KEEP_ASPECT_CENTERED
	button.custom_minimum_size = Vector2(size, size)
	button.focus_mode = Control.FOCUS_NONE
	button.tooltip_text = tip
	if name != "":
		var symbol := gilt(name, roundi(size * 0.56))
		symbol.set_anchors_preset(Control.PRESET_FULL_RECT)
		symbol.offset_left = size * 0.2
		symbol.offset_top = size * 0.2
		symbol.offset_right = -size * 0.2
		symbol.offset_bottom = -size * 0.2
		button.add_child(symbol)
		button.set_meta("symbol", symbol)
	return button


## A fact on parchment: a symbol in ink and a value, its tooltip saying what it is.
static func chip(icon_name: String, value: String, tip := "", tint := INK) -> HBoxContainer:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 5)
	row.tooltip_text = tip
	row.mouse_filter = Control.MOUSE_FILTER_PASS
	row.add_child(icon(icon_name, 20, INK_SOFT))
	var text := label(value, "body", 17)
	text.add_theme_color_override("font_color", tint)
	text.mouse_filter = Control.MOUSE_FILTER_IGNORE
	row.add_child(text)
	return row


## A rubric: a section's title in red capitals between two inked rules.
static func section(title: String) -> HBoxContainer:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 8)
	for i in 2:
		var rule := ColorRect.new()
		rule.color = Color(RUBRIC, 0.45)
		rule.custom_minimum_size = Vector2(16, 1)
		rule.size_flags_horizontal = Control.SIZE_EXPAND_FILL if i == 1 else Control.SIZE_FILL
		rule.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		rule.mouse_filter = Control.MOUSE_FILTER_IGNORE
		row.add_child(rule)
		if i == 0:
			row.add_child(label(title.to_upper(), "heading", 14))
	return row


## A bar inked on the parchment, filled to `fraction` in `color`, with `text` over it; `split` colors the rest (a war
## score's two sides).
static func bar(fraction: float, color: Color, text := "", split := Color(0, 0, 0, 0)) -> Control:
	var bar := ProgressBar.new()
	bar.min_value = 0.0
	bar.max_value = 1.0
	bar.value = clampf(fraction, 0.0, 1.0)
	bar.show_percentage = false
	bar.custom_minimum_size = Vector2(0, 20 if text else 8)
	bar.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var back := StyleBoxFlat.new()
	back.bg_color = split if split.a > 0.0 else Color(INK, 0.12)
	back.border_color = Color(INK, 0.55)
	back.set_border_width_all(1)
	back.set_corner_radius_all(2)
	var fill := StyleBoxFlat.new()
	fill.bg_color = color
	fill.set_corner_radius_all(2)
	bar.add_theme_stylebox_override("background", back)
	bar.add_theme_stylebox_override("fill", fill)
	if text:
		var words := label(text, "body", 15)
		words.set_anchors_preset(Control.PRESET_FULL_RECT)
		words.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		words.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
		words.add_theme_constant_override("outline_size", 5)
		words.add_theme_color_override("font_outline_color", Color(PAPER, 0.9))
		bar.add_child(words)
	return bar


static func _font(path: String, weight: int) -> Font:
	var font := FontVariation.new()
	font.base_font = load(path)
	font.variation_opentype = {TextServerManager.get_primary_interface().name_to_tag("wght"): weight}
	return font
