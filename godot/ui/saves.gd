class_name Saves
## Saved games in user://saves/: each is the sim's save (SimHost.save) in <name>.sav beside <name>.json, which says
## whose game it is and when: {nation (its id), name, date, saved (Unix time)}. Autosaves are kept three deep.

const DIR := "user://saves"
const AUTOSAVES := 3


## Saves a game as `name`; returns what went wrong, or "".
static func write(name: String, bytes: PackedByteArray, nation: String, nation_name: String, date: String) -> String:
	DirAccess.make_dir_recursive_absolute(DIR)
	var data := FileAccess.open("%s/%s.sav" % [DIR, name], FileAccess.WRITE)
	if data == null:
		return "can't write the save: %s" % error_string(FileAccess.get_open_error())
	data.store_buffer(bytes)
	data.close()
	var meta := FileAccess.open("%s/%s.json" % [DIR, name], FileAccess.WRITE)
	meta.store_string(JSON.stringify({"nation": nation, "name": nation_name, "date": date, "saved": int(Time.get_unix_time_from_system())}))
	meta.close()
	return ""


## An autosave, dropping the oldest beyond AUTOSAVES.
static func autosave(bytes: PackedByteArray, nation: String, nation_name: String, date: String) -> void:
	write("autosave %s" % date, bytes, nation, nation_name, date)
	var autos := all().filter(func(s): return s.file.begins_with("autosave"))
	for old in autos.slice(AUTOSAVES):
		remove(old.file)


## Every save, the newest first: {file (its name), nation, name, date, saved}.
static func all() -> Array:
	var out := []
	var dir := DirAccess.open(DIR)
	if dir == null:
		return out
	for f in dir.get_files():
		if not f.ends_with(".json"):
			continue
		var meta = JSON.parse_string(FileAccess.get_file_as_string("%s/%s" % [DIR, f]))
		if meta is Dictionary and FileAccess.file_exists("%s/%s.sav" % [DIR, f.get_basename()]):
			meta["file"] = f.get_basename()
			out.append(meta)
	out.sort_custom(func(a, b): return a.saved > b.saved)
	return out


static func read(file: String) -> PackedByteArray:
	return FileAccess.get_file_as_bytes("%s/%s.sav" % [DIR, file])


static func remove(file: String) -> void:
	DirAccess.remove_absolute("%s/%s.sav" % [DIR, file])
	DirAccess.remove_absolute("%s/%s.json" % [DIR, file])


## When a save was made, as "5 Nov 2026, 14:03".
static func when(saved: int) -> String:
	var t := Time.get_datetime_dict_from_unix_time(saved + int(Time.get_time_zone_from_system().bias) * 60)
	var months := ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]
	return "%d %s %d, %02d:%02d" % [t.day, months[t.month - 1], t.year, t.hour, t.minute]
