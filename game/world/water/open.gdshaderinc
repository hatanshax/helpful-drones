// Water under an open sky: what it mirrors and what it keeps for itself. The same for the surface at the site and for the
// sea beyond, so that no seam shows between them.

uniform sampler2D ripples : hint_normal, filter_linear_mipmap_anisotropic, repeat_enable;
uniform sampler2D sky : filter_linear_mipmap, repeat_enable;
uniform float muddy;
uniform vec3 mud : source_color = vec3(0.52, 0.45, 0.35);
uniform vec3 daylight : source_color;
uniform float sky_turn;
uniform vec3 sky_tint = vec3(1.0);
uniform vec3 sun_way;
uniform vec3 sun_light : source_color;
uniform vec4 haze; // colour of the distance, and extinction per metre
uniform vec4 waves[8]; // kx, kz, omega, amplitude
uniform float phases[8];
uniform float clock;
// The ground of the site, where woods stand on it, and its corner and size in metres.
uniform sampler2D bed : filter_linear, repeat_disable;
uniform sampler2D thicket : filter_linear, repeat_disable;
uniform vec4 ground_grid;
// Heights of the land around, woods included: along each of its square rings, and ring after ring outwards.
uniform sampler2D around : filter_linear, repeat_enable;
uniform vec4 hills = vec4(0.0, 0.0, 1e6, 1.0); // middle to the east and north, half the innermost side, how many
uniform vec2 widen = vec2(5.0, 1.13); // first distance between two rings, and how it grows
uniform float treetops = 10.0; // m above the ground

vec3 sky_at(vec3 d, float blur) {
	d.y = abs(d.y);
	vec2 uv = vec2(fract(atan(d.x, -d.z) / TAU + 0.5 + sky_turn), acos(clamp(d.y, 0.0, 1.0)) / PI);
	return textureLod(sky, uv, blur).rgb * sky_tint;
}

// Of the waves that rock the boat.
vec2 heave(vec2 p) {
	vec2 sum = vec2(0.0);
	for (int i = 0; i < 8; i++) sum += waves[i].xy * waves[i].w * cos(dot(waves[i].xy, p) - waves[i].z * clock + phases[i]);
	return sum;
}

float land_height(vec2 p) {
	vec2 here = (vec2(p.x, -p.y) - ground_grid.xy) / ground_grid.zw;
	if (all(lessThan(abs(here - 0.5), vec2(0.5)))) return textureLod(bed, here, 0.0).r + treetops * textureLod(thicket, here, 0.0).r;
	vec2 q = vec2(p.x - hills.x, -p.y - hills.y);
	float far = max(abs(q.x), abs(q.y));
	if (far < hills.z) return -1e3;
	q /= far;
	float side = abs(q.y) > abs(q.x) ? (q.y < 0.0 ? q.x : 4.0 - q.x) : (q.x > 0.0 ? 2.0 + q.y : 6.0 - q.y);
	float ring = log(1.0 + (far - hills.z) * (widen.y - 1.0) / widen.x) / log(widen.y);
	return textureLod(around, vec2((side + 1.0) / 8.0, (ring + 0.5) / hills.w), 0.0).r;
}

// The hills that a mirrored ray meets, and how much of it.
vec4 land_at(vec3 from, vec3 way) {
	float met = 0.0, far = 1.0, t = 24.0;
	for (int i = 0; i < 12; i++) {
		vec3 p = from + way * t;
		float over = smoothstep(-0.015, 0.02, (land_height(p.xz) - p.y) / t);
		if (over > met) far = t;
		met = max(met, over);
		t *= 1.46;
	}
	vec3 woods = vec3(0.036, 0.047, 0.022) * daylight;
	return vec4(mix(haze.rgb, woods, exp(-haze.a * far)), met);
}

vec2 ripple(vec2 p) {
	return texture(ripples, p).rg * 2.0 - 1.0;
}

// From afar only the longer waves are left, and gusts roughen the surface in patches.
float liveliness(vec2 p, float d) {
	return mix(1.0, 0.35, smoothstep(60.0, 400.0, d)) * (0.70 + 0.60 * fractal(p * vec2(0.007, 0.013)));
}

// Share of the light a surface mirrors. Unseen facets turn away from grazing light.
float mirrored(float facing, float d) {
	return (0.02 + 0.98 * pow(1.0 - max(facing, 0.04), 5.0)) * mix(1.0, 0.62, smoothstep(40.0, 300.0, d));
}

// Light that comes back out of deep water.
vec3 depths_of(vec2 p) {
	float broad = value_noise(p * 0.09 + 3.0) * 0.67 + value_noise(p * 0.21) * 0.33;
	return mix(vec3(0.020, 0.034, 0.032), mud * (0.82 + 0.36 * broad), muddy) * daylight;
}

// What the open surface shows towards `look`, a unit vector, where nothing near stands in the way.
vec3 mirrored_far(vec3 at, vec3 way) {
	vec4 land = land_at(at, vec3(way.x, abs(way.y), way.z));
	return mix(sky_at(way, 1.5), land.rgb, land.a);
}

vec3 sun_in(vec3 way) {
	return sun_light * pow(max(dot(way, sun_way), 0.0), 900.0) * 60.0;
}
