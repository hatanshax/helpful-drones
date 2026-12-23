// The maps of the ground, and what they mean for whatever lies or grows on it.

#include "../common.gdshaderinc"

uniform sampler2D heights : filter_linear, repeat_disable;
// Kinds of surface as the site has them: 0 asphalt, 1 concrete, 2 soil, 3 grass, 4 mud, 5 gravel, 6 sand, 7 rubble.
uniform sampler2D kinds : filter_nearest, repeat_disable;
// Metres to the nearest road edge, where across the lane, dust of fallen houses, and how well the road is known.
uniform sampler2D paint : filter_linear, repeat_disable;
uniform sampler2D woods : filter_linear, repeat_disable;
uniform sampler2DArray colours : source_color, filter_linear_mipmap_anisotropic, repeat_enable;
uniform vec2 origin;
uniform float cell;
uniform vec2 count;
// Below which value of `wide` grass has withered.
uniform float season;

// The layers of `colours`.
const int ASPHALT = 0, CRACKED = 1, CONCRETE = 2, SOIL = 3, GRASS = 4, DRY = 5, MUD = 6, GRAVEL = 7, SAND = 8, RUBBLE = 9, FOREST = 10, ROCK = 11;
// What their photographs are toned by: the gravel was taken in brighter light than the others, and the soil in warmer.
const vec3 PLAIN = vec3(1.0);
const vec3 TONE[12] = { PLAIN, PLAIN, PLAIN, vec3(0.80, 0.88, 1.35), PLAIN, PLAIN, PLAIN, vec3(0.55, 0.52, 0.51), PLAIN, PLAIN, PLAIN, PLAIN };

vec2 map_uv(vec2 xz) {
	return (vec2(xz.x - origin.x, -xz.y - origin.y) / cell + 0.5) / count;
}

// How the ground differs from place to place, over some fifty metres (`broad`), over six (`mid`) and over half a metre (`fine`).
struct Lie {
	float broad;
	float mid;
	float fine;
	float ragged;
	float withered; // share of the grass that has turned to straw
	float woody; // share of the grass that is forest floor
	float sheer; // slope from which on rock shows
};

// `wood` is the share of the sky that trees take.
Lie lie_at(vec2 p, float wood) {
	Lie l;
	l.broad = fractal(p * 0.021);
	l.mid = fractal(p * 0.17 + 9.0);
	l.fine = value_noise(p * 2.3);
	l.ragged = l.mid + (l.fine - 0.5) * 0.22;
	float wide = l.broad * 0.6 + l.ragged * 0.4;
	l.withered = smoothstep(season + 0.10, season - 0.10, wide);
	l.woody = smoothstep(-0.09, 0.09, wood - 0.10 - 0.25 * l.ragged);
	l.sheer = 0.72 + 0.3 * wide;
	return l;
}
