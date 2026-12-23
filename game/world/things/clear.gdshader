shader_type spatial;
// Glass, visors, lenses and the blur of a turning propeller.
render_mode blend_mix, depth_draw_never, cull_disabled, shadows_disabled;

#include "../common.gdshaderinc"

uniform sampler2D colour_map : source_color, filter_linear_mipmap_anisotropic, repeat_enable, hint_default_white;
uniform vec4 colour : source_color = vec4(1.0);
uniform float rough = 0.05;
uniform float metal = 0.0;
uniform float heat = 0.18;
instance uniform float share = 1.0;

void fragment() {
	vec4 c = texture(colour_map, UV) * colour;
	if (!FRONT_FACING) NORMAL = -NORMAL;
	ALBEDO = c.rgb;
	ROUGHNESS = rough;
	METALLIC = metal;
	SPECULAR = 0.5;
	ALPHA = c.a * share;
	if ((CAMERA_VISIBLE_LAYERS & THERMAL) != 0u) {
		ALBEDO = vec3(0);
		SPECULAR = 0.0;
		METALLIC = 0.0;
		EMISSION = vec3(heat);
		ALPHA = share * step(0.35, c.a) * 0.9;
	}
}
