class_name Diary
extends Node
# Дневник игрока: кого из зверей видел, с кем подружился, кого победил, чьи кости изучил, и что ему за это открыто.
# Лежит у каждого в своём файле, в чужой игре тоже пополняется. Прежние детали открыты всем, здесь только новые.

## Что изменилось: вид и «seen», «friend», «beaten» или «bone».
signal changed(kind: int, what: String)

const FILE := "user://dnevnik.cfg"
const MARKS := ["seen", "friend", "beaten", "bone"]
const KINDS := 8
## Первая деталь-подарок. Дальше они идут по порядку видов, см. конец design.rs.
const GIFT := 61
const PALS := 3
const FAR := 14.0
## Имена в нужных падежах: подружись с кем, победи кого.
const WITH := ["Лопухом", "Тонконогом", "Валуном", "Скоком", "Шнырём", "Клыкачом", "Хохлачом", "Плескуном"]

var main: Node3D
var file := FILE
## Вид -> {seen, friend, beaten, bone, day}.
var book: Array[Dictionary] = []
## Друзья, которые пойдут с игроком и в следующий раз, не больше трёх: вид и два числа, по которым это тот самый зверь.
var pals: Array[Vector3i] = []
## В проверках, которые не про дневник, на полке открыто всё.
var open := false

var _looks := {} # вид -> сколько секунд он на виду
var _look_in := 0.0
var _greeted := false # в этом мире старых друзей уже позвали
var _greeted_home := false
var _ashore := 0.0
var _notes: Array[Moment] = []


func _init() -> void:
	var args := OS.get_cmdline_user_args()
	if args:
		# робот никогда не трогает дневник игрока
		file = "user://dnevnik-proverka-%d.cfg" % OS.get_process_id()
		open = not Array(args).any(func(a: String) -> bool: return a.begins_with("diary"))
	read()


func _ready() -> void:
	main.life.happened.connect(_happened)
	main.net.joined.connect(func(slot: int) -> void: if slot > 0: _greeted = false)
	main.net.left.connect(func(_why: String) -> void: _greeted = _greeted_home)


# --- файл

func read() -> void:
	book.clear()
	pals.clear()
	var c := ConfigFile.new()
	# нет файла или он испорчен: начинаем с чистого листа, а испорченный откладываем рядом
	if c.load(file) != OK and FileAccess.file_exists(file):
		DirAccess.rename_absolute(file, file + ".bad")
		c = ConfigFile.new()
	for k in KINDS:
		var one := {day = ""}
		for m: String in MARKS:
			var v: Variant = c.get_value("zver%d" % k, m, false)
			one[m] = v is bool and v
		var day: Variant = c.get_value("zver%d" % k, "day", "")
		if day is String: one.day = day.left(10)
		if one.friend or one.beaten: one.seen = true
		book.append(one)
	var list: Variant = c.get_value("druzya", "kto", [])
	if list is Array:
		for v: Variant in list:
			if v is Vector3i and v.x >= 0 and v.x < KINDS and v == v.clampi(0, 255) and v not in pals and pals.size() < PALS: pals.append(v)
	# в старых дневниках помнился только вид
	list = c.get_value("druzya", "vidy", [])
	if list is Array and pals.is_empty():
		for v: Variant in list:
			if v is int and v >= 0 and v < KINDS and pals.size() < PALS: pals.append(Vector3i(v, randi() % 256, 8 + randi() % 248))


func write() -> void:
	var c := ConfigFile.new()
	for k in KINDS:
		for m: String in book[k]: c.set_value("zver%d" % k, m, book[k][m])
	c.set_value("druzya", "kto", Array(pals))
	# сперва рядом, потом на место: выключенный посреди записи компьютер дневник не съест
	if c.save(file + ".new") == OK:
		DirAccess.rename_absolute(file + ".new", file)


# --- что открыто

func has(kind: int, what: String) -> bool:
	return kind >= 0 and kind < KINDS and book[kind][what]


func found() -> int:
	return book.filter(func(b: Dictionary) -> bool: return b.seen).size()


## Чей это подарок: вид или -1, если деталь обычная.
static func giver(look: int) -> int:
	return look - GIFT if look >= GIFT and look < GIFT + KINDS else -1


func locked(look: int) -> bool:
	var k := giver(look)
	return not open and k >= 0 and not (book[k].friend or book[k].beaten)


## Изучил кость: готовое тело этого зверя и его окрас.
func studied(kind: int) -> bool:
	return open or has(kind, "bone")


func hint(look: int) -> String:
	var k := giver(look)
	return "Подружись с %s или победи его" % WITH[k] if k >= 0 else ""


## Отмечает в дневнике. Правда, если это впервые.
func note(kind: int, what: String) -> bool:
	if kind < 0 or kind >= KINDS or what not in MARKS or book[kind][what]:
		return false
	var part_new := locked(GIFT + kind) and what in ["friend", "beaten"]
	var fresh: bool = not book[kind].seen
	book[kind][what] = true
	if what != "bone": book[kind].seen = true
	if fresh and book[kind].seen: book[kind].day = Time.get_date_string_from_system()
	write()
	changed.emit(kind, what)
	if part_new:
		_tell("gift%d" % kind, "Новая деталь: %s" % Look.part_name(GIFT + kind).to_lower(), "Ждёт на полке")
	elif what == "bone":
		_tell("beast%d" % (20 + kind), "%s изучен" % name_of(kind), "Его тело и окрас ждут за лепкой")
	return true


func name_of(kind: int) -> String:
	return main.life.kinds[kind].name


## Друзья по именам.
func pal_names() -> PackedStringArray:
	var out := PackedStringArray()
	for p in pals: out.append(Life.name_by(Vector2i(p.y, p.z)))
	return out


# --- жизнь на берегу

func _happened(d: Dictionary) -> void:
	var me: int = main.net.slot
	if d.get("slot", -1) != me:
		return
	if d.deed == "gift":
		note(d.kind, ["friend", "beaten", "bone"][d.gift])
	elif d.deed == "trust" and d.beast in main.life.beasts:
		var kin: Vector2i = main.life.beasts[d.beast].get_meta("kin")
		var own: Vector2i = main.life.beasts[d.beast].get_meta("own")
		var one := Vector3i(kin.x, own.x, own.y)
		if d.up and d.now >= Life.FRIEND and kin.y == 0:
			pals.erase(one)
			pals.push_front(one)
			pals.resize(mini(pals.size(), PALS))
			write()
			changed.emit(kin.x, "pals")
		elif not d.up and d.now < 9 and one in pals:
			# обидел друга: в следующий раз он не придёт
			pals.erase(one)
			write()
			changed.emit(kin.x, "pals")


func _process(dt: float) -> void:
	if not main.walk.on or not main.life.visible or main.life.quiet or main.birth.busy:
		_ashore = 0.0
		return
	_ashore += dt
	_look_in += dt
	if _look_in >= 0.25:
		_watch(_look_in)
		_look_in = 0.0
	if not _greeted and _ashore > 1.5:
		_greet()


## Увидел: зверь рядом и в кадре дольше секунды.
func _watch(dt: float) -> void:
	var cam := get_viewport().get_camera_3d()
	if cam == null:
		return
	var here := {}
	for b: Beast in main.life.near(24, FAR):
		if cam.is_position_in_frustum(b.global_position + Vector3.UP * b.body.frame().z * 0.6): here[b.get_meta("kin").x] = true
	for k in KINDS:
		_looks[k] = _looks.get(k, 0.0) + dt if k in here else 0.0
		if _looks[k] >= 1.0 and not book[k].seen:
			main.hud.tell("Новый зверь: %s" % name_of(k))
			note(k, "seen")


## Старые друзья приходят к гнезду игрока, один раз за игру, дома и в гостях.
func _greet() -> void:
	var home: Vector3 = main.mine.home
	if Vector2(main.walk.position.x - home.x, main.walk.position.z - home.z).length() > 10.0:
		return
	_greeted = true
	if main.net.rules(): _greeted_home = true
	for p in pals: main.life._ask({plea = "old", kind = p.x, own = p.y, own2 = p.z})


# --- что сказать

func _tell(pic: String, title: String, more: String, secs := 5.0) -> void:
	var m := Moment.new()
	m.pic = Look.thumb(pic)
	m.title = title
	m.more = more
	m.left = secs
	_notes.append(m)
	if _notes.size() == 1: _show_next()


func _show_next() -> void:
	if _notes.is_empty():
		return
	var m := _notes[0]
	m.done.connect(func() -> void:
		_notes.pop_front()
		_show_next())
	main.hud.add_child(m)
	main.sounds._desk("clay_stick")
	main.sounds._desk("friend_in", -4.0, 1.12)


## Где живёт: ближайшее гнездо, как оно далеко и в какую сторону смотреть.
func home_of(kind: int) -> String:
	var ashore: bool = main.walk.on
	var me: Vector3 = main.walk.position if ashore else main.mine.home
	var best := {}
	for n: Dictionary in Fauna.nests():
		if n.kind == kind and (best.is_empty() or me.distance_to(n.at) < me.distance_to(best.at)): best = n
	if best.is_empty():
		return ""
	var at: Vector3 = best.at
	var place := "берег"
	var near := INF
	var sites := Land.sites()
	for s: String in sites:
		var d := Vector2(at.x - sites[s][0].x, at.z - sites[s][0].z).length()
		if sites[s][1] > 0.0 and d < sites[s][1] * 1.4 and d / sites[s][1] < near:
			near = d / sites[s][1]
			place = s
	var to := Vector2(at.x - me.x, at.z - me.z)
	var far := int(round(to.length() / 5.0)) * 5
	if far < 10:
		return "Живёт рядом: %s" % place
	var words := "Живёт: %s, %d м" % [place, far]
	if ashore:
		var cam: Basis = main.camera.global_basis
		var ahead := Vector2(-cam.z.x, -cam.z.z).normalized()
		var right := Vector2(cam.x.x, cam.x.z).normalized()
		var a := rad_to_deg(atan2(to.dot(right), to.dot(ahead)))
		words += ", впереди" if absf(a) < 30.0 else ", позади" if absf(a) > 150.0 else ", справа" if a > 0.0 else ", слева"
	return words


## Новое вверху экрана: деталь и две строки, на пять секунд.
class Moment:
	extends Control
	signal done
	var pic: Texture2D
	var title := ""
	var more := ""
	var left := 5.0
	var _in := 0.0
	const HIGH := 108.0

	func _ready() -> void:
		mouse_filter = MOUSE_FILTER_IGNORE
		z_index = 12

	func _process(dt: float) -> void:
		left -= dt
		_in = move_toward(_in, 1.0 if left > 0.0 else 0.0, dt * 4.0)
		if left <= 0.0 and _in <= 0.0:
			done.emit()
			queue_free()
		queue_redraw()

	func _draw() -> void:
		var bold := Look.font(true)
		var plain := Look.font()
		var words := maxf(bold.get_string_size(title, HORIZONTAL_ALIGNMENT_LEFT, -1, Look.MID).x, plain.get_string_size(more, HORIZONTAL_ALIGNMENT_LEFT, -1, Look.SMALL).x)
		var side := 150.0 if pic else 0.0
		var wide := side + words + 58.0
		var screen := get_viewport_rect().size
		var e := ease(_in, 0.35)
		var r := Rect2((screen.x - wide) * 0.5, 112.0 - 24.0 * (1.0 - e), wide, HIGH)
		var s := StyleBoxFlat.new()
		s.bg_color = Color(Look.NIGHT, 0.80 * e)
		s.set_corner_radius_all(20)
		draw_style_box(s, r)
		if pic:
			var t := Vector2(pic.get_size())
			var k := minf(132.0 / t.x, 92.0 / t.y) * (1.0 + 0.10 * (1.0 - e))
			var c := Vector2(r.position.x + 22.0 + 66.0, r.get_center().y)
			draw_texture_rect(pic, Rect2(c - t * k * 0.5, t * k), false, Color(1, 1, 1, e))
		var x := r.position.x + side + 26.0
		draw_string(bold, Vector2(x, r.position.y + 49), title, HORIZONTAL_ALIGNMENT_LEFT, -1, Look.MID, Color(Look.PAPER, e))
		draw_string(plain, Vector2(x, r.position.y + 81), more, HORIZONTAL_ALIGNMENT_LEFT, -1, Look.SMALL, Color(Look.SOFT, Look.SOFT.a * e))
