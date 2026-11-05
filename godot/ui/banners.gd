class_name Banners
## Each nation's banner: its arms drawn by `npm run flags:build` into res://ui/flags/<nation>.png (480×320, flat), scaled
## down here once per size with a good filter and kept, and shown through the cloth shader (flag.gdshader): a fine
## weave, soft folds and a darker hem; the realm's emblem also lets it stir.

const CLOTH := preload("res://ui/flag.gdshader")

## Nation ids, nation 1 first (SimHost.flags).
static var _ids := PackedStringArray()
static var _cache := {}
static var _images := {}
static var _material: ShaderMaterial


## The bridge's nation ids (SimHost.flags), nation 1 first.
static func setup(ids: PackedStringArray) -> void:
	_ids = ids
	_cache.clear()


## Nation n's banner, `height` pixels high (null for 0 or an unknown nation).
static func of(n: int, height: int) -> Texture2D:
	if n <= 0 or n > _ids.size():
		return null
	var key := Vector2i(n, height)
	if not _cache.has(key):
		var image := _image(_ids[n - 1])
		if image == null:
			return null
		image = image.duplicate()
		# Twice the size it's drawn at, so the shader's weave has pixels to work on and a 2x screen stays sharp.
		image.resize(roundi(height * 3.0), height * 2, Image.INTERPOLATE_LANCZOS)
		_cache[key] = ImageTexture.create_from_image(image)
	return _cache[key]


## A TextureRect of nation n's banner in its cloth, `height` pixels high, with a tooltip. `stir` lets it wave.
static func rect(n: int, height: int, tip := "", stir := false) -> TextureRect:
	var picture := TextureRect.new()
	picture.texture = of(n, height)
	picture.custom_minimum_size = Vector2(roundi(height * 1.5), height)
	picture.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	picture.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	picture.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	picture.tooltip_text = tip
	picture.mouse_filter = Control.MOUSE_FILTER_PASS if tip else Control.MOUSE_FILTER_IGNORE
	picture.material = cloth(stir)
	return picture


## The cloth: one shared material for still banners, a fresh one for a stirring banner.
static func cloth(stir := false) -> ShaderMaterial:
	if stir:
		var moving := ShaderMaterial.new()
		moving.shader = CLOTH
		moving.set_shader_parameter("stir", 1.0)
		return moving
	if _material == null:
		_material = ShaderMaterial.new()
		_material.shader = CLOTH
	return _material


static func _image(id: String) -> Image:
	if not _images.has(id):
		var path := "res://ui/flags/%s.png" % id
		var texture: Texture2D = load(path) if ResourceLoader.exists(path) else null
		var image: Image = texture.get_image() if texture else null
		if image:
			if image.is_compressed():
				image.decompress()
			image.convert(Image.FORMAT_RGBA8)
		_images[id] = image
	return _images[id]
