class_name TownModels
extends RefCounted
## The models a town is built of (crates/mapmesh's towns places them), made here: a few flat faces each, since a
## town is hundreds of them and each is a few pixels on the screen. In map pixels, standing on y = 0 with their
## length along x. Roofs are told by a vertex color's alpha of 1 (settlements.gdshader tints them by region).

## The kinds, as the bridge numbers them (crates/mapmesh's towns::Kind).
enum Kind { HOUSE, LONG_HOUSE, TOWN_HOUSE, HALL, CHURCH, KEEP, TOWER, GATE, WALL, TREE, PIER }

## Colors as the shader takes them (linear light). A roof's is multiplied by its region's (settlements.gd's _roof),
## which was chosen for the MegaKit's reddish tiles: this base is as red, so the same regions look the same.
const PLASTER := Color(0.6, 0.52, 0.4, 0.0)
const PLASTER_WARM := Color(0.62, 0.47, 0.31, 0.0)
const STONE := Color(0.42, 0.4, 0.35, 0.0)
const DARK := Color(0.03, 0.025, 0.02, 0.0)
const ROOF := Color(0.6, 0.42, 0.34, 1.0)
const TRUNK := Color(0.08, 0.05, 0.03, 0.0)
const LEAVES := Color(0.05, 0.085, 0.02, 0.0)
const WOOD := Color(0.2, 0.14, 0.09, 0.0)

var _vertices := PackedVector3Array()
var _normals := PackedVector3Array()
var _colors := PackedColorArray()


## The models, by kind.
static func build() -> Array[ArrayMesh]:
	var out: Array[ArrayMesh] = []
	for kind in Kind.values():
		var maker := TownModels.new()
		match kind:
			Kind.HOUSE:
				maker._house(Vector3.ZERO, Vector3(0.125, 0.05, 0.085), 0.04, PLASTER)
			Kind.LONG_HOUSE:
				maker._house(Vector3.ZERO, Vector3(0.16, 0.042, 0.08), 0.036, PLASTER)
			Kind.TOWN_HOUSE:
				maker._house(Vector3.ZERO, Vector3(0.11, 0.085, 0.09), 0.042, PLASTER_WARM)
			Kind.HALL:
				maker._house(Vector3.ZERO, Vector3(0.19, 0.08, 0.12), 0.05, PLASTER_WARM)
				maker._box(Vector3(0.07, 0.0, 0.038), Vector3(0.04, 0.19, 0.04), STONE)
				maker._spire(Vector3(0.07, 0.19, 0.038), 0.025, 0.035, ROOF)
			Kind.CHURCH:
				maker._house(Vector3(0.025, 0.0, 0.0), Vector3(0.19, 0.075, 0.095), 0.055, PLASTER)
				maker._box(Vector3(-0.095, 0.0, 0.0), Vector3(0.055, 0.2, 0.055), PLASTER)
				maker._spire(Vector3(-0.095, 0.2, 0.0), 0.034, 0.075, ROOF)
			Kind.KEEP:
				maker._box(Vector3.ZERO, Vector3(0.17, 0.085, 0.17), STONE)
				maker._box(Vector3.ZERO, Vector3(0.095, 0.2, 0.095), STONE)
				maker._box(Vector3(0.0, 0.2, 0.0), Vector3(0.112, 0.02, 0.112), STONE)
			Kind.TOWER:
				maker._box(Vector3.ZERO, Vector3(0.075, 0.13, 0.075), STONE)
				maker._box(Vector3(0.0, 0.13, 0.0), Vector3(0.09, 0.018, 0.09), STONE)
			Kind.GATE:
				maker._box(Vector3.ZERO, Vector3(0.1, 0.11, 0.07), STONE)
				maker._box(Vector3(0.0, 0.11, 0.0), Vector3(0.114, 0.016, 0.084), STONE)
				for side in [-1.0, 1.0]:
					var z: float = side * 0.0355
					maker._quad(Vector3(-0.022, 0.0, z), Vector3(0.022, 0.0, z), Vector3(0.022, 0.06, z), Vector3(-0.022, 0.06, z), Vector3(0.0, 0.0, side), DARK)
			Kind.WALL:
				maker._box(Vector3.ZERO, Vector3(1.0, 0.08, 0.05), STONE)
			Kind.TREE:
				maker._box(Vector3.ZERO, Vector3(0.01, 0.028, 0.01), TRUNK)
				maker._crown(Vector3(0.0, 0.06, 0.0), 0.04, 0.045, LEAVES)
			Kind.PIER:
				# A unit long, as a wall's stretch is; just over the water.
				maker._box(Vector3.ZERO, Vector3(1.0, 0.012, 0.035), WOOD)
		out.append(maker._mesh())
	return out


func _mesh() -> ArrayMesh:
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = _vertices
	arrays[Mesh.ARRAY_NORMAL] = _normals
	arrays[Mesh.ARRAY_COLOR] = _colors
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	return mesh


## A triangle facing `normal`, whichever way its corners were given (front faces wind clockwise).
func _tri(a: Vector3, b: Vector3, c: Vector3, normal: Vector3, color: Color) -> void:
	if (b - a).cross(c - a).dot(normal) > 0.0:
		var swap := b
		b = c
		c = swap
	for v in [a, b, c]:
		_vertices.append(v)
		_normals.append(normal)
		_colors.append(color)


func _quad(a: Vector3, b: Vector3, c: Vector3, d: Vector3, normal: Vector3, color: Color) -> void:
	_tri(a, b, c, normal, color)
	_tri(a, c, d, normal, color)


## A box standing on `base` (the middle of its foot), `size` across, with no floor.
func _box(base: Vector3, size: Vector3, color: Color) -> void:
	var h := size / 2.0
	var top := base.y + size.y
	for side in [-1.0, 1.0]:
		var x: float = base.x + side * h.x
		_quad(Vector3(x, base.y, base.z - h.z), Vector3(x, base.y, base.z + h.z), Vector3(x, top, base.z + h.z), Vector3(x, top, base.z - h.z), Vector3(side, 0.0, 0.0), color)
		var z: float = base.z + side * h.z
		_quad(Vector3(base.x - h.x, base.y, z), Vector3(base.x + h.x, base.y, z), Vector3(base.x + h.x, top, z), Vector3(base.x - h.x, top, z), Vector3(0.0, 0.0, side), color)
	_quad(Vector3(base.x - h.x, top, base.z - h.z), Vector3(base.x + h.x, top, base.z - h.z), Vector3(base.x + h.x, top, base.z + h.z), Vector3(base.x - h.x, top, base.z + h.z), Vector3.UP, color)


## A house: walls `size` across on `base`, under a gabled roof `rise` high whose ridge runs along x.
func _house(base: Vector3, size: Vector3, rise: float, walls: Color) -> void:
	var h := size / 2.0
	var eaves := base.y + size.y
	var ridge := eaves + rise
	for side in [-1.0, 1.0]:
		var x: float = base.x + side * h.x
		_quad(Vector3(x, base.y, base.z - h.z), Vector3(x, base.y, base.z + h.z), Vector3(x, eaves, base.z + h.z), Vector3(x, eaves, base.z - h.z), Vector3(side, 0.0, 0.0), walls)
		_tri(Vector3(x, eaves, base.z - h.z), Vector3(x, eaves, base.z + h.z), Vector3(x, ridge, base.z), Vector3(side, 0.0, 0.0), walls)
		var z: float = base.z + side * h.z
		_quad(Vector3(base.x - h.x, base.y, z), Vector3(base.x + h.x, base.y, z), Vector3(base.x + h.x, eaves, z), Vector3(base.x - h.x, eaves, z), Vector3(0.0, 0.0, side), walls)
		# The roof's slope on this side, a little past the walls.
		var over := 1.12
		var slope := Vector3(0.0, h.z, side * rise).normalized()
		_quad(Vector3(base.x - h.x * over, eaves - rise * (over - 1.0), base.z + side * h.z * over), Vector3(base.x + h.x * over, eaves - rise * (over - 1.0), base.z + side * h.z * over), Vector3(base.x + h.x * over, ridge, base.z), Vector3(base.x - h.x * over, ridge, base.z), slope, ROOF)


## A four-sided spire on `base` (the middle of its foot), `half` to each side, `rise` high.
func _spire(base: Vector3, half: float, rise: float, color: Color) -> void:
	var top := base + Vector3(0.0, rise, 0.0)
	for k in 4:
		var a := Vector3(half, 0.0, half).rotated(Vector3.UP, k * PI / 2.0)
		var b := Vector3(half, 0.0, half).rotated(Vector3.UP, (k + 1) * PI / 2.0)
		var out := ((a + b) / 2.0).normalized()
		_tri(base + a, base + b, top, Vector3(out.x * rise, half, out.z * rise).normalized(), color)


## A tree's crown around `middle`: two six-sided cones, base to base.
func _crown(middle: Vector3, radius: float, half_height: float, color: Color) -> void:
	for k in 6:
		var a := middle + Vector3(radius, 0.0, 0.0).rotated(Vector3.UP, k * TAU / 6.0)
		var b := middle + Vector3(radius, 0.0, 0.0).rotated(Vector3.UP, (k + 1) * TAU / 6.0)
		var out := ((a + b) / 2.0 - middle).normalized()
		_tri(a, b, middle + Vector3(0.0, half_height, 0.0), (out * half_height + Vector3.UP * radius).normalized(), color)
		_tri(a, b, middle - Vector3(0.0, half_height * 0.6, 0.0), (out * half_height - Vector3.UP * radius).normalized(), color.darkened(0.25))
