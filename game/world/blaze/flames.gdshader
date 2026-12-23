shader_type spatial;
render_mode unshaded, cull_disabled, depth_draw_never, shadows_disabled, fog_disabled, blend_premul_alpha, skip_vertex_transform;
// Flames over burning goods: a filmed fire on an upright picture that turns towards the camera.

#include "../common.gdshaderinc"
#include "smoke.gdshaderinc"

uniform sampler2D sheet : filter_linear_mipmap, repeat_disable;
uniform sampler2D depths : hint_depth_texture, filter_nearest, repeat_disable;
uniform vec4 film = vec4(8, 8, 64, 24); // columns, rows, frames, frames per second
uniform float clock = 0.0;
uniform float power = 5.0;

varying flat vec4 info; // when it began, mirrored, strength
varying flat float clear;

void vertex() {
	info = INSTANCE_CUSTOM;
	vec3 at = MODEL_MATRIX[3].xyz;
	vec2 size = vec2(length(MODEL_MATRIX[0].xyz), length(MODEL_MATRIX[1].xyz));
	vec3 to = CAMERA_POSITION_WORLD - at;
	to = normalize(vec3(to.x, 0.0, to.z) + vec3(1e-4));
	// Seen from above, the picture leans back a little.
	vec3 up = normalize(mix(vec3(0, 1, 0), INV_VIEW_MATRIX[1].xyz, 0.3));
	vec3 side = normalize(cross(up, to));
	clear = smoke_between(CAMERA_POSITION_WORLD, at + up * size.y * 0.3);
	VERTEX = (VIEW_MATRIX * vec4(at + side * VERTEX.x * size.x + up * VERTEX.y * size.y, 1.0)).xyz;
	if (info.y > 0.5) UV.x = 1.0 - UV.x;
}

vec2 still(vec2 uv, float index) {
	float i = mod(index, film.z);
	vec2 cell = vec2(mod(i, film.x), floor(i / film.x));
	// Half a dot of margin keeps the neighbours out.
	return textureLod(sheet, (cell + clamp(uv, 0.004, 0.996)) / film.xy, 0.0).rg;
}

void fragment() {
	float frame = clock * film.w + info.x * film.z;
	vec2 s = mix(still(UV, floor(frame)), still(UV, floor(frame) + 1.0), fract(frame));
	float glow = pow(s.x, 1.5), soot = pow(s.y, 1.5);
	float edge = smoothstep(0.0, 0.12, UV.y) * smoothstep(0.0, 0.04, UV.x) * smoothstep(1.0, 0.96, UV.x);
	vec4 behind = INV_PROJECTION_MATRIX * vec4(SCREEN_UV * 2.0 - 1.0, textureLod(depths, SCREEN_UV, 0.0).r, 1.0);
	edge *= smoothstep(0.0, 0.35, VERTEX.z - behind.z / behind.w);
	// Thin flames are red, deep ones yellow.
	vec3 colour = mix(vec3(1.0, 0.17, 0.02), vec3(1.0, 0.46, 0.12), smoothstep(0.0, 0.45, glow));
	colour = mix(colour, vec3(1.0, 0.72, 0.36), smoothstep(0.4, 1.0, glow));
	if ((CAMERA_VISIBLE_LAYERS & THERMAL) != 0u) {
		ALBEDO = vec3(1.0) * glow * edge;
		ALPHA = clamp(glow, 0.0, 1.0) * edge;
	} else {
		ALBEDO = colour * glow * power * info.z * edge * clear;
		ALPHA = clamp(glow * 0.8 + soot * 0.12, 0.0, 0.95) * edge * clear;
	}
}
