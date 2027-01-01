shader_type spatial;
// Камень рода: серый стоячий камень, по которому вьётся завиток. Спящий завиток тёмный, найденный светится.
uniform float lit = 0.0;
varying vec3 at;

float hash(vec3 p) { return fract(sin(dot(p, vec3(127.1, 311.7, 74.7))) * 43758.5453); }
float noise(vec3 p) {
	vec3 i = floor(p), f = fract(p);
	f = f * f * (3.0 - 2.0 * f);
	return mix(mix(mix(hash(i), hash(i + vec3(1, 0, 0)), f.x), mix(hash(i + vec3(0, 1, 0)), hash(i + vec3(1, 1, 0)), f.x), f.y),
		mix(mix(hash(i + vec3(0, 0, 1)), hash(i + vec3(1, 0, 1)), f.x), mix(hash(i + vec3(0, 1, 1)), hash(i + vec3(1, 1, 1)), f.x), f.y), f.z);
}

void vertex() {
	vec3 w = VERTEX * 2.1 + NODE_POSITION_WORLD * 0.37;
	VERTEX.xz *= 0.86 + 0.34 * noise(w);
	VERTEX.x += 0.16 * sin(VERTEX.y * 1.3 + NODE_POSITION_WORLD.x);
	at = VERTEX;
}

void fragment() {
	NORMAL = normalize(cross(dFdy(VERTEX), dFdx(VERTEX)));
	float n = noise(at * 5.0) * 0.6 + noise(at * 17.0) * 0.4;
	vec3 stone = mix(vec3(0.20, 0.20, 0.19), vec3(0.42, 0.40, 0.36), n);
	float moss = smoothstep(0.45, 0.75, noise(at * 2.7 + 4.0)) * smoothstep(0.9, -0.9, at.y);
	stone = mix(stone, vec3(0.16, 0.22, 0.09), moss * 0.7);
	// завиток на обеих сторонах, на высоте глаз
	vec2 p = vec2(at.x, at.y - 0.25) * 2.6;
	float r = length(p), a = atan(p.y, p.x);
	float turn = abs(fract(r * 2.2 - a / TAU) - 0.5) * 2.0;
	float cut = smoothstep(0.72, 0.92, turn) * smoothstep(1.25, 1.1, r);
	ALBEDO = mix(stone, stone * 0.45, cut);
	ROUGHNESS = 0.92;
	EMISSION = vec3(1.0, 0.62, 0.24) * cut * (0.06 + lit * (1.9 + 0.5 * sin(TIME * 1.7)));
}
