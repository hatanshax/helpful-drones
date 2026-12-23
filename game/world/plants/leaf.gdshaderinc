// What leaves on cards look like. The shaders that include this only say where they stand.

#include "plant.gdshaderinc"

uniform sampler2D colour : source_color, filter_linear_mipmap_anisotropic, repeat_disable;
// Normal in red and green, occlusion between the leaves in blue.
uniform sampler2D relief : filter_linear_mipmap, repeat_disable;
// Factor on alpha for each mip level that keeps the covered area the same.
uniform float keep[12];
// Above one, cards thicken with every mip level: twigs thinner than a pixel would thin out the crown.
uniform float dense = 1.0;
uniform vec3 through : source_color = vec3(0.55, 0.62, 0.20);
uniform float relief_depth = 0.8;
uniform float roughness = 0.68;
uniform float gloss = 0.05;
// Metres.
uniform float aloof = 0.45;

varying flat vec4 dice;
varying flat vec2 part;
varying float sky;
varying flat float twig;
// Factor on the colour of the picture.
varying flat vec3 stain;

void fragment() {
	if (yields && part.y > 0.0 && !tuft_here(part, dice)) discard;
	vec4 leaf = texture(colour, UV);
	vec3 bump = texture(relief, UV).rgb;
	float level = clamp(textureQueryLod(colour, UV).y, 0.0, 10.99);
	int i = int(level);
	float solid = leaf.a * mix(keep[i], keep[i + 1], fract(level)) * pow(dense, level);
	// Cards seen from their edge would show as streaks.
	vec3 face = normalize(cross(dFdx(VERTEX), dFdy(VERTEX)));
	solid *= smoothstep(0.02, 0.22, abs(dot(face, VIEW)));
	// Cut hard. Alpha to coverage would soften the edges, but has every layer of leaves lit: half as much again for a view
	// through grass. FXAA or SMAA does as well for next to nothing.
	if (solid < 0.5) discard;

	// The normal belongs to the crown, not to the card. Godot has turned it round on cards seen from behind.
	vec3 outward = normalize(FRONT_FACING ? NORMAL : -NORMAL);
	// Shadows are looked up a little outside the crown: single cards would shade each other in hard blots.
	LIGHT_VERTEX = VERTEX + outward * aloof;
	vec2 n = (bump.rg * 2.0 - 1.0) * relief_depth;
	NORMAL = normalize(TANGENT * n.x + BINORMAL * n.y + outward * sqrt(max(1.0 - dot(n, n), 0.1)));
	ALBEDO = vary(leaf.rgb * stain, dice, twig);
	ROUGHNESS = roughness;
	soak(ALBEDO, ROUGHNESS, wetness, 0.25);
	SPECULAR = sheen(gloss);
	AO = sky * mix(1.0, bump.b, 0.75);
	AO_LIGHT_AFFECT = 0.6; // instead of the shadows that single twigs cast on each other
	BACKLIGHT = ALBEDO * through * (1.0 - 0.3 * wetness);

	if ((CAMERA_VISIBLE_LAYERS & THERMAL) != 0u) {
		// Leaves take on the temperature of the air.
		ALBEDO = vec3(0.0);
		SPECULAR = 0.0;
		BACKLIGHT = vec3(0.0);
		EMISSION = vec3(0.19 + 0.02 * (dice.r - 0.5) - 0.02 * sky);
	}
}
