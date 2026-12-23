shader_type spatial;
render_mode skip_vertex_transform, cull_disabled, diffuse_lambert_wrap, specular_disabled;
// Grass, weeds and ferns around every camera. Nobody keeps a list of them: each cell of an endless grid draws its own numbers and
// asks the ground there what grows on it. An instance only stands for one of the cells near the camera.

#include "leaf.gdshaderinc"
#include "../ground/ground.gdshaderinc"

const int LAWN = 0, MEADOW = 1, WEED = 2, FERN = 3;
uniform int species;
// How many cells the instances cover along a side, and how wide one is, in metres.
uniform int side;
uniform float pitch;
// Where rotors blow on the ground: x, z, radius, and how fast the air runs outwards, m/s.
uniform vec4 gales[4];
// What stands on it: x, z, radius.
uniform vec4 treads[4];

// Height of the ground as it is drawn: every cell is cut into two triangles from north-west to south-east.
float surface(vec2 xz) {
	vec2 t = vec2(xz.x - origin.x, -xz.y - origin.y) / cell;
	ivec2 i = clamp(ivec2(floor(t)), ivec2(0), ivec2(count) - 2);
	vec2 f = t - vec2(i);
	float nw = texelFetch(heights, i + ivec2(0, 1), 0).r, se = texelFetch(heights, i + ivec2(1, 0), 0).r;
	if (f.x + f.y > 1.0) {
		float ne = texelFetch(heights, i + ivec2(1, 1), 0).r;
		return ne + (1.0 - f.x) * (nw - ne) + (1.0 - f.y) * (se - ne);
	}
	float sw = texelFetch(heights, i, 0).r;
	return sw + f.x * (se - sw) + f.y * (nw - sw);
}

vec3 mean(int layer) {
	return textureLod(colours, vec3(0.5, 0.5, float(layer)), 20.0).rgb * TONE[layer];
}

// How large this species grows here; zero for not at all.
float grown(vec2 p, Lie lie, float steep, vec4 lot) {
	vec2 uv = map_uv(p);
	int kind = int(texelFetch(kinds, clamp(ivec2(uv * count + (lot.xy - 0.5) * 0.9), ivec2(0), ivec2(count) - 1), 0).r * 255.0 + 0.5);
	vec4 road = textureLod(paint, uv, 0.0);
	bool clear = road.a > 0.85;
	float verge = clear ? road.r - 0.48 : road.r;
	bool grassy = (kind == 3 || (kind == 0 && road.r > 0.0)) && (!clear || verge > 0.0);
	float green = grassy ? 1.0 - lie.woody : 0.0;
	// Where nobody mows.
	float wild = smoothstep(0.50, 0.62, fractal(p * 0.045 + 40.0)) * smoothstep(0.5, 1.6, verge);
	float chance = 0.0, size = 1.0;
	if (species == LAWN) {
		chance = green * step(0.12, verge);
		size = mix(0.8, 1.6, wild);
	} else if (species == MEADOW) {
		chance = green * wild * 0.8;
		size = mix(0.45, 1.0, wild * lot.y);
	} else if (species == WEED) {
		bool gap = clear && verge < 0.0 && verge > -0.2;
		chance = gap ? 0.30 : (kind == 2 ? 0.28 * lie.mid : (kind == 5 ? 0.14 : (grassy ? 0.16 : (kind == 4 || kind == 6 ? 0.05 : 0.0))));
		size = mix(0.6, 1.5, lot.y);
	} else {
		chance = grassy ? lie.woody * 0.7 * smoothstep(0.30, 0.60, fractal(p * 0.11 + 70.0)) : 0.0;
		size = mix(0.55, 1.1, lot.y);
	}
	chance *= (1.0 - 0.9 * road.b) * smoothstep(lie.sheer + 0.05, lie.sheer - 0.15, steep);
	return lot.x < chance ? size : 0.0;
}

void vertex() {
	mat4 eye = MAIN_CAM_INV_VIEW_MATRIX;
	// The middle of the grid lies ahead of the camera, since nothing behind it shows.
	vec2 home = floor((eye[3].xz - eye[2].xz * 0.55 * range.y) / pitch);
	vec2 own = home + vec2(ivec2(INSTANCE_ID % side, INSTANCE_ID / side) - side / 2);
	dice = vec4(hash22(own + 0.5), hash22(own + 71.3));
	vec2 foot = (own + 0.2 + 0.6 * dice.xy) * pitch;
	float left = 0.0, floor_ = 0.0;
	vec2 rough = foot - eye[3].xz;
	if (dot(rough, rough) < range.y * range.y * 2.1) {
		floor_ = surface(foot);
		vec3 root = vec3(foot.x, floor_, foot.y);
		vec4 seen = PROJECTION_MATRIX * (VIEW_MATRIX * vec4(root, 1.0));
		float spare = 1.0 * max(abs(PROJECTION_MATRIX[0][0]), abs(PROJECTION_MATRIX[1][1]));
		if (max(abs(seen.x), abs(seen.y)) < abs(seen.w) + spare && seen.w > -1.0) {
			// Further out each tuft sinks into the ground at a distance of its own.
			left = 1.0 - smoothstep(range.y - 2.0 * melt.y, range.y, distance(eye[3].xyz, root) * mix(0.7, 1.15, dice.b));
		}
	}
	vec2 fall = vec2(0.0);
	Lie lie;
	if (left > 0.0) {
		lie = lie_at(foot, textureLod(woods, map_uv(foot), 0.0).r);
		fall = vec2(surface(foot + vec2(0.4, 0.0)) - surface(foot - vec2(0.4, 0.0)), surface(foot + vec2(0.0, 0.4)) - surface(foot - vec2(0.0, 0.4))) / 0.8;
		left *= grown(foot, lie, length(fall), vec4(hash22(own + 13.7), 0.0, 0.0));
	}
	if (left <= 0.0) {
		VERTEX = vec3(0.0, 0.0, 1e4);
	} else {
		sky = CUSTOM0.x;
		twig = CUSTOM0.w;
		// The same colour as the ground they grow on, or a front of another green would run along with the camera.
		vec3 under = mix(mean(GRASS), mean(DRY), lie.withered) * (0.82 + 0.36 * lie.broad) * (0.90 + 0.20 * lie.mid);
		// Blades shade each other, so they have to be lighter to look alike.
		under *= 1.45 / textureLod(colour, vec2(0.5), 20.0).rgb;
		stain = mix(vec3(1.0), under, species == LAWN ? 1.0 : (species == MEADOW ? 0.35 : 0.15));

		float a = dice.b * 6.2832, size = mix(0.85, 1.15, dice.a);
		mat3 turn = mat3(vec3(cos(a), 0.0, -sin(a)), vec3(0.0, 1.0, 0.0), vec3(sin(a), 0.0, cos(a)));
		vec3 at = turn * VERTEX * size;
		at.y *= left;
		float under_it = 1.0;
		for (int i = 0; i < 4; i++) {
			vec2 off = foot + at.xz - treads[i].xy;
			under_it *= treads[i].z > 0.0 ? smoothstep(treads[i].z - 0.15, treads[i].z + 0.15, length(off)) * 0.85 + 0.15 : 1.0;
		}
		at.y *= under_it;
		vec2 air = wind.xz;
		for (int i = 0; i < 4; i++) {
			vec2 off = foot - gales[i].xy;
			float r = length(off) / max(gales[i].z, 0.01);
			air += off / max(length(off), 0.01) * gales[i].w * min(r, 1.0 / (0.4 + 0.6 * r * r));
		}
		float speed = length(air);
		float rise = max(at.y, 0.0);
		if (speed > 0.05 && rise > 0.0) {
			// Gusts press it down, and waves run through it.
			vec3 along = vec3(air.x, 0.0, air.y) / speed;
			vec3 aside = vec3(-along.z, 0.0, along.x);
			float force = gust(foot, along.xz, speed);
			float press = 1.0 - exp(-0.075 * speed * force * supple);
			float wave = sin(TIME * (4.0 + 0.25 * speed) - dot(foot, along.xz) * 2.2 + CUSTOM0.z * 4.0);
			float quiver = sin(TIME * 17.0 + CUSTOM0.z * 40.0 + rise * 9.0);
			vec3 shift = (along * (0.75 + 0.35 * wave) + aside * (0.12 * wave + 0.10 * quiver)) * press * rise * CUSTOM0.y;
			at += shift;
			at.y -= min(dot(shift, shift) / (2.0 * rise), 0.8 * rise);
		}
		at.xz += foot;
		at.y += surface(at.xz);
		VERTEX = (VIEW_MATRIX * vec4(at, 1.0)).xyz;
		mat3 look = mat3(VIEW_MATRIX) * turn;
		vec3 up = normalize(vec3(-fall.x, 1.0, -fall.y));
		NORMAL = normalize(look * NORMAL + mat3(VIEW_MATRIX) * (up - vec3(0.0, 1.0, 0.0)));
		TANGENT = normalize(look * TANGENT);
		BINORMAL = normalize(look * BINORMAL);
	}
}
