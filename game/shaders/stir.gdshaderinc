// Как зелень отзывается на зверя и ветер. Общее для травы, пальм и больших деревьев (plant.gdshaderinc, flora.gdshader).
// удары рядом: место xz, сколько прошло и сила; без них считать нечего
uniform int knocks = 0;
uniform vec4 knock[4];
// звери рядом: середина и докуда достают. У каждого восемь стоп и десять кусков туловища: место и радиус
uniform int beasts = 0;
uniform vec4 beast[4];
uniform vec4 pad[32];
uniform vec4 trunk[40];
// от камеры к зверю: листья пальм на этой дороге тают (palm.gdshader). w у камеры: включено ли
uniform vec4 eye = vec4(0.0);
uniform vec3 prey = vec3(0.0);
// кто-то пробежал: место xz, сколько прошло и сила. За крупным зверем трава и кусты ещё качаются
uniform int wakes = 0;
uniform vec4 wake[10];

// Трава под лапой примята, а под животом пригнута: иначе стебли протыкали бы зверя насквозь.
vec3 yield_to(vec3 p, float ground) {
	for (int b = 0; b < beasts; b++) {
		if (distance(p.xz, beast[b].xz) > beast[b].w) continue;
		for (int i = b * 10; i < b * 10 + 10; i++) {
			vec4 s = trunk[i];
			vec2 off = p.xz - s.xz;
			float q = length(off) / max(s.w, 0.001);
			if (q >= 1.0) continue;
			// снизу туловище круглое: у края под ним выше, чем посередине
			float roof = max(s.y + s.w * (1.0 - sqrt(1.0 - q * q)) * 0.8, ground + 0.03);
			float over = p.y - roof;
			if (over <= 0.0) continue;
			p.y = roof - min(over, 0.4) * 0.06;
			p.xz += off / max(length(off), 0.01) * min(over, 0.5) * 0.35;
		}
		for (int i = b * 8; i < b * 8 + 8; i++) {
			vec4 f = pad[i];
			vec2 off = p.xz - f.xz;
			float q = length(off) / max(f.w, 0.001);
			if (q >= 1.0) continue;
			// лапа в воздухе траву отпускает
			float much = (1.0 - smoothstep(0.62, 1.0, q)) * smoothstep(0.16, 0.02, f.y - ground);
			float high = max(p.y - ground, 0.0);
			p.y -= high * 0.94 * much;
			p.xz += off / max(length(off), 0.01) * min(high, f.w) * 0.6 * much;
		}
	}
	return p;
}

// Куда растение откинуло воздухом и боками пробежавшего.
vec2 wash(vec2 root) {
	vec2 go = vec2(0.0);
	for (int i = 0; i < wakes; i++) {
		vec2 off = root - wake[i].xy;
		float far = length(off), t0 = wake[i].z;
		float much = wake[i].w * exp(-t0 * 2.0) * smoothstep(0.6 + 1.7 * wake[i].w, 0.2, far);
		go += off / max(far, 0.15) * much * cos(max(t0 * 9.0 - far * 1.5, 0.0));
	}
	return go / (1.0 + length(go));
}

// Между камерой и зверем листва тает зерном, а не исчезает разом. `tight`: меньше единицы, и просвет шире: за толстым стволом иначе не видно зверя.
bool melts(vec3 place, vec2 frag, float tight) {
	if (eye.w <= 0.0) return false;
	vec3 way = prey - eye.xyz, to = place - eye.xyz;
	float far = max(length(way), 0.01), along = dot(to, way / far);
	// просвет вдоль всей дороги, а у самой камеры листа нет ни с какой стороны
	float off = length(to - way / far * clamp(along, 0.0, far * 0.85));
	float keep = min(smoothstep(0.45, 1.0, off * tight), smoothstep(0.9, 2.2, length(to)));
	float grain = fract(52.9829189 * fract(dot(frag, vec2(0.06711056, 0.00583715))));
	return keep < 0.999 && grain >= keep;
}
