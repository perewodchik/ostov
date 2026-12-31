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
#ifdef BUSH
// куст с ягодами: из чего (0 лист, 1 ветка, 2 ягода) и своё случайное число
varying flat vec2 part;
varying vec2 inside; // по листу: вдоль и поперёк
#endif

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
#ifndef BUSH
		// лапа куст не втаптывает, она раздвигает его туловищем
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
#endif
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
#ifdef BUSH
	// кусты стоят по одному, поэтому случайное число у каждого от его места
	seed = fract(sin(dot(root.xz, vec2(12.9898, 78.233))) * 43758.5453);
#endif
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
#ifdef BUSH
	part = UV2;
	inside = UV;
	// внутри кроны темнее, чем снаружи
	float open = smoothstep(0.10, 0.52, length(at.xz) + max(at.y - 0.55, 0.0) * 1.2);
	tint = vec3(mix(0.42, 1.0, open)) * (0.86 + 0.28 * seed);
	if (part.x < 0.5) VERTEX += vec3(sin(TIME * 2.7 + part.y * 40.0), cos(TIME * 2.2 + part.y * 63.0), sin(TIME * 2.4 + part.y * 21.0)) * 0.0045 * t * (0.6 + gust);
#endif
}

#ifdef BUSH
void fragment() {
	vec3 n = normalize((VIEW_MATRIX * MODEL_MATRIX * vec4(FRONT_FACING ? lean : -lean, 0.0)).xyz);
	vec3 up_ = (VIEW_MATRIX * vec4(0.0, 1.0, 0.0, 0.0)).xyz;
	float px = length(fwidth(at));
	if (part.x < 0.5) {
		// лист: светлая жилка, от неё косые, край потемнее, у молодых краснота
		float x = abs(inside.y - 0.5) * 2.0, t = inside.x;
		float near = 1.0 - smoothstep(0.0012, 0.006, px);
		float side = smoothstep(0.16, 0.0, abs(fract((t - x * 0.22) * 6.5) - 0.5)) * smoothstep(1.0, 0.55, x) * near;
		float rib = smoothstep(0.10, 0.02, x) * smoothstep(1.0, 0.8, t);
		float young = smoothstep(0.62, 0.95, part.y);
		vec3 old = mix(vec3(0.030, 0.082, 0.022), vec3(0.082, 0.150, 0.034), fract(part.y * 7.7));
		vec3 c = mix(old, mix(vec3(0.20, 0.27, 0.055), vec3(0.34, 0.13, 0.055), smoothstep(0.80, 1.0, part.y)), young * 0.85);
		// редкий лист желтеет с края или поеден пятнами
		float sick = step(0.88, fract(part.y * 31.3));
		float spot = vnoise(at * 60.0);
		c = mix(c, vec3(0.36, 0.25, 0.055), sick * smoothstep(0.35, 0.95, x * 0.6 + t * 0.5 + (spot - 0.5) * 0.5));
		c = mix(c, vec3(0.10, 0.055, 0.025), smoothstep(0.74, 0.80, spot) * 0.7 * near);
		c *= 0.80 + 0.35 * vnoise(at * 130.0) * near + 0.12 * (1.0 - near);
		c = mix(c, mix(vec3(0.21, 0.27, 0.10), vec3(0.33, 0.10, 0.06), young), max(rib * 0.65, side * 0.32) * mix(0.35, 1.0, near));
		c *= 1.0 - 0.22 * smoothstep(0.80, 1.0, x);
		// испод светлее и матовый
		if (!FRONT_FACING) c = mix(c, vec3(0.135, 0.180, 0.085), 0.55);
		ALBEDO = c * tint;
		NORMAL = normalize(mix(n, up_, 0.22));
		ROUGHNESS = (FRONT_FACING ? mix(0.50, 0.66, spot) : 0.78) * mix(1.0, 0.55, soaked);
		SPECULAR = 0.32;
		BACKLIGHT = c * tint * mix(vec3(1.5, 1.7, 0.6), vec3(2.0, 1.1, 0.5), young);
	} else if (part.x < 1.5) {
		// кора серо-бурая в мелких рубчиках, плодоножки зелёные с краснотой
		float fib = vnoise(vec3(at.x * 160.0, at.y * 34.0, at.z * 160.0));
		vec3 c = mix(vec3(0.085, 0.062, 0.046), vec3(0.205, 0.170, 0.130), fib);
		c = mix(c, vec3(0.20, 0.16, 0.055), step(0.5, part.y));
		ALBEDO = c * tint;
		NORMAL = n;
		ROUGHNESS = 0.86;
	} else {
		// ягода: тугая, с сизым налётом сверху и засохшей звёздочкой на кончике
		float bloom_ = smoothstep(0.30, 0.75, vnoise(at * 95.0)) * smoothstep(-0.3, 0.7, dot(n, up_));
		vec3 c = mix(vec3(0.62, 0.075, 0.022), vec3(0.36, 0.008, 0.026), smoothstep(0.35, 0.75, part.y));
		c = mix(c, vec3(0.10, 0.006, 0.030), smoothstep(0.82, 1.0, part.y));
		c = mix(c, vec3(0.42, 0.30, 0.36), bloom_ * 0.20);
		c = mix(c, vec3(0.030, 0.014, 0.010), smoothstep(0.90, 0.97, inside.x));
		ALBEDO = c * mix(0.75, 1.0, tint.r);
		NORMAL = n;
		ROUGHNESS = mix(0.17, 0.42, bloom_);
		SPECULAR = 0.55;
		// просвечивает на солнце
		BACKLIGHT = vec3(0.50, 0.035, 0.020) * smoothstep(1.0, 0.5, part.y);
	}
}
#else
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
#endif
