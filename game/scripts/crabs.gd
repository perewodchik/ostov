extends RefCounted
# Те, кто на земле: краб, его норка с кучками песка и лягушка. Шевелит их crawl.gdshader.

const Maker := preload("res://scripts/critter_mesh.gd")
enum { SHELL, LEG, CLAW, EYE, HOLE, PILE }


## Краб шириной с ладонь: панцирь, восемь ног, две клешни разного размера, глаза на стебельках.
static func crab() -> ArrayMesh:
	var m := Maker.new()
	var own := func(_p: Vector3, _w: float) -> Color: return Color(0, 0, 0, SHELL)
	# панцирь шире, чем длинный, спереди срезан, сверху выпуклый
	m.sheet(10, 16, func(u: float, v: float) -> Array:
		var a := TAU * v
		var h := PI * (u - 0.5)
		var d := Vector3(cos(a) * cos(h), sin(h), sin(a) * cos(h))
		var wide := 0.058 * (1.0 + 0.16 * d.z)
		var p := Vector3(signf(d.x) * pow(absf(d.x), 0.86) * wide, 0.038 + d.y * (0.021 if d.y > 0.0 else 0.014), d.z * 0.042 * (0.86 if d.z > 0.0 else 1.0))
		# у переднего края зубчики
		if d.z > 0.0 and absf(d.y) < 0.35: p += Vector3(d.x, 0, d.z) * 0.0022 * absf(sin(a * 11.0))
		return [p, (d / Vector3(wide, 0.019, 0.042)).normalized(), Vector2(0, 0), Color(0, 0, 0, SHELL)])
	for side: float in [-1.0, 1.0]:
		for i in 4:
			var a := lerpf(0.62, -0.72, i / 3.0)
			var out := Vector3(side * cos(a), 0, sin(a))
			var long: float = [0.074, 0.086, 0.084, 0.070][i]
			var hip := out * Vector3(0.046, 0, 0.034) + Vector3(0, 0.034, 0)
			var knee := hip + out * long * 0.50 + Vector3(0, 0.026, 0)
			var shin := hip + out * long * 0.98 + Vector3(0, -0.004, 0)
			var toe := hip + out * long * 1.22 + Vector3(0, -0.035, 0)
			# соседние ноги шагают вразнобой, стороны через одну
			var phase := PI * float((i + (1 if side > 0.0 else 0)) % 2) + i * 0.35
			m.tube([[hip, 0.0048, 0.0056, 0.0], [hip.lerp(knee, 0.55), 0.0056, 0.0072, 0.25], [knee, 0.0040, 0.0046, 0.5], [knee.lerp(shin, 0.5), 0.0040, 0.0044, 0.7], [shin, 0.0026, 0.0030, 0.88], [toe, 0.0007, 0.0007, 1.0]], 6, func(_p: Vector3, _w: float) -> Color: return Color(side, i, 0, LEG), phase, Vector3(0, 0, 1))
		# клешня: плечо, ладонь и два пальца. Правая крупнее
		var big := 1.28 if side > 0.0 else 0.80
		var root := Vector3(side * 0.036, 0.032, 0.030)
		var elbow := root + Vector3(side * 0.030, 0.004, 0.020)
		var palm := elbow + Vector3(-side * 0.016, 0.002, 0.026) * big
		var tip := palm + Vector3(-side * 0.022, -0.004, 0.026) * big
		var claw := func(_p: Vector3, _w: float) -> Color: return Color(root.x, root.y, root.z, CLAW)
		m.tube([[root, 0.006, 0.006, 0.2], [root.lerp(elbow, 0.6), 0.0085, 0.0085, 0.5], [elbow, 0.0070, 0.0070, 0.6]], 7, claw, side)
		m.tube(Maker.smooth([[elbow, 0.005, 0.005, 0.6], [elbow.lerp(palm, 0.5), 0.0110 * big, 0.0135 * big, 0.8], [palm, 0.0105 * big, 0.0140 * big, 1.0], [palm.lerp(tip, 0.35) + Vector3(0, 0.005, 0) * big, 0.0062 * big, 0.0068 * big, 1.0], [tip + Vector3(0, 0.0045, 0) * big, 0.0010, 0.0010, 1.0]], 2), 8, claw, side)
		m.tube(Maker.smooth([[palm + Vector3(0, -0.005, 0) * big, 0.0066 * big, 0.0056 * big, 1.0], [palm.lerp(tip, 0.5) + Vector3(-side * 0.002, -0.0095, 0) * big, 0.0044 * big, 0.0040 * big, 1.0], [tip + Vector3(0, -0.0035, 0) * big, 0.0008, 0.0008, 1.0]], 2), 6, claw, side)
		var stalk := Vector3(side * 0.015, 0.046, 0.034)
		m.tube([[stalk, 0.0024, 0.0024, 0.0], [stalk + Vector3(side * 0.003, 0.015, 0.003), 0.0020, 0.0020, 0.4], [stalk + Vector3(side * 0.0032, 0.0175, 0.003), 0.0040, 0.0040, 1.0], [stalk + Vector3(side * 0.0036, 0.0225, 0.003), 0.0042, 0.0042, 1.0], [stalk + Vector3(side * 0.004, 0.0262, 0.003), 0.0008, 0.0008, 1.0]], 7, func(_p: Vector3, _w: float) -> Color: return Color(0, 0, 0, EYE))
	return m.done("crawl")


## Норка: тёмная дыра, валик и шарики песка веером, как их раскладывают настоящие крабы.
static func burrow() -> ArrayMesh:
	var m := Maker.new()
	var rng := RandomNumberGenerator.new()
	rng.seed = 5
	var ridge := func(r: float, a: float) -> float:
		# валик выше с той стороны, куда краб выбрасывает песок
		return 0.021 * exp(-pow((r - 0.082) / 0.030, 2.0)) * (1.0 + 0.55 * cos(a - 0.8)) * (0.8 + 0.3 * sin(a * 5.0 + 1.0) + 0.15 * sin(a * 13.0)) - 0.010 * smoothstep(0.105, 0.17, r)
	m.sheet(8, 18, func(u: float, v: float) -> Array:
		var a := TAU * v
		var r := lerpf(0.0, 0.17, pow(u, 0.8))
		# дно у дыры настоящее, но землю сквозь неё не прорезать: поэтому она плоская и чёрная
		var y: float = ridge.call(r, a) + 0.003
		var e: float = (ridge.call(r + 0.004, a) - ridge.call(r - 0.004, a)) / 0.008
		return [Vector3(sin(a) * r, y, cos(a) * r), Vector3(-sin(a) * e, 1.0, -cos(a) * e).normalized(), Vector2(r, 0), Color(0, 0, 0, HOLE)])
	for i in 46:
		var a := 0.8 + rng.randfn(0.0, 0.85)
		var r := 0.12 + 0.34 * pow(rng.randf(), 1.25)
		var s := rng.randf_range(0.0055, 0.0125)
		var p := Vector3(sin(a) * r, s * 0.45, cos(a) * r)
		m.sheet(2, 5, func(u: float, v: float) -> Array:
			var h := PI * (u * 0.62 - 0.12)
			var d := Vector3(cos(TAU * v) * cos(h), sin(h), sin(TAU * v) * cos(h))
			return [p + d * s * Vector3(1, 0.86, 1), d, Vector2(1, rng.seed), Color(0, 0, 0, PILE)])
	return m.done("crawl")


## Лягушка: сидит, поджав лапы, а в прыжке вытягивается. Второе положение лежит в CUSTOM0.
static func frog() -> ArrayMesh:
	var m := Maker.new()
	var body := func(p: Vector3, _w: float) -> Color: return Color(p.x * 0.9, p.y - 0.008, p.z * 1.12, 0)
	m.tube(Maker.smooth([[Vector3(0, 0.016, -0.046), 0.004, 0.004, 0.0], [Vector3(0, 0.022, -0.034), 0.017, 0.013, 0.0], [Vector3(0, 0.030, -0.010), 0.026, 0.020, 0.0], [Vector3(0, 0.039, 0.014), 0.025, 0.018, 0.0], [Vector3(0, 0.043, 0.034), 0.022, 0.013, 0.0], [Vector3(0, 0.040, 0.050), 0.013, 0.008, 0.0], [Vector3(0, 0.038, 0.057), 0.003, 0.003, 0.0]], 3), 12, body)
	for side: float in [-1.0, 1.0]:
		var e := Vector3(side * 0.0145, 0.053, 0.033)
		m.tube([[e + Vector3(-side * 0.004, -0.004, 0), 0.006, 0.006, 0.0], [e, 0.0072, 0.0072, 1.0], [e + Vector3(side * 0.0045, 0.0025, 0), 0.0045, 0.0045, 1.0], [e + Vector3(side * 0.006, 0.0032, 0), 0.0005, 0.0005, 1.0]], 8, func(p: Vector3, _w: float) -> Color: return Color(p.x * 0.9, p.y - 0.008, p.z * 1.12, 1), NAN, Vector3(0, 0, 1))
		# задняя: бедро, голень, ступня. Сидя сложена гармошкой, в прыжке прямая
		var sit := [Vector3(side * 0.014, 0.018, -0.032), Vector3(side * 0.040, 0.024, 0.002), Vector3(side * 0.034, 0.006, -0.036), Vector3(side * 0.050, 0.003, 0.004)]
		var jump := [Vector3(side * 0.012, 0.014, -0.040), Vector3(side * 0.026, 0.012, -0.076), Vector3(side * 0.020, 0.008, -0.114), Vector3(side * 0.026, 0.004, -0.148)]
		_limb(m, sit, jump, [0.0075, 0.0085, 0.0046, 0.0028])
		_limb(m, [Vector3(side * 0.018, 0.032, 0.020), Vector3(side * 0.031, 0.018, 0.014), Vector3(side * 0.027, 0.003, 0.028), Vector3(side * 0.031, 0.002, 0.036)], [Vector3(side * 0.016, 0.024, 0.024), Vector3(side * 0.023, 0.012, 0.008), Vector3(side * 0.020, 0.004, -0.010), Vector3(side * 0.020, 0.002, -0.018)], [0.0060, 0.0048, 0.0032, 0.0024])
	return m.done("frog")


static func _limb(m: Maker, a: Array, b: Array, r: Array) -> void:
	# обе позы строятся одинаково, поэтому точки совпадают одна к одной
	var other := []
	var spy := Maker.new()
	var rings := func(p: Array) -> Array: return Maker.smooth(range(4).map(func(i: int) -> Array: return [p[i], r[i], r[i], 0.0]), 2)
	spy.tube(rings.call(b), 6, func(p: Vector3, _w: float) -> Color:
		other.append(p)
		return Color())
	var i := [0]
	m.tube(rings.call(a), 6, func(_p: Vector3, _w: float) -> Color:
		var p: Vector3 = other[i[0]]
		i[0] += 1
		return Color(p.x, p.y, p.z, 0))
