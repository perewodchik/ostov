shader_type spatial;
render_mode specular_schlick_ggx;
#include "hide.gdshaderinc"
#include "wild.gdshaderinc"
// Мех, нарисованный прямо на коже: так выглядит дикий пушистый зверь, когда пучков на нём мало или нет совсем.
// Цвет и свет те же, что у пучков (fur.gdshader), поэтому они проявляются поверх незаметно.
varying vec4 rest;
varying vec4 more;
varying vec3 obj_n;
varying float tall;
varying float bare_;
varying float soft_; // где есть мех: там свет мягкий, а на лапах и носу обычный

void vertex() {
	rest = CUSTOM0;
	more = CUSTOM2;
	obj_n = CUSTOM1.xyz;
	tall = CUSTOM1.w;
	bare_ = COLOR.a * (1.0 - CUSTOM2.w);
	soft_ = smoothstep(0.12, 0.40, CUSTOM1.w / grain) * (1.0 - bare_);
	// длинный мех лежит лохмами, и край у зверя неровный
	VERTEX += NORMAL * CUSTOM1.w * mien.y * (0.55 + 0.9 * vnoise(CUSTOM0.xyz * 24.0));
}

void fragment() {
	if (gone(FRAGCOORD.xy, TIME)) discard;
	vec3 p = rest.xyz;
	vec3 n = normalize(obj_n);
	float px = length(fwidth(p));
	float lod = 1.0 - smoothstep(0.25, 0.9, px * 70.0);
	// пряди вытянуты вдоль тела, на ногах вниз
	float limb = clamp(-rest.w, 0.0, 1.0);
	float lock_ = vnoise(p * mix(vec3(75.0, 75.0, 24.0), vec3(75.0, 24.0, 75.0), limb) + vnoise(p * 14.0) * 2.0);
	float hairy = smoothstep(0.12, 0.40, tall / grain);
	// край пушистый: там, где кожа отворачивается, видны только отдельные пряди
	float facing = clamp(dot(normalize(NORMAL), VIEW), 0.0, 1.0);
	if (facing < 0.34 * lock_ * hairy * step(0.05, mien.y) * lod) discard;
	// пучок красится целиком, поэтому край рисунка рваный на длину меха
	vec3 jag = (vec3(vnoise(p * 62.0), vnoise(p * 62.0 + 9.0), lock_) - 0.5) * tall * hairy;
	vec4 look = COLOR, along = more;
	look.b += jag.y * 2.6;
	along.x += jag.x * 1.3;
	vec3 c = coat(vec4(p + jag * 1.3, rest.w), look, along, n);
	c *= mix(1.0, mix(1.0, 0.50 + 1.00 * lock_, lod), hairy);
	// лохмы: чем длиннее мех, тем глубже тень между ними
	float shag = vnoise(p * mix(vec3(34.0, 34.0, 15.0), vec3(34.0, 13.0, 34.0), limb) + jag * 20.0);
	c *= mix(1.0, 0.52 + 0.80 * shag, smoothstep(0.015, 0.07, tall) * (1.0 - mien.z));
	// светлые кончики поверх тёмного
	float tips = smoothstep(0.66, 0.90, vnoise(p * vec3(150.0, 150.0, 90.0) + 3.0)) * hairy * lod * (1.0 - mien.z);
	c = mix(c, c * 1.35 + 0.045, tips * 0.6);
	c *= mix(0.6, 1.0, COLOR.r) * 0.98;
	c *= mix(1.0, 0.62, mien.z * hairy);
	c *= mix(0.54, 1.0, max(hairy, COLOR.a)); // голая лапа тёмная, как у зверей игроков
	vec3 away;
	float flesh = more.w;
	if (bare_ > 0.01) {
		vec3 pebble = cells(p * 260.0, 0.9, away);
		c = mix(c, mix(mark, vec3(0.05, 0.035, 0.04), 0.5) * (0.8 + 0.4 * pebble.y), bare_ * 0.92);
	}
	c = mix(c, vec3(0.62, 0.16, 0.17), flesh);
	float soak = max(smoothstep(0.17, 0.0, (INV_VIEW_MATRIX * vec4(VERTEX, 1.0)).y + 0.32), 0.62 * soaked);
	c *= mix(1.0, 0.50, soak);
	ALBEDO = max(c * dye.rgb, vec3(0.004));
	ROUGHNESS = mix(0.62, 0.30, max(more.y, bare_ * 0.5));
	SPECULAR = 0.28;
	AO = mix(1.0, COLOR.r, 0.5);
}

// Как у пучков: мех мягко светится и на теневой стороне, а против солнца по краю.
void light() {
	float nl = dot(NORMAL, LIGHT);
	vec3 sun = LIGHT_COLOR * ATTENUATION / PI;
	DIFFUSE_LIGHT += sun * mix(max(nl + 0.45, 0.0) / 2.1, max(nl, 0.0), 1.0 - soft_);
	float edge = pow(1.0 - clamp(abs(dot(NORMAL, VIEW)), 0.0, 1.0), 2.2) * soft_;
	float calm = mix(1.0, 0.30, smoothstep(0.15, 0.65, dot(ALBEDO, vec3(0.3, 0.6, 0.1))));
	float against = calm * pow(clamp(dot(-VIEW, LIGHT) * 0.5 + 0.5, 0.0, 1.0), 2.0);
	DIFFUSE_LIGHT += sun * edge * against * 2.2;
	vec3 h = normalize(LIGHT + VIEW);
	SPECULAR_LIGHT += sun * pow(clamp(dot(NORMAL, h), 0.0, 1.0), mix(22.0, 70.0, bare_)) * mix(0.05, 0.4, bare_) * max(nl, 0.0);
}
