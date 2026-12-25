shader_type canvas_item;
// The shared map: land and roads as they were surveyed long ago, brighter where somebody has looked since, green where a crew
// can walk, warm where something has changed, blue where water stands.
render_mode unshaded;

uniform sampler2D heights : filter_linear, repeat_disable;
uniform sampler2D kinds : filter_nearest, repeat_disable;
uniform sampler2D paint : filter_linear, repeat_disable;
uniform sampler2D woods : filter_linear, repeat_disable;
uniform sampler2D twin : filter_linear, repeat_disable;
uniform sampler2D water : filter_linear, repeat_disable;
// Origin and size in metres of the ground, the survey and the water.
uniform vec4 land = vec4(0.0, 0.0, 1.0, 1.0);
uniform vec4 survey = vec4(0.0, 0.0, 1.0, 1.0);
uniform vec4 pool = vec4(0.0, 0.0, 1.0, 1.0);
uniform vec2 centre;
// The bearing that is up, as its cosine and sine.
uniform vec2 up = vec2(1.0, 0.0);
uniform vec2 span = vec2(100.0);
uniform vec2 size = vec2(100.0);
uniform float radius = 8.0;
uniform float alpha = 0.92;

const int CONCRETE = 1;

bool within(vec2 uv) {
	return uv.x > 0.0 && uv.y > 0.0 && uv.x < 1.0 && uv.y < 1.0;
}

void fragment() {
	vec2 d = (UV - 0.5) * span;
	vec2 p = centre + vec2(d.x * up.x - d.y * up.y, -d.x * up.y - d.y * up.x);
	vec2 at = (p - land.xy) / land.zw;
	vec3 c = vec3(0.055, 0.075, 0.088);
	if (within(at)) {
		int kind = int(texture(kinds, at).r * 255.0 + 0.5);
		vec4 road = texture(paint, at);
		float pixel = span.y / size.y;
		float m = max(1.0, pixel) / land.z;
		float e = textureLod(heights, at + vec2(m, 0.0), 0.0).r - textureLod(heights, at - vec2(m, 0.0), 0.0).r;
		float n = textureLod(heights, at + vec2(0.0, m), 0.0).r - textureLod(heights, at - vec2(0.0, m), 0.0).r;
		float lit = dot(normalize(vec3(-e, -n, 2.0 * m * land.z)), normalize(vec3(-0.55, 0.55, 0.63)));
		c = vec3(0.155, 0.180, 0.172);
		if (kind == CONCRETE) c = vec3(0.190, 0.205, 0.210);
		c = mix(c, vec3(0.085, 0.130, 0.108), texture(woods, at).r * 0.8);
		c *= 0.35 + 1.02 * lit;
		if (road.a > 0.25) c = mix(c, vec3(0.400, 0.430, 0.445), smoothstep(pixel, -pixel, road.r) * (road.a > 0.5 ? 1.0 : 0.55));

		vec2 q = (p - survey.xy) / survey.zw;
		vec4 t = texture(twin, q);
		float seen = within(q) ? smoothstep(0.35, 0.65, t.r) : 0.0;
		// What nobody has looked at stays dark and hatched.
		float hatch = smoothstep(0.35, 0.65, abs(fract((UV.x * size.x + UV.y * size.y) / 9.0) - 0.5) * 2.0);
		vec3 fresh = c * 1.45 + 0.03;
		fresh = mix(fresh, vec3(0.13, 0.42, 0.32), smoothstep(0.05, 0.2, t.b) * 0.32);
		float change = abs(t.g - 0.502) * 10.2;
		fresh = mix(fresh, vec3(0.74, 0.40, 0.16), smoothstep(0.22, 0.55, change) * 0.75);
		c = mix(c * (0.80 + 0.22 * hatch), fresh, seen);

		vec2 w = (p - pool.xy) / pool.zw;
		if (within(w)) {
			float deep = texture(water, w).r;
			vec3 blue = mix(vec3(0.120, 0.300, 0.390), vec3(0.065, 0.190, 0.280), clamp(deep * 0.4, 0.0, 1.0));
			c = mix(c, blue * mix(0.85, 1.2, seen), smoothstep(0.04, 0.16, deep) * 0.92);
		}
	}
	vec2 edge = abs((UV - 0.5) * size) - size * 0.5 + radius;
	float out_by = length(max(edge, 0.0)) + min(max(edge.x, edge.y), 0.0) - radius;
	COLOR = vec4(c, alpha * smoothstep(0.7, -0.7, out_by));
}
