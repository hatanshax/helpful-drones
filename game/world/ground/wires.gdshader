shader_type spatial;
// Cables as ribbons that always face the viewer and never get thinner than two pixels; instead they fade.
render_mode cull_disabled, shadows_disabled;

#include "../common.gdshaderinc"

varying float share;
varying float across;

void vertex() {
	vec3 along = normalize(NORMAL);
	vec3 at = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	vec3 view = CAMERA_POSITION_WORLD - at;
	float d = length(view);
	vec3 side = normalize(cross(along, view));
	float pixel = d * 2.0 / (PROJECTION_MATRIX[1][1] * VIEWPORT_SIZE.y);
	float r = max(UV.y, pixel * 1.4);
	across = UV.x;
	share = UV.y / r;
	VERTEX += side * UV.x * r;
	NORMAL = normalize(view - along * dot(view, along));
}

void fragment() {
	ALBEDO = vec3(0.018);
	ROUGHNESS = 0.9;
	SPECULAR = 0.1;
	ALPHA = clamp(share * 1.5, 0.0, 1.0) * mix(1.0, smoothstep(1.0, 0.25, abs(across)), step(share, 0.99));
	if ((CAMERA_VISIBLE_LAYERS & THERMAL) != 0u) {
		ALBEDO = vec3(0);
		SPECULAR = 0.0;
		EMISSION = vec3(0.21);
	}
}
