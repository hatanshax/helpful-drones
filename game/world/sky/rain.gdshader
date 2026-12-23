shader_type spatial;
render_mode unshaded, cull_disabled, depth_draw_never, shadows_disabled, skip_vertex_transform;
// Rain around every camera: the same drops fall again and again through a box that moves along with it.

#include "../common.gdshaderinc"

const vec3 BOX = vec3(18.0, 12.0, 18.0);
// How long a picture is exposed, s, and how thick a drop is, m.
const float EXPOSED = 0.016;
const float DROP = 0.0024;

global uniform vec3 wind;

// Seconds of the mission, and how far the wind has carried the drops by now, m.
uniform float clock;
uniform vec2 drift;
uniform vec3 light : source_color;

varying float seen;

void vertex() {
	mat4 camera = MAIN_CAM_INV_VIEW_MATRIX;
	vec4 lot = vec4(hash22(vec2(float(INSTANCE_ID), 3.7)), hash22(vec2(float(INSTANCE_ID), 11.3)));
	float speed = mix(6.0, 9.0, lot.w);
	// More of the box lies ahead of the camera than behind it.
	vec3 middle = camera[3].xyz - camera[2].xyz * vec3(0.36, 0.2, 0.36) * BOX.x;
	vec3 at = middle + (fract((lot.xyz * BOX + vec3(drift.x, -speed * clock, drift.y) - middle) / BOX) - 0.5) * BOX;
	vec3 fall = vec3(wind.x, -speed, wind.z) * EXPOSED;
	vec3 view = camera[3].xyz - at;
	float far = length(view), pixel = far * 2.0 / (PROJECTION_MATRIX[1][1] * VIEWPORT_SIZE.y);
	// Thinner than a pixel, a streak becomes fainter instead.
	float wide = max(DROP, 1.3 * pixel);
	seen = DROP / wide * smoothstep(0.4, 2.4, far) * smoothstep(0.75 * BOX.x, 0.35 * BOX.x, far);
	at += fall * (UV.y - 0.5) + normalize(cross(fall, view)) * wide * (UV.x - 0.5);
	VERTEX = (VIEW_MATRIX * vec4(at, 1.0)).xyz;
}

void fragment() {
	if ((CAMERA_VISIBLE_LAYERS & THERMAL) != 0u) discard;
	ALBEDO = light;
	ALPHA = seen * 0.55 * smoothstep(0.0, 0.25, UV.y) * smoothstep(1.0, 0.75, UV.y);
}
