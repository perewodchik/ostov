class_name Orchard
extends Node3D
# Плоды на кустах и кокосы: висят, срываются от удара, падают, катятся и отрастают.
# Кусты у всех игроков одни и те же (crates/world/src/flora.rs), номер куста это его место в списке.
# Что случилось с плодами, решает тот, кто зовёт pick и set_fruit: сеть сюда не заглядывает.

## Плод сорвали или он упал: сколько осталось на кусте.
signal changed(id: int, left: int)
## Посыпались листья: откуда, куда, сколько и каким размахом.
signal shed(at: Vector3, way: Vector3, much: int, wide: float)

const SIDE := 20.0
const REACH := 75.0
## Через столько секунд на кусте поспевает ещё один плод.
const GROW := 80.0
const SWELL := 14.0 # столько плод наливается
const LOOSE := 32
const LIE := 70.0 # столько лежит на земле

var left := PackedInt32Array()
var material: ShaderMaterial
var _full := PackedInt32Array()
var _cap := PackedInt32Array()
var _bush: Array[Transform3D] = []
var _seed := PackedFloat32Array()
var _spots := Land.fruit_spots()
var _home: Array[Array] = [] # куст -> [копии, номер первого плода]
var _clock := {} # куст -> сколько ждать следующего плода
var _young: Array[Array] = [] # [куст, плод, возраст]
var _palms: Array[Transform3D] = []
var _nuts := {} # пальма -> [сколько уже упало, когда вернутся]
var _loose: Array[Dictionary] = []
var _pool: Array[MultiMesh] = []
var _time := 0.0


func _ready() -> void:
	var look := Land.bushes()
	var by := {}
	for i in look.size() / 16:
		var t := _place(look, i * 16)
		_bush.append(t)
		_seed.append(look[i * 16 + 12])
		_full.append(7 + int(look[i * 16 + 12] * 5.99))
		var c := Vector2i(floori(t.origin.x / SIDE), floori(t.origin.z / SIDE))
		if c not in by: by[c] = []
		by[c].append(i)
	left = _full.duplicate()
	_cap = _full.duplicate()
	_home.resize(_bush.size())
	var fruit := Valley._mesh(Land.fruit(0))
	var nut := Valley._mesh(Land.fruit(1))
	for c: Vector2i in by:
		var mm := _copies(fruit, by[c].size() * _spots.size())
		var node := _show(mm)
		node.visibility_range_end = REACH
		var box := AABB(_bush[by[c][0]].origin, Vector3.ZERO)
		for n in by[c].size():
			var id: int = by[c][n]
			_home[id] = [mm, n * _spots.size()]
			box = box.expand(_bush[id].origin)
			for k in _spots.size():
				mm.set_instance_custom_data(n * _spots.size() + k, Color(fposmod(_seed[id] * 7.0 + k * 0.37, 1.0), 0, 0, 0.42))
				_hang(id, k, float(k < _full[id]))
		node.custom_aabb = box.grow(2.4)
	for mesh: Mesh in [fruit, nut]:
		var mm := _copies(mesh, LOOSE)
		for i in LOOSE:
			mm.set_instance_transform(i, Transform3D(Basis.from_scale(Vector3.ZERO), Vector3.ZERO))
			mm.set_instance_custom_data(i, Color(fposmod(i * 0.37, 1.0), 0, 0, 0))
		var node := _show(mm)
		node.custom_aabb = AABB(Vector3.ONE * -500.0, Vector3.ONE * 1000.0)
		node.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_ON
		_pool.append(mm)
	var tree := Land.plant(4)
	for i in tree.size() / 16: _palms.append(_place(tree, i * 16))


static func _place(v: PackedFloat32Array, o: int) -> Transform3D:
	return Transform3D(Basis(Vector3(v[o], v[o + 4], v[o + 8]), Vector3(v[o + 1], v[o + 5], v[o + 9]), Vector3(v[o + 2], v[o + 6], v[o + 10])), Vector3(v[o + 3], v[o + 7], v[o + 11]))


static func _copies(mesh: Mesh, n: int) -> MultiMesh:
	var mm := MultiMesh.new()
	mm.transform_format = MultiMesh.TRANSFORM_3D
	mm.use_custom_data = true
	mm.mesh = mesh
	mm.instance_count = n
	return mm


func _show(mm: MultiMesh) -> MultiMeshInstance3D:
	var node := MultiMeshInstance3D.new()
	node.multimesh = mm
	node.material_override = material
	node.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(node)
	return node


## Где висит плод.
func spot(id: int, k: int) -> Vector3:
	return _bush[id] * _spots[k]


func _hang(id: int, k: int, much: float) -> void:
	var h: Array = _home[id]
	var turn := Basis.from_euler(Vector3(0.35 * sin(k * 2.1), k * 1.7 + _seed[id] * 6.0, 0.35 * cos(k * 1.3)))
	h[0].set_instance_transform(h[1] + k, Transform3D(turn.scaled(Vector3.ONE * much * (0.92 + 0.25 * fposmod(_seed[id] * 11.0 + k * 0.61, 1.0))), spot(id, k)))


## Ближайший куст со спелыми плодами, до плода не дальше `reach`: {id, at, left, root} или пусто.
func near(at: Vector3, reach: float) -> Dictionary:
	var best := reach
	var out := {}
	for id in _bush.size():
		if left[id] == 0 or _bush[id].origin.distance_squared_to(at) > (reach + 2.0) * (reach + 2.0): continue
		# едят снизу: первым уходит самый низкий из оставшихся
		var p := spot(id, _full[id] - left[id])
		if p.distance_to(at) < best:
			best = p.distance_to(at)
			out = {id = id, at = p, left = left[id], root = _bush[id].origin}
	return out


## Один плод исчез с куста: его съели.
func pick(id: int) -> bool:
	if id < 0 or id >= left.size() or left[id] == 0: return false
	put(id, left[id] - 1)
	shed.emit(_bush[id].origin + Vector3.UP * 0.8 * _bush[id].basis.y.length(), Vector3.ZERO, 5, 0.6)
	return true


func put(id: int, n: int) -> void:
	if id < 0 or id >= left.size(): return
	n = clampi(n, 0, _full[id])
	if n == left[id]: return
	left[id] = n
	var gone := _full[id] - n
	for k in _full[id]: _hang(id, k, float(k >= gone))
	_young = _young.filter(func(y: Array) -> bool: return y[0] != id)
	if n < _full[id]:
		if id not in _clock: _clock[id] = GROW
	else: _clock.erase(id)
	changed.emit(id, n)


## Сколько на кусте осталось еды, от 0 до 1: это решает хозяин игры, а здесь видно. Больше этого куст не отрастит.
func serve(at: Vector3, much: float) -> void:
	for id in _bush.size():
		if Vector2(_bush[id].origin.x - at.x, _bush[id].origin.z - at.z).length() < 0.3:
			var n := ceili(_full[id] * much)
			var less := n < _cap[id]
			_cap[id] = n
			if n < left[id]: put(id, n)
			elif n > left[id] and not less: _clock[id] = minf(_clock.get(id, 1.0), 1.0)
			return


## Удар по кусту или пальме. Зерно от номера и остатка, поэтому у всех игроков падает одинаково.
func knock(at: Vector3, force: float) -> void:
	for id in _bush.size():
		var o := _bush[id].origin
		var size := _bush[id].basis.y.length()
		if Vector2(o.x - at.x, o.z - at.z).length() > 0.95 * size + 0.25 or absf(at.y - o.y) > 2.0: continue
		var rng := RandomNumberGenerator.new()
		rng.seed = id * 97 + left[id]
		for n in mini(left[id], 1 + int(rng.randf() * (0.6 + 2.2 * force))):
			var p := spot(id, _full[id] - left[id])
			put(id, left[id] - 1)
			var out := Vector3(p.x - o.x, 0, p.z - o.z).normalized()
			drop(p, out * rng.randf_range(0.5, 1.5) + Vector3(rng.randf_range(-0.5, 0.5), rng.randf_range(0.3, 1.3), rng.randf_range(-0.5, 0.5)), 0)
	for i in _palms.size():
		var o := _palms[i].origin
		if Vector2(o.x - at.x, o.z - at.z).length() > 1.25 or at.y - o.y < 0.15: continue
		var was: Array = _nuts.get(i, [0, 0.0])
		if was[0] > 0 and _time > was[1]: was = [0, 0.0]
		var rng := RandomNumberGenerator.new()
		rng.seed = i * 131 + was[0]
		var n := mini(3 - was[0], 1 + int(rng.randf() * (0.4 + 2.0 * force)))
		_nuts[i] = [was[0] + n, _time + 150.0]
		for k in n:
			var a := rng.randf() * TAU
			drop(_palms[i] * Vector3(1.5 + 0.2 * cos(a), 5.95, 0.2 * sin(a)), Vector3(cos(a), 0, sin(a)) * rng.randf_range(0.2, 0.9), 1)


## Плод летит на землю. `sort`: 0 рыжий, 1 кокос.
func drop(at: Vector3, v: Vector3, sort: int) -> void:
	var busy := _loose.filter(func(f: Dictionary) -> bool: return f.sort == sort).map(func(f: Dictionary) -> int: return f.slot)
	var slot := 0
	while slot in busy: slot += 1
	if slot >= LOOSE: return
	_loose.append({sort = sort, slot = slot, at = at, v = v, turn = Basis.IDENTITY, age = 0.0, still = false, r = 0.068 if sort == 0 else 0.095})


## Ближайший плод на земле: {slot, sort, at} или пусто.
func fallen(at: Vector3, reach: float) -> Dictionary:
	var out := {}
	for f in _loose:
		if f.age > 0.4 and f.at.distance_to(at) < reach:
			reach = f.at.distance_to(at)
			out = {slot = f.slot, sort = f.sort, at = f.at}
	return out


func take(slot: int, sort: int) -> bool:
	for f in _loose:
		if f.slot == slot and f.sort == sort:
			_lay(f, 0.0)
			_loose.erase(f)
			return true
	return false


func _lay(f: Dictionary, much: float) -> void:
	_pool[f.sort].set_instance_transform(f.slot, Transform3D((f.turn as Basis).scaled(Vector3.ONE * much), f.at))


func _process(dt: float) -> void:
	dt = minf(dt, 0.05)
	_time += dt
	for id: int in _clock.keys():
		_clock[id] -= dt
		if _clock[id] > 0.0: continue
		if left[id] >= _cap[id]:
			_clock.erase(id)
			continue
		left[id] += 1
		_young.append([id, _full[id] - left[id], 0.0])
		if left[id] < _cap[id]: _clock[id] = GROW * (0.8 + 0.4 * _seed[id])
		else: _clock.erase(id)
		changed.emit(id, left[id])
	for y in _young:
		y[2] += dt / SWELL
		_hang(y[0], y[1], smoothstep(0.0, 1.0, y[2]))
	_young = _young.filter(func(y: Array) -> bool: return y[2] < 1.0)
	for f: Dictionary in _loose.duplicate():
		f.age += dt
		if f.age > LIE:
			_lay(f, 0.0)
			_loose.erase(f)
			continue
		if not f.still: _roll(f, dt)
		elif f.age < LIE - 1.5: continue
		_lay(f, smoothstep(LIE, LIE - 1.5, f.age))


## Падает, подпрыгивает и катится под уклон, пока трение его не остановит. В воде плавает.
func _roll(f: Dictionary, dt: float) -> void:
	var v: Vector3 = f.v
	var p: Vector3 = f.at
	v.y -= 9.8 * dt
	p += v * dt
	var ground: float = Land.height(p.x, p.z) + f.r * 0.9
	var top: float = Land.water() + f.r * 0.25
	if ground < top and p.y < top:
		p.y = lerpf(p.y, top, minf(1.0, dt * 8.0))
		v = Vector3(v.x, 0, v.z) * exp(-dt * 1.5)
		f.still = v.length() < 0.03
	elif p.y < ground:
		p.y = ground
		var e := 0.12
		var n := Vector3(Land.height(p.x - e, p.z) - Land.height(p.x + e, p.z), 2.0 * e, Land.height(p.x, p.z - e) - Land.height(p.x, p.z + e)).normalized()
		var into := v.dot(n)
		v -= n * into * (1.35 if into < -1.2 else 1.0)
		# в траве катится недалеко
		var drag := lerpf(1.1, 2.6, Land.grass(p.x, p.z))
		v = v.move_toward(Vector3.ZERO, drag * dt)
		f.still = v.length() < 0.06 and f.age > 0.5
	var side := Vector3(v.z, 0, -v.x)
	if side.length() > 0.02:
		f.turn = Basis(side.normalized(), side.length() * dt / f.r) * (f.turn as Basis)
	f.v = v
	f.at = p
