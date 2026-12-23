// The smoke in a burning building as the simulation has it: how much it hides and how hot it is.

global uniform sampler3D smoke_field : filter_linear, repeat_disable;
global uniform sampler3D smoke_daylight : filter_linear, repeat_disable; // share of the sky's light that gets there
global uniform vec3 smoke_from; // its south-western corner on the floor
global uniform vec3 smoke_size; // to the east, to the north and up, m; nothing where nothing burns

vec3 smoke_place(vec3 p) {
	vec3 d = p - smoke_from;
	return vec3(d.x, -d.z, d.y) / max(smoke_size, vec3(0.001));
}

// Extinction per metre, and degrees above the air outside.
vec2 smoke_at(vec3 p) {
	vec3 q = smoke_place(p);
	if (smoke_size.x == 0.0 || any(lessThan(q, vec3(0.0))) || any(greaterThan(q, vec3(1.0)))) return vec2(0.0);
	return textureLod(smoke_field, q, 0.0).rg * vec2(255.0 / 32.0, 255.0 * 4.0);
}

// Little daylight finds its way into a hall full of smoke.
float smoke_shade(vec3 p) {
	vec3 q = smoke_place(p);
	if (smoke_size.x == 0.0 || any(lessThan(q, vec3(0.0))) || any(greaterThan(q, vec3(1.0)))) return 1.0;
	return 0.03 + 0.97 * textureLod(smoke_daylight, q, 0.0).r;
}

// From where to where a ray runs through it.
vec2 smoke_span(vec3 from, vec3 way) {
	vec3 lo = vec3(smoke_from.x, smoke_from.y, smoke_from.z - smoke_size.y);
	vec3 hi = vec3(smoke_from.x + smoke_size.x, smoke_from.y + smoke_size.z, smoke_from.z);
	vec3 a = (lo - from) / way, b = (hi - from) / way;
	vec3 near = min(a, b), far = max(a, b);
	return vec2(max(max(near.x, near.y), max(near.z, 0.0)), min(far.x, min(far.y, far.z)));
}

// Share of the light that gets from one point to another.
float smoke_between(vec3 from, vec3 to) {
	if (smoke_size.x == 0.0) return 1.0;
	vec3 way = to - from;
	float len = max(length(way), 1e-4);
	way /= len;
	vec2 span = smoke_span(from, way);
	float pace = (min(span.y, len) - span.x) / 14.0;
	if (pace <= 0.0) return 1.0;
	float sum = 0.0;
	for (int i = 0; i < 14; i++) sum += smoke_at(from + way * (span.x + (float(i) + 0.5) * pace)).x;
	return exp(-sum * pace);
}

// How much brighter a surface looks to a thermal camera that so much warmer air has heated.
float smoke_glow(float above) {
	return 0.62 * (1.0 - exp(-above / 70.0));
}
