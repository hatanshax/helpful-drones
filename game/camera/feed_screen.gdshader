shader_type canvas_item;
// The whole picture, when one looks through a vehicle's camera.
render_mode unshaded;

#include "feed.gdshaderinc"

uniform sampler2D screen : hint_screen_texture, repeat_disable, filter_nearest;

void fragment() {
	vec2 size = 1.0 / SCREEN_PIXEL_SIZE;
	vec2 uv = feed_uv(SCREEN_UV, size, TIME);
	vec3 c = feed_colour(texture(screen, uv).rgb, SCREEN_UV, size, TIME);
	vec2 d = SCREEN_UV - 0.5;
	COLOR = vec4(c * (1.0 - 0.35 * dot(d, d)), 1.0);
}
