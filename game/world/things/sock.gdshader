shader_type spatial;
// Cloth of a wind sock: each of its five stripes fills at three more knots, what does not fill hangs.
render_mode cull_disabled;

#include "../common.gdshaderinc"

global uniform vec3 wind;

const float LONG = 2.0, MOUTH = 0.225, TAIL = 0.115, ARM = 0.30;
const int STEPS = 10;

void vertex() {
	float speed = length(wind.xz);
	vec2 way = speed > 0.05 ? wind.xz / speed : vec2(1.0, 0.0);
	vec3 at = vec3(ARM, 0.0, 0.0), axis = vec3(1.0, 0.0, 0.0);
	float stride = LONG / float(STEPS), full = 1.0;
	for (int i = 0; i < STEPS; i++) {
		float part = (float(i) + 0.5) / float(STEPS);
		// Gusts run down the cloth.
		float push = speed * (1.0 + 0.10 * sin(TIME * 1.7 - part * 2.0) + 0.06 * sin(TIME * 4.1 - part * 5.0));
		full = smoothstep(part * 7.2 - 1.2, part * 7.2 + 0.9, push);
		float dip = mix(1.42, 0.06, full) + 0.05 * sin(TIME * (5.0 + speed) - part * 9.0) * part * min(speed * 0.3, 1.0);
		float sway = 0.10 * part * sin(TIME * (2.0 + 0.5 * speed) - part * 4.0) * min(speed * 0.4, 1.0);
		axis = normalize(vec3(cos(dip), -sin(dip), sway));
		float left = UV.x * LONG - float(i) * stride;
		at += axis * clamp(left, 0.0, stride);
		if (left <= stride) break;
	}
	vec3 side = normalize(cross(axis, vec3(-axis.y, axis.x, 0.0))), up = cross(side, axis);
	float a = UV.y * TAU, r = mix(MOUTH, TAIL, UV.x), slack = 1.0 - full;
	// Empty cloth collapses into folds.
	r *= 1.0 - slack * (0.30 + 0.18 * sin(a * 3.0 + UV.x * 5.0)) * smoothstep(0.0, 0.15, UV.x);
	vec3 out_ = side * cos(a) * (1.0 - 0.45 * slack * smoothstep(0.0, 0.15, UV.x)) + up * sin(a);
	at += out_ * r;
	NORMAL = normalize(out_);
	VERTEX = vec3(at.x * way.x - at.z * way.y, at.y, at.x * way.y + at.z * way.x);
	NORMAL = vec3(NORMAL.x * way.x - NORMAL.z * way.y, NORMAL.y, NORMAL.x * way.y + NORMAL.z * way.x);
}

void fragment() {
	float stripe = step(0.5, fract(UV.x * 2.5));
	float seam = smoothstep(0.004, 0.001, abs(fract(UV.x * 5.0 + 0.5) - 0.5) * 0.4);
	ALBEDO = mix(vec3(0.80, 0.14, 0.015), vec3(0.74, 0.73, 0.70), stripe) * (1.0 - 0.35 * seam) * (0.92 + 0.12 * value_noise(UV * vec2(60.0, 20.0)));
	BACKLIGHT = ALBEDO * 0.55;
	ROUGHNESS = 0.85;
	SPECULAR = 0.2;
	if ((CAMERA_VISIBLE_LAYERS & THERMAL) != 0u) {
		ALBEDO = vec3(0.0);
		EMISSION = vec3(0.20);
	}
}
