shader_type spatial;
// Lines in the air that always face the viewer and stay a few pixels wide, with dashes that run the way one should go.
render_mode unshaded, cull_disabled, depth_draw_never, shadows_disabled, fog_disabled;

#include "../common.gdshaderinc"

varying float side;
varying float along;
varying float pace;

void vertex() {
	vec3 at = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	vec3 view = CAMERA_POSITION_WORLD - at, way = (MODEL_MATRIX * vec4(NORMAL, 0.0)).xyz;
	float pixel = length(view) * 2.0 / (PROJECTION_MATRIX[1][1] * VIEWPORT_SIZE.y);
	side = UV.x;
	along = UV.y;
	pace = UV2.y;
	VERTEX = (inverse(MODEL_MATRIX) * vec4(at + normalize(cross(way, view)) * side * max(UV2.x, pixel * 2.6), 1.0)).xyz;
}

void fragment() {
	if ((CAMERA_VISIBLE_LAYERS & THERMAL) != 0u) discard;
	float off = abs(side), core = smoothstep(0.64, 0.50, off);
	float dash = pace > 0.0 ? smoothstep(0.30, 0.36, abs(fract(along * 1.25 - TIME * pace) - 0.5)) : 1.0;
	ALBEDO = mix(vec3(0.01), COLOR.rgb, core);
	ALPHA = COLOR.a * mix(0.5, 1.0, core) * smoothstep(1.0, 0.85, off) * mix(1.0, 0.45, dash * step(0.0001, pace));
}
