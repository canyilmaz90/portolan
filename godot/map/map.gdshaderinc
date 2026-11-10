// Who holds a county, its province, a holder's color and ties, and what's selected, shared by the map's shaders. A
// conquest only rewrites county_data.

#include "res://map/map_mode.gdshaderinc"

// County n at (n % 128, n / 128): its holder's number from 1 (0 for no one) in r and g (low byte, high byte), its
// province's in b and a.
uniform sampler2D county_data : filter_nearest;
// County n at (n % 128, n / 128): the number of the enemy occupying it (0 for none) in r and g; in b, whether the
// selected army may march there: 0 no army selected, 1 yes, 2 its realm is closed to the army, 3 across the sea; in
// a, its chief resource's number (0 for none).
uniform sampler2D county_occupiers : filter_nearest;
// Holder h at (h % 256, h / 256).
uniform sampler2D holder_colors : source_color, filter_nearest;
// Holder h at (h % 256, h / 256): its overlord (0 for none) in r and g, the head of its realm (itself if it has no
// overlord) in b and a.
uniform sampler2D holder_ties : filter_nearest;
uniform vec3 stateless_color : source_color = vec3(0.9, 0.86, 0.76);

// What the player has picked and points at (0 for nothing): a nation (lit with its subjects), a province and the
// county picked in it.
uniform int selected_nation = 0;
uniform int selected_province = 0;
uniform int selected_county = 0;
uniform int hovered_province = 0;

int pair(vec2 bytes) {
	return int(bytes.x * 255.0 + 0.5) + 256 * int(bytes.y * 255.0 + 0.5);
}

int holder_of(int county) {
	return pair(texelFetch(county_data, ivec2(county % 128, county / 128), 0).rg);
}

int province_of(int county) {
	return pair(texelFetch(county_data, ivec2(county % 128, county / 128), 0).ba);
}

int occupier_of(int county) {
	return pair(texelFetch(county_occupiers, ivec2(county % 128, county / 128), 0).rg);
}

int reach_of(int county) {
	return int(texelFetch(county_occupiers, ivec2(county % 128, county / 128), 0).b * 255.0 + 0.5);
}

int chief_resource_of(int county) {
	return int(texelFetch(county_occupiers, ivec2(county % 128, county / 128), 0).a * 255.0 + 0.5);
}

int overlord_of(int holder) {
	return pair(texelFetch(holder_ties, ivec2(holder % 256, holder / 256), 0).rg);
}

int realm_of(int holder) {
	return holder == 0 ? 0 : pair(texelFetch(holder_ties, ivec2(holder % 256, holder / 256), 0).ba);
}

// Whether a holder is `nation` or a subject of it, at any depth.
bool under(int holder, int nation) {
	for (int i = 0; i < 6 && holder != 0; i++) {
		if (holder == nation) {
			return true;
		}
		holder = overlord_of(holder);
	}
	return false;
}

vec3 color_of(int holder) {
	if (holder == 0) {
		return stateless_color;
	}
	return texelFetch(holder_colors, ivec2(holder % 256, holder / 256), 0).rgb;
}

// A county's color on the political map, its holder's washed over `paper` (the map's own color) by `wash`, a subject
// paler. What's picked shows by its wash: the selected nation and its subjects stronger (the rest of the world
// fainter), the selected province in full and lit, the hovered one stronger, the picked county lit within it.
vec3 county_color(int county, vec3 paper, float wash) {
	int holder = holder_of(county);
	if (holder == 0) {
		return paper;
	}
	vec3 color = color_of(holder);
	if (overlord_of(holder) != 0) {
		color = mix(color, vec3(0.93, 0.91, 0.86), 0.42);
	}
	float amount = wash;
	if (selected_nation != 0) {
		amount = under(holder, selected_nation) ? mix(wash, 1.0, 0.55) : wash * 0.7;
	}
	int province = province_of(county);
	if (province != 0 && province == selected_province) {
		amount = 1.0;
	} else if (province != 0 && province == hovered_province) {
		amount = mix(amount, 1.0, 0.45);
	}
	color = mix(paper, color, amount);
	if (province != 0 && province == selected_province) {
		color = mix(color, vec3(1.0, 0.97, 0.88), county == selected_county ? 0.22 : 0.08);
	}
	return color;
}

// How the land shows a county for what's picked, as a factor on its color (1 for nothing), for the maps that don't
// wash colors (the terrain, the resources): the hovered province a little lighter, the selected one more, its picked
// county most; with a nation selected, the rest of the world a little darker.
float picked_light(int county) {
	float light = 1.0;
	if (selected_nation != 0 && !under(holder_of(county), selected_nation)) {
		light = 0.86;
	}
	int province = province_of(county);
	if (province != 0 && province == selected_province) {
		light = county == selected_county ? 1.5 : 1.3;
	} else if (province != 0 && province == hovered_province) {
		light *= 1.18;
	}
	return light;
}
