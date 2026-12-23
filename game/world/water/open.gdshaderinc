// Water under an open sky: what it mirrors and what it keeps for itself. The same for the surface at the site and for the
// sea beyond, so that no seam shows between them.

uniform sampler2D ripples : hint_normal, filter_linear_mipmap_anisotropic, repeat_enable;
uniform sampler2D sky : filter_linear_mipmap, repeat_enable;
uniform float muddy;
uniform vec3 mud : source_color = vec3(0.52, 0.45, 0.35);
uniform vec3 daylight : source_color;
uniform float sky_turn;
uniform vec3 sky_tint = vec3(1.0);
uniform vec3 sun_way;
uniform vec3 sun_light : source_color;

vec3 sky_at(vec3 d, float blur) {
	d.y = abs(d.y);
	vec2 uv = vec2(fract(atan(d.x, -d.z) / TAU + 0.5 + sky_turn), acos(clamp(d.y, 0.0, 1.0)) / PI);
	return textureLod(sky, uv, blur).rgb * sky_tint;
}

vec2 ripple(vec2 p) {
	return texture(ripples, p).rg * 2.0 - 1.0;
}

// From afar only the longer waves are left, and gusts roughen the surface in patches.
float liveliness(vec2 p, float d) {
	return mix(1.0, 0.35, smoothstep(60.0, 400.0, d)) * (0.70 + 0.60 * fractal(p * vec2(0.007, 0.013)));
}

// Share of the light a surface mirrors. Unseen facets turn away from grazing light.
float mirrored(float facing, float d) {
	return (0.02 + 0.98 * pow(1.0 - max(facing, 0.04), 5.0)) * mix(1.0, 0.62, smoothstep(40.0, 300.0, d));
}

// Light that comes back out of deep water.
vec3 depths_of(vec2 p) {
	float broad = value_noise(p * 0.09 + 3.0) * 0.67 + value_noise(p * 0.21) * 0.33;
	return mix(vec3(0.020, 0.034, 0.032), mud * (0.82 + 0.36 * broad), muddy) * daylight;
}

vec3 sun_in(vec3 way) {
	return sun_light * pow(max(dot(way, sun_way), 0.0), 900.0) * 60.0;
}
