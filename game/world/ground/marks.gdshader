shader_type spatial;
// Thermoplastic road markings: worn, slightly raised, glassy beads when wet.
render_mode cull_disabled, blend_mix, depth_draw_never, shadows_disabled;

#include "../common.gdshaderinc"

varying vec3 at;

void vertex() {
	at = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	// A touch closer to the eye than the asphalt below, at any distance.
	vec4 clip = PROJECTION_MATRIX * (MODELVIEW_MATRIX * vec4(VERTEX, 1.0));
	clip.z += 0.00006 * clip.w + 0.0004;
	POSITION = clip;
}

void fragment() {
	float worn = fractal(at.xz * 3.1) * 0.65 + fractal(at.xz * 0.35 + 7.0) * 0.45;
	float grit = value_noise(at.xz * 55.0);
	ALBEDO = mix(vec3(0.78, 0.77, 0.73), vec3(0.50, 0.49, 0.46), worn) * (1.0 - 0.3 * wetness);
	ROUGHNESS = mix(0.7, 0.25, wetness);
	SPECULAR = 0.4;
	ALPHA = smoothstep(0.82, 0.60, worn + grit * 0.12) * 0.95;
	if ((CAMERA_VISIBLE_LAYERS & THERMAL) != 0u) {
		ALBEDO = vec3(0);
		EMISSION = vec3(0.21);
	}
}
