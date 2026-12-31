class_name Life
extends Node3D
# Дикие звери на берегу. Ум считает Rust (crates/life) у хозяина игры или у того, кто играет один.
# Сюда приходит снимок десять раз в секунду и случаи: кто крикнул, ударил, съел. Показываем их одинаково,
# свой это мир или хозяйский: чуть позже, зато плавно.

const STEP := 0.05
const SHOT := 0.1
## Насколько показанное отстаёт от последнего снимка, с.
const LATE := 0.15
const FOLK := 14
const HEAD := 17
const EACH := 20
const REACH := 14.0 # ближе этого зверь твёрдый
const FRIEND := 15
enum { STAND, WALK, GRAZE, DRINK, SLEEP, REST, ALERT, CURIOUS, FLEE, THREAT, FIGHT, FOLLOW, PLAY, FEAST, DOWN, STALK, LOST, RIDDEN }
enum { BERRY, FRUIT, SHELL, MEAT, BONE }
const DISHES := ["ягоды", "плод", "ракушка", "мясо", "кость"]
const SKOK := 3
const LONG := 1 # Тонконог
## К какой еде это относится у хозяина: растение, мясо, рыба, ракушка.
const SORT := [0, 0, 3, 1, 1]

## Как зовут зверя: по числу, которое у него одно на всю жизнь.
const NAMES := ["Кнопка", "Репей", "Шишка", "Уголёк", "Пуговка", "Кисель", "Пончик", "Буся", "Жук", "Тучка", "Сыч", "Ириска", "Кекс", "Бублик", "Мята", "Дымок",
	"Клёпа", "Финик", "Гвоздик", "Морошка", "Кисточка", "Чижик", "Лапша", "Персик", "Орешек", "Пряник", "Изюм", "Горошек", "Тыковка", "Бука", "Зефир", "Плюшка",
	"Тапок", "Вафля", "Соня", "Искра", "Галька", "Щепка", "Грибок", "Капля", "Фантик", "Брусника", "Хвостик", "Батон", "Клякса", "Пятка", "Компот", "Ватрушка",
	"Ёжик", "Нюша", "Рыжик", "Сухарик", "Тефтеля", "Умка", "Чудик", "Шорох", "Юла", "Ягодка", "Лоскут", "Мармелад", "Огурчик", "Сметана", "Топтыжка", "Фасолька"]
const COATS := ["", "белый", "чёрный", "золотой"]

## Моё здоровье, сытость и ноша изменились.
signal ailed
## Случай из жизни зверей, уже в тот миг, когда его видно.
signal happened(d: Dictionary)

var main: Node3D
## Номер -> зверь на экране.
var beasts := {}
## Номер -> что лежит: поля из `Food` и узел.
var foods := {}
var kinds: Array = Fauna.kinds()
## Здоровье, сытость, без сил ли и что несёт, по четыре числа на игрока.
var vitals := PackedFloat32Array([100, 100, 0, 0, 100, 100, 0, 0, 100, 100, 0, 0, 100, 100, 0, 0])
## В проверках, которые не про зверей, берег пустой.
var quiet := false
## Кого вижу перед собой, что можно съесть и кому отдать: для подсказок и клавиш.
var before: Beast = null
var tasty: Dictionary = {}
## Номер зверя -> {sign, left}: показал знак и ждёт, что я отвечу тем же.
var asks := {}
## Номер зверя -> сколько секунд ещё видно, что доверие изменилось.
var pulses := {}
## Детёныш, который идёт за мной к своим, и где их гнездо.
var led := -1
var led_to := Vector3.ZERO
## Сколько секунд мой зверь лежит без сил.
var faint := 0.0
## Съедено и угощено за игру: для проверок.
var tally := {}

var _wild: Fauna
var _tracks := {} # номер -> Track
var _clock := INF # насколько мои часы впереди хозяйских, с учётом дороги
var _lags := PackedFloat64Array()
var _time := 0.0 # свои часы: в записи ролика кадр длиннее секундомера
var _step_in := 0.0
var _shot_in := 0.0
var _rev := -1
var _late: Array[Array] = [] # [сколько ждать, случай]
var _close: Array[Array] = [] # [расстояние, зверь], по близости ко мне
var _hulls: Array[Hull] = []
var _bodies := {} # тело игрока -> острота: считается, когда тело сменилось
var _held := {} # камень -> [что, узел]
var _panel := LifeHud.new()
var _pad := {}
var _down := false # мой зверь лежит без сил
var _skip := 0
var _dead := {} # номер туши -> тело, которое ещё лежит целиком
var _heard := {} # о каких потерявшихся уже сказано
var _off := 0.0 # только что слез: снимок ещё старый
var _nested := false # гнёзда уже стоят


## Дорога зверя по снимкам.
class Track:
	var ts := PackedFloat64Array()
	var at: Array[PackedFloat32Array] = []
	var seen := 0.0 # когда последний раз был в снимке, по своим часам
	var now := PackedFloat32Array() # что показано
	var vel := Vector3.ZERO
	var hull := Hull.new()
	var shaped := false
	var grown := 0.0
	var gone := false
	var bite := randf_range(1.0, 9.0) # до следующей перемены: щиплет или поднял голову
	var up := false
	var hop := randf()

	func add(t: float, s: PackedFloat32Array) -> void:
		ts.append(t)
		at.append(s)
		if ts.size() > 12:
			ts.remove_at(0)
			at.pop_front()


func _ready() -> void:
	var args := OS.get_cmdline_user_args()
	quiet = not args.is_empty() and not Array(args).any(func(a: String) -> bool: return a.begins_with("fauna") or a.begins_with("diary"))
	_wild = Fauna.new()
	if not quiet:
		Beast.prepare()
	main.net.herd_came.connect(_take)
	main.net.larder_came.connect(func(rev: int, list: Array) -> void: _lay(rev, list))
	main.net.deed_came.connect(_soon)
	main.net.plea_came.connect(func(slot: int, p: Dictionary) -> void: _wild.plea(slot, p))
	main.net.arrived.connect(func(slot: int) -> void: if _wild.ready(): main.net.tell(_wild.larder(), slot))
	main.net.player_gone.connect(func(slot: int) -> void: if main.net.rules(): _wild.left(slot))
	main.net.joined.connect(func(slot: int) -> void: if slot > 0: _clear())
	main.net.left.connect(func(_why: String) -> void: _clear())
	_panel.life = self
	main.hud.add_child(_panel)


## Мир сменился: чужие часы, чужие звери.
func _clear() -> void:
	for id: int in beasts.keys(): _drop(id)
	for id: int in foods.keys(): _pick_up(id)
	_tracks.clear()
	_late.clear()
	asks.clear()
	pulses.clear()
	_clock = INF
	_lags.clear()
	_rev = -1
	_shot_in = 0.0
	if _down: _rise()


# --- что видно остальным скриптам

## Ближайшие ко мне дикие звери, не больше `n` и не дальше `far` метров.
func near(n: int, far: float) -> Array[Beast]:
	var out: Array[Beast] = []
	for c: Array in _close:
		if out.size() >= n or c[0] > far:
			break
		if is_instance_valid(c[1]): out.append(c[1])
	return out


func id_of(b: CreatureView) -> int:
	return b.get_meta("id", -1)


func is_friend(b: CreatureView) -> bool:
	return trust(b) >= FRIEND


## Как его зовут.
func name_of(b: CreatureView) -> String:
	return name_by(b.get_meta("own", Vector2i.ZERO))


static func name_by(own: Vector2i) -> String:
	return NAMES[(own.x * 7 + own.y) % NAMES.size()]


## Доверие зверя ко мне, 0..15.
func trust(b: CreatureView, slot := -1) -> int:
	var t: Track = _tracks.get(id_of(b))
	return int(t.now[13 + (main.net.slot if slot < 0 else slot)]) if t and t.now else 0


## Что он сейчас делает: число из списка выше.
func act_of(b: CreatureView) -> int:
	var t: Track = _tracks.get(id_of(b))
	return int(t.now[8]) if t and t.now else STAND


func kilos(b: CreatureView) -> float:
	var kin: Vector2i = b.get_meta("kin")
	return kinds[kin.x].kilos * (0.22 if kin.y else 1.0)


## Сколько в нём сил, 0..100.
func health(b: CreatureView) -> float:
	var t: Track = _tracks.get(id_of(b))
	return t.now[12] if t and t.now else 100.0


## На кого он смотрит: игрок 0..3, зверь 10 + номер.
func eye_of(b: CreatureView) -> int:
	var t: Track = _tracks.get(id_of(b))
	return int(t.now[9]) if t and t.now else 255


## Скорость по земле, м/с.
func pace(b: CreatureView) -> float:
	var t: Track = _tracks.get(id_of(b))
	return t.vel.length() if t else 0.0


func hulls() -> Array[Hull]:
	return _hulls


func hp(slot := -1) -> float:
	return vitals[(main.net.slot if slot < 0 else slot) * 4]


func fullness(slot := -1) -> float:
	return vitals[(main.net.slot if slot < 0 else slot) * 4 + 1]


## Вид еды, которую несёт игрок, или -1.
func holds(slot := -1) -> int:
	return int(vitals[(main.net.slot if slot < 0 else slot) * 4 + 3]) - 1


# --- просьбы

func _ask(p: Dictionary) -> void:
	if quiet:
		return
	if main.net.rules(): _wild.plea(main.net.slot, p)
	else: main.net.plea(p)


## Съел что-то сам, без списка еды: рыбу, краба. `what`: 0 растение, 1 мясо, 2 рыба, 3 ракушка, `much`: доля сытости.
func feed(what: int, much: float) -> void:
	_ask({plea = "fed", what = what, much = clampf(much, 0.0, 1.0)})


## Мой удар или укус дошёл до зверя: это видел я, а больно ли ему, решит хозяин.
func strike(id: int, at: Vector3, push: Vector3, power: float, bite: bool) -> void:
	_ask({plea = "hit", beast = id, at = at, push = push, power = power, bite = bite})


func roar() -> void:
	_ask({plea = "roar"})


# --- кадр

func _process(dt: float) -> void:
	if quiet:
		return
	_time += dt
	if main.net.rules() and _wild.ready(): _rule(dt)
	if beasts.is_empty(): Beast.tend()
	if not _nested and not quiet and _wild.ready(): _nests()
	Things.tend()
	_show(dt)
	_rot(dt)
	_rank()
	_play(dt)
	_fade(asks, dt)
	_fade(pulses, dt)
	_carry()
	_health()
	if main.walk.steed and (main.walk.carrier.is_valid() or not main.walk.on): get_off()
	if visible: _aim()
	if visible and main.walk.on: _pity()
	if led >= 0 and led not in beasts: led = -1
	_buttons()


## Хозяин: шаг мира, снимок себе и гостям.
func _rule(dt: float) -> void:
	_step_in += minf(dt, 1.0)
	while _step_in >= STEP:
		_step_in -= STEP
		_wild.step(STEP, _folk(), main.weather.hour, main.weather.rain)
		for d: Dictionary in _wild.deeds():
			main.net.tell(d.raw)
			_soon(d)
	_shot_in -= dt
	if _shot_in <= 0.0:
		_shot_in = maxf(_shot_in + SHOT, 0.0)
		var s := _wild.seen(main.net.slot)
		_take(s.ms, s.seen)
		for slot: int in main.net.guests():
			main.net.tell(_wild.shot(slot), slot, false)
	if _wild.rev() != _rev:
		_lay(_wild.rev(), _wild.foods())
		main.net.tell(_wild.larder())


## Все игроки числами для хозяина мира.
func _folk() -> PackedFloat32Array:
	var out := PackedFloat32Array()
	out.resize(FOLK * 4)
	for slot: int in main.views:
		var v: CreatureView = main.views[slot]
		var mine: bool = v == main.mine
		var f: FarWalk = main.far.get(slot)
		if not mine and (f == null or f.home) or mine and not main.walk.on:
			continue
		var at: Vector3 = main.walk.position if mine else f.spot
		var vel: Vector3 = main.walk.velocity if mine else f.hull.vel
		var size := v.body.frame()
		var k := slot * FOLK
		var all := [1.0, at.x, at.y, at.z, main.walk.yaw if mine else f.hull.yaw, vel.x, vel.y, vel.z, float(main.walk.fly if mine else f.fly), v.body.measures().z, size.z, size.x, v.body.mouth(), _sharp(v)]
		for i in FOLK: out[k + i] = all[i]
	return out


## Насколько у зверя острые зубы и когти, от 0 до 1. По ним он хищник или травоед.
func _sharp(v: CreatureView) -> float:
	if v not in _bodies:
		if not v.has_meta("sharp"):
			v.set_meta("sharp", true)
			v.changed.connect(func() -> void: _bodies.erase(v))
			v.tree_exited.connect(func() -> void: _bodies.erase(v))
		var teeth := 0.0
		var claws := 0.0
		for i in v.body.parts():
			var look := v.body.part_look(i)
			teeth = maxf(teeth, {8: 0.75, 11: 0.9, 10: 0.25, 12: 0.6, 13: 0.25, 7: 0.1, 9: 0.1, 65: 0.85, 66: 0.8}.get(look, 0.0))
			claws = maxf(claws, {32: 0.7, 33: 0.8, 29: 0.4, 26: 0.35, 31: 0.15, 25: 0.2, 64: 0.2}.get(look, 0.0))
		_bodies[v] = clampf(teeth * 0.75 + claws * 0.25, 0.0, 1.0)
	return _bodies[v]


## Пришёл снимок.
func _take(ms: int, seen: PackedFloat32Array) -> void:
	var t := ms / 1000.0
	var now := _time
	# самая быстрая посылка из последних двух секунд точнее всех говорит о разнице часов.
	# Хозяин мог и запнуться, тогда разница вырастет, и мы к ней плавно подойдём
	_lags.append(now - t)
	if _lags.size() > 20: _lags.remove_at(0)
	var lag := INF
	for v in _lags: lag = minf(lag, v)
	if _clock == INF or absf(now - t - _clock) > 2.0:
		_clock = now - t
		_lags = PackedFloat64Array([_clock])
		for k: Track in _tracks.values():
			k.ts.clear()
			k.at.clear()
	else:
		_clock = lag if lag < _clock else move_toward(_clock, lag, 0.03)
	if seen.slice(1, HEAD) != vitals:
		vitals = seen.slice(1, HEAD)
		ailed.emit()
	for k in range(HEAD, seen.size(), EACH):
		var id := int(seen[k])
		var s := seen.slice(k, k + EACH)
		if id not in _tracks: _tracks[id] = Track.new()
		var tr: Track = _tracks[id]
		if tr.ts and t <= tr.ts[-1]:
			continue
		# под этим номером теперь живёт другой
		if tr.at and (tr.at[-1][1] != s[1] or tr.at[-1][2] != s[2] or Vector2(tr.at[-1][3] - s[3], tr.at[-1][4] - s[4]).length() > 8.0):
			_drop(id)
			tr = Track.new()
			_tracks[id] = tr
		tr.seen = now
		tr.gone = false
		tr.add(t, s)


## Где зверь был в миг `t` часов хозяина: место, поворот и скорость, и что он при этом делал.
func _where(tr: Track, t: float) -> Array:
	var i := tr.ts.size() - 1
	while i > 0 and tr.ts[i] > t: i -= 1
	var a := tr.at[i]
	var va := Vector3(a[6], 0, a[7])
	var pa := Vector3(a[3], 0, a[4])
	if i == tr.ts.size() - 1 or t < tr.ts[i]:
		var more := clampf(t - tr.ts[i], 0.0, 0.25)
		return [pa + va * more, a[5], va if t - tr.ts[i] < 0.4 else Vector3.ZERO, a]
	var b := tr.at[i + 1]
	var long := tr.ts[i + 1] - tr.ts[i]
	var k := clampf((t - tr.ts[i]) / long, 0.0, 1.0)
	var vb := Vector3(b[6], 0, b[7])
	var pb := Vector3(b[3], 0, b[4])
	var k2 := k * k
	var k3 := k2 * k
	return [pa * (2 * k3 - 3 * k2 + 1) + va * long * (k3 - 2 * k2 + k) + pb * (3 * k2 - 2 * k3) + vb * long * (k3 - k2), lerp_angle(a[5], b[5], k), va.lerp(vb, k), a]


## Какой миг хозяйских часов сейчас на экране, с.
func moment() -> float:
	return _time - _clock - LATE


func _show(dt: float) -> void:
	var now := _time
	var t := moment()
	var me: Vector3 = main.walk.position if main.walk.on else main.mine.position
	# за лепкой берега не видно: зверей двигаем изредка, чтобы они не прыгали потом через весь экран
	_skip = (_skip + 1) % 8
	if not visible and _skip:
		return
	if not visible: dt *= 8.0
	var fresh := 1 # тела входят в мир по одному за кадр
	_hulls.clear()
	for id: int in _tracks.keys():
		var tr: Track = _tracks[id]
		if now - tr.seen > 1.2: tr.gone = true
		if tr.ts.is_empty():
			if tr.gone: _forget(id)
			continue
		var b: Beast = beasts.get(id)
		var s := _where(tr, t)
		var at: Vector3 = s[0]
		tr.now = s[3]
		tr.vel = s[2]
		if b == null:
			# снимок опоздал: этот уже лежит тушей
			if int(tr.now[8]) == DOWN and _dead.values().any(func(d: Beast) -> bool: return d.kind == int(s[3][1]) and d.position.distance_to(at) < 1.0): continue
			if tr.gone or fresh <= 0:
				if tr.gone: _tracks.erase(id)
				continue
			fresh -= 1
			b = _add(id, int(tr.now[1]), tr.now[2] > 0.5, Vector2i(int(tr.now[18]), int(tr.now[19])))
			# вдали появляется сразу, рядом вырастает: детёныш вылупился или зверь вышел из-за края
			tr.grown = 1.0 if at.distance_to(me) > 60.0 or _tracks.size() > beasts.size() + 2 else 0.0
		tr.grown = move_toward(tr.grown, 0.0 if tr.gone else 1.0, dt * 2.0)
		if tr.gone and (tr.grown <= 0.0 or at.distance_to(me) > 60.0):
			_forget(id)
			continue
		at += tr.hull.calm(dt)
		var land := Land.height(at.x, at.z)
		# в глубине держится на плаву
		at.y = maxf(land, Land.water() - 0.75 * kinds[int(tr.now[1])].high)
		var vel: Vector3 = s[2]
		var air := false
		# Скок уносит ноги прыжками
		if int(tr.now[1]) == SKOK and (vel.length() > 2.7 or tr.hop > 0.0):
			tr.hop += dt / 0.34
			if tr.hop >= 1.0: tr.hop = fposmod(tr.hop, 1.0) if vel.length() > 2.7 else 0.0
			var high := 0.30 * (0.5 if tr.now[2] > 0.5 else 1.0)
			at.y += 4.0 * high * tr.hop * (1.0 - tr.hop)
			vel.y = 4.0 * high * (1.0 - 2.0 * tr.hop) / 0.34
			air = tr.hop > 0.10 and tr.hop < 0.86
		var size := tr.now[17] * maxf(smoothstep(0.0, 1.0, tr.grown), 0.02)
		if not is_equal_approx(b.scale.x, size): b.scale = Vector3.ONE * size
		var rider := int(tr.now[9]) if int(tr.now[8]) == RIDDEN else -1
		if rider >= 0 and _ridden(b, rider):
			_pose(b, STAND)
			# длинная шея под седоком вытянута вперёд, а не торчит сквозь него
			if b.kind == LONG: _hold(b, 0.9, b.body.frame().z * 0.72, 0.0, 0.0, 0.0, 0.0)
			b.look_free()
			# мой зверь сам себе не помеха, а чужой твёрд, как все
			if rider != main.net.slot: _solid(tr, b)
			continue
		b.drive(minf(dt, 0.05) if visible else minf(dt, 0.1), at, s[1], vel, air)
		b.anger = move_toward(b.anger, tr.now[10], dt * 3.0)
		b.fear = move_toward(b.fear, tr.now[11], dt * 3.0)
		var busy := _browse(tr, dt)
		_pose(b, int(tr.now[8]) if busy else STAND, 0.7 if not busy else -1.0)
		if busy or int(tr.now[9]) < 100: _gaze(b, int(tr.now[9]))
		elif tr.bite < 0.02 or b._aim == null:
			var a := b.rotation.y + randf_range(-1.1, 1.1)
			b.look_to(b.position + Vector3(sin(a) * 8.0, b.body.frame().z * randf_range(0.7, 1.1), cos(a) * 8.0))
		if at.distance_to(me) < REACH and b.is_ready(): _solid(tr, b)
	_dismount()


func _solid(tr: Track, b: Beast) -> void:
	var h := tr.hull
	h.at = b.position
	h.yaw = b.rotation.y
	h.vel = tr.vel
	h.shape(b.body)
	h.kilos = kilos(b)
	_hulls.append(h)


## Везёт ли зверь игрока на моём экране. Дальше его ведёт седок: мой Walk или чужой FarWalk.
func _ridden(b: Beast, slot: int) -> bool:
	if not b.is_ready(): return false
	if slot == main.net.slot:
		var w: Walk = main.walk
		if not w.on or _off > 0.0 or _down: return false
		if w.steed != b:
			w.alight()
			w.mount(b)
			main.camera.start_chase(b.body.frame() + Vector3(0, 0, main.mine.body.frame().z * 0.75), main.camera.yaw - PI, -b.box().position.z)
			if visible: _glow(b, 5)
			main.hud.tell("Верхом на звере по имени %s" % name_of(b), 2.5)
		return true
	var f: FarWalk = main.far.get(slot)
	if f == null or f.home: return false
	if f.steed != b:
		if f.steed: f.off()
		f.steed = b
	return true


## Кого больше не везут, тот снова на своих лапах.
func _dismount() -> void:
	_off -= get_process_delta_time()
	var held := func(b: Beast, slot: int) -> bool:
		var t: Track = _tracks.get(id_of(b)) if is_instance_valid(b) else null
		return t != null and t.now and int(t.now[8]) == RIDDEN and int(t.now[9]) == slot
	if main.walk.steed and not held.call(main.walk.steed, main.net.slot):
		var fell: bool = act_of(main.walk.steed) == DOWN
		_leave()
		if fell: main.hud.tell("Друг упал без сил, дай ему отлежаться", 4.0)
	for slot: int in main.far:
		var f: FarWalk = main.far[slot]
		if f.steed and not held.call(f.steed, slot): f.off()


func _leave() -> void:
	main.walk.alight()
	main.camera.start_chase(main.mine.body.frame(), main.camera.yaw - PI, -main.mine.box().position.z)


## Слезть самому.
func get_off() -> void:
	_off = 0.8
	_leave()
	_ask({plea = "off"})


## Повезёт ли меня этот друг: большой, взрослый и рядом. То же считает и хозяин, см. `life::carries`.
func can_ride(b: Beast) -> bool:
	if b == null or b.cub or not is_friend(b) or main.walk.steed or main.walk.fly or act_of(b) in [DOWN, RIDDEN]: return false
	var size: float = (_tracks[id_of(b)] as Track).now[17]
	var its: float = kinds[b.kind].kilos * size ** 3
	return its > 22.0 and its >= 0.6 * main.mine.body.measures().z and b.position.distance_to(main.walk.position) < 1.6 + b.body.frame().y * 0.5 + main.mine.body.frame().x


func _add(id: int, kind: int, cub: bool, own: Vector2i) -> Beast:
	var b := Beast.make(kind, cub)
	b.set_meta("id", id)
	b.set_meta("kin", Vector2i(kind, int(cub)))
	var traces: Traces = main.shore.traces
	# следы и брызги только там, где их видно
	b.stepped.connect(func(at: Vector3, yaw: float, r: float, how: int, force: float, way: Vector3) -> void: if _seen_here(at): traces.step(at, yaw, r, how, force, way))
	b.lifted.connect(func(at: Vector3, r: float, force: float, way: Vector3) -> void: if _seen_here(at): traces.lift(at, r, force, way))
	b.fell.connect(func(at: Vector3, speed: float, r: float, way: Vector3) -> void: if _seen_here(at): traces.fall(at, speed, r, way))
	add_child(b)
	b.set_meta("own", own)
	b.own(own.x, own.y)
	beasts[id] = b
	return b


func _seen_here(at: Vector3) -> bool:
	var cam := get_viewport().get_camera_3d()
	return visible and cam != null and cam.global_position.distance_to(at) < 28.0


func _drop(id: int) -> void:
	if id in beasts:
		beasts[id].queue_free()
		beasts.erase(id)
	if before and id_of(before) == id: before = null


func _forget(id: int) -> void:
	_drop(id)
	_tracks.erase(id)


func _rank() -> void:
	var me: Vector3 = main.walk.position if main.walk.on else main.mine.position
	_close.clear()
	for b: Beast in beasts.values():
		if b.is_ready(): _close.append([b.position.distance_to(me), b])
	_close.sort_custom(func(a: Array, b: Array) -> bool: return a[0] < b[0])


## Пасущийся то и дело поднимает голову, жуёт и озирается, каждый в свой срок. Правда, если сейчас занят делом.
func _browse(tr: Track, dt: float) -> bool:
	var act := int(tr.now[8])
	if act not in [GRAZE, DRINK, FEAST]:
		tr.up = false
		return true
	tr.bite -= dt
	if tr.bite <= 0.0:
		tr.up = not tr.up
		tr.bite = randf_range(1.3, 3.0) if tr.up else randf_range(4.0, 9.0)
	return not tr.up


## Поза по тому, чем он занят. Единственное место, где о позах что-то знают.
func _pose(b: CreatureView, act: int, jaws := -1.0) -> void:
	var stoop := 0.0
	var high := 0.0
	var lie := 0.0
	var limp := 0.0
	var crouch := 0.0
	var bristle := 0.0
	var chew := 0.0
	match act:
		GRAZE:
			stoop = 1.0
			chew = 0.6
		FEAST:
			stoop = 1.0
			high = 0.12
			chew = 1.0
		DRINK:
			stoop = 1.0
			high = maxf(Land.water() - b.position.y, 0.0)
			chew = 0.25
		SLEEP, REST: lie = 1.0
		CURIOUS: crouch = 0.15
		THREAT: bristle = 1.0
		FIGHT: bristle = 0.6
		STALK: crouch = 1.0
		LOST: crouch = 0.35
		DOWN: limp = 1.0
	_hold(b, stoop, high, lie, limp, crouch, bristle)
	if b.body.has_method("set_chew"): b.body.call("set_chew", chew if jaws < 0.0 else jaws)
	if b.body.has_method("set_sleep"): b.body.call("set_sleep", float(act == SLEEP))


func _hold(b: CreatureView, stoop: float, high: float, lie: float, limp: float, crouch: float, bristle: float) -> void:
	if b.body.has_method("set_pose"): b.body.call("set_pose", stoop, high, lie, limp, crouch, bristle)


func _gesture(b: CreatureView, which: int) -> void:
	if b.body.has_method("gesture"): b.body.call("gesture", which)


func _gaze(b: Beast, eye: int) -> void:
	var v := _who(eye)
	if v and v != b: b.look_to(v.global_position + Vector3.UP * v.body.frame().z * 0.9)
	else: b.look_free()


## Игрок 0..3 или зверь 10 + номер.
func _who(n: int) -> CreatureView:
	return main.views.get(n) if n < 4 else beasts.get(n - 10)


# --- случаи

## Показанное отстаёт от снимков, и случай ждёт столько же: удар виден тогда же, когда рука дошла.
func _soon(d: Dictionary) -> void:
	_late.append([LATE, d])


func _play(dt: float) -> void:
	var ready: Array[Dictionary] = []
	for e: Array in _late:
		e[0] -= dt
		if e[0] <= 0.0: ready.append(e[1])
	_late = _late.filter(func(e: Array) -> bool: return e[0] > 0.0)
	for d in ready:
		tally[d.deed] = tally.get(d.deed, 0) + 1
		_deed(d)
		happened.emit(d)


func _deed(d: Dictionary) -> void:
	var v := _who(d.get("who", 255))
	var me: int = main.net.slot
	match d.deed:
		"cry":
			if v and visible and _ear(v, 45.0):
				# пугает меня: это надо услышать
				var at_me: bool = v is Beast and int((_tracks[id_of(v)] as Track).at[-1][9]) == me and d.what == Sounds.GROWL
				if at_me and Sounds.me: Sounds.me._cry(v, Sounds.ROAR if kilos(v) > 200.0 else Sounds.SNARL, 6.0)
				else: Sounds.cry(v, d.what)
		"swing":
			if v and v != main.mine and visible: main.strikes.begin(v, d.n, d.aim, d.bite)
		"struck":
			# свой удар я уже видел и слышал
			if v == null or not visible or d.by == me and d.who >= 10:
				return
			var by := _who(d.by)
			main.strikes.feel(v, d.at, d.push, d.power)
			if by: main.strikes.landed.emit(by, d.at, (d.push as Vector3).normalized(), d.power, Strikes.BODY)
			if v == main.mine:
				_panel.hurt(d.power)
				# тяжёлый зверь сшибает с места и встряхивает взгляд
				if by is Beast:
					var more := clampf(sqrt(kilos(by) / maxf(main.walk.hull.kilos, 10.0)) - 0.9, 0.0, 1.6)
					main.walk.shove(d.push * 0.55 * more)
					main.camera.bump(5.0 * more)
				Sounds.cry(v, Sounds.PAIN)
		"sign":
			if v and v != main.mine: _sign(v, d.sign)
			if v is Beast and main.walk.on and int((_tracks[id_of(v)] as Track).at[-1][9]) == me: asks[id_of(v)] = {sign = d.sign, left = 5.0}
		"ate":
			if v and visible:
				var head := v.global_transform * (v.body.nodes()[0] as Vector3)
				main.shore.traces.burst(head, Vector3.UP * 0.4, 6, 0.08, [Color(0.55, 0.10, 0.16, 0.8), Color(0.80, 0.52, 0.18, 0.8), Color(0.85, 0.80, 0.72, 0.8), Color(0.50, 0.12, 0.10, 0.8), Color(0.8, 0.78, 0.7, 0.8)][d.dish])
				if _ear(v, 25.0): Sounds.eat(v)
		"trust":
			if d.slot == me: _trusted(d)
		"gift":
			if d.slot == me and d.gift == 2: main.hud.tell("Это кость зверя по имени %s" % kinds[d.kind].name)
		"fell":
			if v and visible:
				Sounds.cry(v, Sounds.PAIN)
				main.shore.traces.fall(v.position, 3.0, v.body.frame().x, Vector3.ZERO)
			if d.who == me: main.hud.tell("Без сил. Очнёшься у своего гнезда")
		"woke":
			if d.slot == me: _rise(true)
		"dug":
			if d.beast in beasts and visible:
				var b: Beast = beasts[d.beast]
				_glow(b, 4)
				if d.slot == me: main.hud.tell("%s зовёт: смотри, %s!" % [name_of(b), DISHES[d.dish]], 3.0)
		"stray": _strayed(d)
		"born":
			if d.beast in beasts and visible: Sounds.cry(beasts[d.beast], Sounds.GLAD)


## Потерявшийся детёныш: пошёл за мной, отстал или уже дома.
func _strayed(d: Dictionary) -> void:
	if d.slot != main.net.slot:
		return
	var b: Beast = beasts.get(d.beast)
	match int(d.how):
		0:
			led = d.beast
			led_to = Fauna.nests()[d.nest].at
			main.hud.tell("Детёныш идёт за тобой. Отведи его к своим", 4.0)
			if b: _glow(b, 5)
		1:
			led = -1
			main.hud.tell("Детёныш отстал и снова зовёт", 3.0)
		2:
			led = -1
			main.hud.tell("Детёныш дома. Стая это запомнит", 4.0)
			if b and visible:
				_gesture(b, 2)
				_glow(b, 14)


## Кто-то рядом потерялся: сказать об этом один раз.
func _pity() -> void:
	for b in near(12, 34.0):
		if act_of(b) == LOST and id_of(b) not in _heard:
			_heard[id_of(b)] = true
			main.hud.tell("Кто-то жалобно зовёт: рядом потерялся детёныш", 4.0)


func _ear(v: CreatureView, far: float) -> bool:
	var cam := get_viewport().get_camera_3d()
	return cam != null and cam.global_position.distance_to(v.position) < far


func _trusted(d: Dictionary) -> void:
	var b: Beast = beasts.get(d.beast)
	if b == null:
		return
	var name_: String = "%s по имени %s" % [kinds[b.get_meta("kin").x].name, name_of(b)] if d.up else kinds[b.get_meta("kin").x].name as String
	pulses[d.beast] = 1.6
	if d.up and d.now >= FRIEND: _befriended(b, name_)
	elif not d.up and d.now == 0: main.hud.tell("%s тебе больше не верит" % name_)
	# просто ответил невпопад: он не злится, а недоумевает
	if visible: Sounds.cry(b, Sounds.GLAD if d.up else Sounds.SNARL if d.now == 0 or act_of(b) in [FLEE, FIGHT, THREAT] else Sounds.MURMUR)


## Подружились: поют оба, и вокруг тёплые искры.
func _befriended(b: Beast, name_: String) -> void:
	main.hud.tell("%s теперь твой друг и пойдёт за тобой" % name_, 4.0)
	if not visible: return
	_gesture(b, 0)
	_glow(b, 14)
	get_tree().create_timer(0.7).timeout.connect(func() -> void:
		if main.walk.on and is_instance_valid(b):
			_gesture(main.mine, 0)
			Sounds.cry(main.mine, Sounds.CALL)
			_glow(b, 10)
			_glow(main.mine, 10))


func _glow(v: CreatureView, n: int) -> void:
	var size := v.body.frame()
	for i in n:
		var a := randf() * TAU
		var at := v.position + Vector3(sin(a) * (0.3 + size.x), size.z * randf_range(0.6, 1.3), cos(a) * (0.3 + size.x))
		main.shore.traces.burst(at, Vector3.UP * 1.1, 1, 0.035, Color(1.0, 0.80, 0.42, 0.85))


func _fade(all: Dictionary, dt: float) -> void:
	for id: int in all.keys():
		var left: float = (all[id].left if all[id] is Dictionary else all[id]) - dt
		if left <= 0.0 or id not in beasts: all.erase(id)
		elif all[id] is Dictionary and (act_of(beasts[id]) in [FLEE, FIGHT, THREAT, DOWN, SLEEP] or trust(beasts[id]) >= FRIEND): all.erase(id)
		elif all[id] is Dictionary: all[id].left = left
		else: all[id] = left


## Мой ответ на чей-то знак: верный радует, неверный озадачивает. Доверие при этом считает хозяин.
func _reply(which: int) -> void:
	var best := 10.0
	var who := -1
	for id: int in asks:
		var far: float = beasts[id].position.distance_to(main.walk.position)
		if far < best:
			best = far
			who = id
	if who < 0: return
	var right: bool = asks[who].sign == which
	asks.erase(who)
	get_tree().create_timer(0.45).timeout.connect(func() -> void:
		var b: Beast = beasts.get(who)
		if b == null: return
		_gesture(b, 2 if right else 4)
		if right: _glow(b, 6))


## Спел, поклонился или подпрыгнул.
func _sign(v: CreatureView, which: int) -> void:
	_gesture(v, which)
	if which != 1 and (v == main.mine or _ear(v, 40.0)): Sounds.cry(v, Sounds.CALL if which == 0 else Sounds.GLAD)


# --- еда

func _lay(rev: int, list: Array) -> void:
	_rev = rev
	var left := {}
	for f: Dictionary in list:
		left[f.id] = true
		var old: Dictionary = foods.get(f.id, {})
		if old and old.dish == f.dish and old.kind == f.kind and old.at.distance_to(f.at) < 0.05:
			if old.left != f.left:
				old.left = f.left
				_portion(old)
			continue
		_pick_up(f.id)
		# по месту: у всех игроков здесь лежит одно и то же
		f.node = _dish_mesh(f.dish, f.kind, absi(hash(Vector2i(roundi(f.at.x * 10.0), roundi(f.at.z * 10.0)))))
		if f.dish == MEAT and _was_cub(f): f.node.scale = Vector3.ONE * 0.6
		f.node.position = f.at
		f.node.rotation.y = f.turn
		add_child(f.node)
		foods[f.id] = f
		if f.dish == MEAT and f.kind < 8 and (f.left > _torn(f.kind) or _was_cub(f)): _lay_down(f)
		_portion(f)
	for id: int in foods.keys():
		if id not in left: _pick_up(id)


## Туша детёныша: он только что лежал на этом месте.
func _was_cub(f: Dictionary) -> bool:
	return beasts.values().any(func(b: Beast) -> bool: return b.get_meta("kin") == Vector2i(f.kind, 1) and b.position.distance_to(f.at) < 1.0)


## Сколько порций остаётся, когда от целого тела видны уже одни рёбра.
func _torn(kind: int) -> int:
	return int(clampf(kinds[kind].kilos / 12.0, 2.0, 14.0) * 0.6)


## Упавший зверь остаётся лежать собой, пока его не объедят. Если я видел, как он упал, это то же самое тело.
func _lay_down(f: Dictionary) -> void:
	var b: Beast = null
	for id: int in beasts:
		var o: Beast = beasts[id]
		if o.kind == f.kind and act_of(o) == DOWN and o.position.distance_to(f.at) < 1.5: b = o
	if b:
		beasts.erase(id_of(b))
		_tracks.erase(id_of(b))
		if before == b: before = null
	else:
		b = Beast.make(f.kind, false)
		add_child(b)
		b.own(f.id * 7 % 256, 99)
		b.position = f.at
		b.rotation.y = f.turn
		b.visible = false
	b.set_meta("left", 0.0) # сколько ещё тает, когда его объели
	b.set_meta("set", b.visible)
	b.set_meta("torn", 1 if b.cub else _torn(f.kind))
	_dead[f.id] = b
	f.node.visible = false


## Лежащие тела: улеглись и не шевелятся. Объеденное рассеивается, и под ним видны рёбра.
func _rot(dt: float) -> void:
	for id: int in _dead.keys():
		var b: Beast = _dead[id]
		var f: Dictionary = foods.get(id, {})
		var gone: float = b.get_meta("left")
		if gone > 0.0 or f.is_empty() or f.dish != MEAT or f.left <= b.get_meta("torn"):
			if gone == 0.0 and visible: main.shore.traces.burst(b.position + Vector3.UP * 0.25, Vector3.UP * 0.5, 10, 0.05, Color(0.40, 0.33, 0.25, 0.7))
			gone += dt
			b.set_meta("left", gone)
			b.melt(1.0 - gone / 0.6)
			if not f.is_empty(): f.node.visible = true
			if gone >= 0.6:
				b.queue_free()
				_dead.erase(id)
			continue
		if not b.is_ready(): continue
		_hold(b, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0)
		if b.body.has_method("set_sleep"): b.body.call("set_sleep", 1.0)
		b.anger = 0.0
		b.fear = 0.0
		if not b.get_meta("set"):
			# пришли позже: он давно лежит
			b.set_meta("set", true)
			b.body.rouse(b.position, b.rotation.y, Vector3.ZERO)
			for i in 24: b.drive(0.09, b.position, b.rotation.y, Vector3.ZERO)
		b.drive(minf(dt, 0.05), b.position, b.rotation.y, Vector3.ZERO)


func _pick_up(id: int) -> void:
	if id in foods:
		foods[id].node.queue_free()
		foods.erase(id)
	if tasty and tasty.id == id: tasty = {}


## Съеденное видно: ягод на кусте меньше, туша тает.
func _portion(f: Dictionary) -> void:
	if f.dish == BERRY:
		main.shore.valley.orchard.serve(f.at, f.left / 4.0)
		return
	for n: Node in f.node.get_children():
		if n.has_meta("portion"): n.visible = n.get_meta("portion") < f.left


## Что лежит на берегу: куст, плод, ракушка, туша, кость. Дети с меткой `portion` это порции: видны, пока не съедены.
func _dish_mesh(dish: int, kind: int, seed_ := 0) -> Node3D:
	# куст с ягодами растёт в долине: Orchard
	return Node3D.new() if dish == BERRY else Things.make(dish, kind, seed_)


## Гнёзда всех стай и свои места игроков, как только посчитана земля под ними. Стоят всегда, а вдали не рисуются.
func _nests() -> void:
	_nested = true
	Things.prepare()
	Things.soil = main.shore.valley._land
	var all: Array = Fauna.nests()
	for i in all.size(): add_child(Things.nest("nest%d" % i, all[i].at, all[i].r))
	for slot in 4: add_child(Things.nest("home%d" % slot, Shore.place(slot), 1.05))


## Ноша у рта каждого, кто её несёт.
func _carry() -> void:
	for slot in 4:
		var v: CreatureView = main.views.get(slot)
		var what := holds(slot) if v and vitals[slot * 4 + 2] < 0.5 else -1
		var h: Array = _held.get(slot, [-1, null])
		if h[0] != what:
			if h[1]: h[1].queue_free()
			var n: Node3D = null
			if what >= 0:
				n = Things.held(what)
				n.scale = Vector3.ONE * (0.8 if what in [BERRY, FRUIT, SHELL] else 0.4)
				add_child(n)
			h = [what, n]
			_held[slot] = h
		if h[1]:
			# чуть впереди морды
			var nodes := v.body.nodes()
			var ahead := (nodes[0] - nodes[1]).normalized()
			h[1].position = v.global_transform * (nodes[0] + ahead * 0.35 * v.body.frame().z - Vector3.UP * 0.05)
			h[1].rotation.y = v.rotation.y


# --- здоровье

func _health() -> void:
	for slot in 4:
		var v: CreatureView = main.views.get(slot)
		if v == null: continue
		var fell := vitals[slot * 4 + 2] > 0.5
		if v == main.mine:
			fell = fell and main.walk.on
			faint = faint + get_process_delta_time() if fell else 0.0
			if fell and not _down:
				_down = true
				asks.clear()
				if main.walk.puppet == null: main.walk.puppet = Vector4.ZERO
			elif not fell and _down: _rise()
		if fell != v.get_meta("limp", false):
			v.set_meta("limp", fell)
			_hold(v, 0.0, 0.0, 0.0, float(fell), 0.0, 0.0)


## Очнулся: снова слушается. `home`: у своего гнезда.
func _rise(home := false) -> void:
	_down = false
	if main.walk.puppet is Vector4 and main.walk.puppet == Vector4.ZERO: main.walk.puppet = null
	if home and main.walk.on:
		main.hud.dusk(0.5)
		main.walk.start(main.mine.home, 0.0)
		main.camera.start_chase(main.mine.body.frame(), 0.0, -main.mine.box().position.z)
		main.hud.tell("Ты у своего гнезда")


# --- клавиши

## Что рядом: зверь, на которого смотрю, и еда у морды.
func _aim() -> void:
	before = null
	tasty = {}
	if not main.walk.on or _down:
		return
	var me: Vector3 = main.walk.position
	var ahead: float = main.camera.yaw + PI
	var best := 0.6
	for b in near(10, 12.0):
		if act_of(b) == DOWN: continue
		var to := b.position - me
		var far := Vector2(to.x, to.z).length()
		var off := absf(angle_difference(ahead, atan2(to.x, to.z))) + far * 0.02
		if off < best:
			best = off
			before = b
	var size: Vector3 = main.mine.body.frame()
	var nose := me + Vector3(sin(main.walk.yaw), 0, cos(main.walk.yaw)) * minf(main.mine.box().end.z, 1.2)
	var close := 0.9 + 0.5 * size.x + 0.25 * size.z
	for f: Dictionary in foods.values():
		if f.left <= 0 or absf(f.at.x - nose.x) > 3.0: continue
		var far := Vector2(f.at.x - nose.x, f.at.z - nose.z).length() - (0.35 if f.dish in [BERRY, MEAT] else 0.0)
		if far < close:
			close = far
			tasty = f


## Можно ли отдать ношу тому, кто перед носом.
func can_give() -> bool:
	return holds() >= 0 and before != null and before.position.distance_to(main.walk.position) < 3.2 + 0.5 * main.mine.body.frame().z


## По зубам ли мне такая еда.
func can_eat(dish: int) -> bool:
	return dish == BONE or Fauna.feeds(main.mine.body.mouth(), _sharp(main.mine), dish) > 0.0


## Что сейчас сделают E и F: пары для подсказки.
func hints() -> Array[Array]:
	var out: Array[Array] = []
	if not main.walk.on or _down or main.walk.fly:
		return out
	if main.walk.steed:
		return [["E", "слезть"], ["ЛКМ", "пусть ударит"]]
	if can_give(): out.append(["E", "угостить"])
	elif tasty and can_eat(tasty.dish): out.append(["E", "изучить кость" if tasty.dish == BONE else "съесть: " + DISHES[tasty.dish]])
	elif holds() >= 0 and not tasty and can_eat(holds()): out.append(["E", "съесть"])
	elif can_ride(before): out.append(["E", "сесть верхом"])
	if holds() >= 0: out.append(["F", "положить"])
	elif tasty and tasty.dish != BONE: out.append(["F", "взять с собой" if can_eat(tasty.dish) else "взять с собой, самому не по зубам"])
	return out


func use() -> void:
	if main.walk.steed: get_off()
	elif can_give(): _ask({plea = "give", beast = id_of(before)})
	elif tasty:
		if not can_eat(tasty.dish):
			main.hud.tell("Не по зубам: нужен другой рот")
			return
		_ask({plea = "eat", food = tasty.id})
		if tasty.dish != BONE: main.strikes.press(true, true)
		main.strikes.press(false, true)
	elif holds() >= 0 and can_eat(holds()):
		_ask({plea = "fed", what = SORT[holds()], much = 0.2})
		Sounds.eat(main.mine)
	elif can_ride(before): _ask({plea = "ride", beast = id_of(before)})


## Верхом бьёт не седок, а зверь под ним.
func bid() -> void:
	_ask({plea = "bid"})


func grab() -> void:
	if holds() >= 0: _ask({plea = "drop"})
	elif tasty and tasty.dish != BONE:
		_ask({plea = "take", food = tasty.id})


func sign(which: int) -> void:
	_sign(main.mine, which)
	_reply(which)
	_ask({plea = "sign", sign = which})


## Зовёт своих: друзья сбегаются.
func summon() -> void:
	main.sounds.call_out(Sounds.CALL)
	_ask({plea = "call"})


func _buttons() -> void:
	if not main.walk.on:
		return
	for b: int in [JOY_BUTTON_B, JOY_BUTTON_DPAD_DOWN, JOY_BUTTON_DPAD_UP]:
		var on := Input.is_joy_button_pressed(0, b)
		if on and not _pad.get(b, false):
			if b == JOY_BUTTON_B: use()
			elif b == JOY_BUTTON_DPAD_DOWN: grab()
			else: summon()
		_pad[b] = on


func _unhandled_key_input(e: InputEvent) -> void:
	var k := e as InputEventKey
	if quiet or _down or k == null or not k.pressed or k.echo or k.ctrl_pressed or not main.walk.on:
		return
	match k.physical_keycode:
		KEY_E: use()
		KEY_F: grab()
		KEY_Q: summon()
		KEY_1: sign(0)
		KEY_2: sign(1)
		KEY_3: sign(2)
		_: return
	get_viewport().set_input_as_handled()
