shader_type spatial;
render_mode cull_disabled, depth_draw_never, shadows_disabled, diffuse_lambert_wrap, skip_vertex_transform;
// Spray, steam and dust: soft round clouds, each a little different.

#include "../common.gdshaderinc"
#include "smoke.gdshaderinc"

uniform sampler2D depths : hint_depth_texture, filter_nearest, repeat_disable;
uniform vec3 tint : source_color = vec3(0.86, 0.88, 0.90);
uniform float dense = 0.5;
uniform float grain = 3.0; // finer for spray than for steam
uniform float heat = 0.2;

varying flat vec4 own;
varying float clear;

void vertex() {
	own = vec4(INSTANCE_CUSTOM.xy, COLOR.a, float(INSTANCE_ID % 64) / 64.0);
	vec3 at = MODEL_MATRIX[3].xyz;
	float size = length(MODEL_MATRIX[0].xyz);
	float c = cos(INSTANCE_CUSTOM.x), s = sin(INSTANCE_CUSTOM.x);
	vec2 q = mat2(vec2(c, s), vec2(-s, c)) * VERTEX.xy * size;
	clear = smoke_between(CAMERA_POSITION_WORLD, at);
	VERTEX = (VIEW_MATRIX * vec4(at, 1.0)).xyz + vec3(q, 0.0);
	NORMAL = normalize(vec3(q / max(size, 1e-3), 0.7) + (VIEW_MATRIX * vec4(0.0, 0.7, 0.0, 0.0)).xyz);
}

void fragment() {
	vec2 p = UV * 2.0 - 1.0;
	float n = fractal(UV * grain + own.w * 37.0);
	float shape = smoothstep(1.0, 0.15, length(p) + (n - 0.5) * 0.9);
	vec4 behind = INV_PROJECTION_MATRIX * vec4(SCREEN_UV * 2.0 - 1.0, textureLod(depths, SCREEN_UV, 0.0).r, 1.0);
	shape *= smoothstep(0.0, 0.3, VERTEX.z - behind.z / behind.w);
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
