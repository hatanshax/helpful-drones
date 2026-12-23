shader_type spatial;
render_mode skip_vertex_transform;
// Trunks and branches.

#include "plant.gdshaderinc"

uniform sampler2D colour : source_color, filter_linear_mipmap_anisotropic, repeat_enable;
uniform sampler2D relief : filter_linear_mipmap_anisotropic, repeat_enable;
uniform vec3 moss : source_color = vec3(0.20, 0.23, 0.10);
uniform float mossy = 0.5;

varying flat vec4 dice;
varying flat vec2 part;
varying float sky;
varying float rise;

void vertex() {
	vec3 foot = MODEL_MATRIX[3].xyz;
	float size = length(MODEL_MATRIX[1].xyz);
	part = share(remoteness(foot, size, MAIN_CAM_INV_VIEW_MATRIX, PROJECTION_MATRIX, VIEWPORT_SIZE.y, IN_SHADOW_PASS), COLOR, IN_SHADOW_PASS);
	if (!branch_here(part, 0.999)) {
		VERTEX = vec3(0.0, 0.0, 1e4);
	} else {
		dice = COLOR;
		sky = CUSTOM0.x;
		rise = VERTEX.y;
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

void fragment() {
	if (yields && part.y > 0.0 && !tuft_here(part, dice)) discard;
	vec3 bump = texture(relief, UV).rgb;
	vec3 n = unpack_normal(bump, 1.0);
	vec3 bark = texture(colour, UV).rgb * mix(0.75, 1.25, dice.b);
	// Moss climbs from the foot where the relief holds water.
	float damp = mossy * smoothstep(1.8, 0.0, rise + 1.6 * (dice.g - 0.5)) * smoothstep(0.35, 0.75, value_noise(UV * vec2(5.0, 9.0) + dice.rg * 40.0) + 0.25 * (1.0 - bump.b));
	ALBEDO = mix(bark, moss * (0.5 + 0.6 * bump.b), damp * 0.8);
	NORMAL = normalize(TANGENT * n.x + BINORMAL * n.y + NORMAL * n.z);
	ROUGHNESS = 0.92;
	soak(ALBEDO, ROUGHNESS, wetness, 0.8);
	SPECULAR = 0.25;
	AO = sky * mix(0.5, 1.0, bump.b);
	AO_LIGHT_AFFECT = 0.3;

	if ((CAMERA_VISIBLE_LAYERS & THERMAL) != 0u) {
		ALBEDO = vec3(0.0);
		SPECULAR = 0.0;
		EMISSION = vec3(0.21 + 0.015 * (dice.r - 0.5));
	}
}
