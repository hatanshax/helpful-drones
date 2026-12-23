shader_type spatial;
// A pane with a room behind it that is not there: rays continue into a box with curtains, walls and a ceiling.
render_mode cull_disabled;

#include "../common.gdshaderinc"

uniform float evening; // share of rooms with the light on
uniform vec3 daylight : source_color = vec3(0.5, 0.52, 0.55);

varying flat vec3 size;
varying flat float seed;
varying vec3 local;
varying vec3 eye;

void vertex() {
	size = vec3(length(MODEL_MATRIX[0].xyz), length(MODEL_MATRIX[1].xyz), length(MODEL_MATRIX[2].xyz));
	VERTEX += CUSTOM0.xyz / size;
	NORMAL = NORMAL / size;
	local = VERTEX * size;
	eye = (inverse(MODEL_MATRIX) * vec4(CAMERA_POSITION_WORLD, 1.0)).xyz * size;
	seed = COLOR.a;
}

void fragment() {
	vec3 way = normalize(local - eye);
	float back = sign(way.z);
	float s1 = fract(seed * 17.31), s2 = fract(seed * 91.7), s3 = fract(seed * 43.9), s4 = fract(seed * 151.3);

	vec3 room = vec3(size.x + 0.4 + 1.6 * s1, size.y + 0.35, 2.4 + 1.4 * s2);
	float floor_ = -size.y - (size.y > 0.85 ? 0.04 : 0.95);
	vec3 bound = vec3(way.x > 0.0 ? size.x + 0.3 + 1.5 * s1 : -size.x - 0.3 - 1.5 * s3, way.y > 0.0 ? room.y : floor_, back * room.z);
	vec3 t3 = (bound - local) / (way + vec3(1e-5) * sign(way));
	float t = min(t3.x, min(t3.y, t3.z));
	vec3 hit = local + way * t;
	float deep = abs(hit.z);

	vec3 paper = mix(vec3(0.62, 0.58, 0.50), vec3(0.52, 0.55, 0.52), s2);
	vec3 inside;
	if (t == t3.y) {
		inside = way.y > 0.0 ? vec3(0.62, 0.60, 0.56) : mix(vec3(0.30, 0.19, 0.11), vec3(0.42, 0.38, 0.24), step(0.5, s3));
	} else if (t == t3.z) {
		float door = step(abs(hit.x - (s4 - 0.5) * size.x), 0.42) * step(hit.y, floor_ + 2.0);
		inside = mix(paper, vec3(0.24, 0.15, 0.09), door);
	} else {
		inside = paper * 0.9;
		// A shelf against one wall.
		inside = mix(inside, vec3(0.16, 0.11, 0.08), step(hit.y, floor_ + 0.6 + 1.2 * s1) * step(0.6, s4) * step(abs(deep - 1.4), 0.7));
	}
	bool lit = s4 < evening;
	float fall = exp(-deep * 0.75);
	vec3 glow = inside * daylight * (0.05 + 0.30 * fall);
	if (lit) glow += inside * vec3(1.0, 0.80, 0.55) * 1.6 / (1.0 + 0.25 * deep * deep);

	// Lace by day, drapes at the sides.
	float t_cloth = (back * 0.09 - local.z) / way.z;
	vec3 cloth = local + way * t_cloth;
	float u = cloth.x / size.x;
	float cover = s1 < 0.55 ? 1.0 : (s1 < 0.72 ? 0.0 : step(s2 * 1.2 - 0.6, u * (s3 > 0.5 ? 1.0 : -1.0)));
	float drape = step(0.80 - 0.25 * s4, abs(u)) * step(0.35, s2);
	float fold = 0.86 + 0.14 * sin(cloth.x * (46.0 + 20.0 * s3) + 2.5 * sin(cloth.x * 11.0 + seed * 20.0));
	vec3 lace = vec3(0.40, 0.40, 0.385) * fold;
	vec3 heavy = mix(mix(vec3(0.30, 0.22, 0.16), vec3(0.16, 0.22, 0.24), s2), vec3(0.42, 0.38, 0.30), step(0.6, s3)) * fold;
	float veil = max(cover * 0.72, drape);
	vec3 fabric = mix(lace, heavy, drape);

	float smear = fractal(local.xy * 2.3 + seed * 40.0);
	ALBEDO = fabric * veil * 0.62 + vec3(0.010);
	EMISSION = glow * (1.0 - veil) + (lit ? fabric * veil * vec3(1.0, 0.78, 0.5) * 0.5 : vec3(0));
	ROUGHNESS = 0.03 + 0.10 * smoothstep(0.5, 0.9, smear) + 0.05 * wetness;
	SPECULAR = 0.65;
	METALLIC = 0.0;
	if (!FRONT_FACING) NORMAL = -NORMAL;
	if ((CAMERA_VISIBLE_LAYERS & THERMAL) != 0u) {
		// Glass is a mirror to the thermal camera: a cold sky, never the room.
		ALBEDO = vec3(0);
		SPECULAR = 0.0;
		ROUGHNESS = 1.0;
		EMISSION = vec3(0.13 + 0.03 * smear + (lit ? 0.03 : 0.0));
	}
}
