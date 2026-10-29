// The map's mode (WorldMap.Mode; main.gd sets the global shader parameter): what the ground, borders and names show.
#ifndef MAP_MODE
#define MAP_MODE

global uniform int map_mode;

const int MODE_TERRAIN = 0;
const int MODE_POLITICAL = 1;
const int MODE_PORTOLAN = 2;
const int MODE_RESOURCES = 3;

#endif
