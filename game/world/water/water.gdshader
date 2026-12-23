shader_type spatial;
// River, sea and flood: level and flow from the simulation, the same ripples that rock the boat, reflections of what
// stands around, and as much mud as there is.
render_mode cull_disabled, depth_draw_always, shadows_disabled, ambient_light_disabled, specular_disabled;

#include "../common.gdshaderinc"
#include "open.gdshaderinc"

uniform sampler2D state : filter_nearest, repeat_disable; // depth, level, flow east, flow north
uniform sampler2D stream : filter_linear, repeat_disable; // the same, eased between the cells
uniform sampler2D bed : filter_linear, repeat_disable; // the ground the water stands on
uniform sampler2D foam : filter_linear_mipmap_anisotropic, repeat_enable;
uniform sampler2D screen : hint_screen_texture, repeat_disable, filter_linear_mipmap;
uniform sampler2D depths : hint_depth_texture, repeat_disable, filter_nearest;

uniform vec2 origin;
uniform float cell;
uniform vec2 count;
uniform vec4 ground_grid; // origin and size in metres of the bed map
uniform float rain;
// What hulls and rotors do to the water: height and foam, in a window with this corner and one over its width.
uniform sampler2D wake : filter_linear, repeat_disable;
uniform vec3 wake_window;
uniform vec4 washes[4]; // rotors over water: where, how hard they blow on it, and how wide

varying vec3 at;
varying vec2 flow;
varying float swell;
varying float filled;

// Level and flow at a place, looking only at cells that hold water, so that the surface runs level into its banks.
vec4 water(vec2 xz) {
	vec2 g = vec2(xz.x - origin.x, -xz.y - origin.y) / cell - 0.5;
	ivec2 i = ivec2(floor(g));
	vec2 f = g - vec2(i);
	vec4 sum = vec4(0.0);
	float near = 0.0;
	vec3 wide = vec3(0.0);
	for (int y = -1; y <= 2; y++) for (int x = -1; x <= 2; x++) {
		ivec2 c = clamp(i + ivec2(x, y), ivec2(0), ivec2(count) - 1);
		vec4 s = texelFetch(state, c, 0);
		float wet = smoothstep(0.01, 0.06, s.r);
		vec2 d = abs(vec2(float(x), float(y)) - f);
		float w = max(1.0 - d.x, 0.0) * max(1.0 - d.y, 0.0) * wet;
		sum += vec4(s.g, s.b, s.a, 1.0) * w;
		wide += vec3(s.g, 1.0, 0.0) * wet * max(2.2 - length(d), 0.0);
	}
	if (sum.w > 0.05) return vec4(sum.xyz / sum.w, 1.0);
	if (wide.y > 0.0) return vec4(wide.x / wide.y, 0.0, 0.0, 1.0);
	// Dry, and level with the nearest water, lest the surface climb the banks between one corner of the mesh and the next.
	return vec4(texelFetch(state, clamp(i, ivec2(0), ivec2(count) - 1), 0).g, 0.0, 0.0, 0.0);
}

float bed_at(vec2 xz) {
	return textureLod(bed, (vec2(xz.x, -xz.y) - ground_grid.xy) / ground_grid.zw, 0.0).r;
}

vec2 wake_at(vec2 xz) {
	return textureLod(wake, (xz - wake_window.xy) * wake_window.z, 0.0).ab;
}

bool has_wake(vec2 xz) {
	return wake_window.z > 0.0 && all(lessThan(abs((xz - wake_window.xy) * wake_window.z - 0.5), vec2(0.5)));
}

void vertex() {
	vec3 w = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	vec4 s = water(w.xz);
	flow = vec2(s.y, -s.z);
	float level = s.x;
	swell = clamp((level - bed_at(w.xz)) / 0.8, 0.0, 1.0);
	float h = 0.0;
	for (int i = 0; i < 8; i++) h += waves[i].w * sin(dot(waves[i].xy, w.xz) - waves[i].z * clock + phases[i]);
	if (has_wake(w.xz)) h += wake_at(w.xz).x;
	filled = s.w;
	VERTEX.y = level + h * swell * filled - UV.x;
	at = vec3(w.x, VERTEX.y, w.z);
}

// Follows a reflected ray across the picture until something stands in its way.
vec4 mirror(vec3 from, vec3 way, mat4 project, mat4 back, float dither) {
	// Both ends of the projection change evenly along the ray.
	vec4 start = project * vec4(from, 1.0), pace = project * vec4(way, 0.0);
	float t = max(0.25, -from.z * 0.012) * (0.6 + dither);
	for (int i = 0; i < 15; i++) {
		vec4 c = start + pace * t;
		vec2 uv = c.xy / c.w * 0.5 + 0.5;
		if (c.w <= 0.0 || any(greaterThan(abs(uv - 0.5), vec2(0.5)))) break;
		float behind = -1.0 / (back[2][3] * textureLod(depths, uv, 0.0).r + back[3][3]) - (from.z + way.z * t);
		if (behind > 0.0 && behind < 0.5 + t * 0.45) {
			float lo = t / 1.42, hi = t;
			for (int k = 0; k < 4; k++) {
				float m = 0.5 * (lo + hi);
				c = start + pace * m;
				uv = c.xy / c.w * 0.5 + 0.5;
				if (-1.0 / (back[2][3] * textureLod(depths, uv, 0.0).r + back[3][3]) > from.z + way.z * m) hi = m; else lo = m;
			}
			vec2 rim = smoothstep(vec2(0.0), vec2(0.08), uv) * smoothstep(vec2(0.0), vec2(0.08), 1.0 - uv);
			// Facets too small to draw spread the image the more, the further away its object.
			float blur = log2(1.0 + 34.0 * t / (t - from.z));
			return vec4(textureLod(screen, uv, blur).rgb, rim.x * rim.y);
		}
		t *= 1.42;
	}
	return vec4(0.0);
}

// Rings from falling drops, as a slope.
vec2 rings(vec2 p, float time) {
	vec2 sum = vec2(0.0);
	for (int k = 0; k < 2; k++) {
		vec2 q = p * (4.3 + float(k) * 1.7) + float(k) * 11.3;
		vec2 c = floor(q);
		float beat = hash21(c + float(k)) + time * 1.3;
		vec2 to = fract(q) - 0.25 - 0.5 * hash22(c + floor(beat) * 7.0);
		float age = fract(beat), r = length(to);
		float w = r - age * 0.45;
		sum += to / max(r, 1e-3) * sin(w * 60.0) * exp(-w * w * 500.0) * (1.0 - age) * (1.0 - age);
	}
	return sum;
}

// What rotors do to the water below them: short waves, close together, that run outwards.
vec2 beaten(vec2 p, float time) {
	vec2 sum = vec2(0.0);
	for (int i = 0; i < 4; i++) {
		vec2 to = p - washes[i].xy;
		float r = length(to), wide = washes[i].w, near = washes[i].z * smoothstep(wide * 6.0, wide * 0.8, r);
		if (near < 0.01) continue;
		vec2 way = to / max(r, 0.1);
		float beat = time * 1.4, a = fract(beat), b = fract(beat + 0.5);
		vec2 out_ = way * (0.8 + 1.4 * near) / 1.4;
		sum += mix(ripple((p - out_ * a) / 0.9), ripple((p - out_ * b) / 0.9 + 0.41), abs(a * 2.0 - 1.0)) * near * 0.85;
		float bent = value_noise(p * 1.3 + washes[i].xy) * 5.0 + value_noise(p * 3.1 - time * 0.7) * 2.0;
		sum += way * near * smoothstep(wide * 0.3, wide, r) * (0.13 * sin(r * 17.0 - time * 20.0 + bent) + 0.09 * sin(r * 27.0 - time * 27.0 - bent * 1.3));
	}
	return sum;
}

void fragment() {
	if (filled < 0.5) discard;
	float ground = bed_at(at.xz);
	float deep = at.y - ground;
	float d = length(VERTEX);
	float speed = length(flow);
	vec2 rest = vec2(at.x - origin.x, -at.z - origin.y);
	rest = min(rest, count * cell - rest);
	// Metres to where the sea beyond the site takes over.
	float border = min(rest.x, rest.y);

	// Long ripples as geometry gave them, short ones from the picture, both carried by the current.
	vec2 slope = heave(at.xz) * swell;
	float beat = clock * 0.45 + value_noise(at.xz * 0.07) * 1.5, a = fract(beat), b = fract(beat + 0.5), turn_ = abs(a * 2.0 - 1.0);
	vec2 pa = at.xz - flow * a / 0.45, pb = at.xz - flow * b / 0.45 + 0.37;
	vec2 na = ripple(pa / 4.0 + clock * 0.03), nb = ripple(pb / 4.0 + clock * 0.03);
	vec2 ma = ripple(pa / 13.0 - clock * 0.012), mb = ripple(pb / 13.0 - clock * 0.012);
	float rough_water = 0.16 + 0.42 * smoothstep(0.3, 2.6, speed);
	slope += (mix(na, nb, turn_) * 0.6 + mix(ma, mb, turn_)) * vec2(-1.0, 1.0) * rough_water * smoothstep(0.0, 0.12, deep + 0.03);
	if (rain > 0.0 && d < 80.0) slope += rings(at.xz, clock) * rain * exp(-d * 0.05);
	slope *= liveliness(at.xz, d);
	float churned = 0.0;
	if (has_wake(at.xz)) {
		const vec2 e = vec2(0.2, 0.0);
		// Drawn steeper than it is: the shortest of its waves, which catch the eye most, are finer than the window can hold.
		slope += 1.6 * vec2(wake_at(at.xz + e.xy).x - wake_at(at.xz - e.xy).x, wake_at(at.xz + e.yx).x - wake_at(at.xz - e.yx).x) / (2.0 * e.x) * (1.0 - smoothstep(60.0, 160.0, d) * 0.7);
		churned = wake_at(at.xz).y;
	}
	if (d < 120.0) slope += beaten(at.xz, clock) * (1.0 - smoothstep(30.0, 120.0, d));
	vec3 n = normalize(vec3(-slope.x, 1.0, -slope.y));
	vec3 nv = normalize((VIEW_MATRIX * vec4(n, 0.0)).xyz);
	vec3 look = normalize(-VERTEX);
	float facing = clamp(dot(nv, look), 0.0, 1.0);
	float fresnel = mirrored(facing, d);

	// What lies below, bent by the surface.
	vec2 bend = nv.xy * 0.05 * clamp(deep * 2.0, 0.0, 1.0) / max(1.0, d * 0.12);
	vec2 uv = SCREEN_UV + bend;
	vec4 q = INV_PROJECTION_MATRIX * vec4(uv * 2.0 - 1.0, textureLod(depths, uv, 0.0).r, 1.0);
	float far = q.z / q.w;
	if (far > VERTEX.z) {
		uv = SCREEN_UV;
		q = INV_PROJECTION_MATRIX * vec4(uv * 2.0 - 1.0, textureLod(depths, uv, 0.0).r, 1.0);
		far = q.z / q.w;
	}
	float path = max(VERTEX.z - far, 0.0) * d / max(-VERTEX.z, 1e-3);
	vec3 clear = exp(-path * mix(vec3(0.75, 0.42, 0.50), vec3(5.0, 6.0, 8.0), muddy));
	// Its surface must not show through this one.
	clear *= mix(1.0, smoothstep(1.0, 6.0, border), smoothstep(0.5, 1.5, deep));
	vec3 below = textureLod(screen, uv, 0.0).rgb * clear * mix(1.0, 0.55, smoothstep(0.0, 0.06, deep));
	vec3 body = depths_of(at.xz) * (1.0 - clear);
	// Crests let light through.
	body *= 1.0 + 0.35 * clamp(-slope.x * sun_way.x - slope.y * sun_way.z, -0.5, 1.0);

	vec3 r = reflect(-look, nv);
	vec3 rw = (INV_VIEW_MATRIX * vec4(r, 0.0)).xyz;
	vec3 above = mirrored_far(at, rw);
	// From above one looks into the water, not at what it mirrors. The sea beyond mirrors sky and hills alone.
	if (fresnel > 0.05) {
		// Further off, ripples finer than a pixel would tear the mirrored edges into grains.
		vec2 soft = slope * 0.35 / (1.0 + d * 0.025);
		vec3 calm = normalize((VIEW_MATRIX * vec4(normalize(vec3(-soft.x, 1.0, -soft.y)), 0.0)).xyz);
		vec4 seen = mirror(VERTEX, reflect(-look, calm), PROJECTION_MATRIX, INV_PROJECTION_MATRIX, hash21(FRAGCOORD.xy) / (1.0 + d * 0.025));
		above = mix(above, seen.rgb, seen.a * smoothstep(0.0, 40.0, border) * smoothstep(0.05, 0.08, fresnel));
	}
	above += sun_in(rw);

	// Foam where water is quick, shears, or licks at things.
	vec2 g = vec2(at.x - origin.x, -at.z - origin.y) / cell / count, e = 1.0 / count;
	vec2 here = textureLod(stream, g, 0.0).ba;
	float shear = length(vec4(textureLod(stream, g + vec2(e.x, 0.0), 0.0).ba - here, textureLod(stream, g + vec2(0.0, e.y), 0.0).ba - here));
	float froth = smoothstep(1.3, 3.6, speed) * 0.55 + smoothstep(0.35, 1.6, shear) * 0.65 * smoothstep(0.2, 0.9, speed);
	froth += smoothstep(0.10, 0.0, deep) * 0.16 * muddy + smoothstep(0.35, 0.0, path) * 0.15 * smoothstep(0.5, 1.6, speed);
	froth = max(froth, min(churned, 1.1));
	float white = 0.0;
	if (froth > 0.02) {
		float lace = mix(texture(foam, pa / 5.5).r, texture(foam, pb / 5.5).r, turn_) * 0.7 + mix(texture(foam, pa / 1.7).r, texture(foam, pb / 1.7).r, turn_) * 0.5;
		white = smoothstep(1.0 - froth, 1.25 - froth * 0.6, lace) * clamp(froth * 1.6, 0.0, 1.0);
	}

	vec3 colour = mix(below + body, above, fresnel);
	colour = mix(colour, mix(vec3(0.74), mud * 1.45, muddy * 0.75) * daylight, white * 0.85);
	ALBEDO = vec3(0.0);
	EMISSION = colour;
	ROUGHNESS = 1.0;
	SPECULAR = 0.0;
	NORMAL = nv;
	if ((CAMERA_VISIBLE_LAYERS & THERMAL) != 0u) {
		// Opaque to heat radiation, cool, and a mirror at a slant.
		EMISSION = vec3(0.155 + 0.02 * (value_noise(at.xz * 0.12) - 0.5) - 0.05 * fresnel);
	}
}
