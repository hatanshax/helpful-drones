shader_type spatial;
render_mode cull_disabled, depth_draw_never, diffuse_lambert_wrap, skip_vertex_transform;
// Spray, steam and dust: soft round clouds, each a little different.

#include "../common.gdshaderinc"
#include "smoke.gdshaderinc"

uniform sampler2D depths : hint_depth_texture, filter_nearest, repeat_disable;
uniform vec3 tint : source_color = vec3(0.86, 0.88, 0.90);
uniform float dense = 0.5;
uniform float grain = 3.0; // finer for spray than for steam
uniform float ragged = 0.9; // torn into drops, or round
uniform float heat = 0.2;
uniform float level = -1e6; // of the water that it stands on, into which it must not be cut

varying flat vec4 own;
varying float clear;
varying float above;
varying flat float wide;

void vertex() {
	own = vec4(INSTANCE_CUSTOM.xy, COLOR.a, float(INSTANCE_ID % 64) / 64.0);
	vec3 at = MODEL_MATRIX[3].xyz;
	float size = length(MODEL_MATRIX[0].xyz);
	float c = cos(INSTANCE_CUSTOM.x), s = sin(INSTANCE_CUSTOM.x);
	wide = size;
	vec2 q = mat2(vec2(c, s), vec2(-s, c)) * VERTEX.xy * size;
	clear = smoke_between(CAMERA_POSITION_WORLD, at);
	VERTEX = (VIEW_MATRIX * vec4(at, 1.0)).xyz + vec3(q, 0.0);
	above = (INV_VIEW_MATRIX * vec4(VERTEX, 1.0)).y - level;
	NORMAL = normalize(vec3(q / max(size, 1e-3), 0.7) + (VIEW_MATRIX * vec4(0.0, 0.7, 0.0, 0.0)).xyz);
}

// What is seen at a point of the screen, in the camera's own directions.
vec3 scene(vec2 at, mat4 unproject) {
	vec4 p = unproject * vec4(at * 2.0 - 1.0, textureLod(depths, at, 0.0).r, 1.0);
	return p.xyz / p.w;
}

void fragment() {
	vec2 p = UV * 2.0 - 1.0;
	float n = fractal(UV * grain + own.w * 37.0);
	float shape = smoothstep(1.0, 0.15, length(p) + (n - 0.5) * ragged);
	// It thins out towards whatever it touches, measured straight away from that and not along the way one looks.
	vec3 wall = scene(SCREEN_UV, INV_PROJECTION_MATRIX);
	float reach = clamp(0.45 * wide, 0.08, 1.0), off = (VERTEX.z - wall.z) / reach;
	if (off < 6.0) {
		vec2 px = vec2(1.0, 0.0) / VIEWPORT_SIZE.x, py = vec2(0.0, 1.0) / VIEWPORT_SIZE.y;
		vec3 a = scene(SCREEN_UV + px, INV_PROJECTION_MATRIX) - wall, b = wall - scene(SCREEN_UV - px, INV_PROJECTION_MATRIX);
		vec3 c = scene(SCREEN_UV + py, INV_PROJECTION_MATRIX) - wall, d = wall - scene(SCREEN_UV - py, INV_PROJECTION_MATRIX);
		vec3 facing = normalize(cross(abs(a.z) < abs(b.z) ? a : b, abs(c.z) < abs(d.z) ? c : d));
		off = max(abs(dot(VERTEX - wall, facing)) / reach, off / 3.0 - 1.0);
	}
	shape *= smoothstep(0.0, 1.0, off) * smoothstep(-0.02, 0.16, above);
	ALBEDO = tint;
	ROUGHNESS = 1.0;
	SPECULAR = 0.0;
	BACKLIGHT = vec3(0.4);
	ALPHA = shape * dense * own.z * clear;
	if ((CAMERA_VISIBLE_LAYERS & THERMAL) != 0u) {
		ALBEDO = vec3(0);
		EMISSION = vec3(heat);
		ALPHA *= 0.5;
	}
}
