class_name Egg
extends Node3D
# Яйцо, из которого вылупляется зверь. Стоит в гнезде тупым концом вниз, чуть откинувшись, выход смотрит в +Z узла.
# Узел ставят на землю посередине гнезда и поворачивают только вокруг Y: наклон, посадку и качание яйцо делает само.
#   var e := Egg.make(1.4, body.hide(), seed)   можно сразу в сцену, сетка подъедет сама, ready_() скажет когда
#   e.stir(0.6, Vector3.RIGHT); e.crack(0.4); e.open(куда); e.sweep(2.0)
# Осколки летят по готовым дугам: место, где каждый ляжет, выбрано заранее, поэтому редкие кадры ничего не ломают.

## Гнездо игрока, м: то же число в crates/life/src/props/nest.rs.
const NEST := 1.3
const G := 9.8
const NEAR := 12.0 # дальше сетка простая
const SORTS := 4 # сколько разных скорлуп
const CRUMBS := 72

## Во всём яйце и вокруг него всё лежит спокойно, осколки больше не двигаются.
var settled := false
var kilos := 150.0
## Насколько откинуто назад, рад, и какая доля высоты утонула в соломе.
var lean := 0.27
var sink := 0.075
## Радиус гнезда: в середине осколки не остаются, там стоит зверь.
var nest := NEST

static var _shapes := {} # сорт -> [подробная, простая, солома, простая солома, осколки]
static var _shops: Array = [] # [Props, сорт]
static var _crumb: ArrayMesh

var _size := 1.4
var _want := 1.4
var _sort := 0
var _body := Node3D.new()
var _bed := Node3D.new()
var _bits := MultiMeshInstance3D.new()
var _mat := ShaderMaterial.new()
var _hull: Array[MeshInstance3D] = []
var _dressed := false

var _now := {} # краски сейчас и к каким идут
var _from := {}
var _to := {}
var _shift := 1.0

var _tilt := Vector2.ZERO # куда и насколько качнулось
var _pace := Vector2.ZERO
var _kick := Vector3.ZERO
var _crack := 0.0
var _goal := 0.0
var _turn := PackedVector4Array()
var _move := PackedVector4Array()

var _age := -1.0 # сколько секунд назад развалилось
var _asked: Array = [] # велели развалиться, а сетки ещё нет
var _pieces: Array[Piece] = []
var _still := {} # крошка -> ещё летит: место, скорость, поворот, ось, размер
var _next := 0
var _sweep := -1.0
var _sweeps := 1.0
var _rand := RandomNumberGenerator.new()


## Один осколок в полёте.
class Piece:
	var id := 0
	var mid := Vector3.ZERO # середина в осях яйца
	var from := Vector3.ZERO # где был и где ляжет, в мире
	var to := Vector3.ZERO
	var axis := Vector3.UP # вокруг чего и насколько повернётся
	var angle := 0.0
	var wait := 0.0
	var fly := 0.5
	var lift := 0.0 # скорость вверх
	var hop := 0.03
	var again := 0.15 # сколько длится отскок
	var rock := Vector3.RIGHT
	var up := Vector3.UP
	var ends := PackedVector3Array() # крайние точки от середины, в мире, до поворота
	var rest := 0.0 # насколько середина над землёй, когда лёг
	var heavy := 0.0
	var down := false
	var done := false

	## Насколько середине нужно быть над ровной землёй при таком повороте.
	func over(q: Quaternion) -> float:
		var low := 1e9
		for e in ends:
			low = minf(low, up.dot(q * e))
		return -low / up.y

	func place(t: float) -> Transform3D:
		var u := clampf(t / fly, 0.0, 1.0)
		var v := clampf((t - fly) / again, 0.0, 1.0)
		var w := maxf(t - fly - again, 0.0)
		var k := 0.90 * lerpf(u, u * u, 0.45) + 0.10 * v
		var q := Quaternion(axis, angle * k)
		if w > 0.0:
			q = Quaternion(rock, 0.10 * exp(-8.0 * w) * sin(24.0 * w)) * q
		var p := from.lerp(to, 0.90 * u + 0.10 * (1.0 - (1.0 - v) * (1.0 - v)))
		var floor_ := to.y - rest - ((p.x - to.x) * up.x + (p.z - to.z) * up.z) / up.y + over(q)
		if t < fly:
			# пока осколок не отошёл от яйца, земля его не толкает
			p.y = maxf(from.y + lift * t - G * 0.5 * t * t, floor_ - (1.0 - smoothstep(0.0, 0.7, u)) * 0.5)
		else:
			p.y = floor_ + 4.0 * hop * v * (1.0 - v)
		return Transform3D(Basis(q), p)

	func over_at() -> float:
		return wait + fly + again + 0.40


static func make(size: float, hide_: Dictionary, seed_ := 0) -> Egg:
	var e := Egg.new()
	e._size = size
	e._want = size
	e._sort = posmod(seed_, SORTS)
	e._rand.seed = hash(seed_)
	e._mat.shader = load("res://shaders/egg.gdshader")
	e._mat.set_shader_parameter("own", float(posmod(seed_ * 7, 23)))
	_order(e._sort)
	e.dress(hide_)
	return e


func _init() -> void:
	_turn.resize(48)
	_move.resize(48)
	for i in 48: _turn[i] = Vector4(0, 0, 0, 1)
	add_child(_body)
	add_child(_bed)
	_bits.top_level = true
	_bits.visible = false
	add_child(_bits)


func _ready() -> void:
	_bits.global_transform = Transform3D.IDENTITY
	_tend()
	_pose()


## Сетка уже на месте.
func ready_() -> bool:
	return _dressed


## Окрас зверя изменился: яйцо плавно перекрашивается.
func dress(hide_: Dictionary) -> void:
	var t := _tones(hide_)
	if t == _to: return
	_from = _now.duplicate() if _now else t
	_to = t
	_shift = 0.0 if _now else 1.0
	if _now.is_empty(): _paint(t)
	set_process(true)


## Зверь вырос или уменьшился.
func resize(size: float) -> void:
	_want = size
	set_process(true)


## Толчок изнутри в сторону `way`, сила от 0 до 1.
func stir(power: float, way: Vector3) -> void:
	if _age >= 0.0: return
	var w := (global_basis.inverse() * way) if is_inside_tree() else way
	var side := Vector2(w.x, w.z).normalized() if Vector2(w.x, w.z).length() > 0.01 else Vector2.from_angle(_rand.randf() * TAU)
	power = clampf(power, 0.0, 1.0)
	_pace += side * power * 1.7 / sqrt(maxf(_size, 0.3))
	_kick += Vector3(side.x, 0.25, side.y) * 0.10 * power
	if is_inside_tree(): Sounds.shell(_heart(), Sounds.KNOCK, power, kilos)
	set_process(true)


## Трещины дорастают до `to` (0..1).
func crack(to: float) -> void:
	to = clampf(to, 0.0, 1.0)
	if to <= _goal or _age >= 0.0: return
	if is_inside_tree(): Sounds.shell(_heart(), Sounds.CRACK, clampf(0.25 + (to - _goal) * 1.6, 0.0, 1.0), kilos)
	_goal = to
	set_process(true)


## Скорлупа разваливается: у выхода осколки вылетают в сторону `way`, остальные опрокидываются наружу.
func open(way: Vector3, power := 1.0) -> void:
	if _age >= 0.0 or _asked: return
	if not _dressed or not is_inside_tree():
		_asked = [way, power]
		set_process(true)
		return
	Sounds.shell(_heart(), Sounds.BURST, clampf(0.45 + 0.45 * power, 0.0, 1.0), kilos)
	_crack = 1.0
	_goal = 1.0
	_mat.set_shader_parameter("crack", 1.0)
	_age = 0.0
	_plan(way, power)
	_burst_crumbs(way)
	for n in _hull: n.custom_aabb = AABB(Vector3(-4, -1.5, -4), Vector3(8, 4, 8))
	set_process(true)


## Остатки уходят в песок и солому, потом узел удаляет себя.
func sweep(secs: float) -> void:
	if _sweep >= 0.0: return
	_sweep = 0.0
	_sweeps = maxf(secs, 0.05)
	set_process(true)


func _heart() -> Vector3:
	return global_position + Vector3.UP * _size * 0.5


# --- сетка

static func _order(sort: int) -> void:
	if sort in _shapes: return
	_shapes[sort] = [ArrayMesh.new(), ArrayMesh.new(), ArrayMesh.new(), ArrayMesh.new(), []]
	_shops.append([Props.begin([[0, "egg", sort, 0, false], [2, "cradle", sort, 0, false], [1, "egg", sort, 0, true], [3, "cradle", sort, 0, true]]), sort])


## Готовое из рабочих потоков, по одной вещи за раз.
func _tend() -> void:
	if _dressed: return
	for s: Array in _shops:
		var got: Array = s[0].take()
		if got.is_empty(): continue
		var all: Array = _shapes[s[1]]
		all[got[0]].add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, got[1])
		if got.size() > 2: all[4] = got[2]
		break
	_shops = _shops.filter(func(s: Array) -> bool: return s[0].left() > 0)
	var mine: Array = _shapes[_sort]
	if (range(4) as Array).any(func(i: int) -> bool: return mine[i].get_surface_count() == 0): return
	for i in 4:
		var n := MeshInstance3D.new()
		n.mesh = mine[i]
		n.material_override = _mat if i < 2 else Things.stuff()
		n.gi_mode = GeometryInstance3D.GI_MODE_DYNAMIC
		n.custom_aabb = AABB(Vector3(-0.8, -0.8, -0.8), Vector3(1.6, 1.6, 1.6))
		if i % 2 == 0: n.visibility_range_end = NEAR
		else:
			n.visibility_range_begin = NEAR
			n.visibility_range_end = 120.0
		if i > 1: n.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		(_body if i < 2 else _bed).add_child(n)
		if i < 2: _hull.append(n)
	_bed.rotation.y = _rand.randf() * TAU
	_dressed = true
	_send()
	_pose()


# --- краски

## Краски скорлупы из окраса зверя: известь почти белая и лишь отдаёт цветом брюха и спины, рисунок цвета отметин.
static func _tones(h: Dictionary) -> Dictionary:
	var back: Color = h.get("back", Color(0.35, 0.40, 0.45))
	var belly: Color = h.get("belly", Color(0.90, 0.85, 0.78))
	var accent: Color = h.get("accent", Color(0.8, 0.4, 0.2))
	var mark: Color = h.get("mark", Color(0.1, 0.08, 0.08))
	var pale := func(c: Color, much: float, light: float) -> Color:
		# лиловых и розовых яиц не бывает: такая шкура даёт лишь лёгкий оттенок
		var odd := smoothstep(0.66, 0.76, c.h) * (1.0 - smoothstep(0.96, 1.0, c.h))
		var o := Color.from_hsv(c.h, minf(c.s * 0.60, 0.38) * (1.0 - 0.62 * odd), light)
		return Color(0.62, 0.575, 0.485).lerp(o, much)
	var base: Color = pale.call(belly.lerp(back, 0.42), 0.62, 0.60)
	var base2: Color = pale.call(back, 0.66, 0.50)
	# краска скорлупы землистая, какой бы яркой ни была шкура
	var earth := func(c: Color, much: float, light: float) -> Color:
		var o := Color.from_hsv(c.h, minf(c.s, 0.62), clampf(c.v, 0.14, light))
		return o.lerp(Color(0.27, 0.17, 0.11), much)
	var ink: Color = earth.call(mark, 0.45, 0.26)
	var ink2: Color = earth.call(accent.lerp(back, 0.20), 0.42, 0.46)
	var much: float = clampf(h.get("contrast", 0.8), 0.25, 1.0)
	var kind: int = h.get("pattern", 0)
	var line := func(c: Color) -> Vector3:
		c = c.srgb_to_linear()
		return Vector3(c.r, c.g, c.b)
	return {
		base = line.call(base), base2 = line.call(base2), ink = line.call(ink), ink2 = line.call(ink2),
		blots = [0.10, 0.35, 0.95, 0.30][clampi(kind, 0, 3)] * much,
		specks = [0.85, 0.45, 0.55, 0.60][clampi(kind, 0, 3)] * lerpf(0.6, 1.0, much),
		scrawl = [0.0, 1.0, 0.0, 0.65][clampi(kind, 0, 3)] * much,
		grain = clampf(sqrt(float(h.get("scale", 0.2)) / 0.2), 0.75, 1.35),
	}


func _paint(t: Dictionary) -> void:
	_now = t
	for k: String in t: _mat.set_shader_parameter(k, t[k])


# --- посадка и качание

## Половина высоты и радиус яйца в разрезе, как в egg.rs.
static func _ring(k: int) -> Vector2:
	var a := PI * k / 32.0
	var y := -cos(a)
	return Vector2(y * 0.5, 0.372 * (1.0 - 0.150 * y - 0.035 * y * y) * sin(a))


## Ставит яйцо так, чтобы нижняя точка всегда лежала на одной глубине: качаясь, оно перекатывается, а не висит.
func _pose() -> void:
	if _age >= 0.0: return
	var b := Basis(Vector3(-1, 0, 0.22).normalized(), lean)
	var much := _tilt.length()
	if much > 1e-5: b = Basis(Vector3(_tilt.y, 0, -_tilt.x) / much, much) * b
	var axis := b.y
	var flat := sqrt(maxf(1.0 - axis.y * axis.y, 0.0))
	var low := 9.0
	var at := Vector2.ZERO
	for k in 33:
		var r := _ring(k)
		var y := r.x * axis.y - r.y * flat
		if y < low:
			low = y
			at = r
	_body.transform = Transform3D(b.scaled(Vector3.ONE * _size), Vector3(_tilt.x * 0.34, -low - sink, _tilt.y * 0.34) * _size)
	if much < 1e-4:
		# солома лежит там, где яйцо касается земли
		var out := Vector2(axis.x, axis.z) / maxf(flat, 1e-4)
		var foot := out * (at.x * flat + at.y * axis.y)
		_bed.position = Vector3(foot.x, 0, foot.y) * _size
	_bed.scale = Vector3.ONE * _size
	_mat.set_shader_parameter("size", _size)
	_mat.set_shader_parameter("up", b.inverse() * Vector3.UP)
	_mat.set_shader_parameter("high", (-low - sink) * _size)


func _process(dt: float) -> void:
	if not _dressed:
		_tend()
		if not _dressed: return
	var busy := not _still.is_empty()
	if _asked:
		var a := _asked
		_asked = []
		open(a[0], a[1])
	if _shift < 1.0:
		_shift = minf(_shift + dt / 0.6, 1.0)
		var k := smoothstep(0.0, 1.0, _shift)
		var t := {}
		for key: String in _to: t[key] = lerp(_from[key], _to[key], k)
		_paint(t)
		busy = true
	if _age < 0.0:
		busy = _live(dt) or busy
	elif not settled:
		_fly(dt)
		busy = true
	_crumble(dt)
	if _sweep >= 0.0:
		_sweep += dt
		var k := clampf(_sweep / _sweeps, 0.0, 1.0)
		var down := k * k * _size * 0.22
		position.y -= down - float(get_meta("down", 0.0))
		set_meta("down", down)
		_bits.global_position = Vector3.DOWN * k * 0.05
		_mat.set_shader_parameter("gone", smoothstep(0.55, 1.0, k))
		if _sweep >= _sweeps: queue_free()
		return
	if not busy and _still.is_empty(): set_process(false)


## Целое яйцо: рост, качание, трещины. Правда, если ещё есть чему меняться.
func _live(dt: float) -> bool:
	var busy := false
	if not is_equal_approx(_size, _want):
		_size = lerpf(_size, _want, 1.0 - exp(-dt * 5.0))
		if absf(_size - _want) < 0.002: _size = _want
		busy = true
	if _tilt.length() + _pace.length() * 0.1 > 0.0004:
		# большое качается медленнее
		var w := TAU * 2.1 / sqrt(maxf(_size, 0.3))
		var left := dt
		while left > 0.0:
			var h := minf(left, 1.0 / 120.0)
			_pace += (-_tilt * w * w - _pace * 2.0 * 0.17 * w) * h
			_tilt += _pace * h
			left -= h
		_tilt = _tilt.limit_length(0.22)
		busy = true
	else:
		_tilt = Vector2.ZERO
		_pace = Vector2.ZERO
	if busy: _pose()
	if _kick.length() > 0.001:
		_kick *= exp(-dt * 5.0)
		_mat.set_shader_parameter("kick", _kick)
		busy = true
	if _crack < _goal:
		var was := _crack
		_crack = move_toward(_crack, _goal, dt * maxf((_goal - _crack) / 0.10, 0.6))
		_mat.set_shader_parameter("crack", _crack)
		_loosen()
		_shed(was, _crack)
		busy = true
	return busy


## Осколки, которые трещина уже обошла кругом, чуть выпирают.
func _loosen() -> void:
	for i in _shards().size():
		var s: Dictionary = _shards()[i]
		var k := smoothstep(0.0, 0.45, _crack - s.when)
		if k <= 0.0: continue
		var r := hash(i * 77 + 5) % 1000 / 1000.0
		var q := Quaternion((s.out as Vector3).cross(Vector3.UP).normalized(), (r - 0.5) * 0.05 * k)
		var mid: Vector3 = s.mid
		var t: Vector3 = mid + s.out * k * (0.0006 + 0.0028 * r) - q * mid
		_turn[i] = Vector4(q.x, q.y, q.z, q.w)
		_move[i] = Vector4(t.x, t.y, t.z, 0.02 * k)
	_send()


func _shards() -> Array:
	return _shapes[_sort][4]


func _send() -> void:
	_mat.set_shader_parameter("turn", _turn)
	_mat.set_shader_parameter("move", _move)


# --- развал

## Земля вместе с соломой гнезда.
static func ground(x: float, z: float) -> float:
	return Land.height(x, z) + Props.straw(x, z)


func _plan(way: Vector3, power: float) -> void:
	var b := _body.global_transform
	var turn := b.basis.orthonormalized()
	var c := global_position
	var fore := Vector2(way.x, way.z).normalized() if Vector2(way.x, way.z).length() > 0.01 else Vector2(global_basis.z.x, global_basis.z.z).normalized()
	var root := sqrt(clampf(_size, 0.3, 2.5))
	var taken: Array[Vector3] = [] # x, z, радиус
	var order := range(_shards().size())
	# крупным место выбираем первым
	order.sort_custom(func(i: int, j: int) -> bool: return _shards()[i].size > _shards()[j].size)
	for i: int in order:
		var s: Dictionary = _shards()[i]
		var p := Piece.new()
		p.id = i
		p.mid = s.mid
		p.from = b * p.mid
		p.heavy = s.size
		for h: Vector3 in s.hull: p.ends.append(turn * ((h - p.mid) * _size))
		var out: Vector3 = turn * (s.out as Vector3)
		var r: float = s.size * _size
		var tall := clampf((p.from.y - c.y) / _size, 0.0, 1.0)
		var hatch: bool = Vector3(0.10, 0.52, 0.85).normalized().dot(s.out) > 0.72
		var off := Vector2(p.from.x - c.x, p.from.z - c.z)
		var side := (Vector2(out.x, out.z) + off / _size).normalized()
		if side.length() < 0.1: side = Vector2.from_angle(_rand.randf() * TAU)
		if hatch: side = (side * 0.45 + fore).normalized()
		var reach := off.length() + root * power * (_rand.randf_range(0.75, 1.45) if hatch else lerpf(0.18, 0.75, tall) * _rand.randf_range(0.7, 1.25))
		reach = maxf(reach, nest * 0.62 + r * 0.6) * (1.0 + 0.55 * _rand.randf() * _rand.randf())
		# место, где ещё никто не лежит
		var best := 1e9
		var spot := Vector2.ZERO
		for k in 26:
			var a := side.rotated(_rand.randf_range(-1.0, 1.0) * (0.15 + 0.035 * k))
			var q := Vector2(c.x, c.z) + a * reach * _rand.randf_range(0.97, 1.05 + 0.028 * k)
			var bad := 0.02 * k
			for o in taken: bad += maxf((o.z + r) * 0.82 - q.distance_to(Vector2(o.x, o.y)), 0.0) * 4.0
			if bad < best:
				best = bad
				spot = q
		taken.append(Vector3(spot.x, spot.y, r))
		_lay(p, s, turn, spot, r, side, hatch)
		p.wait = _rand.randf_range(0.0, 0.05) if hatch else lerpf(0.26, 0.03, tall) + _rand.randf_range(0.0, 0.06)
		p.lift = (_rand.randf_range(1.0, 1.9) * power if hatch else lerpf(0.75, 0.35, tall) + _rand.randf_range(0.0, 0.5) * power) * root
		var fall := p.from.y - p.to.y
		# ложится выше, чем был: подбросить сильнее
		p.lift = maxf(p.lift, sqrt(2.0 * G * maxf(0.06 - fall, 0.0)))
		p.fly = (p.lift + sqrt(maxf(p.lift * p.lift + 2.0 * G * fall, 0.0))) / G
		p.hop = _rand.randf_range(0.10, 0.22) * minf(r, 0.25)
		p.again = 2.0 * sqrt(2.0 * p.hop / G)
		_pieces.append(p)


## Как осколок ляжет: чашкой или крышкой, по склону под ним.
func _lay(p: Piece, s: Dictionary, turn: Basis, spot: Vector2, r: float, side: Vector2, hatch: bool) -> void:
	var e := r * 0.6
	p.up = Vector3(ground(spot.x - e, spot.y) - ground(spot.x + e, spot.y), 2.0 * e, ground(spot.x, spot.y - e) - ground(spot.x, spot.y + e)).normalized()
	p.up = p.up.lerp(Vector3.UP, 0.25).normalized()
	var down: Vector3 = turn * (s.bowl if _rand.randf() < 0.60 else s.dome)
	var over := Vector3(side.y, 0, -side.x) # верхом наружу
	var arc := Quaternion(down, -p.up) if down.dot(p.up) < 0.999 else Quaternion(over, PI)
	var q := Quaternion(p.up, _rand.randf_range(-0.7, 0.7)) * arc
	p.axis = q.get_axis().normalized() if absf(q.w) < 0.99999 else over
	p.angle = q.get_angle()
	if p.angle > PI: p.angle -= TAU
	if hatch and _rand.randf() < 0.6: p.angle += TAU * (1.0 if p.axis.dot(over) > 0.0 else -1.0)
	p.rock = p.up.cross(Vector3(_rand.randf_range(-1, 1), 0.1, _rand.randf_range(-1, 1))).normalized()
	# ложится на самое высокое под собой и чуть вминается
	var lie := Quaternion(p.axis, p.angle)
	var y := -1e9
	for h in p.ends:
		var w := lie * h
		y = maxf(y, ground(spot.x + w.x, spot.y + w.z) - w.y)
	p.to = Vector3(spot.x, y - 0.004 * _size, spot.y)
	p.rest = p.over(lie)


func _fly(dt: float) -> void:
	_age += dt
	var back := _body.global_transform.affine_inverse()
	var own := _body.global_basis.orthonormalized().get_rotation_quaternion()
	var left := false
	for p in _pieces:
		if p.done: continue
		var t := _age - p.wait
		if t <= 0.0:
			left = true
			continue
		var end := _age >= p.over_at()
		var x := p.place(9.0 if end else t)
		var q := own.inverse() * x.basis.get_rotation_quaternion() * own
		var m := back * x.origin - q * p.mid
		_turn[p.id] = Vector4(q.x, q.y, q.z, q.w)
		_move[p.id] = Vector4(m.x, m.y, m.z, clampf(t / 0.12, 0.03, 1.0))
		if not p.down and t > p.fly:
			p.down = true
			if p.heavy > 0.22: Sounds.shell(x.origin, Sounds.KNOCK, 0.10 + 0.25 * p.heavy, kilos * 0.3)
		p.done = end
		left = left or not end
	_send()
	_mat.set_shader_parameter("apart", minf(_age / 0.25, 1.0))
	settled = not left


# --- крошки

func _shed(was: float, now: float) -> void:
	if not is_inside_tree(): return
	var b := _body.global_transform
	var near: Array = _shards().filter(func(s: Dictionary) -> bool: return s.when > was - 0.05 and s.when < now + 0.25)
	if near.is_empty(): return
	for i in clampi(int(3.0 + (now - was) * 40.0), 2, 9):
		var s: Dictionary = near[_rand.randi() % near.size()]
		var h: PackedVector3Array = s.hull
		var out := (b.basis * (s.out as Vector3)).normalized()
		_toss(b * h[_rand.randi() % h.size()] + out * 0.012, out * _rand.randf_range(0.25, 0.8) + Vector3.UP * _rand.randf_range(0.0, 0.6), _rand.randf_range(0.004, 0.012) * _size)


func _burst_crumbs(way: Vector3) -> void:
	var b := _body.global_transform
	var to := Vector3(way.x, 0, way.z).normalized()
	for i in 46:
		var s: Dictionary = _shards()[_rand.randi() % _shards().size()]
		var h: PackedVector3Array = s.hull
		var out := (b.basis * (s.out as Vector3)).normalized()
		var hatch := clampf(out.dot(to), 0.0, 1.0)
		_toss(b * h[_rand.randi() % h.size()], out * _rand.randf_range(0.4, 1.5) + to * hatch * _rand.randf_range(0.2, 1.4) + Vector3.UP * _rand.randf_range(0.2, 1.8), _rand.randf_range(0.004, 0.020) * _size)


func _toss(at: Vector3, v: Vector3, r: float) -> void:
	if _bits.multimesh == null:
		var m := MultiMesh.new()
		m.transform_format = MultiMesh.TRANSFORM_3D
		m.use_colors = true
		m.mesh = _chip()
		m.instance_count = CRUMBS
		for i in CRUMBS: m.set_instance_transform(i, Transform3D(Basis.from_scale(Vector3.ONE * 0.0001), Vector3.DOWN * 50.0))
		_bits.multimesh = m
		_bits.custom_aabb = AABB(global_position - Vector3(4, 2, 4), Vector3(8, 5, 8))
		_bits.visible = true
	var i := _next % CRUMBS
	_next += 1
	var base: Vector3 = _now.base
	var c := Color(base.x, base.y, base.z).lerp(Color(0.48, 0.44, 0.365), _rand.randf() * 0.8) * _rand.randf_range(0.75, 1.1)
	_bits.multimesh.set_instance_color(i, c)
	_still[i] = [at, v, Basis.from_euler(Vector3(_rand.randf(), _rand.randf(), _rand.randf()) * TAU), Vector3(_rand.randfn(), _rand.randfn(), _rand.randfn()) * 7.0, r, false]


func _crumble(dt: float) -> void:
	for i: int in _still.keys():
		var c: Array = _still[i]
		var v: Vector3 = c[1]
		var at: Vector3 = c[0] + v * dt - Vector3.UP * G * 0.5 * dt * dt
		v.y -= G * dt
		var spin: Vector3 = c[3]
		c[2] = Basis(spin.normalized(), minf(spin.length() * dt, 1.5)) * c[2]
		var y: float = ground(at.x, at.z) + c[4] * 0.25
		var rest := false
		if at.y < y:
			at.y = y
			rest = c[5]
			c[5] = true
			v = Vector3(v.x * 0.35, absf(v.y) * 0.22, v.z * 0.35)
			if rest: c[2] = Basis.from_euler(Vector3(_rand.randf_range(-0.3, 0.3), _rand.randf() * TAU, _rand.randf_range(-0.3, 0.3)))
		c[0] = at
		c[1] = v
		_bits.multimesh.set_instance_transform(i, Transform3D((c[2] as Basis).scaled(Vector3.ONE * c[4]), at))
		if rest: _still.erase(i)


## Крошка скорлупы: неровная пластинка.
static func _chip() -> ArrayMesh:
	if _crumb: return _crumb
	var s := SurfaceTool.new()
	s.begin(Mesh.PRIMITIVE_TRIANGLES)
	var rim: Array[Vector3] = []
	for k in 6: rim.append(Vector3(cos(k * 1.05), 0, sin(k * 1.05)) * [1.0, 0.65, 0.9, 0.55, 1.05, 0.7][k])
	var up := Vector3.UP * 0.16
	for k in 6:
		var a := rim[k]
		var b := rim[(k + 1) % 6]
		for t: Array in [[up * 1.5, a + up, b + up], [-up * 0.6, b - up, a - up], [a + up, a - up, b + up], [b + up, a - up, b - up]]:
			for p: Vector3 in t:
				s.set_smooth_group(-1)
				s.add_vertex(p)
	s.generate_normals()
	var m := StandardMaterial3D.new()
	m.vertex_color_use_as_albedo = true
	m.roughness = 0.8
	m.cull_mode = BaseMaterial3D.CULL_DISABLED
	s.set_material(m)
	_crumb = s.commit()
	return _crumb
