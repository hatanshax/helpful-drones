shader_type spatial;
// A pane one can really look through, for buildings with an inside.
render_mode cull_disabled, blend_mix, depth_draw_never, shadows_disabled;

#include "../common.gdshaderinc"

varying vec3 at;

void vertex() {
	vec3 size = vec3(length(MODEL_MATRIX[0].xyz), length(MODEL_MATRIX[1].xyz), length(MODEL_MATRIX[2].xyz));
	VERTEX += CUSTOM0.xyz / size;
	NORMAL = NORMAL / size;
	at = VERTEX * size;
}

void fragment() {
	float smear = fractal(at.xy * 2.3);
	if (!FRONT_FACING) NORMAL = -NORMAL;
	float slant = pow(1.0 - clamp(dot(NORMAL, VIEW), 0.0, 1.0), 4.0);
	ALBEDO = vec3(0.05);
	ROUGHNESS = 0.05;
	SPECULAR = 0.65;
	ALPHA = clamp(0.10 + 0.12 * smear + 0.7 * slant, 0.0, 0.9);
	if ((CAMERA_VISIBLE_LAYERS & THERMAL) != 0u) {
		ALBEDO = vec3(0);
		EMISSION = vec3(0.15);
		ALPHA = 0.95;
	}
}
