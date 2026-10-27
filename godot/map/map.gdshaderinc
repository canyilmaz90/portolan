// Who holds a county and the color of a holder, shared by the map's shaders. A conquest only rewrites
// county_holders.

// County n at (n % 128, n / 128), two bytes (low, high): its holder's number from 1, or 0 for no one.
uniform sampler2D county_holders : filter_nearest;
// Holder h at (h % 256, h / 256).
uniform sampler2D holder_colors : source_color, filter_nearest;
uniform vec3 stateless_color : source_color = vec3(0.839, 0.827, 0.8);

int holder_of(int county) {
	vec2 rg = texelFetch(county_holders, ivec2(county % 128, county / 128), 0).rg;
	return int(rg.r * 255.0 + 0.5) + 256 * int(rg.g * 255.0 + 0.5);
}

vec3 color_of(int holder) {
	if (holder == 0) {
		return stateless_color;
	}
	return texelFetch(holder_colors, ivec2(holder % 256, holder / 256), 0).rgb;
}
