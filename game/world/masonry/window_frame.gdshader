shader_type spatial;
// Aluminium sash of fixed thickness around a window of any size. VERTEX is where a corner is anchored, CUSTOM0 by how much it is off.

#include "../common.gdshaderinc"

varying flat vec3 colour;
varying vec3 at;

void vertex() {
	vec3 size = vec3(length(MODEL_MATRIX[0].xyz), length(MODEL_MATRIX[1].xyz), length(MODEL_MATRIX[2].xyz));
	VERTEX += CUSTOM0.xyz / size;
	NORMAL = NORMAL / size;
	colour = COLOR.rgb;
	at = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

void fragment() {
	float grime = fractal(at.xz * 5.0 + at.y * 3.0);
	ALBEDO = colour * (0.75 + 0.35 * grime);
	METALLIC = 0.35;
	ROUGHNESS = 0.38 + 0.25 * grime;
	if ((CAMERA_VISIBLE_LAYERS & THERMAL) != 0u) {
		ALBEDO = vec3(0);
		METALLIC = 0.0;
		SPECULAR = 0.0;
		EMISSION = vec3(0.20);
	}
}
