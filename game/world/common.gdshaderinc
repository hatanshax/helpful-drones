// Shared by every surface: noise, weather, and the thermal camera.

#ifndef COMMON
#define COMMON

global uniform float wetness;

// Cameras that see heat carry this cull-mask bit.
const uint THERMAL = 1u << 19u;

float hash21(vec2 p) {
	vec3 q = fract(vec3(p.xyx) * 0.1031);
	q += dot(q, q.yzx + 33.33);
	return fract((q.x + q.y) * q.z);
}

vec2 hash22(vec2 p) {
	vec3 q = fract(vec3(p.xyx) * vec3(0.1031, 0.1030, 0.0973));
	q += dot(q, q.yzx + 33.33);
	return fract((q.xx + q.yz) * q.zy);
}

float value_noise(vec2 p) {
	vec2 i = floor(p), f = fract(p);
	vec2 u = f * f * (3.0 - 2.0 * f);
	return mix(mix(hash21(i), hash21(i + vec2(1, 0)), u.x), mix(hash21(i + vec2(0, 1)), hash21(i + vec2(1, 1)), u.x), u.y);
}

float fractal(vec2 p) {
	float s = 0.0, a = 0.5;
	for (int i = 0; i < 4; i++) {
		s += a * value_noise(p);
		p = mat2(vec2(1.6, 1.2), vec2(-1.2, 1.6)) * p;
		a *= 0.5;
	}
	return s / 0.9375;
}

vec3 unpack_normal(vec3 t, float strength) {
	vec2 n = (t.xy * 2.0 - 1.0) * strength;
	return vec3(n, sqrt(max(1.0 - dot(n, n), 0.04)));
}

// Water films fill pores: darker, smoother, more so on what faces the sky.
void soak(inout vec3 albedo, inout float roughness, float share, float porous) {
	albedo *= mix(1.0, mix(0.85, 0.52, porous), share);
	roughness = mix(roughness, min(roughness, mix(0.22, 0.68, porous * porous)), share * 0.85);
}

#endif
