shader_type spatial;
render_mode cull_disabled, diffuse_burley, specular_schlick_ggx;
// Всё мелкое, что осталось от зверей и лежит на берегу: кости, туши, плоды, ракушки, гнёзда, яйца, перья.
// Форму и краску даёт Rust (crates/life/src/props), здесь то, что видно вблизи: трещины, волокна, крапины, перламутр.
#include "noise.gdshaderinc"
uniform float water = -0.32;
// 1: лежит на земле, снизу в песке и пыли; 0: в гнезде или в зубах
instance uniform float dust = 0.0;
varying vec3 at;
varying vec3 dir;
varying vec3 world;
varying float foot; // высота над землёй, м
varying flat float what;
varying flat float seed;

void vertex() {
	at = VERTEX;
	dir = NORMAL;
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	foot = world.y - MODEL_MATRIX[3].y;
	what = UV2.x;
	seed = UV2.y;
}

void fragment() {
	vec3 n = normalize(FRONT_FACING ? dir : -dir);
	vec3 c = COLOR.rgb;
	float t = UV.x, x = UV.y, open = COLOR.a;
	float px = length(fwidth(at));
	vec3 slope = vec3(0.0);
	float rough = 0.8, spec = 0.4, coat = 0.0, dirty = 1.0;
	vec3 through = vec3(0.0);
	if (what < 1.5) {
		// кость: выбелена солнцем, вся в тонких трещинах вдоль, в порах и бурых потёках
		float tooth = step(0.5, what);
		vec3 q = at * 1.0;
		float f1 = 1.0 - smoothstep(0.25, 0.9, px * 60.0), f2 = 1.0 - smoothstep(0.25, 0.9, px * 260.0);
		vec4 a = dnoise(q * 9.0 + seed * 7.0), b = dnoise(q * vec3(60.0, 60.0, 26.0) + a.xyz * 0.4), d = dnoise(q * 260.0);
		vec3 away;
		vec3 crack = cells(q * vec3(24.0, 24.0, 8.0) + a.xyz * 0.55 + b.xyz * 0.10, 1.0, away);
		float torn = smoothstep(0.42, 0.62, a.w * 0.6 + vnoise(q * 21.0) * 0.4);
		float split = (1.0 - smoothstep(0.0, 0.05 + 0.10 * b.w, crack.x)) * torn * f1 * (1.0 - tooth * 0.4);
		slope = b.xyz * 0.13 * f1 + d.xyz * 0.12 * f2 + away * split * 0.35;
		c *= 0.62 + 0.36 * a.w + 0.34 * (b.w - 0.5) * f1 + 0.26 * (d.w - 0.5) * f2;
		// в глубине бурая, сверху выбелена
		c = mix(c * vec3(0.42, 0.30, 0.19), c, smoothstep(0.10, 0.95, open));
		c = mix(c * vec3(0.80, 0.70, 0.56), c * vec3(1.10, 1.09, 1.08), smoothstep(-0.2, 0.9, n.y + (b.w - 0.5) * 0.5));
		c = mix(c, c * vec3(0.74, 0.56, 0.38), smoothstep(0.46, 0.66, vnoise(q * vec3(13.0, 5.0, 13.0) + 4.0) * 0.7 + b.w * 0.3) * 0.75 * (1.0 - tooth));
		// губчатая кость видна там, где корка стёрлась
		float pores = smoothstep(0.62, 0.78, vnoise(q * 150.0)) * smoothstep(0.52, 0.72, vnoise(q * 17.0 + 60.0)) * (1.0 - tooth) * f1;
		c *= (1.0 - 0.72 * split) * (1.0 - 0.60 * pores);
		if (seed > 0.85) {
			// щитки панциря: у каждого кольца роста, шов тёмный
			float ring = 0.5 + 0.5 * sin(t * 38.0 + b.w * 1.5);
			c = mix(vec3(0.050, 0.043, 0.026), vec3(0.120, 0.105, 0.062), ring * 0.55 + 0.45 * a.w) * (0.55 + 0.55 * d.w + 0.25 * b.w);
			c = mix(c, vec3(0.25, 0.225, 0.175), smoothstep(0.54, 0.66, vnoise(q * 8.0) * 0.7 + b.w * 0.3) * 0.75);
			c *= mix(0.16, 1.0, smoothstep(0.0, 0.16, x)) * mix(0.35, 1.0, open);
			slope += vec3(0.0, cos(t * 38.0 + b.w * 1.5), 0.0) * 0.12 * f1;
		}
		// мох и лишайник там, где не сохнет
		float moss = smoothstep(0.56, 0.66, vnoise(q * 11.0 + 40.0) * 0.55 + vnoise(q * 37.0) * 0.30 + 0.25 * smoothstep(0.10, 0.0, foot)) * (1.0 - tooth) * dust;
		c = mix(c, vec3(0.075, 0.105, 0.030) * (0.5 + 1.1 * d.w), moss * 0.80);
		rough = mix(0.72, 0.34, tooth) + 0.16 * (b.w - 0.5) + 0.2 * moss;
	} else if (what < 2.5) {
		// вяленое мясо: тёмное, волокна тянутся вдоль, плёнки светлее, края засохли
		vec4 a = dnoise(vec3(x * 9.0, t * 3.0, seed * 30.0)), b = dnoise(vec3(x * 46.0 + a.x * 0.5, t * 7.0, seed * 30.0)), g = dnoise(at * 120.0);
		float f = 1.0 - smoothstep(0.004, 0.02, px);
		c *= vec3(0.62, 0.74, 0.74) * (0.55 + 0.55 * a.w + 0.75 * (b.w - 0.35) * f);
		float film = smoothstep(0.62, 0.80, b.w * 0.6 + a.w * 0.4);
		c = mix(c, vec3(0.30, 0.165, 0.105), film * 0.45);
		slope = (dnoise(at * 34.0).xyz * 0.16 + g.xyz * 0.10) * f;
		rough = mix(0.62, 0.40, film);
		spec = 0.35;
	} else if (what < 3.5) {
		// лоскут шкуры: рваный край, короткая свалявшаяся шерсть, изнанка голая
		float rag = vnoise(at * 26.0) * 0.6 + vnoise(at * 70.0) * 0.4;
		float bite = vnoise(at * 9.0 + seed * 40.0);
		if (open < rag * 0.42 + smoothstep(0.35, 0.8, bite) * 0.55 - 0.08 || rag > 0.72) discard;
		float hair = vnoise(vec3(x * 150.0, t * 22.0, seed * 9.0)) * 0.6 + vnoise(vec3(x * 320.0, t * 60.0, 3.0)) * 0.4;
		c *= FRONT_FACING ? 0.45 + 1.05 * hair : 0.0;
		if (!FRONT_FACING) c = vec3(0.145, 0.082, 0.050) * (0.6 + 0.6 * rag);
		c = mix(c, vec3(0.115, 0.072, 0.045), smoothstep(0.50, 0.15, open) * 0.7);
		slope = dnoise(at * 90.0).xyz * 0.22;
		rough = 0.86;
		spec = 0.2;
	} else if (what < 4.5) {
		// прут или соломина: волокна вдоль, сгибы темнее
		float fib = vnoise(vec3(x * 7.0, t * 5.0, seed * 91.0)) * 0.5 + vnoise(vec3(at.x * 240.0, at.y * 240.0, at.z * 240.0)) * 0.5;
		c *= 0.62 + 0.72 * fib;
		if (open < 0.6) {
			// плотная масса под прутьями: сама вся из стеблей
			float a = vnoise(vec3(t * 17.0, x * 120.0 + t * 9.0, 1.0)), b = vnoise(vec3(t * 23.0 + x * 9.0, x * 84.0 - t * 14.0, 7.0));
			c *= 0.12 + 1.05 * smoothstep(0.35, 0.95, max(a, b));
			slope = vec3(0.0, a - b, 0.0) * 0.6;
		}
		rough = 0.80;
		spec = 0.28;
		through = c * 0.35;
	} else if (what < 5.5) {
		// яйцо: крапины гуще у тупого конца, скорлупа с порами
		float cap_ = smoothstep(0.85, 0.15, t);
		float big = vnoise(at * 95.0 + seed * 60.0) * 0.65 + vnoise(at * 210.0) * 0.35, small = vnoise(at * 330.0 + seed * 20.0);
		vec3 ink = seed < 0.3 ? vec3(0.090, 0.055, 0.035) : seed < 0.6 ? vec3(0.055, 0.028, 0.085) : vec3(0.200, 0.060, 0.025);
		c *= 0.90 + 0.18 * vnoise(at * 38.0);
		c = mix(c, mix(c, ink, 0.45), smoothstep(0.55, 0.62, vnoise(at * 60.0 + 9.0) + 0.10 * cap_));
		c = mix(c, ink, smoothstep(0.66 - 0.10 * cap_, 0.70 - 0.10 * cap_, big) * 0.85);
		c = mix(c, ink, smoothstep(0.80, 0.85, small) * 0.7);
		slope = dnoise(at * 420.0).xyz * 0.05 * (1.0 - smoothstep(0.0006, 0.002, px));
		rough = 0.40;
		through = c * vec3(0.30, 0.22, 0.14);
	} else if (what < 6.5) {
		// плод: кожура в точках и рубцах, в трещине сочная мякоть с косточками
		float flesh_ = smoothstep(0.30, 0.42, open + (vnoise(at * 130.0) - 0.5) * 0.16);
		float dots = smoothstep(0.70, 0.78, vnoise(at * 260.0));
		vec4 a = dnoise(at * 34.0);
		// волокна вдоль долек
		float lines = vnoise(vec3(x * 150.0, t * 9.0, seed * 7.0));
		c *= (0.72 + 0.34 * a.w) * (0.80 + 0.36 * lines);
		c = mix(c, vec3(0.42, 0.29, 0.12), dots * 0.35 * (1.0 - smoothstep(0.0008, 0.0025, px)));
		c = mix(c, vec3(0.115, 0.060, 0.028), smoothstep(0.70, 0.78, vnoise(at * 27.0 + 8.0) * 0.8 + a.w * 0.2) * 0.75);
		vec3 away;
		vec3 seeds = cells(at * vec3(62.0, 44.0, 62.0), 0.8, away);
		vec3 pulp = mix(vec3(0.36, 0.060, 0.040), vec3(0.50, 0.235, 0.110), smoothstep(0.98, 0.50, open)) * (0.75 + 0.4 * vnoise(at * vec3(90.0, 300.0, 90.0)));
		pulp = mix(pulp, vec3(0.030, 0.014, 0.012), smoothstep(0.36, 0.28, seeds.z) * smoothstep(0.75, 0.95, open));
		// ободок кожуры по краю трещины светлый
		c = mix(c, vec3(0.40, 0.25, 0.11), smoothstep(0.10, 0.28, open) * (1.0 - flesh_));
		c = mix(c, pulp, flesh_);
		slope = a.xyz * 0.06 + dnoise(at * 240.0).xyz * 0.05 + away * flesh_ * 0.25;
		// сизый налёт и пыль: без них кожура как из пластмассы
		float haze_ = smoothstep(0.35, 0.75, vnoise(at * 19.0 + 3.0) * 0.7 + a.w * 0.3) * (1.0 - flesh_);
		c = mix(c, vec3(0.33, 0.24, 0.19), haze_ * 0.28);
		rough = mix(0.46 + 0.26 * haze_, 0.17, flesh_);
		spec = 0.4;
		through = c * 0.15 * flesh_;
	} else if (what < 7.5) {
		// ракушка: рёбра роста снаружи, мокрый перламутр внутри
		float turn = clamp(dot(normalize(VIEW), normalize((VIEW_MATRIX * MODEL_MATRIX * vec4(n, 0.0)).xyz)), 0.0, 1.0);
		vec3 shine = 0.5 + 0.5 * cos(TAU * (turn * 1.5 + vnoise(at * 34.0) * 0.7 + vec3(0.0, 0.33, 0.62)));
		float grow = sin(t * (seed < 0.5 ? 620.0 : 95.0) + vnoise(at * 60.0) * 3.0) * 0.5 + 0.5;
		bool in_ = !FRONT_FACING;
		c *= (0.80 + 0.22 * grow) * (0.86 + 0.28 * vnoise(at * 85.0));
		if (in_) c = mix(vec3(0.78, 0.50, 0.42), vec3(0.86, 0.80, 0.76), 0.45) * mix(0.25, 1.0, max(open, step(0.5, seed)));
		c = mix(c, c * (0.62 + 0.85 * shine), in_ ? 0.60 : 0.26);
		slope = vec3(grow - 0.5) * 0.05;
		rough = in_ ? 0.16 : 0.36 + 0.12 * grow;
		coat = in_ ? 0.7 : 0.35;
		spec = 0.6;
		dirty = 0.7;
	} else if (what < 8.5) {
		// водоросль: скользкая, на просвет рыжая
		float vein = smoothstep(0.16, 0.0, abs(x - 0.5));
		c *= 0.70 + 0.55 * vnoise(vec3(x * 6.0, t * 30.0, seed * 20.0));
		c = mix(c, c * 1.6, vein * 0.5);
		rough = 0.22;
		spec = 0.55;
		through = c * vec3(1.4, 1.0, 0.4);
	} else if (what < 9.5) {
		// шерсть: тонкие волоски, концы редеют
		float hair = vnoise(vec3(x * 14.0, t * 2.0, seed * 60.0));
		if (hair < t * t * 0.62 + smoothstep(0.55, 1.0, abs(x - 0.5) * 2.0) * 0.45) discard;
		c *= (0.50 + 0.80 * hair) * mix(0.55, 1.1, t);
		rough = 0.88;
		spec = 0.15;
		through = c * 0.4;
	} else if (what < 10.5) {
		// перо: стержень, бородки наискось, у корня пух
		float w = abs(x - 0.5) * 2.0;
		float barb = vnoise(vec3((t - w * 0.13) * 70.0, 0.5, seed * 50.0));
		float gap = vnoise(vec3((t - w * 0.13) * 13.0, step(0.5, x) * 9.0, seed * 90.0));
		if (w > 0.45 + smoothstep(0.75, 0.50, gap) * 0.8 || (t < 0.24 && w > 0.25 + 0.75 * barb)) discard;
		c *= (0.72 + 0.36 * barb) * mix(0.72, 1.0, smoothstep(0.1, 0.5, t));
		c = mix(c, vec3(0.62, 0.56, 0.45), smoothstep(0.12, 0.04, w) * 0.7);
		rough = 0.66;
		spec = 0.25;
		through = c * 0.45;
	} else if (what < 11.5) {
		float ring = 0.5 + 0.5 * sin(t * 60.0);
		c *= 0.60 + 0.35 * ring + 0.35 * vnoise(at * 120.0);
		rough = 0.55;
	} else {
		float w = abs(x - 0.5) * 2.0;
		c *= mix(0.72, 1.05, smoothstep(0.0, 0.4, w)) * (0.8 + 0.35 * vnoise(vec3(at * 180.0)));
		rough = 0.55;
		through = c * vec3(1.0, 1.1, 0.5);
	}
	// низ стоит в песке: он намёлся и прилип
	float sandy = smoothstep(0.055, 0.0, foot + (vnoise(world * 34.0) - 0.5) * 0.055 + (vnoise(world * 110.0) - 0.5) * 0.02) * dust * dirty;
	sandy = max(sandy, dust * dirty * 0.55 * smoothstep(0.62, 0.78, vnoise(world * 19.0) * 0.6 + vnoise(world * 160.0) * 0.4) * smoothstep(0.4, 0.9, n.y));
	c = mix(c, vec3(0.330, 0.262, 0.176) * (0.55 + 0.75 * vnoise(world * 330.0)), sandy * 0.85);
	rough = mix(rough, 0.95, sandy);
	coat *= 1.0 - sandy;
	float wet = max(soaked * 0.8, smoothstep(0.10, 0.0, world.y - water) * dust);
	c *= mix(1.0, 0.62, wet * step(0.5, rough));
	rough = mix(rough, 0.24, wet);
	vec3 m = normalize(n - (slope - dot(slope, n) * n));
	ALBEDO = c;
	NORMAL = normalize((VIEW_MATRIX * MODEL_MATRIX * vec4(m, 0.0)).xyz);
	ROUGHNESS = clamp(rough, 0.05, 1.0);
	SPECULAR = spec;
	CLEARCOAT = coat;
	CLEARCOAT_ROUGHNESS = 0.08;
	BACKLIGHT = through;
	AO = what < 1.5 ? mix(0.25, 1.0, open) * mix(1.0, 0.7, smoothstep(0.05, 0.0, foot) * dust) : 1.0;
	AO_LIGHT_AFFECT = 0.5;
}
