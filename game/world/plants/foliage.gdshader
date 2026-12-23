shader_type spatial;
render_mode skip_vertex_transform, cull_disabled, diffuse_lambert_wrap, specular_disabled;
// Leaves on cards. Normals point out of the crown, so that it takes light as one body; the sky a leaf can see is baked per point.

#include "leaf.gdshaderinc"

void vertex() {
	vec3 foot = MODEL_MATRIX[3].xyz;
	float size = length(MODEL_MATRIX[1].xyz);
	part = share(remoteness(foot, size, MAIN_CAM_INV_VIEW_MATRIX, PROJECTION_MATRIX, VIEWPORT_SIZE.y, IN_SHADOW_PASS), COLOR, IN_SHADOW_PASS);
	if (!branch_here(part, CUSTOM0.z)) {
		VERTEX = vec3(0.0, 0.0, 1e4);
	} else {
		dice = COLOR;
		sky = CUSTOM0.x;
		twig = CUSTOM0.w;
		stain = vec3(1.0);
		mat3 turn = stature(MODEL_MATRIX, COLOR);
		vec3 at = foot + turn * VERTEX;
		if (yields && part.y > 0.0) cloth = on_cloth(VERTEX, viewer(turn, foot, INV_VIEW_MATRIX, PROJECTION_MATRIX));
		at = blown(at, foot, VERTEX.y * size, CUSTOM0.y, CUSTOM0.z, size);
		VERTEX = (VIEW_MATRIX * vec4(at, 1.0)).xyz;
		mat3 look = mat3(VIEW_MATRIX) * turn;
		NORMAL = normalize(look * NORMAL);
		TANGENT = normalize(look * TANGENT);
		BINORMAL = normalize(look * BINORMAL);
	}
}
