shader_type spatial;
render_mode cull_disabled, diffuse_lambert_wrap;
// Птица целиком. COLOR: шаг, насколько идёт, наклон шеи, поворот головы. INSTANCE_CUSTOM: плечо, кисть, сложено ли крыло, поджаты ли ноги.
uniform vec3 back : source_color;
uniform vec3 belly : source_color;
uniform vec3 tip : source_color;
uniform vec3 cap : source_color;
uniform vec3 throat : source_color;
uniform vec3 beak : source_color;
uniform vec3 legs : source_color;
uniform float streak;
uniform vec3 eye;
uniform float eye_r;
uniform vec2 neck; // y и z, где шея выходит из тела
uniform float top; // z, вокруг которого поворачивается голова
uniform vec3 shoulder;
uniform vec2 hip;
uniform float high;
uniform float wrist;
uniform float reach; // в полёте шея вытянута вперёд, у бродячей
uniform vec2 nape;
varying flat float part;
varying vec3 at;
varying vec3 own;
varying float seed;

float hash(vec2 p) {
	vec3 q = fract(p.xyx * 0.1031);
	q += dot(q, q.yzx + 33.33);
	return fract((q.x + q.y) * q.z);
}

float soft(vec2 p) {
	vec2 i = floor(p), f = fract(p);
	f = f * f * (3.0 - 2.0 * f);
	return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y);
}

// Наклон в плоскости yz: нос вниз, ноги назад.
vec2 tilt(vec2 p, float a) {
	return vec2(p.x * cos(a) - p.y * sin(a), p.x * sin(a) + p.y * cos(a));
}

float eye_scale() { return clamp(eye_r / 0.0070, 0.45, 1.2); }

void vertex() {
	part = floor(CUSTOM0.w + 0.5);
	at = VERTEX;
	own = vec3(UV2, 0.0);
	seed = fract(float(INSTANCE_ID) * 0.6180339);
	vec4 p = INSTANCE_CUSTOM;
	if (part == 1.0) {
		float side = UV2.x;
		vec2 q = vec2(abs(VERTEX.x), VERTEX.y);
		vec2 n = vec2(0.0, 1.0);
		// сначала кисть, потом плечо; у кисти изгиб плавный
		float far = smoothstep(wrist * 0.80, wrist * 1.25, q.x);
		vec2 d = q - vec2(wrist, shoulder.y);
		float a = p.y * far;
		q = vec2(wrist, shoulder.y) + vec2(d.x * cos(a) - d.y * sin(a), d.x * sin(a) + d.y * cos(a));
		n = vec2(-sin(a), cos(a));
		d = q - shoulder.xy;
		a = p.x;
		q = shoulder.xy + vec2(d.x * cos(a) - d.y * sin(a), d.x * sin(a) + d.y * cos(a));
		n = vec2(n.x * cos(a) - n.y * sin(a), n.x * sin(a) + n.y * cos(a));
		float shut = smoothstep(0.0, 1.0, p.z);
		VERTEX = mix(vec3(side * q.x, q.y, VERTEX.z), CUSTOM0.xyz, shut);
		vec3 lies = normalize(vec3(CUSTOM0.x, (CUSTOM0.y - 0.004) * 0.9, 0.0) + vec3(0.0, 0.002, 0.0));
		NORMAL = normalize(mix(vec3(side * n.x, n.y, 0.0), lies, shut));
	} else if (part == 2.0) {
		// сложенный хвост уже раскрытого, на посадке раскрыт весь
		VERTEX.x *= mix(1.15, 0.42, p.z);
	} else if (part == 3.0) {
		float side = UV2.y, t = UV2.x;
		float step_ = COLOR.x + (side > 0.0 ? 3.14159 : 0.0);
		float swing = sin(step_) * 0.42 * COLOR.y;
		float bend = max(cos(step_), 0.0) * 0.9 * COLOR.y;
		vec2 q = VERTEX.yz, n = NORMAL.yz;
		float knee = hip.x + (-high - hip.x) * 0.45;
		if (t > 0.45) {
			// ниже колена нога подгибается назад, а стопа остаётся ровной
			q = vec2(knee, hip.y) + tilt(q - vec2(knee, hip.y), bend * (1.0 - p.w));
			n = tilt(n, bend * (1.0 - p.w));
		}
		// тело клонится, а ноги на земле стоят прямо
		vec3 nose = MODEL_MATRIX[2].xyz;
		float a = mix(-swing + asin(clamp(nose.y / max(length(nose), 1e-4), -1.0, 1.0)), 1.50, p.w);
		q = hip + tilt(q - hip, a);
		VERTEX.yz = q;
		NORMAL.yz = tilt(n, a);
	} else {
		float w = UV2.x;
		if (w > 0.0) {
			float turn = COLOR.w * w * w, s = sin(turn), c = cos(turn);
			vec2 h = vec2(VERTEX.x, VERTEX.z - top);
			VERTEX.xz = vec2(h.x * c + h.y * s, -h.x * s + h.y * c + top);
			NORMAL.xz = vec2(NORMAL.x * c + NORMAL.z * s, -NORMAL.x * s + NORMAL.z * c);
			if (reach > 0.0) {
				// шея ложится вперёд целиком, а голова остаётся ровной
				float r = 1.22 * p.w * reach, h1 = -r * 0.92 * smoothstep(0.84, 0.97, w);
				VERTEX.yz = nape + tilt(VERTEX.yz - nape, h1);
				NORMAL.yz = tilt(NORMAL.yz, h1);
				float r1 = r * smoothstep(0.02, 0.35, w);
				VERTEX.yz = neck + tilt(VERTEX.yz - neck, r1);
				NORMAL.yz = tilt(NORMAL.yz, r1);
			}
			float a = COLOR.z * w;
			VERTEX.yz = neck + tilt(VERTEX.yz - neck, a);
			NORMAL.yz = tilt(NORMAL.yz, a);
		}
	}
}

void fragment() {
	// движок сам переворачивает наклон по стороне треугольника, а тут стороны вперемешку: возвращаем свой
	if (!FRONT_FACING) NORMAL = -NORMAL;
	vec3 c;
	float rough = 0.78;
	float near = 1.0 - smoothstep(6.0, 16.0, -VERTEX.z);
	// перо к перу: мелкий пёстрый рисунок только вблизи
	bool under = dot(NORMAL, VIEW) < 0.0;
	if (part == 1.0) {
		if (under) NORMAL = -NORMAL;
		float s = UV.x, v = UV.y;
		float open = smoothstep(0.42, 0.52, s);
		// маховые перья веером: у кисти поперёк крыла, к концу вдоль
		float n = mix(s * 30.0, (s + (1.0 - v) * 0.16) * 21.0, open);
		float f = fract(n), id = floor(n);
		// между концами дальних перьев просветы
		float gap = smoothstep(0.62, 0.95, s) * smoothstep(0.45, 0.95, v);
		if (gap > 0.25 && abs(f - 0.02) < 0.16 * gap) discard;
		// кроющие лежат черепицей
		vec2 q = vec2(s * 30.0, v * 9.0);
		q += (vec2(soft(q * 0.8 + seed * 9.0), soft(q * 0.8 + 40.0)) - 0.5) * 0.7;
		q.x += 0.5 * mod(floor(q.y), 2.0);
		vec2 g = fract(q) - vec2(0.5, 0.0);
		float scale = smoothstep(0.50, 1.0, length(g * vec2(1.0, 0.85)));
		float long = smoothstep(0.40, 0.48, v);
		float line = mix(scale * 0.55, smoothstep(0.75, 1.0, f) * 0.6 + smoothstep(0.06, 0.0, abs(f - 0.35)) * 0.25, long);
		c = back * mix(0.92, 1.12, hash(vec2(id, 3.0 + seed)));
		c = mix(c, belly * 0.92, smoothstep(0.86, 0.96, v) * (1.0 - open) * 0.8); // светлый задний край
		c = mix(c, belly * vec3(0.72, 0.60, 0.46), streak * 0.45 * scale * (1.0 - long));
		c = mix(c, tip, smoothstep(0.60, 0.72, s + 0.10 * v) * mix(0.55, 1.0, long));
		c = mix(c, belly, smoothstep(0.965, 0.985, s) * 0.0);
		c *= 1.0 - line * 0.42 * near;
		if (under) c = mix(mix(belly * 0.86, back, 0.25 * long + 0.3 * streak), tip * 1.4, smoothstep(0.66, 0.80, s + 0.06 * v) * 0.85) * (1.0 - 0.22 * line * near);
		BACKLIGHT = c * 0.35 * (1.0 - smoothstep(0.6, 0.7, s));
	} else if (part == 2.0) {
		if (under) NORMAL = -NORMAL;
		float f = abs(fract(UV.y * 6.0) - 0.5);
		c = mix(belly, back, 0.35 + 0.5 * streak);
		c = mix(c, tip, smoothstep(0.62, 0.74, UV.x) * 0.85);
		c *= 1.0 - 0.35 * smoothstep(0.36, 0.5, f) * near;
		BACKLIGHT = c * 0.3;
	} else if (part == 3.0) {
		c = legs * (0.75 + 0.35 * soft(vec2(at.y * 900.0, 1.0)) * near);
		// бедро в перьях
		c = mix(belly * 0.8, c, smoothstep(0.10, 0.20, own.x));
		rough = 0.5;
	} else if (part == 4.0) {
		c = mix(beak, beak * 0.25, smoothstep(0.62, 0.86, UV.x));
		c *= 1.0 - 0.45 * smoothstep(0.0009, 0.0, abs(sin(UV.y * 6.28318) + 0.12) * 0.01);
		rough = 0.35;
	} else {
		float up = sin(UV.y * 6.28318); // сверху 1, снизу -1
		float w = own.x;
		float ragged = (soft(vec2(at.z * 160.0, UV.y * 26.0)) - 0.5) * 0.5;
		c = mix(belly, back, smoothstep(-0.05, 0.45, up + ragged * 0.6) * (1.0 - smoothstep(0.15, 0.45, w)));
		// мелочь и бродячая пестрят грудью
		float dash = smoothstep(0.62, 0.80, soft(vec2(at.z * 420.0, UV.y * 40.0 + seed * 7.0)));
		c = mix(c, back * 0.8, dash * streak * smoothstep(-0.9, 0.0, up) * 0.6);
		c = mix(c, throat, smoothstep(0.18, 0.5, w) * (1.0 - smoothstep(0.9, 1.0, w) * smoothstep(-0.2, 0.3, up)));
		// шапочка до глаза и полоска за ним
		float over = at.y - (eye.y - 0.25 * eye_r) + (at.z - eye.z) * 0.18;
		c = mix(c, cap, smoothstep(-0.4, 0.4, over / eye_r + ragged) * smoothstep(0.62, 0.90, w));
		float plume = soft(vec2(at.z * 700.0 / (1.0 + 4.0 * high), UV.y * 90.0));
		// перья лежат рядами: край каждого чуть темнее
		vec2 q = vec2(at.z * 62.0 / eye_scale(), UV.y * 24.0);
		q += (vec2(soft(q * 0.9), soft(q * 0.9 + 31.0)) - 0.5) * 1.1;
		q.y += 0.5 * mod(floor(q.x), 2.0);
		vec2 g = fract(q) - vec2(1.0, 0.5);
		float row = smoothstep(0.55, 1.05, length(g * vec2(0.9, 1.1))) * soft(q * 0.37 + 9.0);
		c *= 1.0 - (0.20 * plume + 0.16 * row * (1.0 - smoothstep(0.7, 1.0, w))) * near;
		float d = length(vec3(abs(at.x) - eye.x, at.y - eye.y, at.z - eye.z)) / eye_r;
		c = mix(c, throat * 0.55, smoothstep(1.45, 1.2, d) * 0.5);
		c = mix(c, vec3(0.012), smoothstep(1.1, 0.9, d));
		rough = mix(0.8, 0.08, smoothstep(1.1, 0.9, d));
	}
	// у каждой свой оттенок
	c *= mix(vec3(0.90, 0.90, 0.92), vec3(1.08, 1.05, 1.0), seed);
	ALBEDO = c;
	ROUGHNESS = rough;
	SPECULAR = 0.35;
}
