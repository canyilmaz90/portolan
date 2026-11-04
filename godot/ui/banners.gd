class_name Banners
## Each nation's banner, painted from its heraldry in content (SimHost.flags): a field, parted in two colors or not;
## an ordinary, a band across it (a cross, a fess...); and a charge in the middle, a game-icons.net symbol; or a
## picture (res://flags/). Banners are 3 wide by 2 high, painted at twice their size and scaled down so their edges
## are smooth, with the cloth's folds in light and shade and a dark edge. Each is painted once per size and kept.

static var _flags: Array = []
static var _cache := {}
static var _charges := {}


## The bridge's banners (SimHost.flags), nation 1 first.
static func setup(flags: Array) -> void:
	_flags = flags
	_cache.clear()


## Nation n's banner, `height` pixels high (0 or an unknown nation: null).
static func of(n: int, height: int) -> Texture2D:
	if n <= 0 or n > _flags.size():
		return null
	var key := Vector2i(n, height)
	if not _cache.has(key):
		_cache[key] = ImageTexture.create_from_image(_paint(_flags[n - 1], height))
	return _cache[key]


## A TextureRect of nation n's banner, `height` pixels high, with a tooltip.
static func rect(n: int, height: int, tip := "") -> TextureRect:
	var picture := TextureRect.new()
	picture.texture = of(n, height)
	picture.custom_minimum_size = Vector2(roundi(height * 1.5), height)
	picture.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	picture.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	picture.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	picture.tooltip_text = tip
	picture.mouse_filter = Control.MOUSE_FILTER_PASS if tip else Control.MOUSE_FILTER_IGNORE
	return picture


static func _paint(flag: Dictionary, height: int) -> Image:
	var h := height * 2
	var w := roundi(h * 1.5)
	var image: Image
	var picture: String = flag.get("image", "")
	if picture != "" and ResourceLoader.exists("res://" + picture):
		image = (load("res://" + picture) as Texture2D).get_image()
		image.convert(Image.FORMAT_RGBA8)
		image.resize(w, h, Image.INTERPOLATE_LANCZOS)
	else:
		image = Image.create_empty(w, h, false, Image.FORMAT_RGBA8)
		var field: Color = flag.field
		var parted: Array = flag.parted
		var ordinary: Array = flag.ordinary
		for y in h:
			for x in w:
				var u := (x + 0.5) / w
				var v := (y + 0.5) / h
				var color := field
				if parted.size() and _parted(parted[0], u, v):
					color = parted[1]
				if ordinary.size() and _ordinary(ordinary[0], u, v, w, h):
					color = ordinary[1]
				image.set_pixel(x, y, color)
		var charge: Array = flag.charge
		if charge.size():
			_charge(image, charge[0], charge[1], ordinary.size() > 0)
	_cloth(image)
	image.resize(roundi(height * 1.5), height, Image.INTERPOLATE_LANCZOS)
	return image


## Whether (u, v) lies in the second color of a field parted this way.
static func _parted(kind: String, u: float, v: float) -> bool:
	match kind:
		"pale":
			return u >= 0.5
		"fess":
			return v >= 0.5
		"bend":
			return v > u
		"quarterly":
			return (u >= 0.5) != (v >= 0.5)
	return false


## Whether (u, v) lies on an ordinary of this kind, on a w×h banner (bands measured in pixels, so they keep their
## width across the banner's 3:2).
static func _ordinary(kind: String, u: float, v: float, w: int, h: int) -> bool:
	var x := u * w
	var y := v * h
	var band := h * 0.2
	match kind:
		"cross":
			return absf(x - w * 0.5) < band / 2.0 or absf(y - h * 0.5) < band / 2.0
		"saltire":
			return _off_line(x, y, 0.0, 0.0, w, h) < band / 2.0 or _off_line(x, y, 0.0, h, w, 0.0) < band / 2.0
		"pale":
			return absf(x - w * 0.5) < w / 6.0
		"fess":
			return absf(y - h * 0.5) < h / 6.0
		"bend":
			return _off_line(x, y, 0.0, 0.0, w, h) < band * 0.6
		"chevron":
			var peak := Vector2(w * 0.5, h * 0.3)
			var left := _off_line(x, y, 0.0, h * 1.05, peak.x, peak.y)
			var right := _off_line(x, y, peak.x, peak.y, w, h * 1.05)
			return y > peak.y - band and minf(left, right) < band / 2.0
		"chief":
			return y < h / 3.0
		"bordure":
			var edge := h * 0.1
			return x < edge or y < edge or x > w - edge or y > h - edge
	return false


## Distance from (x, y) to the line through (ax, ay) and (bx, by).
static func _off_line(x: float, y: float, ax: float, ay: float, bx: float, by: float) -> float:
	var d := Vector2(bx - ax, by - ay)
	return absf(d.x * (y - ay) - d.y * (x - ax)) / d.length()


## The charge: its symbol, tinted, in the middle; smaller where an ordinary crosses the middle.
static func _charge(image: Image, icon: String, color: Color, small: bool) -> void:
	var size := roundi(image.get_height() * (0.5 if small else 0.62))
	var key := "%s@%d" % [icon, size]
	if not _charges.has(key):
		var path := "res://ui/icons/%s.svg" % icon
		var mark := Image.new()
		if FileAccess.file_exists(path) and mark.load_svg_from_string(FileAccess.get_file_as_string(path), size / 64.0) == OK:
			mark.convert(Image.FORMAT_RGBA8)
			_charges[key] = mark
		else:
			_charges[key] = null
	var mark: Image = _charges[key]
	if mark == null:
		return
	var at := Vector2i((image.get_width() - mark.get_width()) / 2, (image.get_height() - mark.get_height()) / 2)
	for y in mark.get_height():
		for x in mark.get_width():
			var a := mark.get_pixel(x, y).a
			if a > 0.0:
				var p := at + Vector2i(x, y)
				image.set_pixel(p.x, p.y, image.get_pixel(p.x, p.y).lerp(color, a))


## Folds of light and shade down the cloth, a light from the upper left, and a dark edge.
static func _cloth(image: Image) -> void:
	var w := image.get_width()
	var h := image.get_height()
	for y in h:
		for x in w:
			var u := float(x) / w
			var v := float(y) / h
			var fold := 1.0 + 0.07 * sin(u * TAU * 2.2 + v * 1.5) - 0.08 * u - 0.05 * v + 0.06 * (1.0 - u) * (1.0 - v)
			var c := image.get_pixel(x, y)
			c = Color(c.r * fold, c.g * fold, c.b * fold, c.a)
			if x < 2 or y < 2 or x >= w - 2 or y >= h - 2:
				c = c.darkened(0.55)
			image.set_pixel(x, y, c)
