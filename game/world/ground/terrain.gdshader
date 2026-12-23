shader_type spatial;
// The ground: height from a map, materials from the kind of surface, roads from distances so that edges stay sharp.

#include "../common.gdshaderinc"

uniform sampler2D heights : filter_linear, repeat_disable;
uniform sampler2D kinds : filter_nearest, repeat_disable;
uniform sampler2D paint : filter_linear, repeat_disable;
uniform sampler2D woods : filter_linear, repeat_disable;
uniform sampler2DArray colours : source_color, filter_linear_mipmap_anisotropic, repeat_enable;
uniform sampler2DArray normals : filter_linear_mipmap_anisotropic, repeat_enable;
uniform sampler2DArray arms : filter_linear_mipmap_anisotropic, repeat_enable;
uniform vec2 origin;
uniform float cell;
uniform vec2 count;
// Share of the asphalt that cracked, 0 to 1.
uniform float cracked;
uniform float season;

const int ASPHALT = 0, CRACKED = 1, CONCRETE = 2, SOIL = 3, GRASS = 4, DRY = 5, MUD = 6, GRAVEL = 7, SAND = 8, RUBBLE = 9, FOREST = 10, ROCK = 11;
const float METRES[12] = { 3.1, 3.0, 3.0, 2.4, 2.0, 2.2, 2.6, 1.6, 2.4, 2.0, 3.0, 5.0 };
const float BUMP[12] = { 0.7, 1.0, 0.7, 1.0, 0.9, 1.0, 1.1, 1.0, 1.0, 1.1, 1.0, 1.2 };

varying vec3 at;

vec2 map_uv(vec2 xz) {
	return (vec2(xz.x - origin.x, -xz.y - origin.y) / cell + 0.5) / count;
}

void vertex() {
	vec3 w = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	ivec2 t = clamp(ivec2(round(vec2(w.x - origin.x, -w.z - origin.y) / cell)), ivec2(0), ivec2(count) - 1);
	VERTEX.y = texelFetch(heights, t, 0).r - UV.x;
	at = vec3(w.x, VERTEX.y, w.z);
}

// Which materials a sample of the surface map stands for here. Slopes, woods and seasons shift them gradually.
void spread(inout float share[12], int kind, float weight, float verge, float steep, float woody, float withered, float broken) {
	if (kind == 0 || kind == 3) {
		// The road covers what lies beside it.
		float road = kind == 0 ? 1.0 - smoothstep(-0.01, 0.01, verge) : 0.0;
		float rock = kind == 3 ? steep : 0.0;
		float litter = kind == 3 ? woody : 0.0;
		share[CRACKED] += weight * road * broken;
		share[ASPHALT] += weight * road * (1.0 - broken);
		weight *= 1.0 - road;
		share[ROCK] += weight * rock;
		weight *= 1.0 - rock;
		share[FOREST] += weight * litter;
		weight *= 1.0 - litter;
		share[DRY] += weight * withered;
		share[GRASS] += weight * (1.0 - withered);
	} else {
		share[kind == 2 ? SOIL : (kind == 4 ? MUD : (kind == 5 ? GRAVEL : (kind == 6 ? SAND : (kind == 7 ? RUBBLE : CONCRETE))))] += weight;
	}
}

struct Look { vec3 colour; vec3 normal; vec3 arm; };

// Two copies shifted by a slowly varying index hide the repetition of the photograph.
Look look(int layer, vec2 p, vec2 dx, vec2 dy, float away) {
	float m = METRES[layer];
	vec2 uv = p / m;
	dx /= m;
	dy /= m;
	float pick = value_noise(p * 0.19 + float(layer) * 7.0) * 8.0;
	float i = floor(pick), f = smoothstep(0.25, 0.75, fract(pick));
	vec2 a = sin(vec2(3.0, 7.0) * i) * 0.5, b = sin(vec2(3.0, 7.0) * (i + 1.0)) * 0.5;
	float l = float(layer);
	Look o;
	o.colour = mix(textureGrad(colours, vec3(uv + a, l), dx, dy).rgb, textureGrad(colours, vec3(uv + b, l), dx, dy).rgb, f);
	o.normal = unpack_normal(mix(textureGrad(normals, vec3(uv + a, l), dx, dy).rgb, textureGrad(normals, vec3(uv + b, l), dx, dy).rgb, f), BUMP[layer]);
	o.arm = mix(textureGrad(arms, vec3(uv + a, l), dx, dy).rgb, textureGrad(arms, vec3(uv + b, l), dx, dy).rgb, f);
	// From afar the eye finds any pattern that comes back every few metres, so it fades into one seven times as wide.
	float wide = smoothstep(18.0, 90.0, away);
	if (wide > 0.0) {
		vec3 broad = textureGrad(colours, vec3(uv.yx * 0.137 + 0.3, l), dx * 0.137, dy * 0.137).rgb;
		o.colour = mix(o.colour, broad, wide * 0.65);
		o.normal = normalize(mix(o.normal, vec3(0, 0, 1), wide * 0.5));
	}
	return o;
}

Look blend(Look a, Look b, float t) {
	// Whatever stands higher shows first.
	float h = clamp((t * 2.0 - 1.0) * 1.2 + (b.arm.b - a.arm.b) * (1.0 - abs(t * 2.0 - 1.0)) * 1.4, -1.0, 1.0) * 0.5 + 0.5;
	h = smoothstep(0.32, 0.68, h);
	a.colour = mix(a.colour, b.colour, h);
	a.normal = mix(a.normal, b.normal, h);
	a.arm = mix(a.arm, b.arm, h);
	return a;
}

void fragment() {
	vec2 uv = map_uv(at.xz);
	vec2 px = 1.0 / count;
	float l = textureLod(heights, uv - vec2(px.x, 0), 0.0).r, r = textureLod(heights, uv + vec2(px.x, 0), 0.0).r;
	float s = textureLod(heights, uv - vec2(0, px.y), 0.0).r, n = textureLod(heights, uv + vec2(0, px.y), 0.0).r;
	vec3 up = normalize(vec3((l - r) / (2.0 * cell), 1.0, (n - s) / (2.0 * cell)));
	float steep = 1.0 - up.y;
	steep = length(up.xz) / up.y;

	vec2 p = at.xz;
	float broad = fractal(p * 0.021), mid = fractal(p * 0.17 + 9.0), fine = value_noise(p * 2.3);
	vec4 road = texture(paint, uv);
	float wood = texture(woods, uv).r;
	bool path = road.a > 0.15 && road.a < 0.5, clear = road.a > 0.85;
	float edge = road.r + (value_noise(p * 6.0) - 0.5) * (clear ? 0.012 : 0.25);

	// The four nearest samples of the surface map, slightly out of true so that no straight lines show.
	vec2 g = uv * count - 0.5 + (vec2(value_noise(p * 0.9), value_noise(p * 0.9 + 31.0)) - 0.5) * 0.9 + (vec2(fine, value_noise(p * 2.9 + 5.0)) - 0.5) * 0.35;
	ivec2 base = ivec2(floor(g));
	vec2 f = fract(g);
	f = f * f * (3.0 - 2.0 * f);
	float ragged = mid + (fine - 0.5) * 0.22, wide = broad * 0.6 + ragged * 0.4;
	float withered = smoothstep(season + 0.10, season - 0.10, wide);
	float cliff = smoothstep(-0.14, 0.14, steep - 0.72 - 0.3 * wide);
	float woody = smoothstep(-0.09, 0.09, wood - 0.10 - 0.25 * ragged);
	float broken = smoothstep(cracked + 0.05, cracked - 0.05, ragged);
	float share[12];
	for (int i = 0; i < 12; i++) share[i] = 0.0;
	for (int i = 0; i < 4; i++) {
		ivec2 t = clamp(base + ivec2(i & 1, i >> 1), ivec2(0), ivec2(count) - 1);
		float weight = ((i & 1) == 0 ? 1.0 - f.x : f.x) * (i < 2 ? 1.0 - f.y : f.y);
		spread(share, int(texelFetch(kinds, t, 0).r * 255.0 + 0.5), weight, edge, cliff, woody, withered, broken);
	}
	// Where the map knows a road exactly it decides alone: asphalt, gutter, and a fringe where the verge creeps in.
	float gutter = 0.0;
	if (clear) {
		float paving = smoothstep(0.50, 0.42, edge - (fine - 0.5) * 0.10);
		gutter = paving * smoothstep(-0.008, 0.008, edge);
		if (share[RUBBLE] < 0.5) {
			for (int i = 0; i < 12; i++) share[i] *= 1.0 - paving;
			share[CONCRETE] += gutter;
			share[CRACKED] += (paving - gutter) * broken;
			share[ASPHALT] += (paving - gutter) * (1.0 - broken);
		}
	}
	int first = 0, second = -1;
	for (int i = 1; i < 12; i++) if (share[i] > share[first]) first = i;
	for (int i = 0; i < 12; i++) if (i != first && share[i] > 0.02 && (second < 0 || share[i] > share[second])) second = i;

	vec2 dx = dFdx(p), dy = dFdy(p);
	float away = length(VERTEX);
	Look o = look(first, p, dx, dy, away);
	if (second >= 0) {
		o = blend(o, look(second, p, dx, dy, away), share[second] / (share[first] + share[second]));
	}
	// From above, a picture would be drawn out into streaks over steep ground; there it is laid on from the side.
	float sheer = smoothstep(0.75, 1.25, steep);
	vec3 side = up;
	if (sheer > 0.0) {
		bool east_west = abs(up.x) + (fine - 0.5) * 0.12 > abs(up.z);
		vec3 ax = dFdx(at), ay = dFdy(at);
		vec2 q = vec2(east_west ? at.z : at.x, -at.y);
		vec2 qx = vec2(east_west ? ax.z : ax.x, -ax.y), qy = vec2(east_west ? ay.z : ay.x, -ay.y);
		Look w = look(first, q, qx, qy, away);
		w.colour *= first == CONCRETE ? 0.62 + 0.30 * fractal(q * vec2(1.3, 0.16)) : 1.0;
		if (first == CONCRETE && steep < 2.4) {
			// Cut slopes, unlike walls, are held by a lattice of raised beams with whatever grows in its squares.
			vec2 square = fract(q * vec2(0.5, 0.58)) - 0.5, out_ = abs(square);
			float blur = max(length(vec2(qx.x, qy.x)), length(vec2(qx.y, qy.y))) * 0.5, sharp = smoothstep(0.30, 0.08, blur);
			float rim = max(out_.x, out_.y);
			float beam = smoothstep(-0.012 - blur, 0.012 + blur, rim - 0.41);
			Look green = look(withered > 0.5 ? DRY : GRASS, q, qx, qy, away);
			// Each square lies in the shade of the beam above it.
			green.colour *= mix(0.72, 0.45 + 0.55 * smoothstep(-0.41, -0.12, square.y) * smoothstep(0.42, 0.30, out_.x), sharp);
			w = blend(green, w, mix(0.32, beam, sharp));
			vec2 flank = step(out_.yx, out_) * smoothstep(0.375, 0.40, out_) * smoothstep(0.425, 0.41, out_);
			w.normal.xy += vec2(-square.x, square.y) * flank * 2.6 * sharp;
			w.normal = normalize(w.normal);
		}
		vec3 along = normalize((east_west ? vec3(0, 0, 1) : vec3(1, 0, 0)) - up * (east_west ? up.z : up.x));
		side = along * w.normal.x + normalize(vec3(0, 1, 0) - up * up.y) * w.normal.y + up * w.normal.z;
		o.colour = mix(o.colour, w.colour, sheer);
		o.arm = mix(o.arm, w.arm, sheer);
	}
	// Splinters and dust around fallen houses.
	float dust = road.b;
	float litter = dust * smoothstep(0.35, 0.75, mid + dust * 0.45);
	if (litter > 0.01) {
		o = blend(o, look(RUBBLE, p, dx, dy, away), litter * 0.85);
	}
	o.colour = mix(o.colour, vec3(0.36, 0.32, 0.26), dust * 0.38 * (0.6 + 0.4 * fine));

	bool paved = first <= CRACKED;
	if (paved) {
		// Tyres polish and darken two bands; oil and patches in between.
		float across = road.g;
		float track = exp(-pow((across - 0.45) / 0.16, 2.0));
		o.colour *= 1.0 - 0.13 * track + 0.10 * (broad - 0.5);
		o.arm.g *= 1.0 - 0.12 * track;
		float mend = step(0.72, value_noise(floor(p * vec2(0.23, 0.31)) + 3.0)) * step(edge, -0.5) * step(-0.2, across);
		o.colour *= 1.0 - 0.14 * mend * smoothstep(0.02, 0.05, min(fract(p.x * 0.23), fract(p.y * 0.31)));
		// Dirt gathers along the edge.
		o.colour = mix(o.colour, vec3(0.13, 0.115, 0.09), smoothstep(-0.9, -0.05, edge) * 0.45 * mid);
	}
	if (clear && edge > -0.02 && edge < 0.47) {
		// The gutter: a dark joint against the asphalt, precast lengths, a kerb that rises and weeds in every gap.
		float joint = smoothstep(0.025, 0.008, abs(edge - 0.01)) + 0.8 * smoothstep(0.02, 0.006, abs(edge - 0.31));
		o.colour *= mix(0.92, 1.12, smoothstep(0.30, 0.34, edge)) * (1.0 - 0.6 * clamp(joint, 0.0, 1.0));
		float weed = smoothstep(0.62, 0.80, fractal(p * 1.7 + 3.0)) * smoothstep(0.16, 0.0, min(abs(edge - 0.01), abs(edge - 0.45)));
		o.colour = mix(o.colour, vec3(0.055, 0.075, 0.025) * (0.6 + fine), weed);
		o.arm.g = mix(o.arm.g, 0.9, weed);
	}
	if (first == GRAVEL && path) {
		// Grass between the ruts of a farm track.
		float rut = smoothstep(0.28, 0.18, abs(road.g - 0.0)) + smoothstep(0.75, 1.0, road.g);
		o.colour = mix(o.colour, vec3(0.13, 0.145, 0.055) * (0.6 + 0.8 * fine), clamp(rut, 0.0, 1.0) * mid * 1.2);
	}
	o.colour *= 0.82 + 0.36 * broad;
	o.colour *= 0.90 + 0.20 * mid;

	// Rain: everything darkens, hollows in paving fill up.
	float porous = paved ? 0.62 : 1.0;
	soak(o.colour, o.arm.g, wetness, porous);
	float pool = wetness * (paved || first == CONCRETE ? 1.0 : 0.7) * smoothstep(0.52, 0.66, fractal(p * 0.33 + 4.0) - o.arm.b * 0.12 + (paved ? 0.03 : 0.0)) * smoothstep(0.10, 0.03, steep);
	o.normal = mix(o.normal, vec3(0, 0, 1), pool * 0.93);
	o.arm.g = mix(o.arm.g, 0.04, pool);
	o.colour *= mix(1.0, 0.55, pool);

	vec3 east = normalize(vec3(1, 0, 0) - up * up.x);
	vec3 north = cross(up, east);
	vec3 bent = normalize(mix(east * o.normal.x + north * o.normal.y + up * o.normal.z, side, sheer));
	NORMAL = (VIEW_MATRIX * vec4(bent, 0.0)).xyz;
	ALBEDO = o.colour;
	AO = o.arm.r;
	ROUGHNESS = o.arm.g;
	SPECULAR = 0.35;

	if ((CAMERA_VISIBLE_LAYERS & THERMAL) != 0u) {
		// Roads keep the warmth of the day a little longer than soil and grass.
		float heat = 0.20 + (paved ? 0.045 : 0.0) + 0.05 * (broad - 0.5) + 0.03 * (fine - 0.5) - 0.06 * pool;
		ALBEDO = vec3(0);
		SPECULAR = 0.0;
		ROUGHNESS = 1.0;
		EMISSION = vec3(heat);
	}
}
