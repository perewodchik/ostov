// Трава, кусты и пальмы. Обычный вариант plant.gdshader, пальмы palm.gdshader: только у них есть discard,
// он не даёт видеокарте отбросить закрытое заранее, и на всей траве это стоило бы дорого.
#include "noise.gdshaderinc"
uniform vec3 dark : source_color = vec3(0.050, 0.100, 0.030);
uniform vec3 light : source_color = vec3(0.415, 0.485, 0.165);
uniform vec3 dry : source_color = vec3(0.44, 0.385, 0.24);
uniform vec3 bloom : source_color = vec3(0.86, 0.34, 0.52);
uniform vec3 bark : source_color = vec3(0.20, 0.15, 0.12);
uniform float sway = 0.06;
uniform float stiff = 0.0;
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
// докуда видно (0: отовсюду); у трав вдали меньше стеблей, но каждый крупнее, как в Valley.crowd
uniform float reach = 0.0;
uniform float thin = 0.0;
varying vec3 place;
varying vec3 tint;
varying float leaf;
varying float across; // поперёк листа: 0 и 1 края, середина это жилка
varying vec3 at;
varying vec3 lean;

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

void vertex() {
	vec3 root = MODEL_MATRIX[3].xyz;
	if (reach > 0.0) {
		float off = distance(root.xz, MAIN_CAM_INV_VIEW_MATRIX[3].xz);
		float grow = smoothstep(reach, reach * 0.8, off);
		if (thin > 0.5) {
			float crowd = smoothstep(7.0, 22.0, off);
			// лишний стебель уходит в землю, а не пропадает разом
			grow *= smoothstep(0.0, 0.05, mix(1.04, 0.26, crowd) - INSTANCE_CUSTOM.z);
			VERTEX.xz *= mix(1.0, 1.9, crowd);
			VERTEX.y *= mix(1.0, 1.35, crowd);
		}
		VERTEX *= grow;
	}
	vec3 w = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	float t = UV.x, seed = INSTANCE_CUSTOM.x;
	float gust = vnoise(vec3(root.xz * 0.35 - vec2(TIME * 0.9, TIME * 0.4), 0.0)) + 0.35 * sin(TIME * 2.6 + seed * 20.0 + w.x * 2.0);
	float h = VERTEX.y;
	at = VERTEX;
	lean = NORMAL;
	mat3 back = inverse(mat3(MODEL_MATRIX));
	VERTEX.xz += (back * vec3(0.8, 0.0, 0.5)).xz * gust * sway * h * mix(1.0, 0.25, stiff);
	for (int i = 0; i < knocks; i++) {
		// отшатнулось от удара и качается, пока не успокоится: высокое реже и дольше, чем трава
		vec2 off = root.xz - knock[i].xy;
		float t0 = knock[i].z, slow = mix(1.0, 0.45, stiff);
		float much = knock[i].w * exp(-t0 * 4.5 * slow) * sin(t0 * 26.0 * slow + 0.5) * smoothstep(1.5, 0.2, length(off));
		vec3 go = vec3(off.x, 0.0, off.y) / max(length(off), 0.05);
		VERTEX += (back * go) * much * mix(0.30 * min(h, 1.0), 0.030 * h * h * 0.5, stiff);
	}
	if (beasts > 0) {
		vec3 now = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
		VERTEX += back * (yield_to(now, root.y) - now);
	}
	float patch_ = fbm(vec3(root.xz * 0.45, 3.0));
	vec3 g = mix(dark, light, clamp(t * 0.85 + 0.12 + (patch_ - 0.5) * 0.5, 0.0, 1.0));
	g = mix(g, dry * (0.6 + 0.5 * t), smoothstep(0.50, 0.75, patch_ * 0.7 + seed * 0.4) * 0.32 * t * (1.0 - 0.8 * stiff));
	leaf = 1.0;
	across = UV.y / 0.04;
	if (UV.y > 0.045 && UV.y < 0.10) {
		// засохший стебель есть не в каждом пучке, и сохнет он с кончика
		across = (UV.y - 0.05) / 0.04;
		float old = smoothstep(0.35, 0.75, fract(seed * 23.0) * 0.7 + patch_ * 0.5);
		g = mix(g, dry * mix(vec3(0.62, 0.58, 0.52), vec3(1.0), t), old * smoothstep(0.0, 0.7, t + old * 0.4));
	} else if (UV.y > 0.75) { g = mix(bloom, bloom * vec3(1.1, 1.5, 1.3), fract(seed * 5.0)) * (0.7 + 0.5 * t); }
	else if (UV.y > 0.25) { g = bark * mix(1.25, 0.85, t); leaf = 0.0; }
	else if (UV.y > 0.10) { g = mix(vec3(0.085, 0.055, 0.032), vec3(0.23, 0.165, 0.090), t); }
	else if (stiff > 0.5) {
		// у каждого дерева свой тон, у каждого листа тоже
		g *= mix(vec3(0.80, 0.92, 0.90), vec3(1.16, 1.05, 0.74), fract(seed * 17.0));
		VERTEX += vec3(sin(TIME * 2.3 + w.x * 3.1 + w.z), cos(TIME * 1.9 + w.z * 2.7), sin(TIME * 2.1 + w.y * 3.0)) * 0.012 * smoothstep(0.4, 1.0, t) * (0.5 + gust);
	}
	if (UV.y > 0.10) across = 0.0;
	place = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	// в глубине пучка темно: свет туда не доходит
	if (stiff < 0.5) g *= mix(0.50, 1.0, smoothstep(0.0, 0.42, t));
	tint = g * (0.74 + 0.52 * fract(seed * 11.0));
}

void fragment() {
#ifdef PALM
	if (eye.w > 0.0 && leaf > 0.5) {
		vec3 way = prey - eye.xyz, to = place - eye.xyz;
		float far = max(length(way), 0.01), along = dot(to, way / far);
		// просвет вдоль всей дороги, а у самой камеры листа нет ни с какой стороны
		float off = length(to - way / far * clamp(along, 0.0, far * 0.85));
		float keep = min(smoothstep(0.45, 1.0, off), smoothstep(0.9, 2.2, length(to)));
		// растворяется зерном, а не исчезает разом
		float grain = fract(52.9829189 * fract(dot(FRAGCOORD.xy, vec2(0.06711056, 0.00583715))));
		if (keep < 0.999 && grain >= keep) discard;
	}
#endif
	// жилка и две половинки листа: лента без них выглядит вырезанной из бумаги
	float rib = mix(0.70, 1.08, smoothstep(0.0, 0.45, abs(across - 0.5) * 2.0)) * mix(0.90, 1.06, step(0.5, across));
	vec3 body = tint * mix(1.0, rib, leaf);
	ALBEDO = body;
	vec3 n = FRONT_FACING ? NORMAL : -NORMAL;
	if (leaf < 0.5) {
		// кора: кольца от опавших листьев, волокна между ними и серый лишайник
		float a = atan(at.z, at.x);
		float wob = vnoise(vec3(a * 1.5, at.y * 3.0, 1.0));
		float k = fract(at.y * 7.0 + wob * 0.7);
		float groove = smoothstep(0.0, 0.10, k) * smoothstep(1.0, 0.72, k);
		vec4 fib = dnoise(vec3(at.x * 70.0, at.y * 7.0, at.z * 70.0));
		float moss = smoothstep(0.52, 0.72, fbm(vec3(at * vec3(5.0, 2.2, 5.0))));
		float near = 1.0 - smoothstep(18.0, 40.0, -VERTEX.z);
		ALBEDO = tint * mix(1.0, mix(0.38, 1.0, groove) * (0.65 + 0.7 * fib.w), near);
		ALBEDO = mix(ALBEDO, vec3(0.34, 0.37, 0.30), moss * 0.5);
		vec3 bend = vec3(fib.x, (1.0 - groove) * 6.0 + fib.y * 0.2, fib.z) * 0.05 * near;
		n = normalize(n - (VIEW_MATRIX * MODEL_MATRIX * vec4(bend, 0.0)).xyz * 1.2);
	}
	// трава освещается как поляна, а не как россыпь ножей
	NORMAL = normalize(mix(n, (VIEW_MATRIX * vec4(0.0, 1.0, 0.0, 0.0)).xyz, 0.60 * leaf));
	ROUGHNESS = mix(0.9, 0.52, leaf);
	SPECULAR = 0.30;
	BACKLIGHT = body * vec3(1.05, 1.10, 0.52) * leaf * mix(1.0, 1.35, stiff);
}
