shader_type spatial;
render_mode skip_vertex_transform, cull_disabled, diffuse_lambert_wrap, specular_disabled;
// A whole plant on one upright strip that turns to the viewer. Every tuft of it is taken from one of the three photographs whose
// directions are nearest, found by following the line of sight into its depth map. Tufts change over one by one as the viewer
// moves round; mixing the photographs instead would blur them.

#include "plant.gdshaderinc"

const int AROUND = 16;
const int ROWS = 5;
const int STEPS = 8;

uniform sampler2D colour : source_color, filter_linear_mipmap, repeat_disable;
// Normal as seen by the camera of each photograph in red and green, sky visibility in blue.
uniform sampler2D relief : filter_linear_mipmap, repeat_disable;
uniform sampler2D depth : filter_linear, repeat_disable;
uniform float keep[12];
// Middling sky visibility.
uniform float typical = 0.5;
// Texture compression shifts the colours in the small mip maps of the twigs, which these pictures do not go through.
uniform vec3 even = vec3(1.0);
uniform vec3 through : source_color = vec3(0.55, 0.62, 0.20);
uniform float roughness = 0.75;
uniform float gloss = 0.05;
// For each elevation: angle, first line and height in the sheet (shares), half the height it shows (metres).
uniform vec4 rows[ROWS];

varying flat vec4 dice;
varying flat vec2 part;
varying flat mat3 turn; // from the plant's axes to view space, for directions
varying vec3 spot; // on the strip, in the plant's own axes, from its middle
varying vec3 ray; // from the eye to there
varying flat vec3 weight;
varying flat vec2 view_a; // azimuth, row
varying flat vec2 view_b;
varying flat vec2 view_c;

// Right, up and towards the viewer, for someone who looks from there.
mat3 gaze(vec2 view) {
	int row = int(view.y + 0.5);
	float a = row == ROWS - 1 ? 1.5707963 : view.x * 6.2831853 / float(AROUND);
	float e = rows[row].x;
	vec3 right = vec3(sin(a), 0.0, -cos(a));
	vec3 back = vec3(cos(e) * cos(a), sin(e), cos(e) * sin(a));
	return mat3(right, cross(back, right), back);
}

void vertex() {
	vec3 foot = MODEL_MATRIX[3].xyz;
	float size = length(MODEL_MATRIX[1].xyz);
	part = share(remoteness(foot, size, MAIN_CAM_INV_VIEW_MATRIX, PROJECTION_MATRIX, VIEWPORT_SIZE.y, IN_SHADOW_PASS), COLOR, IN_SHADOW_PASS);
	if (part.x <= part.y) {
		VERTEX = vec3(0.0, 0.0, 1e4);
	} else {
		dice = COLOR;
		mat3 own = stature(MODEL_MATRIX, COLOR);
		vec3 eye = viewer(own, foot, INV_VIEW_MATRIX, PROJECTION_MATRIX);
		float far = length(eye);
		mat3 plane = facing(eye / far);
		vec3 back = plane[2];

		// The strip.
		float upright = sqrt(max(1.0 - back.y * back.y, 0.0));
		vec2 half_ = vec2(body.y, body.z * upright + body.y * abs(back.y));
		half_ *= far / max(far - (body.z * abs(back.y) + body.y * upright), 0.5 * far);
		cloth = vec3((UV * 2.0 - 1.0) * half_, 1.0);
		spot = plane[0] * cloth.x + plane[1] * cloth.y;
		ray = spot - eye;

		// The three photographs.
		float a = atan(back.z, back.x) / 6.2831853 * float(AROUND);
		float e = asin(clamp(back.y, 0.0, 1.0)) / 1.5707963 * float(ROWS - 1);
		vec2 low = min(floor(vec2(a, e)), vec2(1e3, float(ROWS - 2)));
		vec2 f = vec2(a, e) - low;
		if (f.x + f.y < 1.0) {
			view_a = low;
			weight = vec3(1.0 - f.x - f.y, f.x, f.y);
		} else {
			view_a = low + vec2(1.0);
			weight = vec3(f.x + f.y - 1.0, 1.0 - f.y, 1.0 - f.x);
		}
		view_b = low + vec2(1.0, 0.0);
		view_c = low + vec2(0.0, 1.0);

		vec3 at = foot + own * (vec3(0.0, body.x, 0.0) + spot);
		at = blown(at, foot, clamp((body.x + spot.y) * size, 0.0, tall * size), 0.0, 0.0, size);
		if (IN_SHADOW_PASS && far > 9e5) at -= INV_VIEW_MATRIX[2].xyz * body.y * size;
		VERTEX = (VIEW_MATRIX * vec4(at, 1.0)).xyz;
		turn = mat3(VIEW_MATRIX) * mat3(MODEL_MATRIX[0].xyz / size, MODEL_MATRIX[1].xyz / size, MODEL_MATRIX[2].xyz / size);
		NORMAL = vec3(0.0, 0.0, 1.0);
	}
}

// The place in the sheet of a point in a photograph, metres from its middle.
vec2 place(vec2 view, vec2 at) {
	vec4 row = rows[int(view.y + 0.5)];
	vec2 uv = clamp(at * vec2(0.5, -0.5) / vec2(body.y, row.w) + 0.5, 0.0, 1.0);
	return vec2((mod(view.x + 0.5, float(AROUND)) - 0.5 + uv.x) / float(AROUND), row.y + uv.y * row.z);
}

// Where the line of sight, from `p` along `d`, meets the surface in a photograph. All in the photograph's axes.
vec3 find(vec2 view, vec3 p, vec3 d) {
	float e = rows[int(view.y + 0.5)].x;
	float unit_ = max(body.y, body.z);
	// The plant lies between `top` and -`top`.
	float top = body.z * sin(e) + body.y * cos(e);
	float stride = 2.0 * top / float(STEPS);
	vec3 q = p + d * (p.z - top);
	float before = stride, gap = 0.0;
	for (int i = 0; i <= STEPS; i++) {
		gap = q.z - (textureLod(depth, place(view, q.xy), 0.0).r * 2.0 - 1.0) * unit_;
		if (gap <= 0.0) break;
		before = gap;
		q += d * stride;
	}
	return q + d * stride * gap / max(before - gap, 1e-3);
}

void fragment() {
	if (!tuft_here(part, dice)) discard;
	// Tufts of about a third of a metre.
	float pick = clamp(value_noise(cloth.xy * 3.1 + dice.rg * 50.0) * 1.5 - 0.25, 0.0, 0.999);
	vec3 w = weight * weight;
	pick *= w.x + w.y + w.z;
	vec2 view = pick < w.x ? view_a : pick < w.x + w.y ? view_b : view_c;
	if (IN_SHADOW_PASS) {
		// One picture is enough for a shadow. In full detail, for light falls through the gaps.
		view = w.x > max(w.y, w.z) ? view_a : w.y > w.z ? view_b : view_c;
		if (textureLod(colour, place(view, (spot * gaze(view)).xy), 0.0).a < 0.55 || value_noise(cloth.xy * 7.0 + dice.ba * 50.0) < 0.3) discard;
	} else {
		mat3 axes = gaze(view);
		vec3 p = spot * axes, d = ray * axes;
		d /= -d.z;
		vec3 found = find(view, p, d);
		vec2 uv = place(view, found.xy);
		// Texels per pixel, asked of the strip because the photographs have seams between them.
		vec2 texels = vec2(textureSize(colour, 0)) * vec2(0.5 / (body.y * float(AROUND)), rows[0].z * 0.5 / rows[0].w);
		vec3 px = dFdx(spot), py = dFdy(spot);
		float level = max(0.5 * log2(max(dot(px, px), dot(py, py)) * texels.x * texels.y) - 0.8, 0.0);
		vec4 leaf = textureLod(colour, uv, level);
		if (leaf.a < 0.35) {
			// A trunk is easily missed close under the crown, which hides it in the photograph. It stands on the axis.
			float e = rows[int(view.y + 0.5)].x;
			vec3 axis = p + d * (p.z * cos(e) - p.y * sin(e)) / max(cos(e) + d.y * sin(e), 0.1);
			vec2 there = place(view, axis.xy);
			vec4 stem = textureLod(colour, there, level);
			if (stem.g < stem.r * 0.95) {
				leaf = stem;
				uv = there;
				found = axis;
			}
		}
		vec3 light = textureLod(relief, uv, level).rgb;
		int i = int(min(level, 10.99));
		if (leaf.a * mix(keep[i], keep[i + 1], fract(min(level, 10.99))) < 0.5) discard;

		vec2 n = light.rg * 2.0 - 1.0;
		NORMAL = normalize(turn * (axes * vec3(n, sqrt(max(1.0 - dot(n, n), 0.0)))));
		// Bark differs from tree to tree in its own way.
		ALBEDO = mix(leaf.rgb * mix(0.75, 1.25, dice.b), even * vary(leaf.rgb, dice, 0.5), smoothstep(0.95, 1.1, leaf.g / max(leaf.r, 1e-4)));
		ROUGHNESS = roughness;
		soak(ALBEDO, ROUGHNESS, wetness, 0.25);
		SPECULAR = sheen(gloss);
		// Averaged pictures have lost some of the depth between twigs.
		AO = light.b * mix(1.0, light.b / typical, 0.15);
		AO_LIGHT_AFFECT = 0.6; // instead of the shadows that branches cast on each other
		BACKLIGHT = ALBEDO * through * (1.0 - 0.3 * wetness);
		// Shadows fall on the surface, not on the strip.
		LIGHT_VERTEX = VERTEX + VIEW * found.z;

		if ((CAMERA_VISIBLE_LAYERS & THERMAL) != 0u) {
			ALBEDO = vec3(0.0);
			SPECULAR = 0.0;
			BACKLIGHT = vec3(0.0);
			EMISSION = vec3(0.19 + 0.02 * (dice.r - 0.5) - 0.02 * AO);
		}
	}
}
