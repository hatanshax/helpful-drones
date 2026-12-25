// How a transmitted picture looks: heat as brightness, sensor noise, and the damage a weak link does.

uniform bool thermal;
uniform float quality = 1.0; // of the link
uniform float grain = 0.02;
uniform float zoom = 1.0;

float feed_hash(vec2 p) {
	vec3 q = fract(vec3(p.xyx) * 0.1031);
	q += dot(q, q.yzx + 33.33);
	return fract((q.x + q.y) * q.z);
}

// White is hot; what may be a living body is picked out in colour.
vec3 heat_colour(float h) {
	float g = smoothstep(0.08, 0.52, h);
	vec3 grey = vec3(g * 0.62 + 0.02);
	float t = clamp((h - 0.46) / 0.42, 0.0, 1.0);
	vec3 warm = mix(vec3(0.95, 0.42, 0.05), vec3(1.0, 0.93, 0.55), t);
	return mix(grey, warm, smoothstep(0.44, 0.50, h));
}

vec2 feed_uv(vec2 uv, vec2 size, float time) {
	if (thermal) {
		// The heat sensor has 512 lines.
		float lines = 512.0;
		vec2 grid = vec2(lines * size.x / size.y, lines);
		uv = (floor(uv * grid) + 0.5) / grid;
	}
	float bad = clamp(1.0 - quality * 1.25, 0.0, 1.0);
	if (bad > 0.02) {
		// Lost macroblocks repeat what was there before, shifted.
		vec2 block = floor(uv * size / 32.0);
		float beat = floor(time * 9.0);
		float hit = step(1.0 - bad * 0.55, feed_hash(block + beat * 3.1));
		float tear = step(1.0 - bad * 0.4, feed_hash(vec2(block.y, beat))) * bad;
		uv += hit * (vec2(feed_hash(block + beat), feed_hash(block + beat + 9.0)) - 0.5) * 0.07;
		uv.x += tear * (feed_hash(vec2(block.y, beat + 5.0)) - 0.5) * 0.12;
	}
	return clamp(uv, vec2(0.001), vec2(0.999));
}

vec3 feed_colour(vec3 c, vec2 uv, vec2 size, float time) {
	float n = feed_hash(floor(uv * size * 0.5) + fract(time) * 611.0) - 0.5;
	if (thermal) {
		// Undo the display curve: brightness carried heat.
		float h = dot(pow(c, vec3(2.2)), vec3(0.333));
		float column = feed_hash(vec2(floor(uv.x * 640.0), 3.0)) - 0.5;
		c = heat_colour(h + n * 0.018 + column * 0.006);
	} else {
		c += n * grain * (1.4 - c);
	}
	float bad = clamp(1.0 - quality * 1.25, 0.0, 1.0);
	float beat = floor(time * 9.0);
	vec2 block = floor(uv * size / 32.0);
	c = mix(c, vec3(dot(c, vec3(0.3, 0.6, 0.1))), bad * 0.5);
	c = mix(c, floor(c * 7.0 + 0.5) / 7.0, step(1.0 - bad * 0.7, feed_hash(block + beat * 1.7)) * 0.8);
	if (quality <= 0.0) c = vec3(0.035) + n * 0.05;
	return c;
}
