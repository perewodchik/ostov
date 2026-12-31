// Окрас зверя. Один на кожу и на корни шерсти, чтобы они совпадали.
#include "noise.gdshaderinc"
uniform vec3 back : source_color = vec3(0.3, 0.4, 0.5);
uniform vec3 belly : source_color = vec3(0.9, 0.85, 0.8);
uniform vec3 accent : source_color = vec3(0.9, 0.4, 0.1);
uniform vec3 mark : source_color = vec3(0.05, 0.05, 0.1);
uniform int cover = 0; // 0 кожа, 1 чешуя, 2 шерсть
uniform int pattern = 1; // 1 полосы, 2 пятна, 3 сетка
uniform float scale = 0.2;
uniform float contrast = 0.8;
uniform float grain = 0.02;
uniform float gloss = 0.4;
uniform float body_length = 3.0;

// rest.w: 0 туловище, 1 голова, -1 конечности. skin: открытость, живот, даль, голая кожа.
vec3 coat(vec4 rest, vec4 skin, vec4 more, vec3 n) {
	vec3 p = rest.xyz;
	float head = clamp(rest.w, 0.0, 1.0);
	float limb = clamp(-rest.w, 0.0, 1.0);
	float along = clamp(more.x / body_length, 0.0, 1.0);
	float soft = fbm(p * 3.2 + 5.0) - 0.5;
	float fine = fbm(p * 14.0) - 0.5;
	float speck = vnoise(p * 52.0) - 0.5;

	// живот переходит в бок не ровной полосой, а крапом: где цвета спорят, решают мелкие пятнышки
	float under = smoothstep(0.32, 0.70, skin.g + soft * 0.46 + fine * 0.20);
	under = clamp(under + speck * 1.5 * under * (1.0 - under) * 4.0 * 0.55, 0.0, 1.0);
	// три тона вместо одного: хребет темнее, бок теплее, живот светлый
	vec3 c = mix(back * (0.62 + 0.25 * soft), back, smoothstep(0.02, 0.30, skin.g + soft * 0.2));
	c = mix(c, mix(back, accent, 0.55) * 1.05, smoothstep(0.20, 0.46, skin.g + soft * 0.3 + speck * 0.10) * 0.42 * (1.0 - smoothstep(0.0, 0.25, limb)));
	c = mix(c, belly, under);

	// рисунок
	float m = 0.0;
	if (pattern == 1) {
		float warp = (vnoise(p * vec3(2.6, 3.4, 2.6) / (scale * 4.0) + 2.0) - 0.5) * 1.5 + soft * 0.7;
		// на теле полосы идут вдоль хребта, на лапе вдоль лапы. Смешиваются сами полосы, а не их счёт:
		// иначе вокруг бедра набегают кольца, все полосы между двумя счётами сразу
		vec2 s = vec2(more.x / scale, skin.b * 5.5) + warp;
		vec2 two = abs(fract(s) - 0.5) * 2.0;
		float w = mix(two.x, two.y, smoothstep(0.25, 0.75, limb));
		float thick = mix(0.50, 0.74, smoothstep(0.0, 0.8, skin.g)) - 0.12 * limb;
		m = smoothstep(thick - 0.03, thick + 0.11, w + fine * 0.18 + speck * 0.14);
		m *= 1.0 - smoothstep(0.45, 0.85, skin.g);
	} else if (pattern == 2) {
		vec3 away;
		vec3 k = cells(p / scale * 1.6 + soft * 0.5, 0.85, away);
		float size = mix(0.26, 0.46, k.y);
		float ring = smoothstep(size + 0.06, size - 0.02, k.z + fine * 0.14 + speck * 0.10);
		m = ring * (1.0 - 0.55 * smoothstep(size * 0.62, size * 0.45, k.z)) * (1.0 - smoothstep(0.5, 0.9, skin.g));
	} else if (pattern == 3) {
		vec3 away;
		vec3 k = cells(p / scale * 1.25 + soft * 0.35, 0.9, away);
		float line = smoothstep(0.045, 0.125, k.x + fine * 0.05);
		m = line * (0.60 + 0.4 * k.y) * (1.0 - smoothstep(0.55, 0.95, skin.g));
		c = mix(mix(belly, back, 0.25), c, 0.25 + 0.55 * line);
	}
	c = mix(c, mark * (0.9 + 0.5 * soft), m * contrast);

	// акцент: загривок, темя, щёки. На голове рисунок остаётся виден
	float mane = (1.0 - smoothstep(0.02, 0.17, skin.g + soft * 0.14)) * smoothstep(0.40, 0.10, along) * (1.0 - limb) * (1.0 - head);
	float tip = smoothstep(0.86, 0.93, along + fine * 0.03) * (1.0 - limb) * (1.0 - head);
	float crown = head * smoothstep(0.52, 0.18, skin.b + soft * 0.25 + fine * 0.10) * (1.0 - under);
	c = mix(c, accent * (0.80 + 0.7 * fine + 0.3 * soft), clamp(mane * 0.80 + crown * 0.80, 0.0, 1.0) * (1.0 - 0.65 * m));
	c = mix(c, belly, tip);
	// маска: тёмная полоса от носа через глаз к уху
	float lane = abs(skin.g - 0.20 + fine * 0.10 + speck * 0.05);
	float mask = head * smoothstep(0.10, 0.30, skin.b) * smoothstep(0.98, 0.70, skin.b) * smoothstep(0.24, 0.10, lane);
	c = mix(c, mix(mark, back, 0.15), mask * 0.75);
	// носки на лапах
	c = mix(c, mark * 1.3, limb * smoothstep(0.62, 0.90, skin.b + soft * 0.25) * 0.80);
	// ушная раковина изнутри: тёплая тонкая кожа
	c = mix(c, mix(vec3(0.52, 0.27, 0.235), c, 0.26) * (0.85 + 0.5 * soft), smoothstep(0.36, 1.02, more.z + fine * 0.30 + speck * 0.16) * 0.88);
	return c * (0.92 + 0.34 * fine + 0.26 * soft);
}
