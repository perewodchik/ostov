class_name FirstSteps
extends Node3D
# Первые минуты на берегу: пройтись, поесть, познакомиться, заглянуть в дневник.
# Говорит одной короткой строкой внизу, а дорогу показывает запах. Шаг кончается, когда игрок сам его сделал.
# Что пройдено, лежит в своём файле. H дважды подряд: больше не подсказывать.

enum { MOVE, EAT, FRIEND, DIARY }
const FILE := "user://nachalo.cfg"
const NAMES := ["shag", "eda", "drug", "dnevnik"]
const NEAR_FOOD := 45.0
const NEAR_BEAST := 60.0
const SHOWN := 12.0 # столько видно строку, если её не слушают
const IDLE := 20.0 # столько надо простоять, чтобы она вернулась
const SMELLS := ["Пахнет ягодами", "Пахнет плодами", "Пахнет ракушками", "Пахнет мясом"]
const TINTS := [Color(1.0, 0.83, 0.82), Color(1.0, 0.82, 0.74), Color(0.84, 0.95, 1.0), Color(1.0, 0.80, 0.70)]
const FUR := Color(0.90, 0.84, 1.0) # сиреневое видно и на песке, и на траве
## К кому ведёт знакомиться: мирные стада. Скок мал и пуглив, к нему в последнюю очередь.
const CALM := {0: 0.0, 1: 4.0, 7: 6.0, 3: 14.0}

var main: Node3D
var file := FILE
## Что уже сделал, по порядку шагов.
var did: Array[bool] = [false, false, false, false]
var scent := Scent.new()

var _over := false
var _step := -1
var _food := -1 # номер еды, к которой ведёт
var _beast := -1
var _way := 0.0 # сколько прошёл
var _was := Vector3.INF
var _more := 0.0 # сколько ещё видно про рывок и прыжок
var _tried := [false, false]
var _said := 0.0 # сколько секунд строка этого шага уже на виду
var _still := 0.0
var _pause := 0.0
var _shy := 0.0 # сейчас не до подсказок
var _full := -1.0
var _none := 0.0 # сколько секунд некуда вести
var _skip := {} # к чему нет дороги: номер -> до какого времени
var _time := 0.0
var _text: Array[Array] = []


func _init() -> void:
	var args := OS.get_cmdline_user_args()
	if args:
		# робот не трогает файл игрока, а в чужих проверках подсказок нет
		file = "user://nachalo-proverka-%d.cfg" % OS.get_process_id()
		_over = not Array(args).any(func(a: String) -> bool: return a.begins_with("first"))
	if not _over: read()


func _ready() -> void:
	add_child(scent)
	main.life.happened.connect(_happened)


# --- файл

func read() -> void:
	var c := ConfigFile.new()
	did.fill(false)
	_over = false
	# нет файла или он испорчен: начинаем сначала
	if c.load(file) != OK and FileAccess.file_exists(file):
		DirAccess.rename_absolute(file, file + ".bad")
		return
	for i in NAMES.size():
		var v: Variant = c.get_value("nachalo", NAMES[i], false)
		did[i] = v is bool and v
	var v: Variant = c.get_value("nachalo", "hvatit", false)
	_over = v is bool and v


func write() -> void:
	var c := ConfigFile.new()
	for i in NAMES.size(): c.set_value("nachalo", NAMES[i], did[i])
	c.set_value("nachalo", "hvatit", _over)
	if c.save(file + ".new") == OK:
		DirAccess.rename_absolute(file + ".new", file)


# --- для остальных

## Всё пройдено или игрок попросил замолчать.
func done() -> bool:
	return _over


## Начать сначала.
func reset() -> void:
	did.fill(false)
	_over = false
	_begin(-1)
	_way = 0.0
	_was = Vector3.INF
	_tried = [false, false]
	_more = 0.0
	write()


## Больше не подсказывать.
func dismiss() -> void:
	if _over: return
	_over = true
	write()


# --- жизнь

func _happened(d: Dictionary) -> void:
	if _over: return
	var me: int = main.net.slot
	if d.deed == "ate" and d.who == me and d.dish != Life.BONE: _finish(EAT)
	elif d.deed == "trust" and d.slot == me and d.up: _finish(FRIEND)


func _finish(i: int) -> void:
	if did[i] or _over: return
	did[i] = true
	# дневник последний: дальше молчит, даже если до чего-то дело не дошло
	if i == DIARY: _over = true
	write()
	_pause = 1.2


func _process(dt: float) -> void:
	_time += dt
	if _over or main.life.quiet or not main.walk.on:
		if _step >= 0 or _text: _begin(-1)
		_was = Vector3.INF
		_full = -1.0
		return
	_shy = 1.5 if _busy() else _shy - dt
	_watch(dt)
	_pause -= dt
	if _over or _shy > 0.0 or _pause > 0.0:
		scent.wish = 0.0
		if _pause > 0.0 and _shy <= 0.0 and _step >= 0 and did[_step]: _begin(-1)
		main.hud.teach([] as Array[Array])
		_text = []
		return
	var next := _choose(dt)
	if next != _step: _begin(next)
	if _step < 0:
		return
	var line := _line()
	_text = []
	if line and _said < SHOWN + (3.0 if _step == DIARY else 0.0):
		if main.hud.teach(line):
			_text = line
			_said += dt
			_more -= dt
	else: main.hud.teach([] as Array[Array])
	if _step == DIARY and _said >= SHOWN + 3.0:
		_finish(DIARY)
	elif _said >= SHOWN and _still >= IDLE:
		_said = 0.0
		_still = 0.0


func _begin(step: int) -> void:
	_step = step
	_said = 0.0
	_still = 0.0
	_none = 0.0
	_text = []
	_food = -1
	_beast = -1
	scent.wish = 0.0
	main.hud.teach([] as Array[Array])


## Не до подсказок: рождается, без сил, плывёт, дерётся, высоко летит или открыта страница.
func _busy() -> bool:
	var w: Walk = main.walk
	var birth: Variant = main.get("birth")
	if birth is Node and birth.get("busy"): return true
	if main.hud.paging() or main.life.faint > 0.0 or w.carrier.is_valid(): return true
	var land := maxf(Land.height(w.position.x, w.position.z), Land.water())
	if w.fly and w.position.y - land > 3.0: return true
	if Land.water() - w.position.y > 0.5 * main.mine.body.frame().z: return true
	for b: Beast in main.life.near(12, 14.0):
		if main.life.act_of(b) in [Life.FIGHT, Life.THREAT] and main.life.eye_of(b) == main.net.slot: return true
	return false


## Что игрок делает сам: прошёл, рванул, прыгнул, поел чего угодно, открыл дневник.
func _watch(dt: float) -> void:
	var w: Walk = main.walk
	var by := Vector2(w.position.x - _was.x, w.position.z - _was.z).length() if _was != Vector3.INF else 0.0
	_was = w.position
	var birth: Variant = main.get("birth")
	if birth is Node and birth.get("busy"): return
	if by < 1.0: _way += by
	_still = _still + dt if by < 0.3 * dt else 0.0
	if _way > 4.0 and not did[MOVE]:
		_more = 8.0
		_finish(MOVE)
		_pause = 0.4
	if did[MOVE]:
		if w.speed > main.mine.body.paces().y * 1.08: _tried[0] = true
		if w.air: _tried[1] = true
		if _tried[0] and _tried[1]: _more = minf(_more, 1.0)
	# рыба и краб съедаются без случая, их видно по сытости
	var full: float = main.life.fullness()
	if _full >= 0.0 and full > _full + 2.0 and main.life.faint <= 0.0: _finish(EAT)
	_full = full
	if main.hud._page == "diary": _finish(DIARY)
	# в дневнике уже есть друг: знакомиться он умеет
	if not did[FRIEND] and main.diary.book.any(func(b: Dictionary) -> bool: return b.friend): _finish(FRIEND)


## Первый ещё не сделанный шаг, для которого рядом что-то есть. Заодно ведёт запах.
func _choose(dt: float) -> int:
	if not did[MOVE]: return MOVE
	if not did[EAT] and _to_food(): return EAT
	if not did[FRIEND] and _to_beast(): return FRIEND
	# звери и еда приходят не сразу
	_none += dt
	return _step if _none < 3.0 else DIARY


func _to_food() -> bool:
	var life: Life = main.life
	var me: Vector3 = main.walk.position
	var f: Dictionary = life.foods.get(_food, {})
	if f.is_empty() or f.left <= 0 or not life.can_eat(f.dish) or _flat(f.at, me) > NEAR_FOOD * 1.3:
		f = {}
		var best := INF
		var hunter: bool = main.mine.body.mouth() == 4 and life._sharp(main.mine) > 0.4
		for o: Dictionary in life.foods.values():
			if o.left <= 0 or o.dish == Life.BONE or not life.can_eat(o.dish) or _skip.get(o.id, 0.0) > _time: continue
			var far := _flat(o.at, me)
			if far > NEAR_FOOD: continue
			# зубастому сперва мясо и ракушки, а ягоды, только если больше нечего
			if hunter and o.dish in [Life.BERRY, Life.FRUIT]: far += 1000.0
			if far < best:
				best = far
				f = o
	if f.is_empty():
		_food = -1
		return false
	if _food != f.id:
		_food = f.id
		scent.drop()
	if not scent.lead(f.at, me, TINTS[f.dish]):
		_skip[f.id] = _time + 30.0
		_food = -1
		return _step == EAT
	_none = 0.0
	_blow(_flat(f.at, me), 1.2, 3.0)
	return true


func _to_beast() -> bool:
	var life: Life = main.life
	var me: Vector3 = main.walk.position
	var b: Beast = life.beasts.get(_beast)
	if b == null or not _friendly(b) or _flat(b.position, me) > NEAR_BEAST * 1.3:
		b = null
		var best := NEAR_BEAST
		for o: Beast in life.beasts.values():
			if not o.is_ready() or not _friendly(o) or _skip.get(1000 + life.id_of(o), 0.0) > _time: continue
			var far: float = _flat(o.position, me) + CALM[o.get_meta("kin").x] + (20.0 if life.act_of(o) == Life.SLEEP else 0.0)
			if far < best:
				best = far
				b = o
	if b == null:
		_beast = -1
		return false
	if _beast != life.id_of(b):
		_beast = life.id_of(b)
		scent.drop()
	if not scent.lead(b.position, me, FUR):
		_skip[1000 + _beast] = _time + 30.0
		_beast = -1
		return _step == FRIEND
	_none = 0.0
	_blow(_flat(b.position, me), 3.5, 7.0)
	return true


func _friendly(b: Beast) -> bool:
	var kin: Vector2i = b.get_meta("kin")
	return kin.x in CALM and kin.y == 0 and main.life.act_of(b) not in [Life.FLEE, Life.FIGHT, Life.THREAT, Life.DOWN]


static func _flat(a: Vector3, b: Vector3) -> float:
	return Vector2(a.x - b.x, a.z - b.z).length()


## Сила запаха: у цели тает, на бегу слабеет, ночью бледнее, а если его не слушают, еле виден.
func _blow(far: float, gone: float, full: float) -> void:
	var run := clampf(main.walk.speed / 4.0, 0.0, 1.0)
	scent.wish = smoothstep(gone, full, far) * (1.0 - 0.45 * run) * (1.0 if _said < SHOWN else 0.5) * (1.0 - 0.35 * main.weather.dark())


func _line() -> Array[Array]:
	var life: Life = main.life
	if _step == MOVE: return [["#WASD", "идти"], ["мышь", "осмотреться"]]
	if _more > 0.0:
		return [["Shift", "бегом"], ["Пробел", "прыжок, ещё раз: полёт" if main.hud._winged() else "прыжок"]]
	# у еды и у зверя уже говорит сама игра: E, F или знак
	if life.asks: return []
	var does: Array = life.hints().filter(func(p: Array) -> bool: return p[0] == "E").map(func(p: Array) -> String: return p[1])
	# сытому у куста «E съесть» вести дальше не мешает
	if does and (_step == EAT or not (does[0] as String).begins_with("съесть")): return []
	match _step:
		EAT:
			if _food in life.foods: return [["*leaf", SMELLS[life.foods[_food].dish]]]
		FRIEND:
			var b: Beast = life.beasts.get(_beast)
			if b: return [["*heart", "Рядом %s" % life.kinds[b.get_meta("kin").x].name], ["Ctrl", "подойти шагом"]]
		DIARY: return [["J", "дневник"]]
	return []
