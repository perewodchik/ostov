class_name Birth
extends Node3D
# Дорога из редактора в мир. Новый зверь вылупляется из яйца в своём гнезде, а того, кто уже жил на берегу,
# игрок будит там, где оставил. После обморока он просыпается в гнезде. То же самое видит сосед по сети.
# Пока представление идёт (`busy`), зверь не слушается; любая клавиша обрывает его, и можно бежать.

enum { HATCH, QUICK, NEST, WAKE, SHED, SKIP }
const FILE := "user://gnezdo.cfg"
## Дальше этого места зверя соседям не показываем: гнёзда стоят тесно.
const CROWD := 3.5

## Что и когда происходит, с. Подъём и всё после него у тяжёлого тянется дольше.
const PLAYS := {
	HATCH: [[0.75, "stir", 0.45], [1.45, "stir", 0.8], [1.52, "crack", 0.25], [2.15, "stir", 1.0], [2.2, "crack", 0.6], [2.75, "crack", 1.0], [2.8, "stir", 0.7], [3.1, "open"],
		[3.16, "show"], [3.75, "eyes"], [3.95, "murmur"], [4.35, "rise"], [5.6, "shake"], [6.45, "glad"], [6.5, "free"]],
	QUICK: [[0.35, "stir", 0.8], [0.4, "crack", 0.55], [0.8, "crack", 1.0], [0.85, "stir", 0.6], [1.05, "open"], [1.1, "show"], [1.45, "eyes"], [1.7, "rise"], [2.65, "free"], [2.75, "shake"], [3.6, "glad"]],
	NEST: [[0.0, "lie"], [0.65, "eyes"], [1.0, "rise"], [2.0, "free"], [2.1, "shake"]],
	WAKE: [[0.0, "lie"], [0.1, "eyes"], [0.2, "rise"], [0.75, "free"]],
	SHED: [[0.0, "lie"], [0.15, "eyes"], [0.35, "rise"], [1.15, "free"], [1.2, "shake"]],
}

var main: Node3D
## Мой зверь ещё не слушается.
var busy := false
## Этот зверь уже жил на берегу.
var born := false
## Проверкам, которые не про рождение, представление мешает: зверь сразу стоит в гнезде.
var plain := false

var _bed := {} # где он спит, пока его лепят: at, yaw, cam
var _other := false # на стол взяли другого зверя, а не поправили этого
var _was := PackedByteArray() # каким он был на берегу в последний раз
var _shown := false # длинное представление за эту игру уже было
var _plays := {} # камень -> Play
var _eggs := {} # камень -> Egg, целое или уже скорлупа
var _swing := 0.0 # сколько ещё камере обходить зверя
var _check := 0 # через сколько шагов физики проверить, не в камне ли проснулся
var _held := false # зверя держим мы, а не робот


## Одно представление: своё или соседа.
class Play:
	var slot := 0
	var kind := HATCH
	var t := 0.0
	var next := 0
	var view: CreatureView
	var slow := 1.0
	var small := 1.0 # каким он был внутри яйца
	var seen := -1.0 # сколько секунд назад показался
	var up := -1.0 # и сколько встаёт


func _init() -> void:
	var args := OS.get_cmdline_user_args()
	plain = not args.is_empty() and not Array(args).any(func(a: String) -> bool: return a.begins_with("birth"))
	if args.is_empty(): _read()


func _ready() -> void:
	main.net.rise_came.connect(func(slot: int, m: Dictionary) -> void:
		if slot in main.far:
			m.who = slot
			main.far[slot].later(m))
	main.net.player_gone.connect(_forget)
	main.net.left.connect(func(_why: String) -> void: for s: int in _eggs.keys(): if s > 0: _forget(s))
	main.hud.herd.chosen.connect(func(_act: Callable) -> void: _other = true)
	if not plain: Egg.make(1.0, {}).free() # скорлупа начинает считаться заранее


# --- память

func _read() -> void:
	var c := ConfigFile.new()
	if c.load(FILE) == OK: born = c.get_value("zver", "zhil", false) is bool and c.get_value("zver", "zhil", false)


## Выходим из игры: завтра этот зверь проснётся в гнезде, а не вылупится заново.
func write() -> void:
	if plain: return
	var c := ConfigFile.new()
	c.set_value("zver", "zhil", born and not _is_new())
	c.save(FILE)


## Другой ли это зверь, а не тот, что уже бегал.
func _is_new() -> bool:
	return not born or _other and main.mine.body.bytes() != _was


# --- из редактора и обратно

## Как о нём сказать соседу, пока его лепят: 0 ещё в яйце, 4 спит, где оставили.
func desk() -> Array:
	return [_bed.at, _bed.yaw, 4] if _bed and not plain and not _is_new() else [main.mine.home, 0.0, 0]


func go_out() -> void:
	var walk: Walk = main.walk
	var fresh := _is_new()
	var bed := _bed if _bed and not fresh else {at = main.mine.home, yaw = 0.0, cam = 0.0, nest = true}
	if bed.get("nest", false): bed.at = main.mine.home
	if bed.at.distance_to(main.camera.global_position) > 25.0: main.shore.arrive(bed.at)
	_place(bed.at, bed.yaw, bed.cam)
	if plain: return
	var kind := (QUICK if _shown else HATCH) if fresh else SHED if main.mine.body.bytes() != _was else NEST if bed.get("nest", false) and _was.is_empty() else WAKE
	if kind in [WAKE, SHED]: _check = 3
	_begin(main.net.slot, kind)
	main.net.rise(kind)


func _place(at: Vector3, yaw: float, cam: float) -> void:
	main.walk.start(at, yaw)
	main.camera.start_chase(main.mine.body.frame(), cam, -main.mine.box().position.z)
	# камера сразу там же, а не летит через всю долину
	main.camera.target = main.walk.position + Vector3(0, main.mine.body.frame().z * 0.82, 0)
	main.camera.snap()


func go_in() -> void:
	var walk: Walk = main.walk
	if walk.steed: main.life.get_off()
	if busy and _plays[main.net.slot].seen < 0.0 and _plays[main.net.slot].kind <= QUICK:
		_forget(main.net.slot) # не успел вылупиться: в другой раз
	else:
		var y := _under(walk.position)
		var near := Vector2(walk.position.x - main.mine.home.x, walk.position.z - main.mine.home.z).length() < 1.5
		_bed = {at = Vector3(walk.position.x, y, walk.position.z), yaw = walk.yaw, cam = main.camera.yaw - PI, nest = near}
		if main.life.faint > 0.0 or not _dry(_bed.at): _bed = {at = main.mine.home, yaw = 0.0, cam = 0.0, nest = true}
		_was = main.mine.body.bytes()
		_other = false
	_drop(main.net.slot)
	_calm(main.mine)


## Очнулся после обморока: лежит в своём гнезде и встаёт.
func wake() -> void:
	if main.mine.home.distance_to(main.camera.global_position) > 25.0: main.shore.arrive(main.mine.home)
	_place(main.mine.home, 0.0, 0.0)
	main.hud.dusk(0.5)
	if plain: return
	_begin(main.net.slot, NEST)
	main.net.rise(NEST)


## Вошёл в чужую игру прямо с берега. Если стоит там же, где хозяин, идёт в своё гнездо.
func moved_in(slot: int) -> void:
	if plain or slot == 0: return
	if main.walk.on:
		if Vector2(main.walk.position.x, main.walk.position.z).length() < CROWD: wake()


## Земля или камень под этим местом.
func _under(p: Vector3) -> float:
	var q := PhysicsRayQueryParameters3D.create(p + Vector3.UP * 0.6, p + Vector3.DOWN * 40.0, 1)
	q.exclude = [main.walk.get_rid()]
	var hit := get_world_3d().direct_space_state.intersect_ray(q)
	return maxf(Land.height(p.x, p.z), hit.position.y if hit else -99.0)


## Не заснёт ли он тут под водой.
func _dry(p: Vector3) -> bool:
	return Land.water() - p.y < clampf(main.mine.body.frame().y * 0.5, 0.1, 0.8)


## Перелепленный бывает больше прежнего: если вокруг тесно, проснётся рядом или в гнезде.
func _physics_process(_dt: float) -> void:
	if _check <= 0: return
	_check -= 1
	if _check > 0: return
	var walk: Walk = main.walk
	if not busy or not walk.on: return
	var space := get_world_3d().direct_space_state
	var from := walk.position
	var h := walk.hull
	h.shape(main.mine.body)
	h.slim = 1.0
	h.yaw = walk.yaw
	for i in 40:
		var out := Vector2.from_angle(i * 2.4) * 0.55 * sqrt(float(i))
		var p := Vector3(from.x + out.x, 0, from.z + out.y)
		p.y = _under(Vector3(p.x, from.y + 0.3, p.z))
		h.at = p
		if absf(p.y - from.y) < 1.2 and _dry(p) and h._depth(space, Vector3.UP * 0.05, 0.0) < 0.02:
			if i > 0: _place(p, walk.yaw, main.camera.yaw - PI)
			return
	_place(main.mine.home, 0.0, 0.0)


# --- представление

func _begin(slot: int, kind: int) -> void:
	var v: CreatureView = main.views[slot]
	var p := Play.new()
	p.slot = slot
	p.kind = kind
	p.view = v
	var kilos := maxf(v.body.measures().z, 10.0)
	p.slow = clampf(pow(kilos / 150.0, 0.10), 0.85, 1.3)
	_drop(slot)
	_plays[slot] = p
	var mine: bool = v == main.mine
	var at: Vector3 = main.walk.position if mine else v.position
	var yaw: float = main.walk.yaw if mine else v.rotation.y
	if kind <= QUICK:
		var e := _egg(slot)
		if e == null or e._age >= 0.0: e = _lay_egg(slot)
		e.kilos = kilos
		v.visible = false
		at = v.home
		yaw = 0.0
	# лёг и заснул ещё до того, как его увидят, а в яйце сидит, поджав лапы и уткнувшись носом в грудь
	if kind <= QUICK: v.body.set_pose(0.55, 0.12, 0.0, 0.0, 1.0, 0.0)
	else: v.body.set_pose(0.0, 0.0, 1.0, 0.0, 0.0, 0.0)
	v.body.set_sleep(1.0)
	v.body.rouse(at, yaw, Vector3.ZERO)
	for i in 30: v.stride(0.06, at, yaw, Vector3.ZERO, false)
	if kind <= QUICK:
		p.small = _fit(v, _eggs[slot]._size)
		v.scale = Vector3.ONE * p.small
	if mine:
		busy = true
		if main.walk.puppet == null:
			main.walk.puppet = Vector4.ZERO
			_held = true
		if kind <= QUICK:
			_shown = true
			_stage(0.0, kind)
		main.camera.snap()


## Яйцо растёт вместе со зверем: по длине и по весу.
static func egg_size(v: CreatureView) -> float:
	var b := v.box().size
	return clampf(maxf(0.40 * b.z + 0.20 * b.x, 1.15 * pow(maxf(v.body.measures().z, 1.0) / 257.0, 1.0 / 3.0)), 0.55, 2.2)


## Яйцо или скорлупа на этом месте, если ещё не ушла в песок.
func _egg(slot: int) -> Egg:
	if slot in _eggs and not is_instance_valid(_eggs[slot]): _eggs.erase(slot)
	return _eggs.get(slot)


func _lay_egg(slot: int) -> Egg:
	if _egg(slot): _egg(slot).queue_free()
	var v: CreatureView = main.views[slot]
	var e := Egg.make(egg_size(v), v.body.hide(), slot + hash(v.body.bytes().slice(0, 40)))
	add_child(e)
	e.position = v.home
	_eggs[slot] = e
	return e


## Во сколько раз свернувшийся зверь меньше настоящего, чтобы поместиться в скорлупе.
func _fit(v: CreatureView, egg: float) -> float:
	var all := v.footing()
	var mid := Vector2.ZERO
	for i in range(9, 19): mid += Vector2(all[i].x, all[i].z) / 10.0
	var far := 0.05
	for i in range(9, 19): far = maxf(far, mid.distance_to(Vector2(all[i].x, all[i].z)) + all[i].w)
	return clampf(egg * 0.55 / far, 0.50, 1.0)


func _process(dt: float) -> void:
	if plain: return
	visible = main.shore.visible
	_neighbours()
	# ушёл от гнезда: скорлупа тихо уходит в песок
	var mine := _egg(main.net.slot)
	if mine and mine.settled and mine._sweep < 0.0 and main.walk.on and main.walk.position.distance_to(mine.position) > 16.0: mine.sweep(5.0)
	for slot: int in _plays.keys(): _run(_plays[slot], minf(dt, 0.1))
	if _swing > 0.0: _around(minf(dt, 0.05))


func _run(p: Play, dt: float) -> void:
	if not is_instance_valid(p.view):
		_plays.erase(p.slot)
		return
	p.t += dt
	var play: Array = PLAYS[p.kind]
	var late := 0.0 # подъём тяжёлого длиннее, и всё после него позже
	for e: Array in play:
		if e[1] == "rise": late = e[0]
	while p.next < play.size():
		var e: Array = play[p.next]
		if p.t < (e[0] if e[0] <= late else late + (e[0] - late) * p.slow): break
		p.next += 1
		_act(p, e[1], e[2] if e.size() > 2 else 0.0)
		if p.slot not in _plays: return
	if p.seen >= 0.0:
		p.seen += dt
		if p.up >= 0.0: p.up += dt
		# в яйце он был тесно свёрнут: сперва расправляется, а встав, распушается до своего роста
		var k := 0.45 * smoothstep(0.0, 0.7, p.seen) + 0.55 * smoothstep(0.0, 1.15 * p.slow, p.up)
		p.view.scale = Vector3.ONE * lerpf(p.small, 1.0, k)
	if p.view == main.mine and busy: _stage(p.t, p.kind)
	if p.next >= play.size() and p.up > 1.4 * p.slow:
		p.view.scale = Vector3.ONE
		_plays.erase(p.slot)


func _act(p: Play, what: String, much: float) -> void:
	var v := p.view
	var mine: bool = v == main.mine
	var e := _egg(p.slot) if p.kind <= QUICK else null
	match what:
		"stir":
			if e:
				e.stir(much, Vector3(sin(p.next * 2.1), 0, cos(p.next * 2.1)))
				Sounds.straw(v.home, 0.35 * much)
		"crack": if e: e.crack(much)
		"open": if e: e.open(Vector3(0.12, 0, 1), 1.0)
		"show":
			v.visible = true
			p.seen = 0.0
			main.shore.traces.burst(v.home + Vector3.UP * 0.25, Vector3.UP * 0.5, 10, 0.05, Color(0.80, 0.70, 0.48, 0.55))
		"lie": p.seen = 0.0
		"eyes":
			v.body.set_sleep(0.0)
			v.wince()
		"murmur": Sounds.cry(v, Sounds.MURMUR)
		"rise":
			p.up = 0.0
			v.body.set_pose(0.0, 0.0, 0.0, 0.0, 0.0, 0.0)
			Sounds.straw(v.position, 0.7)
			if mine and p.kind <= QUICK: _swing = 1.0
		"shake":
			if mine and main.walk.speed > 0.4 or not mine and p.slot in main.far and main.far[p.slot].pace > 0.4: return
			v.body.gesture(3)
			Sounds.shake(v)
			var f := v.body.frame()
			var cover: Color = v.body.hide().back
			for i in 8:
				var a := i * TAU / 8.0
				main.shore.traces.burst(v.position + Vector3(sin(a) * f.x * 0.8, f.z * 0.6, cos(a) * f.x * 0.8), Vector3(sin(a), 0.7, cos(a)), 2, 0.022, cover.lerp(Color(0.86, 0.80, 0.66, 0.5), 0.8))
		"glad": if not mine or main.walk.speed < 0.4: Sounds.cry(v, Sounds.GLAD)
		"free":
			if mine: _free()


## Дальше бежит сам игрок.
func _free() -> void:
	busy = false
	if not born or _other: born = true
	_other = false
	_was = main.mine.body.bytes()
	if _held and main.walk.puppet is Vector4: main.walk.puppet = null
	_held = false
	main.hud.greet()


## Не хочет смотреть: всё недостающее случается сразу.
func skip() -> void:
	if not busy: return
	var p: Play = _plays[main.net.slot]
	var play: Array = PLAYS[p.kind]
	while p.next < play.size():
		var e: Array = play[p.next]
		p.next += 1
		if e[1] in ["open", "show", "lie", "eyes", "rise", "free"]: _act(p, e[1], 0.0)
	main.net.rise(SKIP)


## Сосед появляется: пришла его весть.
func far_rise(m: Dictionary) -> void:
	var slot: int = m.who
	if plain or slot not in main.views or main.views[slot] == main.mine or not main.walk.on: return
	if m.rise == SKIP:
		if slot in _plays:
			var p: Play = _plays[slot]
			var play: Array = PLAYS[p.kind]
			while p.next < play.size():
				var e: Array = play[p.next]
				p.next += 1
				if e[1] in ["open", "show", "lie", "eyes", "rise"]: _act(p, e[1], 0.0)
	else:
		_begin(slot, m.rise)


## Чем занят сосед, пока его не видно за делом: в яйце или спит, где оставили.
func _neighbours() -> void:
	for slot: int in main.views:
		var v: CreatureView = main.views[slot]
		if v == main.mine or slot in _plays: continue
		var f: FarWalk = main.far.get(slot)
		var outdoors: bool = main.walk.on
		if f: f.outdoors = outdoors
		var egg: bool = outdoors and (f == null or f.home and not f.abed)
		var lies: bool = outdoors and f != null and f.abed
		if lies != v.get_meta("abed", false):
			v.set_meta("abed", lies)
			v.body.set_pose(0.0, 0.0, float(lies), 0.0, 0.0, 0.0)
			v.body.set_sleep(float(lies))
		if not outdoors: continue
		var e := _egg(slot)
		if egg:
			if v.body.settled() and (e == null or e._age >= 0.0): e = _lay_egg(slot)
			elif e and v.get_meta("rev", 0) != v.body.bytes().size() + hash(v.body.hide()):
				v.set_meta("rev", v.body.bytes().size() + hash(v.body.hide()))
				e.resize(egg_size(v))
				e.dress(v.body.hide())
		elif e and e._age < 0.0:
			# вышел, а весть о рождении не дошла
			_forget(slot)
		v.visible = not egg


# --- камера

## Игрок тронул мышь: дальше он смотрит сам.
func look_away() -> void:
	_swing = 0.0


## Пока он в яйце, смотрим на яйцо спереди и чуть снизу, а за спину заходим, когда встал.
func _stage(t: float, kind: int) -> void:
	if kind > QUICK: return
	var c: Orbit = main.camera
	var egg: float = _eggs[main.net.slot]._size
	var size: Vector3 = main.mine.body.frame()
	var p: Play = _plays[main.net.slot]
	var k := smoothstep(0.0, 1.6, p.up)
	c._idle = 0.0
	c._rest = 0.0
	c.target = main.mine.home + Vector3(0, lerpf(lerpf(egg * 0.46, size.z * p.small * 0.35, smoothstep(0.0, 0.9, p.seen)), size.z * 0.72, k), 0)
	if _swing > 0.0: return
	var near := t / (3.1 if kind == HATCH else 1.05)
	# к новорождённому подъезжаем ближе и заглядываем через траву сверху
	var out := smoothstep(0.0, 0.9, p.seen)
	c.yaw = 0.62 - 0.16 * smoothstep(0.0, 1.3, near)
	c.pitch = lerpf(0.17, 0.30, out)
	c.dist = 1.1 + egg * lerpf(1.75, 1.40, smoothstep(0.0, 1.0, near)) - 0.32 * egg * out


## Обходит зверя и встаёт за спиной. Тронул мышь, дальше ведёт сам.
func _around(dt: float) -> void:
	var c: Orbit = main.camera
	if not main.walk.on:
		_swing = 0.0
		return
	c._rest = 0.0
	var slow: float = _plays[main.net.slot].slow if main.net.slot in _plays else 1.0
	var was := 1.0 - _swing
	_swing = maxf(_swing - dt / (2.3 * slow), 0.0)
	var now := 1.0 - _swing
	var a := smoothstep(0.0, 1.0, was)
	var b := smoothstep(0.0, 1.0, now)
	var part := (b - a) / maxf(1.0 - a, 0.001)
	var size: Vector3 = main.mine.body.frame()
	var tail: float = -main.mine.box().position.z
	var long := tail - size.z * 0.6
	c.yaw += angle_difference(c.yaw, main.walk.yaw + PI - 0.001) * part
	c.pitch = lerpf(c.pitch, 0.13 + 0.26 * smoothstep(0.0, 1.1, long), part)
	c.dist = lerpf(c.dist, clampf(maxf(1.18 + size.z * 1.55, tail + 1.9), 1.9, 6.8), part)


# --- убрать

## Представление прервано: зверь снова обычного роста и на лапах.
func _drop(slot: int) -> void:
	if slot not in _plays: return
	var v: CreatureView = _plays[slot].view
	_plays.erase(slot)
	if is_instance_valid(v):
		v.scale = Vector3.ONE
		_calm(v)
	if slot == main.net.slot:
		if _held and main.walk.puppet is Vector4: main.walk.puppet = null
		_held = false
		busy = false
		_swing = 0.0


func _calm(v: CreatureView) -> void:
	v.scale = Vector3.ONE
	v.visible = true
	v.body.set_pose(0.0, 0.0, 0.0, 0.0, 0.0, 0.0)
	v.body.set_sleep(0.0)


func _forget(slot: int) -> void:
	_drop(slot)
	if _egg(slot): _egg(slot).queue_free()
	_eggs.erase(slot)
