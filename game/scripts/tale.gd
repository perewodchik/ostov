class_name Tale
extends Node3D
# История игрока: вылупился один, ищет следы своего рода и под конец выводит своего малыша.
# Главы идут по порядку, каждая кончается делом. По пути зверь взрослеет: бежит быстрее, прыгает выше, бьёт сильнее.
# Между главами есть чем заняться: забеги за светлячками и янтарь по всей долине. У каждого игрока своё, по сети не ходит.

## Глава пройдена, найден янтарь, кончился забег.
signal moved

const FILE := "user://rod.cfg"
const STAGES := ["Детёныш", "Подросток", "Взрослый", "Вожак", "Прародитель"]
## Во сколько раз быстрее бежит, выше прыгает и сильнее бьёт на каждой ступени.
const PACE := [1.0, 1.06, 1.11, 1.16, 1.20]
const JUMP := [1.0, 1.05, 1.10, 1.15, 1.20]
const HIT := [1.0, 1.10, 1.20, 1.32, 1.45]
const AMBER := 24
const SIX := 6 # столько янтаря дают одну прибавку к прыжку
const SPRING := 0.05
const DUSK := 0.35

enum { EAT, STONE, FRIEND, KNOWN, RUN, HOME }
## what: чем кончается глава, site: где камень, need: сколько раз, grow: становится старше, words: что узнал.
const CHAPTERS := [
	{name = "Один в гнезде", what = EAT, need = 3, goal = "Поешь, чтобы окрепнуть", how = "Подойди к еде и нажми E", words = ["Рядом с твоей скорлупой лежит ещё одна, старая", "Ты здесь не первый. Но где остальные?"]},
	{name = "Старая тропа", what = STONE, site = "кости", goal = "Найди камень рода у великаньих костей", grow = 1, words = ["«Мы шли за водой, и нас было много»", "Твой род жил здесь. Камней ещё три"]},
	{name = "Не один", what = FRIEND, need = 1, goal = "Подружись с любым зверем", how = "Иди шагом (Ctrl), угости едой или повтори его знак: 1, 2, 3", words = ["Он узнал твой запах", "Такие, как ты, уже дружили с его стаей"]},
	{name = "Большое дерево", what = STONE, site = "дерево", goal = "Найди камень рода у большого дерева", grow = 2, words = ["«Здесь мы делились едой с каждым»", "Поэтому звери долины помнят твой род добром"]},
	{name = "Быстрее ветра", what = RUN, need = 1, goal = "Догони светлячков: пройди любой забег", how = "Коснись большого огонька и беги с Shift", words = ["Светлячки вели твой род ночами", "Теперь они знают и тебя"]},
	{name = "Туманный лес", what = STONE, site = "лес", goal = "Найди камень рода в лесу", words = ["«Пришла зима, и мы ушли наверх, к теплу»", "Последний камень там, где земля греет"]},
	{name = "Имя в долине", what = KNOWN, need = 3, goal = "Подружись с тремя видами или победи их", how = "Мирных угости, сердитых одолей или обойди", grow = 3, words = ["Тебя знают и в траве, и у воды", "С таким вожаком род не пропадёт"]},
	{name = "Тёплая земля", what = STONE, site = "источники", goal = "Поднимись к горячим источникам", words = ["«Кто прочтёт это, тот и есть наш род»", "«Возвращайся к гнезду: мы оставили там яйцо»"]},
	{name = "Новый род", what = HOME, goal = "Вернись к своему гнезду", grow = 4, words = ["Твой малыш вылупился и пойдёт за тобой", "Ты больше не последний"]},
]
## Где по кругу летают светлячки: место, сколько метров до него от середины круга.
const RUNS := [["лагуна", 17.0], ["луг", 20.0], ["лес", 17.0], ["мыс", 13.0], ["источники", 15.0]]
const ORBS := 9
const GROWS_IN := 1500.0 # за столько секунд на берегу малыш вырастает

var main: Node3D
var file := FILE
## Какая глава идёт. Дальше последней история кончилась, и остаются вольные дела.
var chapter := 0
var count := 0
var stage := 0
var amber := {} # номер -> найден
var best := {} # номер забега -> лучшее время
var pairs := {} # какие парные круги уже открывал
var juggle := 0 # сколько раз подряд подбросили мяч, не уронив
var age := -1.0 # сколько секунд малышу, меньше нуля: его ещё нет
var quiet := false ## в проверках не про историю её нет
## Чем занят забег: номер, сколько огоньков собрано, сколько секунд осталось и прошло.
var run := -1
var got := 0
var left := 0.0
var spent := 0.0
var heir: Heir

var _spots := {} # имя места -> где стоит камень
var _stones := {} # номер главы -> Node3D
var _bits := {} # номер янтаря -> Node3D
var _starts := {} # номер забега -> Node3D
var _path: Array[Vector3] = []
var _orbs: Array[Node3D] = []
var _egg: Egg
var _full := -1.0
var _ate_in := 0.0
var _in := 0.0
var _rest := 0.0
var _save_in := 0.0
var _panel := TaleHud.new()


func _init() -> void:
	var args := OS.get_cmdline_user_args()
	if args:
		file = "user://rod-proverka-%d.cfg" % OS.get_process_id()
		quiet = not Array(args).any(func(a: String) -> bool: return a.begins_with("tale") or a.begins_with("games"))
	read()


func _ready() -> void:
	main.life.happened.connect(_happened)
	_panel.tale = self
	main.hud.add_child(_panel)


# --- файл

func read() -> void:
	var c := ConfigFile.new()
	if c.load(file) != OK and FileAccess.file_exists(file):
		DirAccess.rename_absolute(file, file + ".bad")
		c = ConfigFile.new()
	var num := func(key: String, low: float, high: float, usual: float) -> float:
		var v: Variant = c.get_value("rod", key, usual)
		return clampf(v, low, high) if (v is int or v is float) and is_finite(v) else usual
	chapter = num.call("glava", 0, CHAPTERS.size(), 0)
	count = num.call("skolko", 0, 99, 0)
	age = num.call("malysh", -1, 1e6, -1)
	amber.clear()
	best.clear()
	pairs.clear()
	juggle = num.call("myach", 0, 9999, 0)
	for i in 4: if num.call("krug%d" % i, 0, 1, 0) > 0.5: pairs[i] = true
	for i in AMBER: if num.call("yantar%d" % i, 0, 1, 0) > 0.5: amber[i] = true
	for i in RUNS.size():
		var t: float = num.call("zabeg%d" % i, 0, 999, 0)
		if t > 0.0: best[i] = t
	stage = _grown()


func write() -> void:
	if quiet: return
	var c := ConfigFile.new()
	c.set_value("rod", "glava", chapter)
	c.set_value("rod", "skolko", count)
	c.set_value("rod", "malysh", age)
	c.set_value("rod", "myach", juggle)
	for i: int in pairs: c.set_value("rod", "krug%d" % i, 1)
	for i: int in amber: c.set_value("rod", "yantar%d" % i, 1)
	for i: int in best: c.set_value("rod", "zabeg%d" % i, best[i])
	if c.save(file + ".new") == OK: DirAccess.rename_absolute(file + ".new", file)


## Ступень идёт от главы, отдельно её не храним.
func _grown() -> int:
	var s := 0
	for i in mini(chapter, CHAPTERS.size()): s = CHAPTERS[i].get("grow", s)
	return s


# --- для остальных

func pace() -> float: return 1.0 if quiet else PACE[stage]
## Сколько раз подряд мяч подбросили, не уронив: новый ли это рекорд.
func juggled(n: int) -> bool:
	if n <= juggle: return false
	juggle = n
	return n > 3


## Открыли парные круги: в первый раз там янтарь, которого ещё нет.
func treasure(i: int) -> void:
	if i in pairs or amber.size() >= AMBER:
		pairs[i] = true
		main.hud.tell("Круги откликнулись", 2.0)
		return
	pairs[i] = true
	for k in range(AMBER - 1, -1, -1):
		if k in amber: continue
		amber[k] = true
		if k in _bits:
			_bits[k].queue_free()
			_bits.erase(k)
		break
	_tell("Клад рода", "Вдвоём круги открылись. Янтарь: %d из %d" % [amber.size(), AMBER])
	Sounds.cry(main.mine, Sounds.GLAD)
	write()
	moved.emit()


func spring() -> float: return 1.0 if quiet else JUMP[stage] + SPRING * (amber.size() / SIX)
func grit() -> float: return 1.0 if quiet else HIT[stage]
func over() -> bool: return chapter >= CHAPTERS.size()


## Заголовок, что сделать, сколько уже и сколько надо, и где это. Место пустое, если оно где угодно.
func goal() -> Dictionary:
	var play: Dictionary = main.games.goal()
	if play and run < 0: return play
	if run >= 0:
		return {name = "Забег", text = "Беги за огоньками", now = got, need = ORBS, at = _path[got], icon = "foot"}
	if not over():
		var c: Dictionary = CHAPTERS[chapter]
		var out := {name = c.name, text = c.goal, now = mini(_done(c), c.get("need", 1)), need = c.get("need", 1), at = null, icon = "keep", how = c.get("how", "")}
		match c.what:
			EAT:
				out.at = _food()
				out.icon = "leaf"
			FRIEND, KNOWN:
				out.at = _stranger()
				out.icon = "heart"
			STONE: out.at = spot(c.site)
			HOME: out.at = main.mine.home
			RUN:
				var near := INF
				for i in RUNS.size():
					var p := start_of(i)
					if p.distance_to(main.walk.position) < near:
						near = p.distance_to(main.walk.position)
						out.at = p
				out.icon = "plume"
		return out
	# вольные дела: первое, что ещё не сделано
	if best.size() < RUNS.size():
		for i in RUNS.size():
			if i not in best: return {name = "Дела вожака", text = "Пройди все забеги светлячков", now = best.size(), need = RUNS.size(), at = start_of(i), icon = "plume"}
	if amber.size() < AMBER: return {name = "Дела вожака", text = "Собери янтарь: он блестит у дороги", now = amber.size(), need = AMBER, at = null, icon = "drop"}
	var known := _known(["friend"])
	if known < Diary.KINDS: return {name = "Дела вожака", text = "Подружись с каждым видом долины", now = known, need = Diary.KINDS, at = _stranger(), icon = "heart"}
	return {name = "Долина твоя", text = "Малыш растёт. Покажи ему всё", now = 0, need = 1, at = null, icon = "heart"}


## Ближайшая еда по зубам.
func _food() -> Variant:
	var out: Variant = null
	var near := 70.0
	for f: Dictionary in main.life.foods.values():
		if f.left <= 0 or f.dish == Life.BONE or not main.life.can_eat(f.dish): continue
		var far: float = f.at.distance_to(main.walk.position)
		if far < near:
			near = far
			out = f.at - Vector3.UP * 1.4
	return out


## Ближайший взрослый зверь, с видом которого ещё не дружил. К сердитым не зовёт.
func _stranger() -> Variant:
	var out: Variant = null
	var near := 150.0
	for b: Beast in main.life.beasts.values():
		var kin: Vector2i = b.get_meta("kin")
		if kin.y or kin.x in [2, 5] and not over() or main.diary.book[kin.x].friend or main.life.act_of(b) in [Life.FLEE, Life.FIGHT, Life.THREAT, Life.DOWN]: continue
		var far: float = b.position.distance_to(main.walk.position)
		if far < near:
			near = far
			out = b.position + Vector3.UP * (b.box().end.y - 1.6)
	return out


func _done(c: Dictionary) -> int:
	match c.what:
		FRIEND: return _known(["friend"])
		KNOWN: return _known(["friend", "beaten"])
		RUN: return best.size()
	return count


func _known(how: Array) -> int:
	return main.diary.book.filter(func(b: Dictionary) -> bool: return how.any(func(m: String) -> bool: return b[m])).size()


## Занятия рядом: что это, где и как назвать. Для знаков на экране.
func around() -> Array[Dictionary]:
	var out: Array[Dictionary] = []
	if run >= 0: return out
	var me: Vector3 = main.walk.position
	for i: int in _bits:
		if me.distance_to(_bits[i].position) < 22.0: out.append({icon = "drop", at = _bits[i].position + Vector3.UP * 0.5, text = "янтарь"})
	for i: int in _starts:
		if me.distance_to(_starts[i].position) < 60.0: out.append({icon = "plume", at = _starts[i].position, text = "забег" if i not in best else "забег, %d с" % roundi(best[i])})
	out.append_array(main.games.around())
	return out


# --- места

## Сухое ровное место рядом с `to`, всегда одно и то же.
func _flat(to: Vector3, from := 2.0) -> Vector3:
	var best_ := to
	var least := INF
	for k in 90:
		var r := from + 0.16 * k
		var p := to + Vector3(sin(k * 2.4), 0, cos(k * 2.4)) * r
		var y := Land.height(p.x, p.z)
		var steep := 0.0
		for s: Vector2 in [Vector2(1, 0), Vector2(-1, 0), Vector2(0, 1), Vector2(0, -1)]: steep = maxf(steep, absf(Land.height(p.x + s.x, p.z + s.y) - y))
		var bad := steep * 4.0 + maxf(Land.water() + 0.25 - y, 0.0) * 20.0 + r * 0.05
		if not main.first.scent.clear(p.x, p.z): bad += 8.0
		if bad < least:
			least = bad
			best_ = Vector3(p.x, y, p.z)
	return best_


func spot(site: String) -> Vector3:
	if site not in _spots:
		# у дерева ствол широкий, а горячие ямы обходим
		_spots[site] = _flat(Land.sites()[site][0], 7.0 if site == "дерево" else 5.0)
	return _spots[site]


func start_of(i: int) -> Vector3:
	return _ring(i)[0]


## Круг огоньков вокруг места: только по суше и по ровному.
func _ring(i: int) -> Array[Vector3]:
	var key := "круг%d" % i
	if key not in _spots:
		var mid: Vector3 = Land.sites()[RUNS[i][0]][0]
		var all: Array[Vector3] = []
		var least := 99
		# круг поворачиваем, пока от огонька к огоньку нельзя будет бежать напрямик
		for turn in 8:
			var ring: Array[Vector3] = []
			var bent := 0
			for k in ORBS:
				var a := TAU * (k + turn / 8.0) / ORBS + i
				var next := Vector3.ZERO
				var free := false
				for r: float in [1.0, 1.18, 0.84, 1.36, 0.68]:
					next = _flat(mid + Vector3(sin(a), 0, cos(a)) * RUNS[i][1] * r, 0.0) + Vector3.UP * 0.9
					free = k == 0 or main.first.scent._straight(Vector2(ring[-1].x, ring[-1].z), Vector2(next.x, next.z)) and ring[-1].distance_to(next) < 27.0
					if free: break
				bent += int(not free)
				ring.append(next)
			if bent < least:
				least = bent
				all = ring
			if bent == 0: break
		_spots[key] = all
	return _spots[key]


func _amber_at(i: int) -> Vector3:
	var sites := ["лагуна", "кости", "мангры", "луг", "лес", "мыс", "водопад", "источники", "иглы", "овраги"]
	var rnd := RandomNumberGenerator.new()
	rnd.seed = 977 + i * 31
	var s: Array = Land.sites()[sites[i % sites.size()]]
	var a := rnd.randf() * TAU
	return _flat(s[0] + Vector3(sin(a), 0, cos(a)) * s[1] * rnd.randf_range(0.35, 1.05), 0.0)


# --- вид

static func glow(tint: Color, size: Vector2, tall := 0.0, power := 1.0) -> MeshInstance3D:
	var m := MeshInstance3D.new()
	var q := QuadMesh.new()
	q.size = size
	q.center_offset = Vector3(0, size.y * 0.5 * tall, 0)
	m.mesh = q
	var s := ShaderMaterial.new()
	s.shader = load("res://shaders/halo.gdshader")
	s.set_shader_parameter("tint", tint)
	s.set_shader_parameter("tall", tall)
	s.set_shader_parameter("power", power)
	m.material_override = s
	m.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	m.extra_cull_margin = 2.0
	return m


func _stone(i: int) -> Node3D:
	var n := StaticBody3D.new()
	n.collision_layer = 1
	var m := MeshInstance3D.new()
	var c := CylinderMesh.new()
	c.top_radius = 0.30
	c.bottom_radius = 0.62
	c.height = 2.6
	c.radial_segments = 9
	c.rings = 7
	m.mesh = c
	m.position.y = 1.0
	m.material_override = ShaderMaterial.new()
	m.material_override.shader = load("res://shaders/kin_stone.gdshader")
	n.add_child(m)
	n.set_meta("paint", m.material_override)
	var col := CollisionShape3D.new()
	col.shape = CapsuleShape3D.new()
	col.shape.radius = 0.5
	col.shape.height = 2.4
	col.position.y = 1.0
	n.add_child(col)
	n.position = spot(CHAPTERS[i].site)
	add_child(n)
	return n


func _orb(at: Vector3, big: float) -> Node3D:
	var n := Node3D.new()
	n.add_child(glow(Color(0.85, 1.0, 0.45), Vector2.ONE * 2.1 * big, 0.0, 1.7))
	n.add_child(glow(Color(1.0, 1.0, 0.85), Vector2.ONE * 0.7 * big, 0.0, 3.0))
	n.position = at
	add_child(n)
	return n


func _piece(at: Vector3) -> Node3D:
	var n := Node3D.new()
	var m := MeshInstance3D.new()
	var s := SphereMesh.new()
	s.radius = 0.15
	s.height = 0.36
	s.radial_segments = 7
	s.rings = 4
	m.mesh = s
	var paint := StandardMaterial3D.new()
	paint.albedo_color = Color(0.95, 0.48, 0.08)
	paint.emission_enabled = true
	paint.emission = Color(0.9, 0.38, 0.05)
	paint.emission_energy_multiplier = 0.55
	paint.roughness = 0.12
	m.material_override = paint
	m.position.y = 0.32
	n.add_child(m)
	var g := glow(Color(1.0, 0.62, 0.2), Vector2.ONE * 1.3, 0.0, 0.5)
	g.position.y = 0.32
	n.add_child(g)
	n.position = at
	add_child(n)
	return n


## Ставит то, что рядом, и убирает далёкое: в долине всего этого десятки.
func _tend() -> void:
	var me: Vector3 = main.walk.position
	for i in CHAPTERS.size():
		if CHAPTERS[i].what != STONE: continue
		var near := spot(CHAPTERS[i].site).distance_to(me) < 120.0
		if near and i not in _stones: _stones[i] = _stone(i)
		elif not near and i in _stones:
			_stones[i].queue_free()
			_stones.erase(i)
		if i in _stones:
			var n: Node3D = _stones[i]
			(n.get_meta("paint") as ShaderMaterial).set_shader_parameter("lit", 1.0 if i < chapter else DUSK if i == chapter else 0.0)
			var beam: Node3D = n.get_node_or_null("beam")
			if i == chapter and beam == null:
				beam = glow(Color(1.0, 0.72, 0.35), Vector2(2.6, 26.0), 1.0, 0.30)
				beam.name = "beam"
				n.add_child(beam)
			elif i != chapter and beam: beam.queue_free()
	for i in AMBER:
		if i in amber: continue
		var key := "янтарь%d" % i
		if key not in _spots: _spots[key] = _amber_at(i)
		var near: bool = _spots[key].distance_to(me) < 70.0
		if near and i not in _bits: _bits[i] = _piece(_spots[key])
		elif not near and i in _bits:
			_bits[i].queue_free()
			_bits.erase(i)
	for i in RUNS.size():
		# светлячки просыпаются, когда о них заходит речь
		var near := chapter >= 1 and run < 0 and start_of(i).distance_to(me) < 90.0
		if near and i not in _starts: _starts[i] = _orb(start_of(i), 1.7)
		elif not near and i in _starts:
			_starts[i].queue_free()
			_starts.erase(i)
	var wants: bool = not over() and CHAPTERS[chapter].what == HOME
	if wants and _egg == null:
		_egg = Egg.make(Birth.egg_size(main.mine) * 0.62, main.mine.body.hide(), 5)
		add_child(_egg)
		_egg.position = main.mine.home
	elif not wants and _egg:
		_egg.queue_free()
		_egg = null


# --- ход

func _happened(d: Dictionary) -> void:
	if not quiet and d.deed == "ate" and d.who == main.net.slot and d.dish != Life.BONE: _bite()


func _bite() -> void:
	if _ate_in > 0.0 or over() or CHAPTERS[chapter].what != EAT: return
	_ate_in = 0.6 # рыба сообщает о себе только сытостью, не считаем её дважды
	count += 1
	moved.emit()


func _process(dt: float) -> void:
	var out: bool = not quiet and main.walk.on and main.life.visible and not main.birth.busy
	_panel.visible = out
	if not out:
		if run >= 0: _stop(false)
		_full = -1.0
		_rest = 1.5
		if heir: heir.visible = false
		return
	_ate_in -= dt
	_rest -= dt
	var me: Vector3 = main.walk.position
	_in -= dt
	if _in <= 0.0:
		_in = 0.4
		_tend()
	var t := Time.get_ticks_msec() * 0.001
	for i: int in _bits:
		_bits[i].rotation.y = t * 0.9 + i
	for i: int in _starts: _starts[i].position.y = start_of(i).y + 0.18 * sin(t * 1.9 + i)
	var full: float = main.life.fullness()
	if _full >= 0.0 and full > _full + 2.0 and main.life.faint <= 0.0: _bite()
	_full = full
	_pick_up(me)
	_running(me, dt)
	if heir or age >= 0.0: _raise(dt)
	if _rest <= 0.0 and run < 0 and not over() and _met(me): _turn()
	_save_in += dt
	if _save_in > 20.0:
		_save_in = 0.0
		write()


func _met(me: Vector3) -> bool:
	var c: Dictionary = CHAPTERS[chapter]
	match c.what:
		STONE: return Vector2(me.x - spot(c.site).x, me.z - spot(c.site).z).length() < 2.6 + main.mine.body.frame().y * 0.5
		HOME: return Vector2(me.x - main.mine.home.x, me.z - main.mine.home.z).length() < 4.0 + main.mine.body.frame().y * 0.5
	return _done(c) >= c.need


## Глава кончилась: что узнал, кем стал и куда дальше.
func _turn() -> void:
	var c: Dictionary = CHAPTERS[chapter]
	var at: Vector3 = spot(c.site) + Vector3.UP * 1.6 if c.what == STONE else main.mine.position + Vector3.UP * main.mine.body.frame().z
	if c.what == HOME:
		at = main.mine.home + Vector3.UP * 0.5
		Sounds.shell(main.mine.home, Sounds.BURST, 1.0)
		age = 0.0
	_sparks(at, 26)
	chapter += 1
	count = 0
	_rest = 9.0 # слова сперва дочитают
	var was := stage
	stage = _grown()
	_tell(c.words[0], c.words[1])
	if stage > was:
		_tell("Ты теперь %s" % STAGES[stage].to_lower(), "Бежишь быстрее, прыгаешь выше, бьёшь сильнее")
		Sounds.cry(main.mine, Sounds.ROAR)
	else: Sounds.cry(main.mine, Sounds.CALL)
	_tend()
	write()
	moved.emit()


func _tell(title: String, more: String) -> void:
	main.diary._tell("", title, more, 7.0)


func _sparks(at: Vector3, n: int) -> void:
	for i in n:
		var a := randf() * TAU
		main.shore.traces.burst(at + Vector3(sin(a), randf_range(-0.5, 0.8), cos(a)) * 0.7, Vector3(sin(a) * 0.5, 1.5, cos(a) * 0.5), 1, 0.045, Color(1.0, 0.78, 0.38, 0.9))


func _pick_up(me: Vector3) -> void:
	var f: Vector3 = main.mine.body.frame()
	for i: int in _bits.keys():
		var p: Vector3 = _bits[i].position
		if Vector2(p.x - me.x, p.z - me.z).length() > 0.9 + f.y * 0.5 or absf(p.y - me.y) > 1.6 + f.z: continue
		_sparks(p + Vector3.UP * 0.3, 8)
		main.sounds._desk("friend_in", -9.0, 1.5)
		_bits[i].queue_free()
		_bits.erase(i)
		amber[i] = true
		if amber.size() % SIX == 0: _tell("Янтарь: %d из %d" % [amber.size(), AMBER], "Ноги крепнут, прыжок выше")
		else: main.hud.tell("Янтарь: %d из %d" % [amber.size(), AMBER])
		write()
		moved.emit()


# --- забег

func _running(me: Vector3, dt: float) -> void:
	if run < 0:
		for i: int in _starts:
			if _rest <= 0.0 and _touch(me, start_of(i)):
				_go(i)
				return
		return
	spent += dt
	left -= dt
	if _touch(me, _path[got]):
		_sparks(_path[got], 7)
		main.sounds._desk("friend_in", -8.0, 1.0 + 0.07 * got)
		got += 1
		if got >= ORBS:
			_stop(true)
			return
		left = _time_for(got)
		_light()
		moved.emit()
	elif left <= 0.0: _stop(false)


func _touch(me: Vector3, p: Vector3) -> bool:
	return Vector2(p.x - me.x, p.z - me.z).length() < 1.5 + main.mine.body.frame().y * 0.5 and absf(p.y - me.y) < 3.5


## Сколько секунд на следующий огонёк: бегом успеешь, шагом нет.
func _time_for(i: int) -> float:
	var far := _path[i].distance_to(_path[i - 1]) if i > 0 else 0.0
	return 3.0 + far / maxf(main.mine.body.paces().y * 0.66, 1.0)


func _go(i: int) -> void:
	run = i
	got = 1 # первый огонёк и есть начало
	spent = 0.0
	_path = _ring(i).duplicate()
	left = _time_for(got)
	main.hud.tell("Забег! Беги за огоньками", 2.0)
	_tend()
	_light()


## Светит следующий огонёк, а тот, что за ним, еле виден.
func _light() -> void:
	for o in _orbs: o.queue_free()
	_orbs.clear()
	for k in [0, 1]:
		if got + k < ORBS: _orbs.append(_orb(_path[got + k], 1.5 if k == 0 else 0.7))


func _stop(won: bool) -> void:
	var i := run
	run = -1
	_rest = 4.0
	for o in _orbs: o.queue_free()
	_orbs.clear()
	if not won:
		if main.walk.on: main.hud.tell("Огоньки улетели. Вернись к началу и попробуй ещё", 3.5)
		return
	var old: float = best.get(i, INF)
	best[i] = minf(old, spent)
	main.net.ran(i, spent)
	Sounds.cry(main.mine, Sounds.GLAD)
	_tell("Забег пройден за %d с" % roundi(spent), "Это твой лучший" if spent < old else "Лучший был %d с" % roundi(old))
	write()
	moved.emit()


# --- малыш

func _raise(dt: float) -> void:
	age += dt
	if heir == null:
		heir = Heir.new()
		heir.main = main
		add_child(heir)
		heir.place(main.mine.home if main.walk.position.distance_to(main.mine.home) < 9.0 else main.walk.position)
	heir.grown = clampf(age / GROWS_IN, 0.0, 1.0)
	heir.lead(dt)


## Свой малыш: то же тело, только маленькое. Держится рядом, догоняет, играет, откликается.
class Heir:
	extends CreatureView
	var main: Node3D
	var grown := 0.0
	var _big := 0.4
	var _yaw := 0.0
	var _go := 0.0
	var _bytes := PackedByteArray()
	var _idle := 0.0
	var _to := Vector3.ZERO
	var _say := 5.0
	var _hop := 0.0 # прыжок: высота и скорость
	var _lift := 0.0

	func place(at: Vector3) -> void:
		position = Vector3(at.x + 0.8, Land.height(at.x + 0.8, at.z), at.z)
		_to = position

	func lead(dt: float) -> void:
		dt = minf(dt, 0.05)
		if _bytes != main.mine.body.bytes():
			_bytes = main.mine.body.bytes()
			body.show(_bytes)
		visible = body.settled()
		if not visible: return
		_big = lerpf(0.38, 0.86, grown)
		if not is_equal_approx(scale.x, _big): scale = Vector3.ONE * _big
		var me: Vector3 = main.walk.position
		var f: Vector3 = main.mine.body.frame()
		var far := Vector2(me.x - position.x, me.z - position.z).length()
		if far > 45.0:
			# отстал совсем: выбегает из-за спины
			var back: Vector3 = main.camera.global_basis.z
			place(me + Vector3(back.x, 0, back.z).normalized() * 12.0)
			return
		_idle -= dt
		var near := 1.6 + f.y * (0.5 + 0.5 * _big)
		var moving: bool = main.walk.velocity.length() > 0.7
		if far > near + 2.5 or moving:
			var side := Vector3(cos(main.walk.yaw), 0, -sin(main.walk.yaw)) * (near * 0.7)
			_to = me - Vector3(sin(main.walk.yaw), 0, cos(main.walk.yaw)) * near * 0.8 + side
			_idle = randf_range(1.0, 3.0)
		elif _idle <= 0.0:
			# мама стоит: носится вокруг
			_idle = randf_range(1.6, 4.5)
			var a := randf() * TAU
			_to = me + Vector3(sin(a), 0, cos(a)) * (near + randf() * 2.2)
			if randf() < 0.35: _lift = 2.6
		var way := Vector3(_to.x - position.x, 0, _to.z - position.z)
		var p := body.paces()
		var top := clampf(way.length() * 1.6, 0.0, maxf(p.z * sqrt(_big), main.walk.velocity.length() * 1.25)) if way.length() > 0.35 else 0.0
		_go = move_toward(_go, top, dt * 14.0)
		if way.length() > 0.35: _yaw = lerp_angle(_yaw, atan2(way.x, way.z), 1.0 - exp(-dt * 8.0))
		var vel := Vector3(sin(_yaw), 0, cos(_yaw)) * _go
		var at := position + vel * dt
		_hop = maxf(_hop + _lift * dt, 0.0)
		_lift = _lift - 9.8 * dt if _hop > 0.0 or _lift > 0.0 else 0.0
		at.y = maxf(Land.height(at.x, at.z), Land.water() - f.z * _big * 0.6) + _hop
		stride(dt, at, _yaw, vel + Vector3.UP * _lift, _hop > 0.02)
		gaze = to_local(main.mine.global_position + Vector3.UP * f.z) if _go < 0.5 else null
		_say -= dt
		if _say <= 0.0:
			_say = randf_range(9.0, 22.0)
			Sounds.cry(self, Sounds.CALL if far > near + 5.0 else Sounds.GLAD if randf() < 0.5 else Sounds.MURMUR)

	## Тело шагает в своём полном росте, а мир вокруг для него во столько же раз больше.
	func _step(dt: float, at: Vector3, yaw: float, vel: Vector3, air: bool) -> void:
		var ground := PackedFloat32Array()
		for p in body.probes(at / _big, yaw, vel / _big): ground.append(_ground(p * _big, at.y) / _big)
		body.stride(dt, at / _big, yaw, vel / _big, air, ground, _skeletons)
