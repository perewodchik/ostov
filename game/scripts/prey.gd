class_name Prey
extends Node3D
# Добыча: рыба в лагуне и соседи, которых можно унести. В полёте держишь левую кнопку, зверь тянет лапы вниз и хватает того,
# над кем пролетел. Нажал ещё раз, выпустил. Сел с рыбой, съел её. Пойманный сосед вырывается пробелом.
# Рыба у каждого игрока своя, а что у кого в лапах, говорит сеть.

## Сколько рыбы и где она водится: лагуна, река, озеро под водопадом, мангры.
const FISH := 16
const WATERS := [[Rect2(-45, -45, 75, 75), FISH], [Rect2(40, 24, 84, 72), 7], [Rect2(138, 16, 20, 20), 3], [Rect2(-10, 84, 52, 44), 5]]
enum { NONE, CATCH, PLAYER, FREE = 6 }

var main: Node3D
## Что в лапах у меня.
var what := NONE
## Кого несу я или кто несёт меня: друг в друга мы не упираемся.
var partner: CreatureView = null
var eaten := 0
var _reach := false
var _fish: Array[Dictionary] = []
var _hold := {} # камень соседа -> [что держит, его рыба]
var _mine: MeshInstance3D # рыба в моих лапах
var _eat := -1.0
var _heavy := 0.0
var _body: ArrayMesh
var _wake := 0.0
var _flop_in := 0.0 # через сколько рыба в лапах дёрнется опять


func _ready() -> void:
	_body = _shape()
	_fill()
	main.net.hold_came.connect(_told)
	main.net.player_gone.connect(func(slot: int) -> void: _told(slot, NONE))
	main.net.left.connect(func(_why: String) -> void: release())
	main.walk.broke.connect(func() -> void:
		partner = null
		main.net.hold(FREE))
	main.walk.flew.connect(func(on: bool) -> void:
		if not on: _sat())
	main.strikes.snapped.connect(_bitten)


## Есть ли чем хватать.
func able() -> bool:
	return main.mine.body.talons().is_finite()


func press(on: bool) -> void:
	if on and what != NONE:
		release()
		return
	_reach = on


func claws(v: CreatureView) -> Vector3:
	return v.global_transform * v.body.talons()


func release() -> void:
	_reach = false
	if what == NONE:
		return
	if what >= PLAYER and main.far.get(what - PLAYER):
		main.far[what - PLAYER].pin = Vector3.INF
	if _mine:
		# упала обратно в воду или на песок
		var at := _mine.global_position
		if Land.height(at.x, at.z) < Land.water():
			_splash(at, 0.4)
		_mine.queue_free()
		_mine = null
	what = NONE
	partner = null
	main.walk.load = 0.0
	main.net.hold(NONE)


func _process(dt: float) -> void:
	var walk: Walk = main.walk
	_swim(dt)
	_heavy -= dt
	if not walk.on:
		if what: release()
		_reach = false
	if not walk.fly and what == NONE:
		_reach = false
	walk.reaching = walk.fly and _reach
	main.mine.body.set_reach(walk.fly and (_reach or what != NONE))
	if walk.fly and _reach and what == NONE:
		_grab(dt)
	if _mine:
		_carry(_mine, main.mine)
	_flop_in -= dt
	if _flop_in <= 0.0:
		_flop_in = randf_range(0.7, 1.9)
		if _mine: Sounds.flop(_mine.global_position, randf_range(0.2, 0.7))
		for slot: int in _hold:
			if _hold[slot][1]: Sounds.flop(_hold[slot][1].global_position, randf_range(0.2, 0.7))
	if what >= PLAYER:
		var f: FarWalk = main.far.get(what - PLAYER)
		if f == null or f.home:
			release()
		else:
			f.pin = _ease(f, _under(main.mine, f.view), dt)
	for slot: int in _hold:
		var h: Array = _hold[slot]
		if slot not in main.far:
			continue
		if h[1]: _carry(h[1], main.views[slot])
		if h[0] >= PLAYER and h[0] < FREE and main.far.get(h[0] - PLAYER):
			main.far[h[0] - PLAYER].pin = _ease(main.far[h[0] - PLAYER], _under(main.views[slot], main.views[h[0] - PLAYER]), dt)
	if _eat > 0.0:
		_eat -= dt
		if _eat <= 0.0 and what == CATCH: _swallow()


## Всплеск, который видно и слышно.
func _splash(at: Vector3, power: float) -> void:
	at.y = Land.water()
	main.shore.traces.hit(at, Vector3.UP, power, 1)
	main.sounds.hit(at, "water", power * 0.6)


## Рыба прыгнула сама: брызги те же, а звук лёгкий.
func _leap(at: Vector3, power: float) -> void:
	at.y = Land.water()
	main.shore.traces.hit(at, Vector3.UP, power, 1)
	Sounds.plop(at, power)


## Схваченный подтягивается к лапам за четверть секунды, а не прыгает в них.
func _ease(f: FarWalk, to: Vector3, dt: float) -> Vector3:
	if not f.pin.is_finite(): f.snug = 0.0
	f.snug = minf(f.snug + dt * 4.0, 1.0)
	return f.view.position.lerp(to, smoothstep(0.0, 1.0, f.snug))


func _under(by: CreatureView, v: CreatureView) -> Vector3:
	var at := claws(by) - Vector3.UP * v.body.frame().z * 0.95
	at.y = maxf(at.y, Land.height(at.x, at.z))
	return at


func _grab(dt: float) -> void:
	var at := claws(main.mine)
	_wake -= dt
	if at.y < Land.water() + 0.12 and Land.height(at.x, at.z) < Land.water() and _wake <= 0.0:
		# лапы чертят по воде
		_wake = 0.09
		main.shore.traces.hit(Vector3(at.x, Land.water(), at.z), main.walk.velocity.normalized(), 0.18, 1)
	main.walk.lure = Vector3.INF
	var wide: float = 0.55 + 0.35 * main.mine.body.frame().z
	for slot: int in main.far:
		var f: FarWalk = main.far[slot]
		if f.home or f.pin.is_finite():
			continue
		var size := f.view.body.frame()
		var back := f.view.position + Vector3.UP * size.z
		if Vector2(back.x - at.x, back.z - at.z).length() > wide + size.x * 0.6 or absf(back.y - at.y) > 0.5 + 0.4 * size.z:
			continue
		main.walk.hull.shape(main.mine.body)
		var ratio: float = f.hull.kilos / maxf(main.walk.hull.kilos * lerpf(0.6, 2.8, main.mine.body.wings()), 1.0)
		if ratio > 1.0:
			if _heavy <= 0.0: main.hud.tell("Не поднять: слишком тяжёлый")
			_heavy = 3.0
			continue
		what = PLAYER + slot
		partner = f.view
		main.walk.load = ratio
		main.net.hold(what)
		main.camera.bump(3.0)
		Sounds.snatch(f.view.position + Vector3.UP * size.z)
		Sounds.cry(f.view, Sounds.FEAR)
		return
	for f in _fish:
		if f.gone > 0.0:
			continue
		var p: Vector3 = f.node.position
		if Vector2(p.x - at.x, p.z - at.z).length() < wide + 0.25 and absf(p.y - at.y) < 0.75:
			f.gone = 25.0
			f.node.visible = false
			_mine = _new_fish(f.size, f.tint)
			what = CATCH
			main.net.hold(CATCH)
			_splash(p, 0.8)
			Sounds.flop(p)
			main.camera.bump(2.0)
			main.hud.tell("Рыба поймана! Сядь, чтобы съесть")
			return
		if Vector2(p.x - at.x, p.z - at.z).length() < 2.4 and at.y - p.y < 2.0:
			main.walk.lure = p


## Сел: с соседом отпускает, рыбу ест.
func _sat() -> void:
	_reach = false
	if what >= PLAYER:
		release()
	elif what == CATCH:
		_eat = 0.9
		main.strikes.press(true, true)
		main.strikes.press(false, true)


func _swallow() -> void:
	eaten += 1
	Sounds.eat(main.mine)
	main.shore.traces.burst(claws(main.mine) + Vector3.UP * 0.1, Vector3.UP, 7, 0.10, Color(0.75, 0.80, 0.84, 0.8))
	main.hud.tell("Рыба съедена. Всего: %d" % eaten)
	what = NONE
	_eat = -1.0
	if _mine:
		_mine.queue_free()
		_mine = null
	main.net.hold(NONE)


## Рот сомкнулся: в воде мог поймать рыбу и без крыльев.
func _bitten(v: CreatureView, at: Vector3, _power: float, how: int) -> void:
	if v != main.mine or how == 6:
		return
	if what == CATCH and not main.walk.fly:
		_swallow()
		return
	for f in _fish:
		if f.gone <= 0.0 and f.node.position.distance_to(at) < 0.45 + 0.2 * v.body.frame().z:
			f.gone = 25.0
			f.node.visible = false
			eaten += 1
			_splash(at, 0.7)
			Sounds.eat(main.mine)
			main.hud.tell("Рыба поймана. Всего: %d" % eaten)
			return


func _told(slot: int, now: int) -> void:
	var was: Array = _hold.get(slot, [NONE, null])
	if was[1]: was[1].queue_free()
	if was[0] >= PLAYER and was[0] < FREE:
		if main.far.get(was[0] - PLAYER): main.far[was[0] - PLAYER].pin = Vector3.INF
		if was[0] - PLAYER == main.net.slot and main.walk.carrier.is_valid():
			main.walk.drop()
			partner = null
	_hold.erase(slot)
	if now == FREE:
		# тот, кого я несу, вырвался
		if what == PLAYER + slot: release()
		for other: int in _hold.keys():
			if _hold[other][0] == PLAYER + slot: _told(other, NONE)
		return
	var v: CreatureView = main.views.get(slot)
	if v: v.body.set_reach(now != NONE)
	if now == NONE or v == null:
		return
	_hold[slot] = [now, _new_fish(0.42, 0.5) if now == CATCH else null]
	if now == PLAYER + main.net.slot:
		if main.walk.on:
			release()
			partner = v
			main.walk.carrier = func() -> Vector3: return claws(v) if is_instance_valid(v) else Vector3.INF
			main.hud.tell("Тебя схватили! Жми пробел, чтобы вырваться")
			Sounds.snatch(main.walk.position + Vector3.UP * main.mine.body.frame().z)
			Sounds.cry(main.mine, Sounds.FEAR)
		else:
			main.net.hold(FREE)


func _carry(n: MeshInstance3D, by: CreatureView) -> void:
	n.position = claws(by) - Vector3.UP * 0.05
	n.rotation = Vector3(0, by.rotation.y + 0.5, 0.25 * sin(Time.get_ticks_msec() * 0.02))


func _fill() -> void:
	var rng := RandomNumberGenerator.new()
	rng.seed = 21
	for w: Array in WATERS: _settle(rng, w[0], w[1])


func _settle(rng: RandomNumberGenerator, where: Rect2, many: int) -> void:
	var full := _fish.size() + many
	for tries in 900:
		if _fish.size() >= full:
			break
		var at := Vector2(rng.randf_range(where.position.x, where.end.x), rng.randf_range(where.position.y, where.end.y))
		# в реке тесно: круги меньше
		var round_ := rng.randf_range(1.6, 3.4) if many == FISH else rng.randf_range(0.8, 1.6)
		var ok := true
		for k in 8:
			var p := at + Vector2.from_angle(TAU * k / 8.0) * round_
			var h := Land.height(p.x, p.y)
			ok = ok and h < Land.water() - 0.55 and h > Land.water() - 6.0
		for b: Dictionary in main.shore.boulders:
			var c: Vector3 = b.body.position
			ok = ok and Vector2(c.x, c.z).distance_to(at) > round_ + 3.5
		if ok:
			var f := {at = at, round = round_, turn = rng.randf() * TAU, pace = rng.randf_range(0.5, 1.0) * (1.0 if rng.randf() < 0.5 else -1.0), size = rng.randf_range(0.34, 0.60), tint = rng.randf(), gone = 0.0, leap = rng.randf_range(3.0, 24.0), up = -1.0, fear = 0.0}
			f.node = _new_fish(f.size, f.tint)
			_fish.append(f)


func _swim(dt: float) -> void:
	visible = main.shore.visible
	if not visible:
		return
	for f in _fish:
		if f.gone > 0.0:
			f.gone -= dt
			f.node.visible = f.gone <= 0.0
			continue
		f.leap -= dt
		if f.leap <= 0.0:
			f.leap = randf_range(9.0, 28.0)
			f.up = 0.0
			_leap(f.node.position, 0.25)
		# от того, кто идёт по воде рядом, удирает
		var near := 9.0
		for v: CreatureView in main.views.values():
			if v.position.y < Land.water(): near = minf(near, v.position.distance_to(f.node.position))
		f.fear = move_toward(f.fear, float(near < 3.0), dt * (4.0 if near < 3.0 else 0.5))
		f.turn += dt * f.pace * (1.0 + 2.2 * f.fear) / f.round
		var way := Vector2.from_angle(f.turn)
		var r: float = f.round * (1.0 + 0.25 * sin(f.turn * 3.0))
		var y: float = Land.water() - 0.17 - 0.10 * sin(f.turn * 2.0) - 0.25 * f.fear
		var tip := 0.0
		if f.up >= 0.0:
			f.up += dt / 0.75
			y += 0.85 * sin(PI * minf(f.up, 1.0))
			tip = -1.1 * cos(PI * minf(f.up, 1.0))
			if f.up >= 1.0:
				f.up = -1.0
				_leap(f.node.position, 0.4)
		f.node.position = Vector3(f.at.x + way.x * r, y, f.at.y + way.y * r)
		f.node.rotation = Vector3(tip, atan2(-way.y * f.pace, way.x * f.pace), 0)


func _new_fish(size: float, tint: float) -> MeshInstance3D:
	var n := MeshInstance3D.new()
	n.mesh = _body
	n.scale = Vector3.ONE * size
	n.set_instance_shader_parameter("own", tint)
	add_child(n)
	return n


## Рыба длиной метр носом вдоль z: веретено и хвост.
func _shape() -> ArrayMesh:
	var s := SurfaceTool.new()
	s.begin(Mesh.PRIMITIVE_TRIANGLES)
	const RINGS := 14
	const SIDES := 12
	for i in RINGS + 1:
		var t := i / float(RINGS)
		# от носа к хвосту: толще всего на трети, у хвоста тонкий стебель
		var high := 0.15 * pow(sin(PI * pow(t, 0.62)), 0.8) + 0.022 * t if t < 1.0 else 0.03
		for k in SIDES + 1:
			var a := TAU * k / SIDES
			s.set_uv(Vector2(t, 0.5 + 0.5 * cos(a)))
			s.add_vertex(Vector3(sin(a) * high * 0.52, cos(a) * high, 0.5 - t * 0.82))
	for i in RINGS:
		for k in SIDES:
			var a := i * (SIDES + 1) + k
			for v: int in [a, a + SIDES + 1, a + 1, a + 1, a + SIDES + 1, a + SIDES + 2]: s.add_index(v)
	# хвост и плавник на спине: плоские, видны с обеих сторон
	var n := (RINGS + 1) * (SIDES + 1)
	for p: Vector3 in [Vector3(0, 0, -0.29), Vector3(0, 0.17, -0.52), Vector3(0, 0, -0.42), Vector3(0, -0.17, -0.52), Vector3(0, 0.13, 0.20), Vector3(0, 0.24, -0.02), Vector3(0, 0.10, -0.12)]:
		s.set_uv(Vector2(0.97, 1.0))
		s.add_vertex(p)
	for v: int in [0, 1, 2, 0, 2, 3, 4, 5, 6]: s.add_index(n + v)
	s.generate_normals()
	var m := ShaderMaterial.new()
	m.shader = load("res://shaders/fish.gdshader")
	s.set_material(m)
	return s.commit()
