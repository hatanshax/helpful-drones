shader_type spatial;
// Every solid piece of a building: a unit shape scaled to half its size, finished with a layer of the skins array.

#include "../common.gdshaderinc"
#include "../blaze/smoke.gdshaderinc"

uniform sampler2DArray colours : source_color, filter_linear_mipmap_anisotropic, repeat_enable;
uniform sampler2DArray normals : filter_linear_mipmap_anisotropic, repeat_enable;
uniform sampler2DArray arms : filter_linear_mipmap_anisotropic, repeat_enable;

// Metres across the picture, across and up; strength of its relief; how much water it takes in.
uniform vec4 skins[32];

// Goods that have caught fire: their middle and how black they are, and how strongly they glow.
uniform int burnt = 0;
uniform vec4 burns[32];
uniform float embers[32];

varying flat vec3 size;
varying flat vec4 info; // layer, ground height, state, spare
varying flat vec4 tint;
varying vec3 local;
varying vec3 at;
varying vec3 face; // normal in the part's own axes
varying flat mat3 turn;
varying flat vec2 fire; // blackness and glow

// Charcoal breaks into scales: how far it is to the next crack, and a number for every scale.
vec2 scales(vec2 p) {
	vec2 i = floor(p), f = fract(p);
	float one = 9.0, two = 9.0, which = 0.0;
	for (int y = -1; y <= 1; y++) {
		for (int x = -1; x <= 1; x++) {
			vec2 g = vec2(float(x), float(y));
			float d = length(g + 0.5 + (hash22(i + g) - 0.5) * 0.8 - f);
			if (d < one) {
				two = one;
				one = d;
				which = hash21(i + g + 0.7);
			} else {
				two = min(two, d);
			}
		}
	}
	return vec2(two - one, which);
}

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
	fire = vec2(0.0);
	if (info.x > 23.5 && info.x < 24.5) {
		for (int i = 0; i < burnt; i++) {
			if (distance(MODEL_MATRIX[3].xyz, burns[i].xyz) < 0.06) fire = vec2(burns[i].w, embers[i]);
		}
	}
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
	// Ribs and slats a few pixels apart would beat against the pixels.
	float soft = layer == 5 || layer == 15 || layer == 27 ? 0.9 : 0.0;
	vec3 colour = texture(colours, vec3(uv, info.x), soft).rgb * tint.rgb;
	vec3 relief = unpack_normal(texture(normals, vec3(uv, info.x), soft).rgb, skin.z);
	vec3 arm = texture(arms, vec3(uv, info.x), soft).rgb;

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

	if (fire.x > 0.0) {
		// Black from the edges inwards, cracked into scales like charcoal, with embers deep in the cracks and ash on the scales.
		vec2 m = uv * skin.xy + tint.a * 31.0;
		float patches = fractal(m * 2.6), black = smoothstep(0.0, 0.35, fire.x * 1.35 - patches * 0.35);
		vec2 bent = m + 0.05 * vec2(value_noise(m * 9.0), value_noise(m * 9.0 + 17.0));
		vec2 scale = scales(bent * vec2(17.0, 25.0));
		float crack = smoothstep(0.13, 0.02, scale.x), hot = smoothstep(0.50, 0.78, patches + 0.07 * sin(TIME * 1.7 + scale.y * 6.0));
		vec3 coal = mix(vec3(0.011, 0.010, 0.010), vec3(0.17, 0.165, 0.155), smoothstep(0.66, 0.30, patches) * scale.y * 0.55 * (1.0 - crack));
		colour = mix(colour, coal * (1.0 - 0.7 * crack), black);
		arm.g = mix(arm.g, 0.93, black);
		arm.b *= 1.0 - black;
		float live = fire.y * black * (crack * mix(0.02, 1.0, hot) + 0.22 * hot * hot * scale.y);
		EMISSION = mix(vec3(1.0, 0.11, 0.01), vec3(1.0, 0.30, 0.05), crack * hot) * live * 1.3;
	}

	ALBEDO = colour;
	NORMAL = normalize((VIEW_MATRIX * vec4(nw, 0.0)).xyz) * (FRONT_FACING ? 1.0 : -1.0);
	// Half a metre off, so that it is the room in front of a wall that counts, not the wall.
	AO = arm.r * smoke_shade(at + up * 0.55);
	ROUGHNESS = arm.g;
	METALLIC = arm.b;
	SPECULAR = 0.42;

	if ((CAMERA_VISIBLE_LAYERS & THERMAL) != 0u) {
		// Bare metal mirrors the cold sky; walls of heated houses glow faintly.
		float heat = 0.20 + 0.05 * (blot - 0.5) + (wall && layer <= 5 ? 0.035 : 0.0) - 0.10 * METALLIC - 0.05 * max(up.y, 0.0);
		// Hot smoke warms what it touches, and a roof or a wall of sheet metal all the way through.
		heat += max(smoke_glow(smoke_at(at + up * 0.3).y), 0.62 * smoke_glow(smoke_at(at - up * 0.45).y));
		heat += fire.y * 0.9 + fire.x * 0.12;
		ALBEDO = vec3(0);
		METALLIC = 0.0;
		SPECULAR = 0.0;
		ROUGHNESS = 1.0;
		EMISSION = vec3(heat);
	}
}
