shader_type spatial;
// Every solid piece of a building: a unit shape scaled to half its size, finished with a layer of the skins array.

#include "../common.gdshaderinc"

uniform sampler2DArray colours : source_color, filter_linear_mipmap_anisotropic, repeat_enable;
uniform sampler2DArray normals : filter_linear_mipmap_anisotropic, repeat_enable;
uniform sampler2DArray arms : filter_linear_mipmap_anisotropic, repeat_enable;

// Metres across the picture, across and up; strength of its relief; how much water it takes in.
uniform vec4 skins[32];

varying flat vec3 size;
varying flat vec4 info; // layer, ground height, state, spare
varying flat vec4 tint;
varying vec3 local;
varying vec3 at;
varying vec3 face; // normal in the part's own axes
varying flat mat3 turn;

void vertex() {
	size = vec3(length(MODEL_MATRIX[0].xyz), length(MODEL_MATRIX[1].xyz), length(MODEL_MATRIX[2].xyz));
	turn = mat3(MODEL_MATRIX[0].xyz / size.x, MODEL_MATRIX[1].xyz / size.y, MODEL_MATRIX[2].xyz / size.z);
	info = INSTANCE_CUSTOM;
	tint = COLOR;
	// Panels meet; the gap between them only exists so that the physics can tell them apart.
	if (info.z == 1.0) VERTEX += sign(VERTEX) * 0.003 / size;
	local = VERTEX * size;
	at = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	face = normalize(NORMAL / size);
}

void fragment() {
	int layer = int(info.x + 0.5);
	vec4 skin = skins[layer];
	vec3 n = normalize(face), a = abs(n);
	// Lay the picture out along the part's own axes, but anchored in the world, so that neighbouring panels line up.
	vec3 t, b;
	if (a.y > max(a.x, a.z)) {
		t = vec3(1, 0, 0);
		b = vec3(0, 0, -1);
	} else if (a.x > a.z) {
		t = vec3(0, 0, -sign(n.x));
		b = vec3(0, 1, 0);
	} else {
		t = vec3(sign(n.z), 0, 0);
		b = vec3(0, 1, 0);
	}
	vec3 anchored = transpose(turn) * at;
	bool loose = layer == 24 || layer == 23; // goods and fabric keep their picture to themselves
	vec3 q = loose ? local + tint.a * 7.0 : anchored;
	vec2 uv = vec2(dot(q, t), -dot(q, b)) / skin.xy;
	if (layer == 6 && size.y > max(size.x, size.z)) uv = uv.yx; // grain runs along the post
	if (layer == 6 && size.z > max(size.x, size.y)) uv = uv.yx;
	vec3 colour = texture(colours, vec3(uv, info.x)).rgb * tint.rgb;
	vec3 relief = unpack_normal(texture(normals, vec3(uv, info.x)).rgb, skin.z);
	vec3 arm = texture(arms, vec3(uv, info.x)).rgb;

	// Rounded edges catch the light.
	vec3 gap = size - abs(local);
	vec3 round_ = normalize(n);
	float reach = min(0.011, 0.35 * min(size.x, min(size.y, size.z)));
	float grain = max(fwidth(local.x), max(fwidth(local.y), fwidth(local.z)));
	float seen = clamp(1.6 - grain / max(reach, 1e-4) * 0.7, 0.0, 1.0);
	vec3 near = clamp(1.0 - gap / reach, 0.0, 1.0) * (1.0 - a) * sign(local);
	bool joined = info.z > 0.5 && info.z < 1.5;
	if (!joined) round_ = normalize(n + near * 0.8 * seen);
	float chip = joined ? 0.0 : max(abs(near.x), max(abs(near.y), abs(near.z))) * seen;

	vec3 nw = turn * normalize(t * relief.x + b * relief.y + round_ * relief.z);
	vec3 up = turn * n;

	float blot = fractal(at.xz * 0.6 + at.y * 0.35), fine = value_noise(uv * 37.0);
	bool wall = abs(up.y) < 0.4;
	float rise = at.y - info.y;
	bool painted = layer <= 5 || (layer >= 17 && layer <= 19);
	if (painted) {
		// Rain runs down in streaks, splashes back up from the ground, and algae follow.
		float streak = fractal(vec2(dot(anchored, t) * 3.7, rise * 0.22 + tint.a * 3.0));
		float splash = smoothstep(0.55, 0.0, rise + (streak - 0.5) * 0.5) * (wall ? 1.0 : 0.0);
		float run = wall ? smoothstep(0.50, 0.85, streak) * 0.16 : 0.0;
		colour *= 1.0 - run * (layer == 4 ? 0.2 : 0.75);
		colour = mix(colour, vec3(0.115, 0.108, 0.080), splash * 0.42);
		if (layer == 18) colour = mix(colour, vec3(0.055, 0.070, 0.032), smoothstep(0.52, 0.72, blot + splash * 0.35) * 0.65);
		arm.g = mix(arm.g, 0.95, splash * 0.5);
	}
	colour *= 0.93 + 0.14 * blot;
	if (layer == 6 || layer == 17 || layer == 7) colour = mix(colour, colour * 1.35, chip * 0.5 * fine);
	if (layer == 26 || layer == 21 || layer == 22) colour *= 1.0 - 0.10 * smoothstep(0.4, 0.8, blot);

	// What has fallen lies under its own dust.
	if (info.z > 1.5) {
		float dust = clamp(0.30 + 0.65 * smoothstep(-0.2, 0.8, nw.y), 0.0, 1.0) * (0.45 + 0.55 * blot);
		dust *= mix(0.75, 0.35, wetness);
		colour = mix(colour, vec3(0.315, 0.28, 0.225), dust * 0.62);
		arm.g = mix(arm.g, 0.96, dust * 0.8);
		arm.b *= 1.0 - dust * 0.8;
	}

	float open_sky = smoothstep(-0.1, 0.7, up.y);
	soak(colour, arm.g, wetness * mix(0.45, 1.0, open_sky), skin.w);

	ALBEDO = colour;
	NORMAL = normalize((VIEW_MATRIX * vec4(nw, 0.0)).xyz) * (FRONT_FACING ? 1.0 : -1.0);
	AO = arm.r;
	ROUGHNESS = arm.g;
	METALLIC = arm.b;
	SPECULAR = 0.42;

	if ((CAMERA_VISIBLE_LAYERS & THERMAL) != 0u) {
		// Bare metal mirrors the cold sky; walls of heated houses glow faintly.
		float heat = 0.20 + 0.05 * (blot - 0.5) + (wall && layer <= 5 ? 0.035 : 0.0) - 0.10 * METALLIC - 0.05 * max(up.y, 0.0);
		ALBEDO = vec3(0);
		METALLIC = 0.0;
		SPECULAR = 0.0;
		ROUGHNESS = 1.0;
		EMISSION = vec3(heat);
	}
}
