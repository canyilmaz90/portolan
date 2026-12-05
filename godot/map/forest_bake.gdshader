// What each cell of the trees' lattice holds (forest.gd), worked out once as the lattice moves, not at every vertex
// of every tree every frame: one texel a cell (forest_place.gdshaderinc's lattice_cell), the first layer's cells
// above the second's. Drawn into a float viewport the trees' vertices read (forest_trees).
shader_type canvas_item;
render_mode blend_disabled, unshaded;

#define FOREST_BAKE
#include "res://map/forest_place.gdshaderinc"

void fragment() {
	ivec2 texel = ivec2(floor(FRAGCOORD.xy));
	vec4 lattice = fine ? forest_fine_lattice : forest_lattice;
	int side = int(lattice.z);
	int layer = texel.y / side;
	ivec2 cell = ivec2(lattice.xy) + ivec2(texel.x, texel.y - layer * side);
	COLOR = lattice_cell(cell, layer);
}
