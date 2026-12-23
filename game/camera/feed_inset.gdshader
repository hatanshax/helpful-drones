shader_type canvas_item;
// A small picture from a camera one is not looking through.
render_mode unshaded;

#include "feed.gdshaderinc"

void fragment() {
	vec2 size = 1.0 / TEXTURE_PIXEL_SIZE;
	COLOR = vec4(feed_colour(texture(TEXTURE, feed_uv(UV, size, TIME)).rgb, UV, size, TIME), 1.0);
}
