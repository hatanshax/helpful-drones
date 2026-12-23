// What all plants share: the wind, the change from one level of detail to the next, and differences from plant to plant.

#include "../common.gdshaderinc"

// Metres per second, level, in Godot's axes.
global uniform vec3 wind;

// Distances (metres) between which this level is drawn, and half the width of the change to its neighbours at both ends.
uniform vec2 range = vec2(0.0, 1e9);
uniform vec2 melt = vec2(4.0);
// The distances between which this level casts the shadow. Nobody counts the leaves of a shadow, so simpler levels take over early.
uniform vec2 shade = vec2(0.0, 1e9);
// The strongest zoom for which richer levels are drawn further out; see `Plants.focus`.
uniform float closest = 1.0;
// The level before the stand-in for far away makes room for it tuft by tuft, on the pattern in which that comes in. If it went
// branch by branch, the dark inside of the crown would show, because the stand-in is drawn in the middle of the plant.
uniform bool yields = false;
// Height of the middle above the foot, half width, half height (metres); only plants with a stand-in have it.
uniform vec3 body;
// Height of the plant at scale one, and how willingly it bends.
uniform float tall = 10.0;
uniform float supple = 1.0;
// How far plants differ from each other in colour, 0 to 1.
uniform float variety = 1.0;

// Metres across and up the plane through the plant's middle that faces the viewer, both times the third number.
varying vec3 cloth;

// How far away a plant looks. Up to a view of 32 degrees on 1080 lines its levels bear the zoom of a camera, after that it counts
// as nearer than it is. Shadows know nothing of the zoom.
float remoteness(vec3 foot, float size, mat4 camera, mat4 projection, float lines, bool shadow) {
	float zoom = shadow ? 1.0 : clamp(abs(projection[1][1]) * tan(radians(16.0)) * lines / 1080.0, 1.0, closest);
	return distance(camera[3].xyz, foot + vec3(0.0, 0.5 * tall * size, 0.0)) / zoom;
}

// How far this level has come in (x) and gone out again (y). Near ones change over branch by branch: a branch that drew the
// number `lot`, 0 to 1, is there while x > lot >= y. The next level comes in before this one goes, so that no crown has holes.
// Plants change at slightly different distances, or a front would be seen running through the wood.
vec2 share(float far, vec4 dice, bool shadow) {
	vec2 span = shadow ? shade : range;
	vec2 t = (vec2(far * mix(0.92, 1.08, dice.b)) - span) / melt * 0.5 + 0.5;
	return vec2(span.x > 0.0 ? clamp(t.x * 1.5, 0.0, 1.0) : 1.0, clamp(t.y * 1.5 - (yields ? 0.06 : 0.5), 0.0, 1.0));
}

bool here(vec2 part, float lot) {
	return lot < part.x && lot >= part.y;
}

// The same for points of a level that yields, to be asked in vertex() and in fragment().
bool branch_here(vec2 part, float lot) {
	return here(yields && part.y < 1.0 ? vec2(part.x, 0.0) : part, lot);
}

bool tuft_here(vec2 part, vec4 dice) {
	return here(part, value_noise(cloth.xy / cloth.z * 2.3 + dice.ba * 50.0));
}

// The plant's axes with its scale. Some are slightly slimmer, some fuller, by the same amount in every level.
mat3 stature(mat4 model, vec4 dice) {
	float g = mix(0.93, 1.07, dice.a);
	return mat3(model[0].xyz * g, model[1].xyz, model[2].xyz * g);
}

// The viewer in the plant's own axes, measured from its middle. The sun looks from very far.
vec3 viewer(mat3 stature_, vec3 foot, mat4 inv_view, mat4 projection) {
	mat3 home = inverse(stature_);
	bool sun = projection[3][3] > 0.5;
	return sun ? normalize(home * inv_view[2].xyz) * 1e6 : home * (inv_view[3].xyz - foot) - vec3(0.0, body.x, 0.0);
}

// Right, up and towards the viewer for the plane that faces someone in that direction.
mat3 facing(vec3 back) {
	vec3 right = abs(back.y) > 0.9995 ? vec3(1.0, 0.0, 0.0) : normalize(vec3(back.z, 0.0, -back.x));
	return mat3(right, cross(back, right), back);
}

// Where the line of sight to a point of the plant crosses that plane, in the terms of `cloth`.
vec3 on_cloth(vec3 at, vec3 eye) {
	float far = length(eye);
	vec3 p = (at - vec3(0.0, body.x, 0.0)) * facing(eye / far);
	return vec3(p.xy, 1.0 - p.z / far);
}

// Gusts run over the wood with the wind, tens of metres apart. Around 1.
float gust(vec2 at, vec2 along, float speed) {
	vec2 p = at - along * TIME * (2.0 + 0.8 * speed);
	return 0.45 + 1.1 * value_noise(p * 0.035) + 0.35 * (value_noise(p * 0.13 + 17.0) - 0.5);
}

// Where the wind takes a point of a plant that stands at `foot`. `rise` is its height above the foot,
// `flex` its share of the way out along a branch, `phase` differs from branch to branch.
vec3 blown(vec3 at, vec3 foot, float rise, float flex, float phase, float size) {
	float speed = length(wind.xz);
	if (speed < 0.05) return at;
	vec3 along = vec3(wind.x, 0.0, wind.z) / speed;
	vec3 aside = vec3(-along.z, 0.0, along.x);
	float beat = hash21(foot.xz) * 6.283;
	float force = gust(foot.xz, along.xz, speed);

	// The stem: leans with the square of the speed, swings at its own slow pace.
	float height = tall * size;
	float lean = supple * height * 0.055 * (1.0 - exp(-0.0016 * speed * speed)) * force;
	float pace = 6.283 * 0.30 * sqrt(17.0 / height);
	float swing = 0.55 * sin(TIME * pace + beat) + 0.25 * sin(TIME * pace * 1.73 + beat * 2.1);
	float bend = pow(clamp(rise / height, 0.0, 1.2), 1.6);
	vec3 shift = (along * (0.65 + 0.5 * swing) + aside * 0.30 * sin(TIME * pace * 0.83 + beat * 1.7)) * lean * bend;

	// Branches nod, twigs flutter.
	float strength = force * speed / 10.0;
	float t = TIME * (5.0 + 3.0 * phase) + phase * 6.283 + beat;
	float nod = sin(t) + 0.5 * sin(t * 1.61 + 1.0);
	shift += (vec3(0.0, 0.035, 0.0) * nod + along * (0.05 + 0.025 * nod)) * flex * flex * strength;
	float quiver = sin(TIME * 21.0 + dot(at, vec3(7.0, 9.0, 8.0)) + phase * 20.0);
	shift += (aside * 0.6 + vec3(0.0, 0.8, 0.0)) * quiver * 0.008 * flex * strength;
	return at + shift;
}

// How much of the sky leaves mirror: more when wet, never much. They do not mirror lights at all (`specular_disabled`), or the rim
// of every crown would glint against a low sun.
float sheen(float gloss) {
	return gloss * (1.0 + 0.6 * wetness);
}

// No two plants have the same green. `dice` are the plant's random numbers, `twig` one per branch.
vec3 vary(vec3 colour, vec4 dice, float twig) {
	vec3 cold = vec3(0.90, 0.99, 0.95), warm = vec3(1.16, 1.03, 0.82);
	vec3 tint = mix(cold, warm, clamp(dice.g + (twig - 0.5) * 0.35, 0.0, 1.0)) * mix(0.80, 1.20, dice.r) * mix(0.82, 1.18, twig);
	return colour * mix(vec3(1.0), tint, variety);
}
