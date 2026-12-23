shader_type sky;
// A photographed sky: sharp where one looks at it, high dynamic range where it lights the scene.

uniform sampler2D picture : source_color, filter_linear_mipmap_anisotropic, repeat_enable;
uniform sampler2D light : filter_linear_mipmap, repeat_enable;
uniform float keep = 0.53125; // share of the sphere's height in the picture
uniform float turn; // of the panorama, in revolutions
uniform float gain = 1.0;
uniform float power = 0.0;
uniform vec3 tint = vec3(1.0);
uniform vec3 below : source_color = vec3(0.1, 0.1, 0.09); // ground light, seen in reflections from above

void sky() {
	vec3 d = normalize(EYEDIR);
	vec2 at = vec2(fract(atan(d.x, -d.z) / TAU + 0.5 + turn), acos(clamp(d.y, -1.0, 1.0)) / PI);
	if (AT_CUBEMAP_PASS) {
		vec3 c = textureLod(light, at, 0.0).rgb;
		COLOR = mix(c, below, smoothstep(0.0, -0.10, d.y)) * tint;
	} else {
		at.y = min(at.y, keep - 0.002) / keep;
		vec3 c = textureLod(picture, at, 0.0).rgb;
		COLOR = c * gain / pow(vec3(1.06) - c, vec3(power)) * tint;
	}
}
