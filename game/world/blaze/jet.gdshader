shader_type spatial;
render_mode cull_disabled, depth_draw_never, shadows_disabled, diffuse_lambert_wrap, skip_vertex_transform;
// Water from a hose: a ribbon along its path that breaks up on the way.

#include "../common.gdshaderinc"
#include "smoke.gdshaderinc"

uniform vec3 path[64];
uniform int points = 0;
uniform float pace = 1.2; // metres between two points
uniform float clock = 0.0;

// How far drops fly beside the stream, in half its widths.
const float FRAY = 2.4;

varying float along;
varying float clear;

void vertex() {
	int i = int(UV.x + 0.5);
	int last = max(points - 1, 1);
	i = min(i, last);
	vec3 here = path[i], next = path[min(i + 1, last)], before = path[max(i - 1, 0)];
	vec3 to = CAMERA_POSITION_WORLD - here;
	vec3 side = normalize(cross(next - before + vec3(1e-5), to));
	along = float(i) * pace;
	float half_ = 0.008 + 0.0065 * along + 0.0006 * along * along;
	clear = smoke_between(CAMERA_POSITION_WORLD, here);
	VERTEX = (VIEW_MATRIX * vec4(here + side * VERTEX.y * half_ * FRAY, 1.0)).xyz;
	NORMAL = normalize((VIEW_MATRIX * vec4(normalize(to) + vec3(0.0, 0.6, 0.0), 0.0)).xyz);
}

void fragment() {
	float v = (UV.y * 2.0 - 1.0) * FRAY;
	float gone = along - clock * 24.0;
	float strands = value_noise(vec2(gone * 1.1, v * 5.0)) * 0.6 + value_noise(vec2(gone * 3.7, v * 13.0)) * 0.4;
	float loose = smoothstep(0.3, 9.0, along);
	// A white rope of water that frays the farther it gets.
	float rope = pow(max(1.0 - v * v, 0.0), mix(0.4, 1.2, loose)) * mix(0.7 + 0.3 * strands, smoothstep(0.15, 0.65, strands) * 0.9, loose);
	float drops = exp(-v * v * 0.8) * smoothstep(FRAY, FRAY * 0.6, abs(v)) * smoothstep(0.45, 0.8, value_noise(vec2(gone * 5.0, v * 9.0 + 31.0)));
	ALBEDO = mix(vec3(0.55, 0.58, 0.60), vec3(0.88, 0.90, 0.92), loose);
	ROUGHNESS = 0.4;
	SPECULAR = 0.5;
	BACKLIGHT = vec3(0.45);
	ALPHA = clamp(rope + drops * mix(0.12, 0.4, loose), 0.0, 1.0) * clear;
	if ((CAMERA_VISIBLE_LAYERS & THERMAL) != 0u) {
		ALBEDO = vec3(0);
		SPECULAR = 0.0;
		EMISSION = vec3(0.16);
	}
}
