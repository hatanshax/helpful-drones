shader_type spatial;
// Any modelled thing: what its own material says, plus rain, dust and how warm it is to a thermal camera.

#include "../common.gdshaderinc"
#include "../blaze/smoke.gdshaderinc"

uniform sampler2D colour_map : source_color, filter_linear_mipmap_anisotropic, repeat_enable, hint_default_white;
uniform sampler2D normal_map : hint_normal, filter_linear_mipmap_anisotropic, repeat_enable;
uniform sampler2D rough_map : filter_linear_mipmap_anisotropic, repeat_enable, hint_default_white;
uniform sampler2D metal_map : filter_linear_mipmap_anisotropic, repeat_enable, hint_default_white;
uniform sampler2D occlusion_map : filter_linear_mipmap_anisotropic, repeat_enable, hint_default_white;
uniform sampler2D glow_map : source_color, filter_linear_mipmap_anisotropic, repeat_enable, hint_default_white;
uniform vec4 colour : source_color = vec4(1.0);
uniform vec3 glow : source_color = vec3(0.0);
uniform float glow_energy = 0.0;
uniform float relief = 1.0;
uniform float rough = 1.0;
uniform float metal = 0.0;
uniform vec4 rough_channel = vec4(0, 1, 0, 0);
uniform vec4 metal_channel = vec4(0, 0, 1, 0);
uniform float occlusion = 0.0;
uniform float scissor = 0.0;
uniform float heat = 0.22;
uniform float porous = 0.2;
uniform vec2 scroll = vec2(0.0);
uniform float painted = 0.0; // cars, each in a colour of its own

instance uniform float warmth = 0.0; // added heat: motors, engines, living bodies
instance uniform float dust = 0.0;
instance uniform float lit = 1.0; // lamps on or off

// Half of all cars are white or silver, few are bright.
const vec3 PAINTS[12] = {
	vec3(0.80, 0.80, 0.78), vec3(0.80, 0.80, 0.78), vec3(0.72, 0.71, 0.66), vec3(0.78, 0.79, 0.79),
	vec3(0.38, 0.39, 0.40), vec3(0.38, 0.39, 0.40), vec3(0.09, 0.10, 0.11), vec3(0.015, 0.016, 0.018),
	vec3(0.17, 0.36, 0.45), vec3(0.03, 0.06, 0.16), vec3(0.42, 0.35, 0.25), vec3(0.36, 0.022, 0.02) };

varying flat vec3 paint;

void vertex() {
	paint = PAINTS[int(clamp(COLOR.a, 0.0, 0.999) * 12.0)] * (0.9 + 0.2 * COLOR.r);
}

void fragment() {
	vec2 uv = UV + scroll;
	vec4 c = texture(colour_map, uv) * colour;
	if (painted > 0.5) c.rgb *= paint;
	if (scissor > 0.0 && c.a < scissor) discard;
	vec3 wn = normalize((INV_VIEW_MATRIX * vec4(NORMAL, 0.0)).xyz);
	vec3 p = (INV_VIEW_MATRIX * vec4(VERTEX, 1.0)).xyz;
	float r = dot(texture(rough_map, uv), rough_channel) * rough;
	float m = dot(texture(metal_map, uv), metal_channel) * metal;
	float powder = dust * clamp(0.25 + 0.75 * wn.y, 0.0, 1.0) * (0.5 + 0.7 * fractal(p.xz * 9.0 + p.y * 5.0));
	vec3 albedo = mix(c.rgb, vec3(0.33, 0.295, 0.24), clamp(powder, 0.0, 0.85));
	r = mix(r, 0.95, powder);
	m *= 1.0 - powder;
	soak(albedo, r, wetness * clamp(0.5 + 0.5 * wn.y, 0.0, 1.0), porous);
	ALBEDO = albedo;
	NORMAL_MAP = texture(normal_map, uv).rgb;
	NORMAL_MAP_DEPTH = relief;
	ROUGHNESS = r;
	METALLIC = m;
	AO = mix(1.0, texture(occlusion_map, uv).r, occlusion) * smoke_shade(p + wn * 0.25);
	EMISSION = texture(glow_map, uv).rgb * glow * glow_energy * lit;
	if ((CAMERA_VISIBLE_LAYERS & THERMAL) != 0u) {
		ALBEDO = vec3(0);
		METALLIC = 0.0;
		SPECULAR = 0.0;
		ROUGHNESS = 1.0;
		// Edges radiate a little less towards the camera.
		EMISSION = vec3((heat + warmth) * (0.86 + 0.14 * clamp(dot(NORMAL, VIEW), 0.0, 1.0)) - 0.05 * m + 0.7 * smoke_glow(smoke_at(p + wn * 0.2).y));
	}
}
