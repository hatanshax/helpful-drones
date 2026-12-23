shader_type spatial;
// River, sea and flood: level and flow from the simulation, the same ripples that rock the boat, reflections of what
// stands around, and as much mud as there is.
render_mode cull_disabled, depth_draw_always, shadows_disabled, ambient_light_disabled, specular_disabled;

#include "../common.gdshaderinc"

uniform sampler2D state : filter_nearest, repeat_disable; // depth, level, flow east, flow north
uniform sampler2D stream : filter_linear, repeat_disable; // the same, eased between the cells
uniform sampler2D bed : filter_linear, repeat_disable; // the ground the water stands on
uniform sampler2D ripples : hint_normal, filter_linear_mipmap_anisotropic, repeat_enable;
uniform sampler2D foam : filter_linear_mipmap_anisotropic, repeat_enable;
uniform sampler2D sky : filter_linear_mipmap, repeat_enable;
uniform sampler2D screen : hint_screen_texture, repeat_disable, filter_linear_mipmap;
uniform sampler2D depths : hint_depth_texture, repeat_disable, filter_nearest;

uniform vec2 origin;
uniform float cell;
uniform vec2 count;
uniform vec4 ground_grid; // origin and size in metres of the bed map
uniform vec4 waves[8]; // kx, kz, omega, amplitude
uniform float phases[8];
uniform float clock;
uniform float muddy;
uniform float rain;
uniform vec3 mud : source_color = vec3(0.52, 0.45, 0.35);
uniform vec3 daylight : source_color;
uniform float sky_turn;
uniform vec3 sky_tint = vec3(1.0);
uniform vec3 sun_way;
uniform vec3 sun_light : source_color;

varying vec3 at;
varying vec2 flow;
varying float swell;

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
	return vec4(-100.0, 0.0, 0.0, 0.0);
}

float bed_at(vec2 xz) {
	return textureLod(bed, (vec2(xz.x, -xz.y) - ground_grid.xy) / ground_grid.zw, 0.0).r;
}

void vertex() {
	vec3 w = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	vec4 s = water(w.xz);
	flow = vec2(s.y, -s.z);
	float level = s.x;
	swell = clamp((level - bed_at(w.xz)) / 0.8, 0.0, 1.0);
	float h = 0.0;
	for (int i = 0; i < 8; i++) h += waves[i].w * sin(dot(waves[i].xy, w.xz) - waves[i].z * clock + phases[i]);
	VERTEX.y = (s.w > 0.0 ? level + h * swell : bed_at(w.xz) - 0.6) - UV.x;
	at = vec3(w.x, VERTEX.y, w.z);
}

vec3 sky_at(vec3 d, float blur) {
	d.y = abs(d.y);
	vec2 uv = vec2(fract(atan(d.x, -d.z) / TAU + 0.5 + sky_turn), acos(clamp(d.y, 0.0, 1.0)) / PI);
	return textureLod(sky, uv, blur).rgb * sky_tint;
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

void fragment() {
	float ground = bed_at(at.xz);
	float deep = at.y - ground;
	float d = length(VERTEX);
	float speed = length(flow);

	// Long ripples as geometry gave them, short ones from the picture, both carried by the current.
	vec2 slope = vec2(0.0);
	for (int i = 0; i < 8; i++) slope += waves[i].xy * waves[i].w * cos(dot(waves[i].xy, at.xz) - waves[i].z * clock + phases[i]);
	slope *= swell;
	float beat = clock * 0.45 + value_noise(at.xz * 0.07) * 1.5, a = fract(beat), b = fract(beat + 0.5), turn_ = abs(a * 2.0 - 1.0);
	vec2 pa = at.xz - flow * a / 0.45, pb = at.xz - flow * b / 0.45 + 0.37;
	vec2 na = texture(ripples, pa / 4.0 + clock * 0.03).rg * 2.0 - 1.0, nb = texture(ripples, pb / 4.0 + clock * 0.03).rg * 2.0 - 1.0;
	vec2 ma = texture(ripples, pa / 13.0 - clock * 0.012).rg * 2.0 - 1.0, mb = texture(ripples, pb / 13.0 - clock * 0.012).rg * 2.0 - 1.0;
	float rough_water = 0.16 + 0.42 * smoothstep(0.3, 2.6, speed);
	slope += (mix(na, nb, turn_) * 0.6 + mix(ma, mb, turn_)) * vec2(-1.0, 1.0) * rough_water * smoothstep(0.0, 0.12, deep + 0.03);
	if (rain > 0.0 && d < 80.0) slope += rings(at.xz, clock) * rain * exp(-d * 0.05);
	slope *= mix(1.0, 0.35, smoothstep(60.0, 400.0, d));
	vec3 n = normalize(vec3(-slope.x, 1.0, -slope.y));
	vec3 nv = normalize((VIEW_MATRIX * vec4(n, 0.0)).xyz);
	vec3 look = normalize(-VERTEX);
	float facing = clamp(dot(nv, look), 0.0, 1.0);
	float fresnel = 0.02 + 0.98 * pow(1.0 - max(facing, 0.04), 5.0);
	fresnel *= mix(1.0, 0.62, smoothstep(40.0, 300.0, d)); // unseen facets turn away from grazing light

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
	vec3 below = textureLod(screen, uv, 0.0).rgb * clear * mix(1.0, 0.55, smoothstep(0.0, 0.06, deep));
	float broad = value_noise(at.xz * 0.09 + 3.0) * 0.67 + value_noise(at.xz * 0.21) * 0.33;
	vec3 body = mix(vec3(0.020, 0.034, 0.032), mud * (0.82 + 0.36 * broad), muddy) * daylight * (1.0 - clear);
	// Crests let light through.
	body *= 1.0 + 0.35 * clamp(-slope.x * sun_way.x - slope.y * sun_way.z, -0.5, 1.0);

	vec3 r = reflect(-look, nv);
	vec3 rw = (INV_VIEW_MATRIX * vec4(r, 0.0)).xyz;
	vec3 above = sky_at(rw, 1.5);
	// From above one looks into the water, not at what it mirrors.
	if (fresnel > 0.05) {
		vec3 calm = normalize((VIEW_MATRIX * vec4(normalize(vec3(-slope.x * 0.35, 1.0, -slope.y * 0.35)), 0.0)).xyz);
		vec4 seen = mirror(VERTEX, reflect(-look, calm), PROJECTION_MATRIX, INV_PROJECTION_MATRIX, hash21(FRAGCOORD.xy));
		above = mix(above, seen.rgb, seen.a * smoothstep(0.05, 0.08, fresnel));
	}
	above += sun_light * pow(max(dot(rw, sun_way), 0.0), 900.0) * 60.0;

	// Foam where water is quick, shears, or licks at things.
	vec2 g = vec2(at.x - origin.x, -at.z - origin.y) / cell / count, e = 1.0 / count;
	vec2 here = textureLod(stream, g, 0.0).ba;
	float shear = length(vec4(textureLod(stream, g + vec2(e.x, 0.0), 0.0).ba - here, textureLod(stream, g + vec2(0.0, e.y), 0.0).ba - here));
	float froth = smoothstep(1.3, 3.6, speed) * 0.55 + smoothstep(0.35, 1.6, shear) * 0.65 * smoothstep(0.2, 0.9, speed);
	froth += smoothstep(0.10, 0.0, deep) * 0.16 * muddy + smoothstep(0.35, 0.0, path) * 0.15 * smoothstep(0.5, 1.6, speed);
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
		EMISSION = vec3(0.155 + 0.02 * (broad - 0.5) - 0.05 * fresnel);
	}
}
