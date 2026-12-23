shader_type spatial;
render_mode unshaded, blend_add, depth_draw_never, cull_disabled, shadows_disabled;

#include "../common.gdshaderinc"

uniform vec3 colour : source_color;
uniform float size;

void vertex() {
	vec3 at = (MODELVIEW_MATRIX * vec4(0.0, 0.0, 0.0, 1.0)).xyz;
	float pixel = -at.z * 2.0 / (PROJECTION_MATRIX[1][1] * VIEWPORT_SIZE.y);
	float wide = max(size * 6.0, pixel * 9.0);
	VERTEX = at + vec3(VERTEX.xy * wide, 0.06);
	POSITION = PROJECTION_MATRIX * vec4(VERTEX, 1.0);
}

void fragment() {
	float r = length(UV - 0.5) * 2.0;
	float core = smoothstep(0.24, 0.08, r), halo = pow(max(1.0 - r, 0.0), 3.0) * 0.35;
	ALBEDO = (colour + core * 0.6) * (core * 3.0 + halo);
	if ((CAMERA_VISIBLE_LAYERS & THERMAL) != 0u) ALBEDO = vec3(0.0);
}
