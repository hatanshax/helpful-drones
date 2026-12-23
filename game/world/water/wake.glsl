#[compute]
#version 450
// Waves raised on the water by whatever presses on it, a hull with its weight or rotors with their wash, and the foam they
// leave. Every point is pulled by those around it so that a wave runs as fast as gravity lets one of its length run on
// deep water, long ones faster than short ones: that is what gives a wake its shape and its height. The weights are a
// least-squares fit to omega^2 = g k, within a few percent for waves from 0.5 to 8 m.
layout(local_size_x = 8, local_size_y = 8, local_size_z = 1) in;

// Height, height a step earlier, foam, and height with that of the water added that would press as hard.
layout(rgba16f, set = 0, binding = 0) uniform restrict readonly image2D before;
layout(rgba16f, set = 0, binding = 1) uniform restrict writeonly image2D after;
// Two each: place and radius in texels, pressure in metres of water; foam, how roughly the water is beaten, and the
// long axis over how many times longer it is.
layout(std430, set = 0, binding = 2) restrict readonly buffer Stirs { vec4 stirs[]; };

layout(push_constant, std430) uniform Step {
	ivec2 shift; // texels the window has moved on
	int count;
	float pull; // g dt^2 / cell
	float keep; // share of its speed the water keeps
	float fade; // and of its foam
	float beat;
	float unused;
} now;

const int REACH = 6;
const float WEIGHTS[49] = float[](
	1.684639, -0.046207, -0.114284, 0.039760, -0.025199, 0.009820, -0.006577,
	-0.046207, -0.195833, -0.022618, 0.019613, -0.018062, 0.005620, -0.003940,
	-0.114284, -0.022618, 0.031731, -0.017232, -0.000549, -0.001070, -0.000507,
	0.039760, 0.019613, -0.017232, -0.003086, -0.001692, 0.000398, -0.001938,
	-0.025199, -0.018062, -0.000549, -0.001692, -0.000130, 0.001183, -0.004160,
	0.009820, 0.005620, -0.001070, 0.000398, 0.001183, -0.004949, 0.001199,
	-0.006577, -0.003940, -0.000507, -0.001938, -0.004160, 0.001199, -0.001732
);

// Outside the image a load gives zero: calm water.
vec4 water(ivec2 p) {
	return imageLoad(before, p);
}

float hash(vec3 p) {
	p = fract(p * vec3(0.1031, 0.1030, 0.0973));
	p += dot(p, p.yzx + 33.33);
	return fract((p.x + p.y) * p.z);
}

void main() {
	ivec2 p = ivec2(gl_GlobalInvocationID.xy), q = p + now.shift, size = imageSize(before);
	float press = 0.0, white = 0.0;
	for (int i = 0; i < now.count; i++) {
		vec4 a = stirs[2 * i], b = stirs[2 * i + 1];
		vec2 d = (vec2(p) + 0.5 - a.xy) / a.z;
		float along = dot(d, b.zw), slim = dot(b.zw, b.zw);
		// Even in the middle and with a clear edge, as a hull is.
		float q2 = dot(d, d) - along * along * (1.0 / slim - 1.0), near = exp(-q2 * q2);
		press += (a.w + b.y * (hash(vec3(floor(vec2(p) / 2.0), floor(now.beat / 4.0))) - 0.5)) * near;
		white = max(white, b.x * near);
	}
	// Water that comes into the window is at rest under whatever stands on it.
	vec4 here = q == clamp(q, ivec2(0), size - 1) ? water(q) : vec4(-press, -press, 0.0, 0.0);
	float sum = 0.0;
	for (int y = -REACH; y <= REACH; y++) {
		for (int x = -REACH; x <= REACH; x++) sum += WEIGHTS[abs(y) * (REACH + 1) + abs(x)] * water(q + ivec2(x, y)).a;
	}
	float height = here.r + (here.r - here.g) * now.keep - now.pull * sum;
	float round_ = 0.25 * (water(q + ivec2(1, 0)).b + water(q - ivec2(1, 0)).b + water(q + ivec2(0, 1)).b + water(q - ivec2(0, 1)).b);
	float foam = max(mix(here.b, round_, 0.06) * now.fade, white);
	// Whatever reaches the edge of the window leaves it.
	ivec2 rim = min(p, size - 1 - p);
	float open = smoothstep(0.0, 20.0, float(min(rim.x, rim.y)));
	imageStore(after, p, vec4(height * open, here.r * open, foam * open, (height + press) * open));
}
