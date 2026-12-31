extends RefCounted
# Крылатая мелочь: бабочка, стрекоза, кузнечик, светлячок. И рыбёшка, она строится так же. Машет bug.gdshader.

const Maker := preload("res://scripts/critter_mesh.gd")
enum { BODY, WING, HIND, LEG }


static func _own(part: int) -> Callable:
	return func(_p: Vector3, _w: float) -> Color: return Color(0, 0, 0, part)


## Крыло по контуру: точки (вбок, вдоль) от корня по кругу. UV внутри крыла: x от корня к краю, y вокруг.
static func _petal(m: Maker, root: Vector3, rim: Array, side: float, part: int, lift := 0.0) -> void:
	m.sheet(4, rim.size() - 1, func(u: float, v: float) -> Array:
		var k := v * (rim.size() - 1)
		var a: Vector2 = rim[int(k)]
		var b: Vector2 = rim[mini(int(k) + 1, rim.size() - 1)]
		var p := a.lerp(b, k - floorf(k)) * u
		return [root + Vector3(side * p.x, lift * u, p.y), Vector3.UP, Vector2(side, 0), Color(0, 0, 0, part)])


static func butterfly() -> ArrayMesh:
	var m := Maker.new()
	m.tube([[Vector3(0, 0, -0.021), 0.0008, 0.0008, 0.0], [Vector3(0, 0.0005, -0.012), 0.0022, 0.0022, 0.0], [Vector3(0, 0.001, 0.001), 0.0019, 0.0019, 0.0], [Vector3(0, 0.001, 0.008), 0.0031, 0.0031, 0.0], [Vector3(0, 0.001, 0.014), 0.0022, 0.0022, 0.0], [Vector3(0, 0.001, 0.0175), 0.0006, 0.0006, 0.0]], 6, _own(BODY))
	for side: float in [-1.0, 1.0]:
		m.tube([[Vector3(side * 0.0008, 0.0015, 0.0165), 0.00035, 0.00035, 0.0], [Vector3(side * 0.007, 0.006, 0.031), 0.0003, 0.0003, 0.0], [Vector3(side * 0.0076, 0.0064, 0.0325), 0.0009, 0.0009, 0.0]], 4, _own(BODY))
		_petal(m, Vector3(side * 0.0015, 0.0025, 0.007), [Vector2(0.004, 0.0085), Vector2(0.020, 0.024), Vector2(0.036, 0.031), Vector2(0.0455, 0.030), Vector2(0.048, 0.024), Vector2(0.043, 0.014), Vector2(0.040, 0.006), Vector2(0.034, -0.001), Vector2(0.018, -0.003), Vector2(0.002, -0.003)], side, WING)
		_petal(m, Vector3(side * 0.0015, 0.0022, 0.002), [Vector2(0.003, 0.003), Vector2(0.018, 0.003), Vector2(0.031, -0.001), Vector2(0.0345, -0.010), Vector2(0.031, -0.020), Vector2(0.0245, -0.024), Vector2(0.021, -0.034), Vector2(0.0175, -0.027), Vector2(0.010, -0.025), Vector2(0.002, -0.013)], side, HIND, -0.001)
	return m.done("bug")


static func dragonfly() -> ArrayMesh:
	var m := Maker.new()
	m.tube(Maker.smooth([[Vector3(0, 0, -0.062), 0.0010, 0.0010, 0.0], [Vector3(0, 0, -0.054), 0.0022, 0.0018, 0.0], [Vector3(0, 0, -0.020), 0.0016, 0.0016, 0.0], [Vector3(0, 0.0005, -0.004), 0.0022, 0.0024, 0.0], [Vector3(0, 0.002, 0.006), 0.0046, 0.0056, 0.0], [Vector3(0, 0.001, 0.015), 0.0030, 0.0036, 0.0], [Vector3(0, 0.001, 0.019), 0.0058, 0.0040, 1.0], [Vector3(0, 0.0, 0.0245), 0.0020, 0.0018, 1.0]], 2), 8, _own(BODY))
	for side: float in [-1.0, 1.0]:
		for back in 2:
			var rim: Array = [Vector2(0.002, 0.002), Vector2(0.018, 0.0055), Vector2(0.036, 0.0060), Vector2(0.0495, 0.0045), Vector2(0.0525, 0.0005), Vector2(0.049, -0.0040), Vector2(0.034, -0.0065 - 0.002 * back), Vector2(0.016, -0.0060 - 0.005 * back), Vector2(0.002, -0.002 - 0.003 * back)]
			var turn := -0.20 if back else 0.10
			_petal(m, Vector3(side * 0.002, 0.0062, 0.007 - 0.009 * back), rim.map(func(p: Vector2) -> Vector2: return p.rotated(turn)), side, HIND if back else WING)
	return m.done("dart")


static func hopper() -> ArrayMesh:
	var m := Maker.new()
	m.tube(Maker.smooth([[Vector3(0, 0, -0.030), 0.0010, 0.0014, 0.0], [Vector3(0, 0, -0.018), 0.0036, 0.0044, 0.0], [Vector3(0, 0.001, 0.004), 0.0046, 0.0058, 0.0], [Vector3(0, 0.001, 0.013), 0.0042, 0.0062, 0.0], [Vector3(0, 0.0, 0.019), 0.0022, 0.0040, 0.0]], 2), 8, _own(BODY))
	for side: float in [-1.0, 1.0]:
		# задняя нога в прыжке вытянута назад
		m.tube([[Vector3(side * 0.004, 0.0, 0.0), 0.0030, 0.0040, 0.0], [Vector3(side * 0.009, 0.004, -0.020), 0.0016, 0.0020, 0.0], [Vector3(side * 0.011, -0.004, -0.042), 0.0007, 0.0007, 0.0]], 5, _own(LEG))
		m.tube([[Vector3(side * 0.002, 0.003, 0.018), 0.0004, 0.0004, 0.0], [Vector3(side * 0.008, 0.010, 0.036), 0.0002, 0.0002, 0.0]], 4, _own(LEG))
		_petal(m, Vector3(side * 0.003, 0.005, 0.006), [Vector2(0.001, 0.003), Vector2(0.014, 0.006), Vector2(0.025, 0.003), Vector2(0.027, -0.004), Vector2(0.022, -0.013), Vector2(0.012, -0.020), Vector2(0.002, -0.018)], side, WING)
	return m.done("bug")


## Рыбёшка с палец: веретено и вилка хвоста.
static func fry() -> ArrayMesh:
	var m := Maker.new()
	m.tube(Maker.smooth([[Vector3(0, 0, -0.034), 0.0008, 0.0030, 0.0], [Vector3(0, 0, -0.020), 0.0026, 0.0046, 0.0], [Vector3(0, 0, 0.004), 0.0048, 0.0076, 0.0], [Vector3(0, 0, 0.022), 0.0040, 0.0060, 0.0], [Vector3(0, 0, 0.034), 0.0010, 0.0014, 0.0]], 2), 8, _own(BODY))
	m.scrap([Vector3(0, 0, -0.030), Vector3(0, 0.012, -0.050), Vector3(0, 0, -0.041), Vector3(0, -0.012, -0.050)], Vector3.RIGHT, Vector2.ZERO, Vector2.ZERO, _own(WING))
	m.scrap([Vector3(0, 0.008, 0.008), Vector3(0, 0.016, -0.004), Vector3(0, 0.006, -0.010)], Vector3.RIGHT, Vector2.ZERO, Vector2.ZERO, _own(WING))
	return m.done("fry")


static func spark() -> Mesh:
	var q := QuadMesh.new()
	q.size = Vector2(0.16, 0.16)
	var m := ShaderMaterial.new()
	m.shader = load("res://shaders/spark.gdshader")
	m.render_priority = 3 # после воды, как брызги
	q.material = m
	return q
