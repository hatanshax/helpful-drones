shader_type spatial;
render_mode unshaded, cull_front, depth_test_disabled, depth_draw_never, shadows_disabled, fog_disabled, blend_premul_alpha;
// Smoke that leaves a burning building: it rises with its warmth, bends with the wind and thins out as it mixes with air
// (Briggs' two-thirds law), so that it hides as much as the soot in it can.

#include "../common.gdshaderinc"

uniform sampler2D depths : hint_depth_texture, filter_nearest, repeat_disable;
uniform sampler3D billows : filter_linear_mipmap, repeat_enable;
uniform vec3 source;
uniform vec2 spread = vec2(1.0); // of where it comes out, to the east and to the north, m
uniform vec2 down = vec2(1.0, 0.0); // where the wind goes
uniform float speed = 3.0;
uniform float soot = 0.0; // g/s
uniform float rise = 2.0; // m after the first second
uniform float clock = 0.0;
uniform vec3 sky = vec3(0.3);
uniform vec3 haze = vec3(0.3);
uniform float clarity = 0.0;
// How much farther apart than looks best the smoke is sampled along a ray.
uniform float coarse = 1.0;

const float LAST = 26.0; // s after which nothing is left to see

float risen(float age) {
	return rise * (pow(age + 0.4, 0.6667) - 0.543);
}

float rising(float age) {
	return rise * 0.6667 * pow(age + 0.4, -0.3333);
}

void fragment() {
	vec4 behind = INV_PROJECTION_MATRIX * vec4(SCREEN_UV * 2.0 - 1.0, textureLod(depths, SCREEN_UV, 0.0).r, 1.0);
	float end = length(behind.xyz / behind.w);
	// Downwind, up and across.
	mat3 turn = mat3(vec3(down.x, 0.0, down.y), vec3(0, 1, 0), vec3(-down.y, 0.0, down.x));
	vec3 way = normalize((INV_VIEW_MATRIX * vec4(VERTEX, 0.0)).xyz) * turn;
	vec3 eye = (CAMERA_POSITION_WORLD - source) * turn;
	// A ridge that lies askew to the wind: how far downwind the smoke starts depends on where along it.
	vec2 wide = vec2(length(spread * down), max(length(spread * down.yx), 0.01));
	float slant = -down.x * down.y * (spread.x * spread.x - spread.y * spread.y) / (wide.y * wide.y);
	float lee = abs(slant) * 3.0 * wide.y;
	wide.x = sqrt(max(wide.x * wide.x - slant * slant * wide.y * wide.y, 0.0));
	vec3 lo = vec3(-lee - 3.0 * wide.x - 2.0, -2.0, -3.0 * wide.y - 14.0), hi = vec3(speed * LAST + lee + 8.0, risen(LAST) * 2.1, 3.0 * wide.y + 14.0);
	vec3 a = (lo - eye) / way, b = (hi - eye) / way;
	vec3 near = min(a, b), far = max(a, b);
	float t = max(max(near.x, near.y), max(near.z, 0.0));
	end = min(end, min(far.x, min(far.y, far.z)));
	if (end <= t) discard;
	bool thermal = (CAMERA_VISIBLE_LAYERS & THERMAL) != 0u;
	float pace = (0.35 + 0.012 * t) * coarse;
	t += pace * fract(52.9829189 * fract(dot(FRAGCOORD.xy, vec2(0.06711056, 0.00583715))));
	float clear = 1.0, first = -1.0;
	vec3 light = vec3(0.0), grey = mix(vec3(dot(sky, vec3(0.21, 0.72, 0.07))), sky, 0.4);
	int most = int(72.0 / coarse);
	for (int i = 0; i < most && t < end; i++) {
		vec3 p = eye + way * t;
		p.x -= slant * p.z;
		// How long ago the smoke that is there came out.
		float age = clamp(p.x / speed, 0.0, LAST);
		vec2 off, size, go;
		float r;
		for (int k = 0; k < 3; k++) {
			r = 0.45 + 0.36 * risen(age);
			size = vec2(sqrt(wide.x * wide.x + r * r), r);
			off = vec2(p.x - speed * age, p.y - risen(age));
			go = vec2(speed, rising(age));
			age = clamp(age + dot(off / (size * size), go) / dot(go / (size * size), go), 0.0, LAST);
		}
		float side = sqrt(wide.y * wide.y + r * r);
		float away = sqrt(dot(off / size, off / size) + p.z * p.z / (side * side));
		pace = (0.35 + 0.012 * t) * coarse;
		if (away > 2.7) {
			t += max(pace, (away - 2.6) * min(r, side) * 0.8);
			continue;
		}
		// What passes a cross-section stays the same, however wide it gets.
		float through = length(go);
		float across = length(vec2(size.x * go.y, size.y * go.x)) / through;
		float k = 8.7 * soot / (6.283 * side * across * through) * exp(-0.5 * away * away) * smoothstep(LAST, LAST * 0.6, age) * smoothstep(2.7, 2.2, away);
		vec3 q = vec3((clock - age) * 0.24, vec2(off.y, p.z) / (1.6 + 1.5 * r));
		float n = textureLod(billows, q * 0.55, 0.0).r * 0.62 + textureLod(billows, q * 1.9 + 0.3, 0.0).r * 0.38;
		k *= 2.6 * smoothstep(0.34, 0.74, n);
		if (thermal) k *= 0.12;
		if (k > 0.002) {
			if (first < 0.0) first = t;
			float left = exp(-k * pace);
			vec3 here;
			if (thermal) {
				here = vec3(0.24 + 0.35 * exp(-age * 0.6));
			} else {
				// Lit from above, and darker inside.
				float top = smoothstep(-1.6, 1.8, off.y / r + (n - 0.5) * 2.0);
				here = grey * vec3(1.06, 1.0, 0.92) * mix(0.16, 0.46, top) * mix(1.0, exp(-k * r), 0.6);
			}
			light += clear * (1.0 - left) * here;
			clear *= left;
			if (clear < 0.01) break;
		}
		t += pace;
	}
	float hidden = min((1.0 - clear) / 0.99, 1.0);
	if (hidden < 0.004) discard;
	ALBEDO = thermal ? light : mix(haze * hidden, light, exp(-clarity * max(first, 0.0)));
	ALPHA = hidden;
}
