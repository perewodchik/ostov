shader_type spatial;
render_mode blend_mix, unshaded, cull_disabled, shadows_disabled, depth_draw_never;
// Капля вытянута вдоль полёта и блестит.
uniform float now = 0.0;
uniform float life = 0.95;
uniform float water = -0.32;
varying float age;

void vertex() {
	float t = now - INSTANCE_CUSTOM.w;
	age = clamp(t / life, 0.0, 1.0);
	float s = length(MODEL_MATRIX[0].xyz) * (1.0 - 0.5 * age) * step(t, life) * step(0.0, t);
	vec3 v = INSTANCE_CUSTOM.xyz;
	vec3 w = MODEL_MATRIX[3].xyz + v * t - vec3(0.0, 4.9 * t * t, 0.0);
	s *= step(water - 0.005, w.y); // упала в воду и пропала
	vec4 at = VIEW_MATRIX * vec4(w, 1.0);
	vec2 go = (VIEW_MATRIX * vec4(v - vec3(0.0, 9.8 * t, 0.0), 0.0)).xy;
	float fast = length(go);
	go = fast > 0.05 ? go / fast : vec2(0.0, 1.0);
	at.xy += (go * VERTEX.y * (1.0 + 0.55 * fast) + vec2(-go.y, go.x) * VERTEX.x) * 2.0 * s;
	POSITION = PROJECTION_MATRIX * at;
}

void fragment() {
	vec2 q = UV * 2.0 - 1.0;
	float r = length(q);
	float shine = smoothstep(0.55, 0.0, length(q - vec2(-0.25, -0.35)));
	// по краю капля тёмная, в середине прозрачная, и одна яркая точка от солнца
	ALBEDO = mix(vec3(0.62, 0.74, 0.77), vec3(1.9, 1.8, 1.65), shine);
	ALPHA = smoothstep(1.0, 0.70, r) * COLOR.a * smoothstep(1.0, 0.75, age) * mix(0.40 + 0.30 * smoothstep(0.3, 0.95, r), 1.0, shine);
}
