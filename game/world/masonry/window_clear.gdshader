shader_type spatial;
// A pane one can really look through, for buildings with an inside.
render_mode cull_disabled, blend_premul_alpha, depth_draw_never, shadows_disabled;

#include "../common.gdshaderinc"
#include "../blaze/smoke.gdshaderinc"

varying vec3 at;
varying float clear;

void vertex() {
	vec3 size = vec3(length(MODEL_MATRIX[0].xyz), length(MODEL_MATRIX[1].xyz), length(MODEL_MATRIX[2].xyz));
	VERTEX += CUSTOM0.xyz / size;
	NORMAL = NORMAL / size;
	at = VERTEX * size;
	clear = smoke_between(CAMERA_POSITION_WORLD, (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz);
}

void fragment() {
	// Dust hides a little of what lies behind. What the pane mirrors comes on top, however clean it is.
	float dust = 0.04 + 0.10 * fractal(at.xy * 2.3);
	float mirrored = 0.08 + 0.92 * pow(1.0 - clamp(dot(NORMAL, VIEW), 0.0, 1.0), 5.0);
	ALBEDO = vec3(0.30) * dust;
	ROUGHNESS = 0.05;
	SPECULAR = 0.7;
	ALPHA = (1.0 - (1.0 - dust) * (1.0 - mirrored)) * clear;
	PREMUL_ALPHA_FACTOR = clear;
	if ((CAMERA_VISIBLE_LAYERS & THERMAL) != 0u) {
		ALBEDO = vec3(0);
		SPECULAR = 0.0;
		EMISSION = vec3(0.14);
		ALPHA = 0.95;
		PREMUL_ALPHA_FACTOR = 1.0;
	}
}
