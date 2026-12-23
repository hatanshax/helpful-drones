shader_type spatial;
render_mode skip_vertex_transform, cull_disabled, diffuse_lambert_wrap, specular_disabled;
// Grass, weeds and ferns near the viewer. Further out each tuft sinks into the ground at a distance of its own.

#include "leaf.gdshaderinc"

void vertex() {
	vec3 foot = MODEL_MATRIX[3].xyz;
	float size = length(MODEL_MATRIX[1].xyz);
	float far = distance(MAIN_CAM_INV_VIEW_MATRIX[3].xyz, foot) * mix(0.7, 1.15, COLOR.b);
	float left = 1.0 - smoothstep(range.y - 2.0 * melt.y, range.y, far);
	if (left <= 0.0) {
		VERTEX = vec3(0.0, 0.0, 1e4);
	} else {
		dice = COLOR;
		sky = CUSTOM0.x;
		twig = CUSTOM0.w;
		mat3 turn = mat3(MODEL_MATRIX[0].xyz, MODEL_MATRIX[1].xyz, MODEL_MATRIX[2].xyz);
		vec3 at = foot + turn * (VERTEX * vec3(1.0, left * mix(0.75, 1.2, COLOR.a), 1.0));
		float speed = length(wind.xz);
		float rise = max(at.y - foot.y, 0.0);
		if (speed > 0.05 && rise > 0.0) {
			// Gusts press it down, and waves run through it.
			vec3 along = vec3(wind.x, 0.0, wind.z) / speed;
			vec3 aside = vec3(-along.z, 0.0, along.x);
			float force = gust(foot.xz, along.xz, speed);
			float press = 1.0 - exp(-0.075 * speed * force * supple);
			float wave = sin(TIME * (4.0 + 0.25 * speed) - dot(foot.xz, along.xz) * 2.2 + CUSTOM0.z * 4.0);
			float quiver = sin(TIME * 17.0 + CUSTOM0.z * 40.0 + rise * 9.0);
			vec3 shift = (along * (0.75 + 0.35 * wave) + aside * (0.12 * wave + 0.10 * quiver)) * press * rise * CUSTOM0.y;
			at += shift;
			at.y -= min(dot(shift, shift) / (2.0 * rise), 0.8 * rise);
		}
		VERTEX = (VIEW_MATRIX * vec4(at, 1.0)).xyz;
		mat3 look = mat3(VIEW_MATRIX) * turn;
		NORMAL = normalize(look * NORMAL);
		TANGENT = normalize(look * TANGENT);
		BINORMAL = normalize(look * BINORMAL);
	}
}
