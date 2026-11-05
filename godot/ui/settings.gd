class_name Settings
## The player's settings, kept in user://settings.cfg: full screen (on by default; a phone always is), the interface's
## scale, and vsync. `apply` sets them on the window.

const PATH := "user://settings.cfg"
const SCALES := [1.0, 1.25, 1.5]

static var fullscreen := true
static var vsync := true
static var ui_scale := 1.0


static func load_saved() -> void:
	var file := ConfigFile.new()
	if file.load(PATH) == OK:
		fullscreen = file.get_value("display", "fullscreen", true)
		vsync = file.get_value("display", "vsync", true)
		ui_scale = file.get_value("display", "ui_scale", 1.0)


static func save() -> void:
	var file := ConfigFile.new()
	file.set_value("display", "fullscreen", fullscreen)
	file.set_value("display", "vsync", vsync)
	file.set_value("display", "ui_scale", ui_scale)
	file.save(PATH)


## Sets them on the window (`tree`'s root). Tools that take screenshots keep their window as they asked for it.
static func apply(tree: SceneTree, keep_window := false) -> void:
	if not keep_window and not OS.has_feature("mobile"):
		var mode := DisplayServer.WINDOW_MODE_FULLSCREEN if fullscreen else DisplayServer.WINDOW_MODE_WINDOWED
		if DisplayServer.window_get_mode() != mode:
			DisplayServer.window_set_mode(mode)
		DisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_ENABLED if vsync else DisplayServer.VSYNC_DISABLED)
	tree.root.content_scale_factor = ui_scale
