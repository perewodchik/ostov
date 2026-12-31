shader_type spatial;
render_mode cull_disabled, specular_schlick_ggx;
#include "noise.gdshaderinc"
#include "touch.gdshaderinc"
#include "wild.gdshaderinc"
uniform vec3 accent : source_color = vec3(0.9, 0.4, 0.1);
uniform vec3 mark : source_color = vec3(0.05, 0.05, 0.1);
uniform vec3 belly : source_color = vec3(0.9, 0.85, 0.8);
// 1: деталь на полке, рог светлый, чтобы читался на тёмном
uniform float light = 0.0;
uniform float bare = 0.0; // оскал: сколько видно зубов из-под губы
uniform float root = 0.0; // сколько корня спрятать: он сидел бы в коже
varying vec3 at;
varying flat float owner;
varying flat float seed;

void vertex() {
	owner = UV2.x;
	seed = COLOR.g;
	at = VERTEX;
	VERTEX = plop(VERTEX, NORMAL);
}

void fragment() {
	if (gone(FRAGCOORD.xy, TIME)) discard;
	float plume = COLOR.r * 4.0;
	bool leaf = plume > 3.1 && plume < 3.5;
	if (only >= 0.0 && ((UV.x < root && !leaf) || dot(at, trim.xyz) < trim.w)) discard;
	float t = UV.x, kind = COLOR.r * 4.0;
	if (kind > 1.2 && kind < 1.3 && t > max(bare, mien.x) * 1.6 - 0.15) discard;
	float n1 = vnoise(vec3(UV.y * 22.0, t * 5.0, seed * 40.0));
	// волокна вдоль: рог и шип растут, как ноготь, и нигде не гладкие, как пластик
	float fib = vnoise(vec3(UV.y * 90.0, t * 7.0, seed * 40.0));
	vec3 c; float rough;
	if (kind < 0.5) {
		// рог, коготь, копыто: слоями, к кончику темнее и глаже
		float rings = sin(t * 95.0 + n1 * 2.5) * 0.5 + 0.5;
		c = mix(mix(vec3(0.42, 0.36, 0.31), vec3(0.80, 0.70, 0.55), light), mix(vec3(0.045, 0.040, 0.045), vec3(0.42, 0.34, 0.27), light), smoothstep(0.05, 0.75, t)) * (0.72 + 0.35 * n1 + 0.16 * rings * (1.0 - t));
		rough = mix(0.58, 0.24, t);
	} else if (kind > 1.4 && kind < 1.6) {
		c = vec3(0.60, 0.20, 0.22) * (0.8 + 0.3 * n1);
		rough = 0.25;
	} else if (kind < 1.5) {
		c = mix(vec3(0.52, 0.36, 0.20), vec3(0.88, 0.82, 0.68), smoothstep(0.0, 0.35, t)) * (0.85 + 0.2 * n1);
		rough = 0.22;
	} else if (kind > 2.1 && kind < 2.33) {
		// щитки: сетка шестиугольников, у каждого свои кольца роста и тёмный шов
		vec2 q = vec2(UV.x * max(3.0, seed * 9.0 + 3.5), (UV.y - 0.5) * 4.6);
		vec2 best = vec2(9.0); vec2 id = vec2(0.0);
		for (int k = 0; k < 9; k++) {
			vec2 cell = floor(q) + vec2(float(k % 3) - 1.0, float(k / 3) - 1.0);
			vec2 mid = cell + vec2(0.5 + 0.5 * mod(cell.y, 2.0), 0.5);
			float d = length((q - mid) * vec2(1.0, 1.12));
			if (d < best.x) { best.y = best.x; best.x = d; id = cell; } else if (d < best.y) best.y = d;
		}
		float seam = smoothstep(0.16, 0.02, best.y - best.x);
		float ring = 0.5 + 0.5 * sin(best.x * 38.0 + n1 * 3.0);
		float own = fract(sin(dot(id, vec2(12.9, 78.2))) * 43758.5);
		c = mix(mix(accent, belly, 0.18), mark, smoothstep(0.12, 0.62, best.x) * 0.75) * (0.62 + 0.30 * own + 0.16 * ring + 0.35 * n1);
		c *= 1.0 - 0.72 * seam;
		c *= smoothstep(0.0, 0.035, min(min(t, 1.0 - t), min(UV.y, 1.0 - UV.y))) * 0.5 + 0.5;
		rough = 0.52 + 0.20 * n1 + 0.2 * seam;
	} else if (kind > 2.33 && kind < 2.5) {
		// пояса: у заднего края каждого светлая кайма, по нему мелкие пластинки
		float belt = fract(t * floor(seed * 16.0 + 0.5));
		float scute = smoothstep(0.42, 0.50, abs(fract(UV.y * 26.0) - 0.5));
		c = mix(mix(mark, accent, 0.35), mix(accent, belly, 0.45), smoothstep(0.55, 0.95, belt)) * (0.62 + 0.55 * n1);
		c *= (1.0 - 0.45 * scute) * mix(0.35, 1.0, smoothstep(0.0, 0.16, belt));
		rough = 0.46 + 0.2 * n1;
	} else if (leaf && kind > 3.33) {
		// прядь волос: тонкие волоски вдоль, концы редеют
		float hair = vnoise(vec3(UV.y * 46.0, t * 1.8, seed * 60.0));
		if (hair < smoothstep(0.30, 1.0, t) * 0.62 + smoothstep(0.30, 0.5, abs(UV.y - 0.5)) * 0.35) discard;
		c = mix(mark, accent, 0.25 + 0.5 * seed) * (0.45 + 0.75 * hair) * mix(0.45, 1.15, smoothstep(0.0, 0.6, t));
		rough = 0.48;
		BACKLIGHT = accent * 0.18 * t;
	} else if (leaf) {
		// перо: светлый стержень, бородки наискось, края с прорезями. seed: до 0,45 обычное, больше 0,55 павлинье с глазком
		float x = abs(UV.y - 0.5) * 2.0;
		float barb = vnoise(vec3((t - x * 0.10) * 95.0, 0.5, seed * 50.0));
		float gap = vnoise(vec3((t - x * 0.10) * 17.0, step(0.5, UV.y) * 9.0, seed * 90.0));
		if (x > 0.35 + smoothstep(0.70, 0.52, gap) * 0.9 + 0.10 * barb || (t < 0.08 && x > 0.6)) discard;
		float stem = smoothstep(0.13, 0.05, x) * smoothstep(1.0, 0.75, t);
		c = mix(accent, mark, smoothstep(0.52, 0.95, t + 0.10 * seed)) * (0.62 + 0.5 * barb) * (0.85 + 0.3 * fract(seed * 7.3));
		c = mix(c, mix(accent, belly, 0.55), (1.0 - smoothstep(0.05, 0.30, t)) * 0.7);
		if (seed > 0.55) {
			float eye_ = length(vec2((t - 0.80) * 6.4, (UV.y - 0.5) * 1.9));
			c = mix(c, mix(accent, belly, 0.35) * 0.95, smoothstep(0.98, 0.88, eye_));
			c = mix(c, vec3(0.03, 0.33, 0.36), smoothstep(0.72, 0.64, eye_));
			c = mix(c, vec3(0.012, 0.018, 0.09), smoothstep(0.42, 0.35, eye_));
		}
		c = mix(c * 0.80, belly * 0.55, stem * 0.7);
		rough = 0.62 + 0.2 * barb;
		BACKLIGHT = c * 0.35;
	} else if (kind > 3.5) {
		// перепонка: тонкая кожа, на просвет видны волокна и жилки. UV.x поперёк крыла, UV.y от тела к кончику
		float fibre = sin(UV.y * 150.0 + UV.x * 9.0 + n1 * 0.7) * 0.5 + 0.5;
		float vein = smoothstep(0.80, 1.0, 1.0 - abs(vnoise(vec3(UV.y * 26.0 + UV.x * 6.0, UV.x * 1.6, seed * 17.0)) * 2.0 - 1.0)) * (0.35 + 0.65 * vnoise(vec3(UV.y * 7.0, UV.x * 5.0, 3.0)));
		// у руки перепонка толще, к краю тоньше и светлее
		vec3 skin = mix(mix(mark, accent, 0.30), mix(accent, belly, 0.30), smoothstep(0.0, 0.9, t));
		c = skin * (0.42 + 0.10 * fibre + 0.26 * n1) * (1.0 - 0.45 * vein) * mix(1.0, 0.62, smoothstep(0.93, 1.0, t));
		rough = 0.62 - 0.12 * fibre;
		BACKLIGHT = (accent * 0.32 + vec3(0.13, 0.05, 0.03)) * (1.0 - 0.6 * vein) * smoothstep(-0.1, 0.5, t);
	} else if (kind > 2.5) {
		// клюв: роговой, тёплый, с глянцем и тёмным кончиком
		c = mix(accent * 1.05 + 0.03, mix(accent, vec3(0.95, 0.80, 0.45), 0.45), smoothstep(0.1, 0.5, t));
		c = mix(c, vec3(0.07, 0.05, 0.05), smoothstep(0.72, 0.98, t)) * (0.80 + 0.35 * n1);
		rough = 0.30;
	} else {
		c = mix(mix(mark, accent, 0.30), accent, smoothstep(0.05, 0.55, t)) * (0.65 + 0.6 * n1);
		c = mix(c, mix(accent, belly, 0.6), smoothstep(0.70, 1.0, t));
		// у корня шип темнее и в кожу врастает грязным, а не чистым краем
		c *= (0.72 + 0.45 * fib) * mix(0.55, 1.0, smoothstep(0.0, 0.30, t));
		rough = 0.40 + 0.25 * fib;
		BACKLIGHT = accent * 0.22 * smoothstep(0.2, 0.9, t);
	}
	if (kind < 0.5) { c *= 0.86 + 0.28 * fib; rough += 0.14 * (fib - 0.4); }
	ALBEDO = c * dye.rgb;
	ROUGHNESS = rough;
	SPECULAR = leaf ? 0.18 : 0.5;
	EMISSION = warm(owner, clamp(dot(NORMAL, VIEW), 0.0, 1.0), at);
}
