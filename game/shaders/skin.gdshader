shader_type spatial;
render_mode diffuse_burley, specular_schlick_ggx;
#include "hide.gdshaderinc"
#include "touch.gdshaderinc"

varying vec4 rest;
varying vec4 more;
varying vec3 obj_n;
varying vec3 at;
varying flat float owner;

void vertex() {
	rest = CUSTOM0;
	more = CUSTOM2;
	obj_n = NORMAL;
	owner = CUSTOM1.w;
	at = VERTEX;
	VERTEX = plop(VERTEX, NORMAL);
	// голая кожа под шерстью чуть глубже, чтобы не просвечивала между пучками
}

void fragment() {
	vec3 p = rest.xyz;
	if (only >= 0.0 && (owner < 0.5 || whole) && distance(p, crop.xyz) > crop.w) discard;
	if (only >= 0.0 && dot(p, trim.xyz) < trim.w) discard;
	vec3 n = normalize(obj_n);
	float bare = COLOR.a, wet = more.y, flesh = more.w, open = COLOR.r;
	float limb = clamp(-rest.w, 0.0, 1.0), head = clamp(rest.w, 0.0, 1.0);
	vec3 c = coat(rest, COLOR, more, n);
	vec3 slope = vec3(0.0); // насколько кожа наклонена, в долях
	float rough = mix(0.72, 0.42, gloss);
	float pit = 0.0;

	// складки у суставов и крупная мятость
	vec4 fold = dnoise(p * 26.0 + dnoise(p * 9.0).xyz * 0.6);
	slope += fold.xyz * 0.10 * (1.0 - bare * 0.5);

	if (cover == 1) {
		// чешуя: на спине крупная, на морде, животе и пальцах мелкая
		// размер ступенчатый: плавно менять его нельзя, узор растягивается в полосы
		float little = smoothstep(0.35, 0.65, max(max(head * 0.9, limb * smoothstep(0.3, 0.9, COLOR.b)), COLOR.g * 0.62) + (fold.w - 0.5) * 0.25);
		vec3 away = vec3(0.0), k = vec3(0.0);
		float lod = fade(p, 0.8 / (grain * mix(1.0, 0.56, little)));
		if (little < 0.999) { vec3 w; k += cells(p / grain, 0.72, w) * (1.0 - little); away += w * (1.0 - little); }
		if (little > 0.001) { vec3 w; k += cells(p / (grain * 0.56), 0.72, w) * little; away += w * little; }
		float dome = smoothstep(0.0, 0.42, k.x);
		slope += away * (1.0 - dome) * 0.62 * lod * (1.0 - bare);
		pit = (1.0 - smoothstep(0.0, 0.16, k.x)) * lod * (1.0 - bare);
		c *= mix(1.0, 0.74 + 0.52 * k.y, lod);
		c = mix(c, c * vec3(0.75, 1.10, 1.25) + 0.02, smoothstep(0.75, 1.0, k.y) * 0.6);
		c *= 1.0 - 0.62 * pit;
		rough = mix(rough + 0.12, rough - 0.16 * k.y, dome);
		// мельчайшие бороздки на каждой чешуйке
		vec4 micro = dnoise(p * 520.0);
		slope += micro.xyz * 0.05 * fade(p, 420.0) * (1.0 - bare);
	} else {
		// кожа: сеточка морщин и поры
		vec3 away;
		// под шерстью своя мелкая сетка, длина меха тут ни при чём
		float net = cover == 2 ? 0.007 : grain;
		float lod = fade(p, 1.1 / net) * (1.0 - more.z);
		vec3 k = cells(p / net * vec3(1.0, 1.25, 1.0) + fold.xyz * 0.12, 0.95, away);
		float crack = 1.0 - smoothstep(0.0, 0.20, k.x);
		slope += away * crack * 0.42 * lod * (1.0 - bare);
		pit = crack * lod * 0.6 * (1.0 - bare);
		c *= 1.0 - 0.30 * pit * (1.0 - more.z);
		c *= mix(1.0, 0.90 + 0.20 * k.y, lod);
		vec4 micro = dnoise(p * 380.0);
		slope += micro.xyz * 0.06 * fade(p, 300.0);
		rough += 0.10 * crack - 0.06 * k.y;
	}

	slope *= 1.0 - 0.8 * smoothstep(0.3, 0.9, more.z);
	// нос, веки, губы, подушечки: своя тёмная влажная кожа
	vec3 away2;
	vec3 pebble = cells(p * 260.0, 0.9, away2);
	float pl = fade(p, 200.0) * bare * (1.0 - flesh);
	slope += away2 * (1.0 - smoothstep(0.0, 0.35, pebble.x)) * 0.30 * pl;
	vec3 nose = mix(mark, vec3(0.05, 0.035, 0.04), 0.5) * (0.8 + 0.4 * pebble.y);
	c = mix(c, nose, bare * (1.0 - flesh) * 0.92);
	c = mix(c, vec3(0.62, 0.16, 0.17) * (0.7 + 0.6 * fold.w), flesh);
	rough = mix(rough, 0.30, max(wet, bare * 0.5));

	// в складках темнее и теплее: свет там уже прошёл через кожу
	float crease = 1.0 - smoothstep(0.25, 0.95, open);
	c = mix(c, c * mix(vec3(0.42, 0.30, 0.34), vec3(0.75), 0.25), crease * 0.8);
	if (cover == 2) {
		c = c * mix(0.52, 1.0, bare);
		rough = mix(0.95, rough, bare);
	}
	ALBEDO = max(c, vec3(0.004));
	vec3 bent = normalize(n - (slope - dot(slope, n) * n));
	NORMAL = normalize((VIEW_MATRIX * MODEL_MATRIX * vec4(bent, 0.0)).xyz);
	ROUGHNESS = clamp(rough + 0.06 * (fold.w - 0.5), 0.12, 1.0);
	SPECULAR = mix(0.42, 0.55, wet);
	AO = mix(1.0, open, 0.9) * (1.0 - 0.5 * pit);
	AO_LIGHT_AFFECT = 0.35;
	SSS_STRENGTH = cover == 2 ? 0.05 : 0.22;
	BACKLIGHT = vec3(0.85, 0.28, 0.18) * more.z * 0.45;
	RIM = 0.12;
	RIM_TINT = 0.6;
	EMISSION = warm(owner, clamp(dot(NORMAL, VIEW), 0.0, 1.0), at);
}
