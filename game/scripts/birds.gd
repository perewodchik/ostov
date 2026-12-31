extends RefCounted
# Птицы: чайка, длинноногая бродячая и мелкая луговая. Сетка одна на вид, позу складывает bird.gdshader:
# у крыла два положения (раскрыто и сложено на спине) и два сустава, шея гнётся по весу, ноги шагают и поджимаются.
# Виды выдуманы: шапочка, ржавое горло, вилка хвоста. Начало координат в середине тела, нос вдоль z.

const Maker := preload("res://scripts/critter_mesh.gd")
enum { BODY, WING, TAIL, LEG, BILL }

## Путь тела от хвоста к носу: [z, y, вширь, ввысь, вес шеи].
const GULL := {
	body = [[-0.185, 0.020, 0.006, 0.005, 0.0], [-0.150, 0.014, 0.026, 0.020, 0.0], [-0.085, 0.004, 0.049, 0.042, 0.0], [-0.010, -0.004, 0.060, 0.056, 0.0], [0.055, 0.000, 0.057, 0.055, 0.0], [0.100, 0.018, 0.044, 0.045, 0.12], [0.132, 0.042, 0.032, 0.034, 0.4], [0.158, 0.062, 0.028, 0.030, 0.75], [0.184, 0.073, 0.029, 0.031, 1.0], [0.208, 0.073, 0.024, 0.026, 1.0], [0.224, 0.069, 0.014, 0.016, 1.0]],
	bill = [[0.218, 0.069, 0.011, 0.013, 1.0], [0.245, 0.066, 0.0072, 0.0100, 1.0], [0.272, 0.062, 0.0050, 0.0085, 1.0], [0.288, 0.054, 0.0020, 0.0030, 1.0]],
	eye = Vector3(0.0255, 0.081, 0.197), eye_r = 0.0056, neck = Vector2(0.012, 0.085), top = 0.165,
	leg = 0.125, thick = 0.0052, hip = Vector2(-0.040, -0.012), wide = 0.026, web = true, toe = 0.045,
	span = 0.62, chord = 0.145, elbow = 0.42, sweep = 0.10, blunt = 0.012, shoulder = Vector3(0.036, 0.030, 0.062),
	tail = [0.105, 0.050, 0.030], back = Color(0.40, 0.42, 0.43), belly = Color(0.86, 0.83, 0.76), tip = Color(0.045, 0.045, 0.05), cap = Color(0.10, 0.095, 0.095), throat = Color(0.86, 0.83, 0.76), beak = Color(0.55, 0.27, 0.075), legs = Color(0.42, 0.205, 0.085), streak = 0.0,
}
const WADER := {
	body = [[-0.215, 0.012, 0.008, 0.006, 0.0], [-0.165, 0.012, 0.038, 0.032, 0.0], [-0.080, 0.004, 0.072, 0.070, 0.0], [0.010, 0.002, 0.082, 0.082, 0.0], [0.085, 0.020, 0.066, 0.068, 0.0], [0.135, 0.058, 0.040, 0.044, 0.15], [0.158, 0.115, 0.024, 0.027, 0.35], [0.142, 0.190, 0.019, 0.021, 0.55], [0.112, 0.270, 0.0175, 0.019, 0.72], [0.112, 0.340, 0.017, 0.019, 0.86], [0.142, 0.385, 0.020, 0.022, 0.96], [0.178, 0.396, 0.023, 0.024, 1.0], [0.208, 0.392, 0.016, 0.017, 1.0], [0.222, 0.388, 0.010, 0.011, 1.0]],
	bill = [[0.214, 0.389, 0.0105, 0.0115, 1.0], [0.275, 0.380, 0.0068, 0.0085, 1.0], [0.340, 0.362, 0.0045, 0.0060, 1.0], [0.392, 0.332, 0.0016, 0.0020, 1.0]],
	eye = Vector3(0.0205, 0.402, 0.190), eye_r = 0.0055, neck = Vector2(0.035, 0.105), top = 0.120,
	leg = 0.52, thick = 0.0066, hip = Vector2(-0.055, -0.020), wide = 0.030, web = false, toe = 0.085,
	span = 0.80, chord = 0.25, elbow = 0.46, sweep = 0.02, blunt = 0.075, shoulder = Vector3(0.046, 0.042, 0.075),
	tail = [0.100, 0.050, -0.008], back = Color(0.215, 0.235, 0.255), belly = Color(0.72, 0.66, 0.55), tip = Color(0.040, 0.046, 0.055), cap = Color(0.07, 0.07, 0.075), throat = Color(0.50, 0.215, 0.085), beak = Color(0.10, 0.09, 0.08), legs = Color(0.30, 0.27, 0.17), streak = 0.5,
}
const FINCH := {
	body = [[-0.055, 0.004, 0.003, 0.003, 0.0], [-0.040, 0.002, 0.012, 0.011, 0.0], [-0.016, -0.002, 0.021, 0.021, 0.0], [0.010, 0.000, 0.023, 0.023, 0.0], [0.032, 0.008, 0.018, 0.019, 0.3], [0.048, 0.018, 0.0155, 0.016, 0.8], [0.062, 0.021, 0.0135, 0.014, 1.0], [0.071, 0.019, 0.007, 0.0075, 1.0]],
	bill = [[0.067, 0.019, 0.0062, 0.0068, 1.0], [0.076, 0.017, 0.0035, 0.0042, 1.0], [0.084, 0.0145, 0.0008, 0.0008, 1.0]],
	eye = Vector3(0.0125, 0.0245, 0.060), eye_r = 0.0027, neck = Vector2(0.006, 0.026), top = 0.046,
	leg = 0.045, thick = 0.0016, hip = Vector2(-0.014, -0.004), wide = 0.009, web = false, toe = 0.013,
	span = 0.125, chord = 0.052, elbow = 0.38, sweep = 0.022, blunt = 0.008, shoulder = Vector3(0.015, 0.011, 0.022),
	tail = [0.052, 0.014, 0.012], back = Color(0.245, 0.175, 0.105), belly = Color(0.74, 0.62, 0.42), tip = Color(0.09, 0.07, 0.055), cap = Color(0.20, 0.105, 0.055), throat = Color(0.46, 0.25, 0.095), beak = Color(0.22, 0.17, 0.13), legs = Color(0.30, 0.20, 0.14), streak = 1.0,
}


static func build(s: Dictionary) -> ArrayMesh:
	var m := Maker.new()
	var small: bool = s.leg < 0.1
	var path := func(list: Array) -> Array: return list.map(func(p: Array) -> Array: return [Vector3(0, p[1], p[0]), p[2], p[3], p[4]])
	var body: Array = Maker.smooth(path.call(s.body), 2)
	m.tube(body, 10 if small else 14, func(_p: Vector3, _w: float) -> Color: return Color(0, 0, 0, BODY))
	m.tube(Maker.smooth(path.call(s.bill), 2), 6, func(_p: Vector3, _w: float) -> Color: return Color(0, 0, 0, BILL))
	for side: float in [-1.0, 1.0]:
		_wing(m, s, body, side, small)
		_leg(m, s, side)
	# хвост: веер, у чайки и мелочи с вырезом посередине
	var z0: float = s.body[1][0]
	var y0: float = s.body[1][1] + s.body[1][3] * 0.45
	m.sheet(3, 8, func(u: float, v: float) -> Array:
		var w := v * 2.0 - 1.0
		var long: float = s.tail[0] + s.tail[2] * absf(w)
		return [Vector3(w * lerpf(s.body[1][2] * 0.7, s.tail[1], u), y0 - 0.10 * long * u - 0.006 * w * w, z0 - long * u), Vector3.UP, Vector2(w, u), Color(0, 0, 0, TAIL)])
	var mesh := m.done("bird")
	var mat: ShaderMaterial = mesh.surface_get_material(0)
	for k: String in ["back", "belly", "tip", "cap", "throat", "beak", "legs", "streak", "eye", "eye_r", "neck", "top", "shoulder", "hip"]:
		mat.set_shader_parameter(k, s[k])
	# голову держит ровно только тот, у кого шея длинная
	mat.set_shader_parameter("reach", 1.0 if s.leg > 0.3 else 0.0)
	mat.set_shader_parameter("nape", Vector2(0.355, 0.118))
	mat.set_shader_parameter("high", s.leg)
	mat.set_shader_parameter("wrist", s.shoulder.x + (s.span - s.shoulder.x) * s.elbow)
	return mesh


## Крыло: по размаху от плеча к концу, поперёк от переднего края к заднему.
static func _wing(m: Maker, s: Dictionary, body: Array, side: float, small: bool) -> void:
	var from: Vector3 = s.shoulder
	var span: float = s.span - from.x
	var elbow: float = s.elbow
	m.sheet(12 if small else 18, 4 if small else 6, func(u: float, v: float) -> Array:
		# до кисти передний край идёт вперёд, за ней уходит назад
		var out := maxf(u - elbow, 0.0) / (1.0 - elbow)
		var lead: float = from.z + 0.30 * s.chord * sin(minf(u / elbow, 1.0) * PI * 0.5) - s.sweep * pow(out, 1.6) - 0.25 * s.chord * out
		var wide: float = lerpf(s.chord * (0.92 + 0.10 * sin(u / elbow * PI)) if u < elbow else s.chord * 0.92, s.blunt, pow(out, 1.9))
		# задний край у кисти заходит внутрь, дальше начинаются маховые
		wide *= 1.0 - 0.10 * exp(-pow((u - elbow * 1.02) / 0.10, 2.0))
		var arch: float = 0.055 * s.chord * sin(PI * minf(v * 1.4, 1.0)) * (1.0 - 0.6 * out)
		var open := Vector3(side * (from.x + span * u), from.y + arch, lead - wide * v)
		# сложенное: лежит по боку от плеча, концы сходятся над хвостом
		var z: float = lerpf(from.z + 0.014, s.body[0][0] - s.tail[0] * (0.95 if s.sweep > 0.05 else 0.45), pow(u, 0.9))
		var round_ := _around(body, z)
		var slim := smoothstep(0.45, 1.0, u)
		var a := lerpf(lerpf(-0.42, 0.55, slim), lerpf(1.28, 0.95, slim), v) + 0.30 * (1.0 - smoothstep(0.0, 0.12, u)) * (0.5 - v)
		var over := 1.10 + 0.10 * (1.0 - absf(v * 2.0 - 1.0))
		var shut := Vector3(side * cos(a) * maxf(round_.y * over, lerpf(0.0, 0.010, slim) * s.chord * 4.0), round_.x + sin(a) * maxf(round_.z * over, 0.03 * s.chord), z)
		return [open, Vector3.UP, Vector2(side, 0), Color(shut.x, shut.y, shut.z, WING)])


## Середина и радиусы тела на этой длине: по ним ложится сложенное крыло.
static func _around(body: Array, z: float) -> Vector3:
	var last: Array = body[0]
	if z <= last[0].z:
		# за крупом крылья лежат уже над хвостом
		var k := clampf((last[0].z - z) / 0.12, 0.0, 1.0)
		return Vector3(last[0].y + 0.006 * k, last[1], last[2])
	for p: Array in body:
		if p[3] > 0.2: break
		if p[0].z >= z:
			var t := inverse_lerp(last[0].z, p[0].z, z) if p[0].z > last[0].z else 1.0
			return Vector3(lerpf(last[0].y, p[0].y, t), lerpf(last[1], p[1], t), lerpf(last[2], p[2], t))
		last = p
	return Vector3(last[0].y, last[1], last[2])


static func _leg(m: Maker, s: Dictionary, side: float) -> void:
	var x: float = side * s.wide
	var hip: Vector2 = s.hip
	var r: float = s.thick
	var own := func(_p: Vector3, _w: float) -> Color: return Color(0, 0, 0, LEG)
	var knee: float = hip.x + (-s.leg - hip.x) * 0.45
	var path := [[Vector3(x, hip.x + r * 3.0, hip.y), r * 2.6, r * 3.0, 0.0], [Vector3(x, lerpf(hip.x, knee, 0.6), hip.y - r), r * 1.4, r * 1.5, 0.27], [Vector3(x, knee, hip.y - r * 1.6), r * 1.35, r * 1.4, 0.45], [Vector3(x, lerpf(knee, -s.leg, 0.25), hip.y - r), r * 0.9, r, 0.6], [Vector3(x, -s.leg + r, hip.y), r, r, 1.0]]
	# вес тут доля пути от бедра до стопы, сторона едет вторым числом
	m.tube(path, 6, own, side)
	var foot := Vector3(x, -s.leg + r * 0.7, hip.y)
	var toes: Array[Vector3] = []
	for a: float in [-0.52, 0.0, 0.52] + ([] if s.web else [PI]):
		var tip: Vector3 = foot + Vector3(sin(a), 0, cos(a)) * s.toe * (0.6 if a > 1.0 else 1.0) - Vector3(0, r * 0.5, 0)
		toes.append(tip)
		m.tube([[foot, r * 0.8, r * 0.7, 1.0], [tip, r * 0.35, r * 0.35, 1.0]], 5, own, side)
	if s.web:
		m.scrap([foot, toes[0], foot.lerp((toes[0] + toes[1]) * 0.5, 0.86), toes[1], foot.lerp((toes[2] + toes[1]) * 0.5, 0.86), toes[2]], Vector3.UP, Vector2.ZERO, Vector2(1.0, side), own)
