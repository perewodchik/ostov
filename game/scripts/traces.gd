class_name Traces
extends Node3D
# Что остаётся после зверя: следы на песке, пыль из-под лап, брызги и круги на воде.
# Всё в готовых запасах: сколько бы ни бегали, новых предметов не появляется.

const PRINTS := 110
const KEEP := 45.0 # секунд след виден целиком

var water: ShaderMaterial
## Сколько брызг и пыли бросать: на простой картинке меньше.
var plenty := 1.0
var _prints: Array[Decal] = []
var _born := PackedFloat32Array()
var _next := 0
var _rings := PackedVector4Array()
var _ring := 0
var _spray := _swarm(1400, 0.95, "drop")
var _sheet := _swarm(180, 0.75, "spray")
var _dust := _swarm(160, 1.6, "puff")
var _leaves := _swarm(90, 1.8, "leaf")
var _time := 0.0


func _ready() -> void:
	_rings.resize(16)
	_rings.fill(Vector4(0, 0, -99, 0))
	add_child(_sheet)
	add_child(_spray)
	add_child(_dust)
	add_child(_leaves)


## Запас летящих частиц. Полёт считает шейдер по мигу рождения, скрипт только запускает.
static func _swarm(n: int, life: float, look: String) -> MultiMeshInstance3D:
	var q := QuadMesh.new()
	var s := ShaderMaterial.new()
	s.shader = load("res://shaders/%s.gdshader" % look)
	s.set_shader_parameter("life", life)
	s.render_priority = 3 if look == "drop" else 2 # после воды: иначе она закрашивает всё, что над ней летит
	q.material = s
	var mm := MultiMesh.new()
	mm.transform_format = MultiMesh.TRANSFORM_3D
	mm.use_colors = true
	mm.use_custom_data = true
	mm.mesh = q
	mm.instance_count = n
	for i in n:
		mm.set_instance_custom_data(i, Color(0, 0, 0, -99))
	var node := MultiMeshInstance3D.new()
	node.multimesh = mm
	node.custom_aabb = AABB(Vector3(-90, -10, -90), Vector3(180, 40, 180))
	node.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	return node


func _throw(swarm: MultiMeshInstance3D, at: Vector3, v: Vector3, size: float, c: Color) -> void:
	var mm := swarm.multimesh
	var i: int = swarm.get_meta("next", 0)
	swarm.set_meta("next", (i + 1) % mm.instance_count)
	mm.set_instance_transform(i, Transform3D(Basis.IDENTITY.scaled(Vector3.ONE * size), at))
	mm.set_instance_color(i, c)
	mm.set_instance_custom_data(i, Color(v.x, v.y, v.z, _time))


## Лапа встала: `r` её радиус, `kind` чем она кончается, `force` 0..1 как сильно.
func step(at: Vector3, yaw: float, r: float, kind: int, force: float, way: Vector3) -> void:
	var land := Land.height(at.x, at.z)
	if land < Land.water() - 0.02:
		splash(Vector3(at.x, Land.water(), at.z), r, 0.25 + 0.75 * force, way)
		return
	if at.y > land + 0.06:
		return # стоит на камне
	var sand := 1.0 - Land.grass(at.x, at.z)
	if sand > 0.45:
		_print(Vector3(at.x, land, at.z), yaw, r, kind, sand)
	if land > Land.water() + 0.07 and force > 0.35:
		var c := Color(0.60, 0.50, 0.37, 0.55 * sand + 0.08)
		for i in int(1 + 7 * force * force * sand):
			_throw(_dust, at + Vector3(randf_range(-r, r), 0.03, randf_range(-r, r)), -way * randf_range(0.05, 0.25) + Vector3(randf_range(-0.5, 0.5), randf_range(0.15, 0.7), randf_range(-0.5, 0.5)) * force, maxf(r, 0.09) * randf_range(1.6, 3.2), c)


## Облачко от удара: пыль с песка, крошка с камня, пух со шкуры.
func burst(at: Vector3, out: Vector3, n: int, r: float, c: Color) -> void:
	for i in n:
		var any := Vector3(randf_range(-1, 1), randf_range(-0.3, 1), randf_range(-1, 1))
		_throw(_dust, at + any * r * 0.5, (out * randf_range(0.3, 1.0) + any * 0.8) * randf_range(0.8, 2.4), maxf(r, 0.05) * randf_range(0.7, 1.9), c)


## Листья с куста, размахом `r` метров.
func leaves(at: Vector3, way: Vector3, n: int, r: float) -> void:
	for i in n:
		var any := Vector3(randf_range(-1, 1), randf_range(-0.2, 1), randf_range(-1, 1))
		_throw(_leaves, at + any * r * 0.5, way * randf_range(0.6, 2.6) + any * 1.6, randf_range(0.020, 0.045), Color(0.20, 0.33, 0.08).lerp(Color(0.42, 0.48, 0.14), randf()))


func splash(at: Vector3, r: float, force: float, way: Vector3) -> void:
	_ring_at(at, clampf(force * (0.6 + r * 4.0), 0.1, 1.4))
	_burst(at, r, force, way * randf_range(0.25, 0.45), 1.0)


## Лапа вырвалась из воды: за ней тянется шлейф, выше и вперёд.
func lift(at: Vector3, r: float, force: float, way: Vector3) -> void:
	var top := Land.water()
	if force < 0.12 or Land.height(at.x, at.z) > top - 0.05 or at.y > top + 0.25:
		return
	_burst(Vector3(at.x, top, at.z), r, 0.25 + 0.6 * force, way * 0.65, 0.7)


## Приземлился всем весом: вода встаёт стеной, а с сухого песка поднимается пыль.
func fall(at: Vector3, speed: float, r: float, way: Vector3) -> void:
	var force := clampf(speed / 6.0, 0.2, 1.3)
	var land := Land.height(at.x, at.z)
	if land < Land.water() - 0.03 and at.y < Land.water() + 0.3:
		var top := Vector3(at.x, Land.water(), at.z)
		_ring_at(top, 1.4 * force)
		for i in 3:
			_burst(top + Vector3(randf_range(-r, r), 0, randf_range(-r, r)), 0.22, force, way * 0.35, 0.8)
	elif at.y < land + 0.1:
		_cloud(Vector3(at.x, land, at.z), maxf(r, 0.15), force, way, 1.0 - Land.grass(at.x, at.z))


## Удар или столкновение: `sort` 0 песок, 1 вода, 2 камень.
func hit(at: Vector3, way: Vector3, power: float, sort: int) -> void:
	if sort == 1:
		var top := Vector3(at.x, Land.water(), at.z)
		_ring_at(top, 0.4 + power)
		_burst(top, 0.16, 0.35 + 0.8 * power, way, 1.0)
	else:
		_cloud(at, 0.10, 0.3 + 0.7 * power, way, 0.9 if sort == 0 else 0.35)


func _cloud(at: Vector3, r: float, force: float, way: Vector3, sand: float) -> void:
	var c := Color(0.60, 0.50, 0.37, 0.55 * sand + 0.05)
	for i in int((3 + 9 * force) * sand * plenty):
		var out := Vector3.RIGHT.rotated(Vector3.UP, randf() * TAU)
		_throw(_dust, at + out * r + Vector3(0, 0.04, 0), out * randf_range(0.6, 1.8) * force + way * 0.15 + Vector3.UP * randf_range(0.1, 0.7) * force, r * randf_range(0.9, 1.7), c)


func _ring_at(at: Vector3, much: float) -> void:
	_rings[_ring] = Vector4(at.x, at.z, _time, much)
	_ring = (_ring + 1) % _rings.size()


## Всплеск: рваные языки воды в середине и веер капель вокруг, шире туда, куда бежит.
func _burst(at: Vector3, r: float, force: float, way: Vector3, much: float) -> void:
	var up := sqrt(force)
	r = clampf(r, 0.05, 0.22)
	for i in int((2.0 + 12.0 * force) * much * plenty):
		var a := randf() * TAU
		var out := Vector3(cos(a), 0, sin(a)) * randf_range(0.3, 1.5) * force
		_throw(_sheet, at + out * r * 0.7 + Vector3(0, 0.04, 0), out + way * randf_range(0.5, 1.2) + Vector3.UP * randf_range(1.0, 3.6) * up, (0.05 + r * 0.55) * randf_range(0.6, 1.5) * (0.5 + 0.8 * force), Color(1, 1, 1, randf_range(0.35, 0.8) * smoothstep(0.1, 0.5, force)))
	for i in int((10 + 85 * force) * much * plenty):
		var a := randf() * TAU
		# капель мелких много, крупных единицы
		var out := Vector3(cos(a), 0, sin(a)) * randf_range(0.3, 2.1) * force
		_throw(_spray, at + out * r * 0.6, out + way * randf_range(0.3, 1.4) + Vector3.UP * randf_range(0.8, 4.6) * up, lerpf(0.0055, 0.024, pow(randf(), 3.0)) * (0.8 + 0.5 * force), Color(0.92, 0.97, 1.0, randf_range(0.5, 1.0)))


func _print(at: Vector3, yaw: float, r: float, kind: int, sand: float) -> void:
	if _prints.size() < PRINTS:
		var d := Decal.new()
		d.cull_mask = 1
		d.upper_fade = 0.4
		d.lower_fade = 0.4
		d.normal_fade = 0.6
		d.distance_fade_enabled = true
		d.distance_fade_begin = 22.0
		d.distance_fade_length = 8.0
		add_child(d)
		_prints.append(d)
		_born.append(0.0)
	var d := _prints[_next]
	var t := _stamp(kind)
	d.texture_albedo = t[0]
	d.texture_normal = t[1]
	var wide := maxf(r * 3.0, 0.30)
	d.size = Vector3(wide, 0.24, wide)
	d.position = at
	d.rotation = Vector3(0, yaw + PI, 0) # верх картинки у наклейки смотрит назад, а пальцы нужны вперёд
	# сырой песок у воды держит след чётче
	d.set_meta("much", sand * lerpf(1.0, 0.8, smoothstep(0.05, 0.30, at.y - Land.water())))
	_born[_next] = _time
	_next = (_next + 1) % PRINTS


func _process(dt: float) -> void:
	_time += dt
	for swarm: MultiMeshInstance3D in [_spray, _sheet, _dust, _leaves]:
		swarm.multimesh.mesh.material.set_shader_parameter("now", _time)
	if water:
		water.set_shader_parameter("rings", _rings)
		water.set_shader_parameter("now", _time)
	for i in _prints.size():
		var old := _time - _born[i]
		_prints[i].albedo_mix = _prints[i].get_meta("much", 0.0) * (1.0 - smoothstep(KEEP, KEEP + 12.0, old))
		_prints[i].visible = old < KEEP + 12.0


static var _stamps := {}

## Оттиск: тёмная ямка и её наклоны. 0 лапа, 1 копыто, 2 птичья, 3 круглая подошва и остриё.
static func _stamp(kind: int) -> Array:
	if kind in _stamps:
		return _stamps[kind]
	const N := 72
	var spots: Array = {
		0: [[0.0, -0.10, 0.20, 0.17], [-0.21, 0.16, 0.075, 0.10], [-0.075, 0.25, 0.075, 0.105], [0.075, 0.25, 0.075, 0.105], [0.21, 0.16, 0.075, 0.10]],
		1: [[-0.085, 0.0, 0.085, 0.21], [0.085, 0.0, 0.085, 0.21]],
		2: [[0.0, 0.08, 0.05, 0.27], [-0.13, 0.05, 0.05, 0.20], [0.13, 0.05, 0.05, 0.20], [0.0, -0.20, 0.05, 0.10]],
		3: [[0.0, 0.0, 0.24, 0.26]],
	}[kind]
	var deep := func(x: float, y: float) -> float:
		var v := 1.0
		for s: Array in spots:
			var q := Vector2((x - s[0]) / s[2], (y - s[1]) / s[3]).length()
			v = minf(v, smoothstep(0.55, 1.15, q) + 0.22 * smoothstep(1.15, 1.3, q) * smoothstep(1.7, 1.35, q))
		return v
	var dark := Image.create_empty(N, N, false, Image.FORMAT_RGBA8)
	var bend := Image.create_empty(N, N, false, Image.FORMAT_RGBA8)
	for j in N:
		for i in N:
			var x := (i + 0.5) / N - 0.5
			var y := 0.5 - (j + 0.5) / N
			var h: float = deep.call(x, y)
			var e := 0.012
			var sx: float = (deep.call(x + e, y) - deep.call(x - e, y)) * 1.8
			var sy: float = (deep.call(x, y + e) - deep.call(x, y - e)) * 1.8
			var n := Vector3(-sx, -sy, 1.0).normalized()
			var a := clampf(1.0 - h, 0.0, 1.0)
			dark.set_pixel(i, j, Color(0.135, 0.10, 0.065, minf(a * 1.15, 1.0) * 0.86))
			bend.set_pixel(i, j, Color(n.x * 0.5 + 0.5, n.y * 0.5 + 0.5, n.z * 0.5 + 0.5, 1.0))
	dark.generate_mipmaps()
	bend.generate_mipmaps()
	_stamps[kind] = [ImageTexture.create_from_image(dark), ImageTexture.create_from_image(bend)]
	return _stamps[kind]
