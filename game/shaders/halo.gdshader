shader_type spatial;
render_mode unshaded, blend_add, depth_draw_never, cull_disabled, shadows_disabled, fog_disabled;
// Мягкое сияние вокруг огонька, янтаря и камня рода. Всегда лицом к камере.
uniform vec3 tint : source_color = vec3(1.0, 0.75, 0.35);
uniform float power = 1.0;
uniform float tall = 0.0; // 1: столб света, 0: шарик

void vertex() {
	vec3 side = normalize(vec3(INV_VIEW_MATRIX[0].x, 0.0, INV_VIEW_MATRIX[0].z));
	mat4 m = mat4(INV_VIEW_MATRIX[0], INV_VIEW_MATRIX[1], INV_VIEW_MATRIX[2], MODEL_MATRIX[3]);
	if (tall > 0.5) m = mat4(vec4(side, 0.0), vec4(0.0, 1.0, 0.0, 0.0), vec4(cross(side, vec3(0.0, 1.0, 0.0)), 0.0), MODEL_MATRIX[3]);
	MODELVIEW_MATRIX = VIEW_MATRIX * m;
}

void fragment() {
	vec2 p = UV * 2.0 - 1.0;
	float ball = pow(max(1.0 - length(p), 0.0), 2.2);
	float pillar = pow(max(1.0 - abs(p.x), 0.0), 2.5) * smoothstep(0.0, 0.9, UV.y) * smoothstep(1.0, 0.93, UV.y);
	ALBEDO = tint * mix(ball, pillar, tall) * power * (0.85 + 0.15 * sin(TIME * 2.3));
}
