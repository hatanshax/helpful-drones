shader_type canvas_item;
// A strip of course seen from above, and how far to the side one may be.

uniform vec2 points[66];
uniform int count = 0;
uniform vec2 room = vec2(0.0); // where it costs marks and where it ends, m; zero where nobody minds
uniform float across = 11.0; // metres from side to side
uniform vec4 ground : source_color = vec4(0.043, 0.059, 0.071, 0.72);
uniform vec4 line : source_color = vec4(1.0, 0.48, 0.10, 1.0);
uniform vec4 warn : source_color = vec4(1.0, 0.76, 0.28, 1.0);
uniform vec4 stop : source_color = vec4(1.0, 0.29, 0.24, 1.0);

void fragment() {
	vec2 p = (UV - 0.5) * across;
	float d = 1e3;
	for (int i = 0; i < count; i++) {
		vec2 a = points[i], b = points[min(i + 1, count - 1)] - a, q = p - a;
		d = min(d, length(q - b * clamp(dot(q, b) / max(dot(b, b), 1e-6), 0.0, 1.0)));
	}
	float px = fwidth(p.x);
	vec4 colour = ground;
	if (count > 0) {
		if (room.x > 0.0) {
			colour = mix(colour, vec4(0.16, 0.20, 0.22, 0.86), smoothstep(px, -px, d - room.x));
			vec4 slack = vec4(mix(ground.rgb, warn.rgb, 0.16), 0.80);
			colour = mix(colour, slack, smoothstep(-px, px, d - room.x) * smoothstep(px, -px, d - room.y));
			colour = mix(colour, warn, 0.75 * smoothstep(1.4 * px, 0.4 * px, abs(d - room.x)));
			colour = mix(colour, stop, 0.9 * smoothstep(1.8 * px, 0.8 * px, abs(d - room.y)));
		}
		colour = mix(colour, line, smoothstep(2.4 * px, 1.2 * px, d));
	}
	// Round corners.
	vec2 size = 0.5 / fwidth(UV), corner = abs(UV - 0.5) * 2.0 * size - size + 8.0;
	COLOR = vec4(colour.rgb, colour.a * smoothstep(0.7, -0.7, length(max(corner, 0.0)) - 8.0));
}
