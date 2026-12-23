shader_type spatial;
// Land beyond the site: woods, fields, settlements and water from a coarse picture, drawn out of noise.
render_mode diffuse_burley;

#include "../common.gdshaderinc"
#include "../water/open.gdshaderinc"

uniform sampler2D cover : filter_linear_mipmap_anisotropic, repeat_disable;
uniform sampler2DArray colours : source_color, filter_linear_mipmap_anisotropic, repeat_enable;
uniform vec2 middle;
uniform float reach;
uniform vec2 levels; // of the sea and of the river; the heights may be those of the water already
uniform bool flush;
uniform float edge; // half a side of the site, m; for some way beyond it real trees stand

varying vec3 at;
varying float level;

vec2 where(vec2 xz) {
	return (vec2(xz.x - middle.x, xz.y + middle.y) / reach) * 0.5 + 0.5;
}

void vertex() {
	float shore = (textureLod(cover, where(VERTEX.xz), 0.0).r - 0.5) * 256.0;
	level = flush ? max(levels.x, VERTEX.y) : (VERTEX.z > 200.0 ? levels.x : levels.y);
	if (shore < 4.0) VERTEX.y = max(VERTEX.y, level - max(shore, 0.0) * 0.4);
	at = VERTEX;
}

// Round crowns: slope and height of the nearest one, and a number of its own.
vec4 crowns(vec2 p, float size) {
	p /= size;
	vec2 i = floor(p), f = fract(p), whose = vec2(0.0);
	float best = 9.0;
	vec2 to = vec2(0.0);
	for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) {
		vec2 g = vec2(float(x), float(y));
		vec2 o = g + 0.15 + 0.7 * hash22(i + g) - f;
		float d = dot(o, o);
		if (d < best) { best = d; to = o; whose = i + g; }
	}
	return vec4(-to, 1.0 - clamp(sqrt(best) * 1.15, 0.0, 1.0), hash21(whose + 3.0));
}

void fragment() {
	vec2 p = at.xz;
	vec3 has = texture(cover, where(p)).rgb;
	float shore = (has.r - 0.5) * 256.0;
	float d = length(VERTEX);
	vec3 up = normalize((INV_VIEW_MATRIX * vec4(NORMAL, 0.0)).xyz);
	float broad = fractal(p * 0.012), mid = fractal(p * 0.07);
	vec3 colour, bump = up;
	float rough = 0.95, spec = 0.3, heat = 0.20;
	vec3 glow = vec3(0.0);
	if (shore < 0.0 && at.y < level + 0.5) {
		vec2 slope = (heave(p) + (ripple(p / 4.0 + clock * 0.03) * 0.6 + ripple(p / 13.0 - clock * 0.012)) * vec2(-1.0, 1.0) * 0.16) * liveliness(p, d);
		bump = normalize(vec3(-slope.x, 1.0, -slope.y));
		vec3 look = normalize(CAMERA_POSITION_WORLD - at), back = reflect(-look, bump);
		glow = mix(depths_of(p), mirrored_far(at, back) + sun_in(back), mirrored(clamp(dot(bump, look), 0.0, 1.0), d));
		colour = vec3(0.0);
		rough = 1.0;
		spec = 0.0;
		heat = 0.17;
	} else {
		// Fields in strips along the valley, with paths between them.
		vec2 field = p / vec2(31.0, 62.0);
		field.x += 0.5 * mod(floor(field.y), 2.0);
		float crop = hash21(floor(field)), line = min(fract(field.x) * 31.0, fract(field.y) * 62.0);
		vec3 ground = crop < 0.5 ? textureLod(colours, vec3(p / 9.0, 6.0), 3.0).rgb : textureLod(colours, vec3(p / 7.0, crop < 0.8 ? 5.0 : 4.0), 2.0).rgb;
		ground = mix(texture(colours, vec3(p / 3.0, 5.0)).rgb, ground, smoothstep(1.0, 1.4, line));
		// Roofs and yards.
		vec2 plot = p / 19.0;
		vec2 in_plot = abs(fract(plot) - 0.5) * 19.0;
		float roof = hash21(floor(plot) + 5.0);
		if (has.b > 0.25 + 0.5 * roof) {
			float house = step(in_plot.x, 5.5) * step(in_plot.y, 4.0);
			vec3 tiles = roof < 0.4 ? vec3(0.10, 0.105, 0.115) : (roof < 0.7 ? vec3(0.17, 0.175, 0.18) : vec3(0.19, 0.085, 0.055));
			ground = mix(mix(ground, vec3(0.19, 0.18, 0.16), 0.5), tiles, house);
		}
		// What is finer than a pixel shows as its average, or it would crawl.
		vec3 grain = max(abs(dFdx(at)), abs(dFdy(at)));
		float pixel = max(grain.x, grain.z), twigs = 1.0 - smoothstep(0.1, 0.45, pixel);
		// On a slope crowns show one above the other, each as wide as it is high: there they are laid out on its face.
		bool slope = up.y < 0.975, across = abs(up.x) > abs(up.z) + 0.12 * (mid - 0.5);
		vec2 face = vec2(across ? p.y : p.x, at.y * 1.7);
		float trees = 1.0 - smoothstep(1.6, 5.5, slope ? max(across ? grain.z : grain.x, grain.y * 1.7) : pixel);
		vec4 crown = mix(vec4(0.0, 0.0, 0.5, 0.5), crowns(slope ? face : p, 6.5), trees);
		vec3 tilt = slope ? vec3(across ? 0.0 : crown.x, crown.y, across ? crown.x : 0.0) : vec3(crown.x, 0.0, crown.y);
		// Stands of cedar among broadleaved woods; far off, where the light is flat, less and less told apart.
		float cedar = mix(0.5, smoothstep(0.42, 0.56, fractal(p * 0.021 + 40.0)), 0.35 + 0.65 * exp(-d * 0.0012));
		vec3 leaves = mix(vec3(0.062, 0.072, 0.034), vec3(0.028, 0.048, 0.022), cedar) * (0.55 + 0.9 * crown.z) * (0.8 + 0.5 * crown.w);
		float wood = smoothstep(0.30, 0.62, has.g + 0.25 * (mid - 0.5));
		vec2 rustle = (vec2(value_noise(p * 1.9), value_noise(p * 1.9 + 17.0)) - 0.5) * twigs;
		vec3 lean = (tilt + vec3(rustle.x, 0.0, rustle.y) * 0.9) * 0.9 * wood;
		leaves *= mix(1.0, 0.75 + 0.5 * value_noise(p * 2.7), twigs);
		// Crowns are painted only as far as real trees leave them to be; below those lies their shade.
		vec2 out_there = abs(vec2(p.x - middle.x, p.y + middle.y));
		float painted = smoothstep(edge + 50.0, edge + 330.0, max(out_there.x, out_there.y));
		leaves = mix(vec3(0.020, 0.019, 0.011) * (0.7 + 0.6 * mid), leaves, painted);
		bump = normalize(up + lean * painted);
		colour = mix(ground, leaves, wood) * (0.8 + 0.4 * broad);
		// Bare rock where it is too steep: beds that dip, broken by gullies, with green on the ledges. Sand along the sea.
		float cliff = smoothstep(0.68, 0.50, up.y + 0.10 * (mid - 0.5));
		if (cliff > 0.0) {
			vec2 wall = vec2(dot(p, normalize(vec2(-up.z, up.x) + 1e-4)), at.y);
			float beds = fractal(vec2(wall.x * 0.012 + wall.y * 0.02, wall.y * 0.23 + wall.x * 0.03));
			float gully = fractal(vec2(wall.x * 0.11, wall.y * 0.018)), ledge = fractal(wall * vec2(0.09, 0.21) + 7.0);
			vec3 stone = mix(vec3(0.085, 0.080, 0.075), vec3(0.24, 0.215, 0.18), beds * 0.75 + gully * 0.45 - 0.1);
			stone = mix(stone, vec3(0.045, 0.058, 0.026) * (0.6 + ledge), smoothstep(0.30, 0.62, ledge + 0.35 * (up.y - 0.4)));
			colour = mix(colour, stone, cliff);
			bump = normalize(mix(bump, up + (vec3(beds, gully, ledge) - 0.5) * 0.9 * exp(-d * 0.0022), cliff));
		}
		colour = mix(colour, vec3(0.32, 0.27, 0.19), smoothstep(16.0, 5.0, shore) * smoothstep(4.0, 2.0, at.y - levels.x));
		soak(colour, rough, wetness * 0.7, 1.0);
	}
	ALBEDO = colour;
	EMISSION = glow;
	NORMAL = (VIEW_MATRIX * vec4(bump, 0.0)).xyz;
	ROUGHNESS = rough;
	SPECULAR = spec;
	if ((CAMERA_VISIBLE_LAYERS & THERMAL) != 0u) {
		ALBEDO = vec3(0);
		SPECULAR = 0.0;
		ROUGHNESS = 1.0;
		EMISSION = vec3(heat + 0.05 * (mid - 0.5));
	}
}
