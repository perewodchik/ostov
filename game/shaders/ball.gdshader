shader_type spatial;
// Мяч: большой сухой плод. Дольки светлые и рыжие, чтобы видно было, как он катится.
varying vec3 own;

void vertex() { own = VERTEX; }

void fragment() {
	vec3 n = normalize(own);
	float turn = atan(n.x, n.z) / 6.2831853;
	float slice = abs(fract(turn * 4.0) - 0.5) * 2.0;
	float seam = smoothstep(0.0, 0.07, abs(slice - 0.5)) * smoothstep(0.995, 0.97, abs(n.y));
	float grain = fract(sin(dot(floor(own * 46.0), vec3(12.9, 78.2, 37.7))) * 43758.5);
	vec3 skin = mix(vec3(0.50, 0.13, 0.035), vec3(0.62, 0.47, 0.25), step(0.5, slice));
	ALBEDO = mix(vec3(0.20, 0.08, 0.03), skin * (0.90 + 0.14 * grain), seam);
	ROUGHNESS = 0.62;
}
