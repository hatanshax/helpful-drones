shader_type spatial;
render_mode unshaded, cull_front, depth_test_disabled, depth_draw_never, shadows_disabled, fog_disabled, blend_premul_alpha;
// Smoke inside a building. Every ray is followed through the simulated field, so that one sees as far as the simulation says.

#include "../common.gdshaderinc"
#include "smoke.gdshaderinc"

uniform sampler2D depths : hint_depth_texture, filter_nearest, repeat_disable;
uniform sampler3D billows : filter_linear_mipmap, repeat_enable;
uniform vec3 sky = vec3(0.3); // what a white sheet on the ground sends back
uniform vec4 fires[4]; // where, and how strong
uniform vec4 lamps[2]; // where, and how strong
uniform vec3 beams[2]; // which way
uniform float clock = 0.0;
// How much farther apart than looks best the smoke is sampled along a ray.
uniform float coarse = 1.0;

const vec3 ALBEDO_ = vec3(0.37, 0.335, 0.30);
const float LEAST = 0.01; // light from behind that is no longer worth following
const vec3 FIRE = vec3(1.0, 0.44, 0.14);
const vec2 BEAM = vec2(0.86, 0.97); // cosines of where the light of a lamp ends and where it is full

// Forward scattering, one on average.
float phase(float c) {
	const float G = 0.45;
	return (1.0 - G * G) / pow(1.0 + G * G - 2.0 * G * c, 1.5);
}

// From where to where a ray runs through the beam of a lamp; `v` leads from the lamp to the eye.
vec2 lit(vec3 v, vec3 way, vec3 beam) {
	const float K = BEAM.x * BEAM.x;
	float along = dot(v, beam), pace = dot(way, beam);
	float a = pace * pace - K, b = along * pace - K * dot(v, way), c = along * along - K * dot(v, v);
	float root = b * b - a * c;
	if (root <= 0.0 || abs(a) < 1e-6) return vec2(0.0);
	root = sqrt(root);
	vec2 cut = vec2(-b - root, -b + root) / a;
	if (a > 0.0) return pace > 0.0 ? vec2(cut.y, 1e4) : vec2(-1e4, cut.x);
	return along + pace * 0.5 * (cut.x + cut.y) > 0.0 ? cut.yx : vec2(0.0);
}

void fragment() {
	vec4 behind = INV_PROJECTION_MATRIX * vec4(SCREEN_UV * 2.0 - 1.0, textureLod(depths, SCREEN_UV, 0.0).r, 1.0);
	float end = length(behind.xyz / behind.w);
	vec3 eye = CAMERA_POSITION_WORLD;
	vec3 way = normalize((INV_VIEW_MATRIX * vec4(VERTEX, 0.0)).xyz);
	vec2 span = smoke_span(eye, way);
	span.y = min(span.y, end);
	if (span.y <= span.x) discard;
	bool thermal = (CAMERA_VISIBLE_LAYERS & THERMAL) != 0u;
	int count = int(clamp((span.y - span.x) / 0.28, 8.0, 48.0) / coarse);
	float pace = (span.y - span.x) / float(count);
	float t = span.x + pace * fract(52.9829189 * fract(dot(FRAGCOORD.xy, vec2(0.06711056, 0.00583715))));
	float clear = 1.0;
	vec2 beam[2];
	for (int k = 0; k < 2; k++) beam[k] = lamps[k].w > 0.0 ? lit(eye - lamps[k].xyz, way, beams[k]) : vec2(0.0);
	vec3 light = vec3(0.0), grey = mix(vec3(dot(sky, vec3(0.21, 0.72, 0.07))), sky, 0.4);
	for (int i = 0; i < count; i++) {
		vec3 p = eye + way * t;
		vec2 s = smoke_at(p);
		if (s.x > 0.01) {
			float bright = 1.0;
			if (thermal) {
				s.x *= 0.12;
			} else {
				vec3 q = p * 0.31 - vec3(0.02, 0.11, 0.03) * clock;
				float n = textureLod(billows, q, 0.0).r;
				// Every billow is brighter on the side the light comes from: from above outside, from below under a ceiling.
				bright = clamp(0.9 + 2.0 * (n - textureLod(billows, q + vec3(0.03, -0.10, 0.05), 0.0).r) + 1.2 * (textureLod(billows, q * 3.1, 0.0).r - 0.5), 0.4, 1.6);
				s.x *= 0.35 + 1.3 * n;
			}
			float left = exp(-s.x * pace);
			vec3 here;
			if (thermal) {
				here = vec3(0.22 + smoke_glow(s.y));
			} else {
				here = grey * 0.5 * bright * textureLod(smoke_daylight, smoke_place(p), 0.0).r + vec3(0.0016);
				for (int k = 0; k < 4; k++) {
					vec3 d = fires[k].xyz - p;
					float far = dot(d, d) + 0.4;
					here += FIRE * bright * fires[k].w / far * exp(-0.5 * s.x * sqrt(far));
				}
				for (int k = 0; k < 2; k++) {
					// Close to the lamp its beam is narrower than a step: only the share of the step that lies in it counts.
					vec2 part = vec2(max(t - 0.5 * pace, beam[k].x), min(t + 0.5 * pace, beam[k].y));
					if (part.y <= part.x) continue;
					vec3 d = eye + way * 0.5 * (part.x + part.y) - lamps[k].xyz;
					float far = max(length(d), 0.02), aim = dot(d, beams[k]) / far;
					here += lamps[k].w * (part.y - part.x) / pace * smoothstep(BEAM.x, BEAM.y, aim) / max(far, 0.9) * exp(-s.x * far) * phase(-dot(way, d) / far) * 0.25;
				}
				here *= ALBEDO_;
			}
			light += clear * (1.0 - left) * here;
			clear *= left;
			if (clear < LEAST) break;
		}
		t += pace;
	}
	// What is left of a bright wall would show again once the exposure opens up in the dark.
	clear = max(clear - LEAST, 0.0) / (1.0 - LEAST);
	ALBEDO = light;
	ALPHA = 1.0 - clear;
}
