class_name Sounds
extends Node
# Уши игры. Сам смотрит, что происходит: кто ступил, что взяли с лотка, далеко ли вода, и подбирает звук.
# Остальные скрипты о нём не знают. Кому нужен звук нарочно, зовёт Sounds.hit или Sounds.cry.

## Зверь подал голос по клавише: об этом должен узнать сосед.
signal called(what: int)

enum { MURMUR, GLAD, ROAR, EFFORT, OOF, PAIN, CALL, SNARL, FEAR, GROWL }
const CRIES := 10
## Голоса записаны у настоящих зверей: кто говорит и сколько он весил. Тяжелее его, значит, ниже.
const VOICES := {
	bison = 500.0, cow = 450.0, deer = 110.0, sheep = 60.0, goat = 38.0, horse = 380.0, crane = 60.0, fowl = 25.0, squirrel = 7.0,
	fox = 25.0, dog = 70.0, beast = 220.0, frog = 12.0, seal = 130.0, trunk = 420.0,
}
const WORDS := ["murmur", "glad", "roar", "effort", "oof", "pain", "call", "snarl", "fear", "growl"]
## Чьим голосом говорит каждый вид из долины, по порядку `Life.kinds`.
const KIN_VOICE := ["deer", "crane", "bison", "squirrel", "fox", "beast", "fowl", "seal"]
## Что со скорлупой: толкнулись изнутри, побежала трещина, развалилась.
enum { KNOCK, CRACK, BURST }

const PLACE := "res://sounds/"
const SETTINGS := "user://sound.cfg"
## Дорожки: общая, звери, берег, мастерская.
const TRACKS := ["Master", "Звери", "Берег", "Лепка"]
const HIT := {body = "hit_body", stone = "hit_stone", wood = "hit_wood", ground = "hit_ground", water = "splash"}

static var me: Sounds

var main: Node3D
## Громкость дорожек от 0 до 1, ровно посередине обычная.
var wish := [0.5, 0.5, 0.5, 0.5]
var mute := false
## В проверках чужие настройки не читаем и не портим.
var still := false
## Сколько каких звуков сыграно: для проверок.
var played := {}

var _bank := {}
var _last := {}
var _near: Array[AudioStreamPlayer3D] = []
var _flat: Array[AudioStreamPlayer] = []
var _clock := 0.0 # своё время: в записи ролика кадр длиннее секундомера
var _turn := 0
var _turn_flat := 0
var _beasts := {} # CreatureView -> что о нём помним
var _quiet := {} # вид звука -> миг, раньше которого он молчит
var _rings := {}
var _lap := AudioStreamPlayer3D.new()
var _sea := 12.0 # метров до воды
var _edge := Vector3.ZERO
var _look_round := 0
var _found := INF
var _found_at := Vector3.ZERO
var _far_in := 4.0
var _hand := {mode = 0, look = -1, part = -1, landed = false, at = Vector2.ZERO, went = 0.0, parts = 0, wheel = 0.0}


func _init() -> void:
	process_priority = 10 # после всех: видит уже готовый кадр
	for i in range(1, TRACKS.size()):
		if AudioServer.get_bus_index(TRACKS[i]) < 0:
			AudioServer.add_bus()
			AudioServer.set_bus_name(AudioServer.bus_count - 1, TRACKS[i])
			AudioServer.set_bus_send(AudioServer.bus_count - 1, "Master")
	# сколько бы ни звучало разом, хрипа не будет
	var stop := AudioEffectHardLimiter.new()
	stop.ceiling_db = -1.0
	AudioServer.add_bus_effect(0, stop)


func _enter_tree() -> void:
	me = self


func _exit_tree() -> void:
	if me == self:
		me = null


func _ready() -> void:
	still = not OS.get_cmdline_user_args().is_empty()
	var c := ConfigFile.new()
	if not still and c.load(SETTINGS) == OK:
		for i in wish.size():
			wish[i] = clampf(c.get_value("громкость", TRACKS[i], 0.5), 0.0, 1.0)
		mute = c.get_value("громкость", "тихо", false)
	_apply()
	for i in 28:
		var p := AudioStreamPlayer3D.new()
		p.bus = TRACKS[1]
		p.attenuation_filter_cutoff_hz = 9000.0
		p.max_db = 6.0
		add_child(p)
		_near.append(p)
	for i in 14:
		var p := AudioStreamPlayer.new()
		p.bus = TRACKS[3]
		add_child(p)
		_flat.append(p)
	for what: String in ["surf", "wind", "insects", "rain", "night", "air"]:
		var p := AudioStreamPlayer.new()
		p.bus = TRACKS[2]
		p.volume_db = -60.0
		p.stream = _ring(what)
		add_child(p)
		_rings[what] = p
		if p.stream:
			p.play(randf() * p.stream.get_length()) # каждый раз с другого места
	_lap.bus = TRACKS[2]
	_lap.unit_size = 3.0
	_lap.volume_db = -60.0
	_lap.stream = _ring("lap")
	add_child(_lap)
	if _lap.stream:
		_lap.play()
	get_tree().node_added.connect(_meet)
	_meet_all(get_tree().root)
	_later.call_deferred()


## Удар и физика приходят со своими сигналами. Пока их нет в игре, звук просто ждёт.
func _later() -> void:
	if main.get("strikes"):
		hear_strikes(main.get("strikes"))
	called.connect(main.net.cry)
	main.net.cry_came.connect(_heard)
	var walk: Walk = main.walk
	if walk.has_signal("bumped"):
		walk.connect("bumped", func(at: Vector3, speed: float, what: int) -> void:
			if what == 2:
				# бок о бок: глухой толчок, а не шлепок
				var h: float = _beast(main.mine).heavy
				_at(_pick("weight"), at, lerpf(-9.0, 4.0, clampf(speed / 7.0, 0.0, 1.0)), lerpf(1.35, 0.85, h), 6.0)
			else:
				hit(at, ["stone", "wood"][clampi(what, 0, 1)], clampf(speed / 14.0, 0.05, 0.6))
			if speed > 6.5:
				_cry(main.mine, OOF))


## Кто объявляет удары: сигналы `swung` и `landed`, см. docs/07-strike.md.
func hear_strikes(from: Object) -> void:
	if from.has_signal("began"):
		from.connect("began", _strain)
	if from.has_signal("snapped"):
		from.connect("snapped", bite)
	if from.has_signal("swung"):
		from.connect("swung", swing)
	if from.has_signal("landed"):
		from.connect("landed", func(view: CreatureView, at: Vector3, _way: Vector3, power: float, what: int) -> void:
			hit(at, ["body", "stone", "wood", "grass", "ground", "water"][clampi(what, 0, 5)], power)
			if what == 0 and power > 0.12:
				_hurt(view, at))


# --- громкость

func set_wish(track: int, v: float) -> void:
	wish[track] = clampf(v, 0.0, 1.0)
	mute = false
	_apply()


func save() -> void:
	if still:
		return
	var c := ConfigFile.new()
	for i in wish.size():
		c.set_value("громкость", TRACKS[i], wish[i])
	c.set_value("громкость", "тихо", mute)
	c.save(SETTINGS)


func _apply() -> void:
	for i in TRACKS.size():
		var bus := AudioServer.get_bus_index(TRACKS[i])
		AudioServer.set_bus_mute(bus, (i == 0 and mute) or wish[i] < 0.01)
		# ухо слышит доли, а не ватты: середина 0 дБ, край +9, у нуля почти тишина
		AudioServer.set_bus_volume_db(bus, 9.0 * (wish[i] * 2.0 - 1.0) if wish[i] >= 0.5 else linear_to_db(pow(maxf(wish[i] * 2.0, 0.001), 1.6)))


# --- запасы

func _all(what: String) -> Array:
	if what not in _bank:
		var list := []
		for i in 8:
			var p := "%s%s_%d" % [PLACE, what, i]
			if ResourceLoader.exists(p + ".wav"): list.append(load(p + ".wav"))
			elif ResourceLoader.exists(p + ".ogg"): list.append(load(p + ".ogg"))
			else: break
		if list.is_empty() and ResourceLoader.exists(PLACE + what + ".wav"):
			list.append(load(PLACE + what + ".wav"))
		_bank[what] = list
	return _bank[what]


func _ring(what: String) -> AudioStream:
	var p := PLACE + what + ".ogg"
	if not ResourceLoader.exists(p):
		return null
	var s: AudioStreamOggVorbis = load(p)
	s.loop = true
	return s


## Любой из похожих, только не тот же, что в прошлый раз.
func _pick(what: String) -> AudioStream:
	var list := _all(what)
	if list.is_empty():
		return null
	var i := randi() % list.size()
	if list.size() > 1 and i == _last.get(what, -1):
		i = (i + 1 + randi() % (list.size() - 1)) % list.size()
	_last[what] = i
	played[what] = played.get(what, 0) + 1
	return list[i]


## Не чаще, чем раз в `gap` секунд.
func _may(what: String, gap: float) -> bool:
	var now := _clock
	if now < _quiet.get(what, -1.0):
		return false
	_quiet[what] = now + gap
	return true


## Звук в мире. `size`: с какого расстояния он слышен в полную силу.
func _at(s: AudioStream, at: Vector3, db: float, pitch := 1.0, size := 4.5, track := 1) -> AudioStreamPlayer3D:
	if s == null or db < -50.0:
		return null
	var p: AudioStreamPlayer3D
	for i in _near.size():
		_turn = (_turn + 1) % _near.size()
		p = _near[_turn]
		if not p.playing:
			break
	p.stop()
	p.stream = s
	p.bus = TRACKS[track]
	p.position = at
	p.volume_db = db
	p.pitch_scale = clampf(pitch, 0.25, 4.0)
	p.unit_size = size
	p.play()
	return p


## Звук мастерской: он на столе, а не в мире.
func _desk(what: String, db := 0.0, pitch := 1.0) -> void:
	var s := _pick(what)
	if s == null:
		return
	_turn_flat = (_turn_flat + 1) % _flat.size()
	var p := _flat[_turn_flat]
	p.stream = s
	p.volume_db = db
	p.pitch_scale = pitch * randf_range(0.985, 1.015)
	p.play()


# --- звери

## Насколько зверь тяжёлый: 0 с кошку, 1 с быка и больше.
static func _heavy(kilos: float) -> float:
	return clampf(log(maxf(kilos, 1.0) / 8.0) / log(120.0), 0.0, 1.0)


func _beast(view: CreatureView) -> Dictionary:
	if view not in _beasts:
		var b := {
			kilos = 60.0, heavy = 0.4, legs = 4, air = false, high = 0.0, step = 0.0, tune = 0.2, bytes = PackedByteArray(), parts = -1,
			tone = 1.0, cries = [], was = -1, plume = false, fret = 0.0, was_fear = 0.0, drag = null, dragged = "", murmur = randf_range(4.0, 9.0), mouth = null,
		}
		for i in CRIES:
			b.cries.append([])
		if view.has_meta("kin"):
			b.kin = view.get_meta("kin")
		_beasts[view] = b
		view.stepped.connect(func(at: Vector3, _yaw: float, _r: float, kind: int, force: float, _way: Vector3) -> void: _step(view, at, kind, force))
		# те же сигналы, по которым летят брызги и пыль: звук и картинка не расходятся
		view.fell.connect(func(at: Vector3, speed: float, _r: float, _way: Vector3) -> void: _touch_down(view, at, speed))
		view.lifted.connect(func(at: Vector3, _r: float, force: float, _way: Vector3) -> void: _pull_out(view, at, force))
		view.changed.connect(func() -> void: b.tune = 0.35)
		view.flapped.connect(func(at: Vector3, power: float) -> void: _flap(at, power, b.plume))
		view.tree_exited.connect(func() -> void: _beasts.erase(view))
	return _beasts[view]


## Что под лапой. После дождя сухого песка не бывает.
static func under(at: Vector3) -> String:
	var land := Land.height(at.x, at.z)
	if land < Land.water() - 0.02 and at.y < Land.water() + 0.05:
		return "water"
	if at.y > land + 0.06:
		return "stone"
	if Land.grass(at.x, at.z) > 0.45:
		return "grass"
	return "wet" if land < Land.water() + 0.12 or wetness() > 0.5 else "sand"


## Насколько всё вокруг мокрое от дождя, от 0 до 1.
static func wetness() -> float:
	return me.main.weather.soaked if me and me.main else 0.0


func _step(view: CreatureView, at: Vector3, kind: int, force: float) -> void:
	var b := _beast(view)
	if "kin" in b and (not _by_ear(at, 24.0) or not _may("herd", 0.045)):
		return # от целого стада слышен топот, а не каждая лапа
	var on := under(at)
	var now := _clock
	# шесть лап разом не должны греметь вшестеро
	var crowd := -2.5 * log(maxf(b.legs / 4.0, 0.5)) / log(2.0) - (5.0 if now - b.step < 0.035 else 0.0)
	b.step = now
	var h: float = b.heavy
	var db := lerpf(-13.0, -1.0, sqrt(force)) + lerpf(-7.0, 2.5, h) + crowd
	var pitch := lerpf(1.32, 0.76, h) * randf_range(0.94, 1.07)
	_at(_pick("step_" + on), at, db + (2.0 if on == "water" else 0.0), pitch)
	if on in ["grass", "stone"] and wetness() > 0.4:
		# мокрая трава и лужицы на камне
		_at(_pick("step_water"), at, db - 11.0, pitch * 1.45)
	if on == "stone" and kind in [1, 2]:
		_at(_pick("step_hoof" if kind == 1 else "step_claws"), at, db - 2.0, pitch)
	if on != "water":
		_at(_pick("weight"), at, lerpf(-34.0, -1.0, h) + lerpf(-10.0, 1.0, force) + crowd, lerpf(1.5, 0.72, h) * randf_range(0.95, 1.05), lerpf(4.0, 8.0, h))


func _by_ear(at: Vector3, far: float) -> bool:
	var cam := get_viewport().get_camera_3d()
	return cam != null and cam.global_position.distance_to(at) < far


func _take_off(view: CreatureView) -> void:
	var b := _beast(view)
	var at := view.global_position
	var h: float = b.heavy
	var on := under(at)
	_at(_pick("step_" + on), at, lerpf(-3.0, 5.0, h), lerpf(1.25, 0.72, h))
	_at(_pick("swing"), at + Vector3.UP * 0.4, -13.0, lerpf(1.2, 0.6, h))
	if randf() < 0.75:
		_cry(view, EFFORT, -3.0)


## Лапа вырвалась из воды: за ней тянется шлейф капель.
func _pull_out(view: CreatureView, at: Vector3, force: float) -> void:
	if view.has_meta("kin") and not _by_ear(at, 18.0):
		return
	if force < 0.12 or Land.height(at.x, at.z) > Land.water() - 0.05 or at.y > Land.water() + 0.25:
		return
	var h: float = _beast(view).heavy
	_at(_pick("step_water"), at, lerpf(-20.0, -8.0, sqrt(force)) + lerpf(-4.0, 2.0, h), lerpf(1.75, 1.15, h) * randf_range(0.93, 1.08))


## Брюхо по земле и бока в воде: звучит, пока зверь движется.
func _drag(view: CreatureView, b: Dictionary, pace: float, air: bool, dt: float) -> void:
	var at := view.global_position
	var lies: float = view.body.stance().w
	var land := Land.height(at.x, at.z)
	var sunk := clampf((Land.water() - at.y) / maxf(view.body.frame().z, 0.2), 0.0, 1.0)
	var fast := clampf(pace / maxf(view.body.paces().z, 0.5), 0.0, 1.0)
	var what := ""
	var much := 0.0
	if fast > 0.02 and not air:
		if sunk > 0.12 and land < Land.water() - 0.05:
			what = "wade"
			much = smoothstep(0.12, 0.45, sunk)
		elif lies > 0.35 and at.y < land + 0.35:
			what = "drag_grass" if Land.grass(at.x, at.z) > 0.45 else "drag_sand"
			much = smoothstep(0.35, 0.8, lies)
	var p: AudioStreamPlayer3D = b.drag
	if p == null:
		if what == "":
			return
		p = AudioStreamPlayer3D.new()
		p.bus = TRACKS[1]
		p.volume_db = -60.0
		p.attenuation_filter_cutoff_hz = 9000.0
		p.unit_size = 4.5
		view.add_child(p)
		b.drag = p
	var want := -60.0
	if what and (b.dragged == what or p.volume_db < -38.0):
		if b.dragged != what or not p.playing:
			b.dragged = what
			p.stream = _ring(what)
			if p.stream:
				p.play(randf() * p.stream.get_length())
			played[what] = played.get(what, 0) + 1
		want = lerpf(-17.0, -3.0, sqrt(fast)) + lerpf(-5.0, 3.0, b.heavy) + lerpf(-12.0, 0.0, much)
	p.position = Vector3(0, 0.15, 0)
	p.volume_db = move_toward(p.volume_db, want, dt * 130.0)
	p.pitch_scale = lerpf(lerpf(1.15, 0.85, b.heavy), lerpf(1.4, 1.05, b.heavy), fast)
	if p.playing and want < -50.0 and p.volume_db < -50.0:
		p.stop()


func _touch_down(view: CreatureView, at: Vector3, speed: float) -> void:
	if speed < 1.6 or view.has_meta("kin") and not _by_ear(at, 30.0):
		return
	var b := _beast(view)
	var k := clampf((speed - 1.6) / 8.0, 0.0, 1.0)
	var h: float = b.heavy
	var on := under(at)
	if on == "water":
		_at(_pick("splash"), at, lerpf(-10.0, 1.0, k) + lerpf(-5.0, 3.0, h), lerpf(1.35, 0.78, h), 6.0)
	else:
		_at(_pick("step_" + on), at, lerpf(-4.0, 5.0, k) + lerpf(-3.0, 3.0, h), lerpf(1.1, 0.62, h))
		_at(_pick("weight"), at, lerpf(-12.0, 3.0, k) + lerpf(-12.0, 3.0, h), lerpf(1.3, 0.62, h), 7.0)
		if on in ["sand", "wet"] and k > 0.45:
			_at(_pick("hit_ground"), at, lerpf(-22.0, -7.0, k) + lerpf(-4.0, 3.0, h), lerpf(1.2, 0.75, h))
	if k > 0.55 and randf() < 0.8:
		_cry(view, OOF)
	elif k > 0.12 and randf() < 0.45 and _may("land%d" % view.get_instance_id(), 2.5):
		_cry(view, EFFORT, -3.0)


## Напрягся на замахе. Не каждый раз и не одинаково: то кряхтит, то огрызается.
func _strain(view: CreatureView, how: int) -> void:
	if how == 6:
		# рта нет: из всего укуса остаётся короткий звук в нос
		_cry(view, SNARL if randf() < 0.5 else EFFORT, 1.0)
	elif randf() < (0.55 if Strikes.oral(how) else 0.42) and _may("strain%d" % view.get_instance_id(), 0.9):
		_cry(view, SNARL if randf() < (0.65 if Strikes.oral(how) else 0.35) else EFFORT, randf_range(-3.0, 0.0))


## Рот сомкнулся: клюв клацнул, пасть захлопнулась, хобот шлёпнул. Чем зверь тяжелее, тем ниже.
func bite(view: CreatureView, at: Vector3, power: float, how: int) -> void:
	if how < 3 or how > 5:
		return
	var h: float = _beast(view).heavy
	_at(_pick(["bite_beak", "bite_jaws", "bite_trunk"][how - 3]), at, lerpf(-4.0, 3.0, clampf(power, 0.0, 1.0)), lerpf(1.35, 0.72, h) * randf_range(0.94, 1.07), 6.0)


## Мах крыльев: чем больше зверь, тем ниже и тяжелее воздух. Кожа хлопает, перья шуршат.
func _flap(at: Vector3, power: float, plume: bool) -> void:
	_at(_pick("wing_feather" if plume else "wing_skin"), at, lerpf(-9.0, -1.0, power) + randf_range(-1.0, 0.5), lerpf(1.25, 0.70, power) * randf_range(0.94, 1.06), 7.0)


## Рыба бьётся в лапах или во рту.
static func flop(at: Vector3, much := 1.0) -> void:
	if me:
		me._at(me._pick("flop"), at, lerpf(-14.0, -3.0, much), randf_range(0.92, 1.12))


## Рыба выпрыгнула или упала обратно: лёгкий плюх, а не всплеск от целого зверя. Издали его не слышно.
static func plop(at: Vector3, power: float) -> void:
	var cam := me.get_viewport().get_camera_3d() if me else null
	if cam and cam.global_position.distance_to(at) < 26.0:
		me._at(me._pick("step_water"), at, lerpf(-14.0, -5.0, power), randf_range(1.25, 1.55), 3.5, 2)


## Мелкая живность, виды по порядку из critters.gd. Свои записи ей не нужны: крылья, вода, песок и дальние голоса уже есть.
func critter(what: int, at: Vector3, power: float) -> void:
	var cam := get_viewport().get_camera_3d()
	if cam == null or cam.global_position.distance_to(at) > (70.0 if what in [Critters.CRY, Critters.HERON] else 30.0):
		return
	match what:
		Critters.BURST, Critters.FLUTTER:
			# стая снялась: хлопки россыпью, сначала густо, потом реже
			var small := what == Critters.FLUTTER
			for i in 3 + int(7.0 * power):
				get_tree().create_timer(i * 0.055 + 0.012 * i * i * randf()).timeout.connect(func() -> void:
					_at(_pick("wing_feather"), at + Vector3(randf_range(-1.5, 1.5), 0.4 + i * 0.12, randf_range(-1.5, 1.5)), (-17.0 if small else -9.0) + randf_range(-3.0, 1.0) - i * 0.6, randf_range(2.3, 2.9) if small else randf_range(1.35, 1.75), 5.0, 2))
		Critters.CRY:
			_voice([0, 0, 4][randi() % 3], at, lerpf(-13.0, -7.0, power), randf_range(0.88, 1.06), 11.0)
		Critters.CHIRP:
			_voice([1, 2, 5][randi() % 3], at, -19.0, randf_range(0.95, 1.2), 4.0)
		Critters.HERON:
			_voice(3, at, -8.0, randf_range(0.85, 0.98), 9.0)
		Critters.SCUTTLE:
			if _may("scuttle", 0.12):
				for i in 3:
					get_tree().create_timer(i * 0.07).timeout.connect(func() -> void: _at(_pick("step_sand"), at, -17.0 - i * 2.0, randf_range(2.3, 3.0), 2.5, 2))
		Critters.PLOP:
			plop(at, power)
		Critters.HOP:
			_at(_pick("step_grass"), at, -17.0, randf_range(2.0, 2.6), 2.5, 2)
		Critters.FLICK, Critters.STAB:
			_at(_pick("step_water"), at, -17.0, randf_range(1.7, 2.1), 3.0, 2)


## Один определённый голос из дальних: у каждого вида он свой.
func _voice(i: int, at: Vector3, db: float, pitch: float, size: float) -> void:
	var list := _all("far")
	if i < list.size(): _at(list[i], at, db, pitch, size, 2)


## Схватил лапами: взмах, шлепок когтей по шкуре.
static func snatch(at: Vector3) -> void:
	if me:
		me._at(me._pick("swing"), at, -5.0, 1.15)
		me._at(me._pick("hit_body"), at, -9.0, 1.25)


## Прожевал и проглотил. Чем зверь тяжелее, тем ниже.
static func eat(view: CreatureView) -> void:
	if me == null:
		return
	var head := view.global_transform * (view.body.nodes()[0] as Vector3)
	me._at(me._pick("munch" if me._beast(view).get("who", "") in ["fox", "dog", "beast", "seal", "frog"] else "eat"), head, -2.0, lerpf(1.3, 0.75, me._beast(view).heavy) * randf_range(0.95, 1.05), 6.0)
	view.body.say(0.35, 0.8)


## Скорлупа: KNOCK, CRACK или BURST. `power` от 0 до 1, `kilos` вес того, кто внутри: в большом яйце всё ниже.
static func shell(at: Vector3, what: int, power: float, kilos := 150.0) -> void:
	what = clampi(what, KNOCK, BURST)
	if me == null or not me._may("shell%d%s" % [what, Vector3i(at)], 0.05):
		return
	var h := _heavy(kilos)
	var k := sqrt(clampf(power, 0.0, 1.0))
	var file: String = ["shell_knock", "shell_crack", "shell_burst"][what]
	var db := lerpf([-15.0, -14.0, -9.0][what], [-3.0, 0.0, 3.0][what], k)
	me._at(me._pick(file), at, db, lerpf(1.32, 0.76, h) * randf_range(0.95, 1.06), 6.0)


## Солома в гнезде зашуршала под телом.
static func straw(at: Vector3, power: float) -> void:
	if me and me._may("straw%s" % Vector3i(at), 0.12):
		me._at(me._pick("straw"), at, lerpf(-12.0, 1.0, sqrt(clampf(power, 0.0, 1.0))), randf_range(0.90, 1.10), 6.0)


## Отряхнулся: шкура хлопает по бокам. Тяжёлый трясётся реже и ниже: и то и другое делает высота.
static func shake(view: CreatureView) -> void:
	if me == null or view == null:
		return
	var h: float = me._beast(view).heavy
	var mid := view.global_position + Vector3.UP * view.body.frame().z * 0.7
	me._at(me._pick("shake"), mid, lerpf(-5.0, 2.0, h), lerpf(1.30, 0.78, h) * randf_range(0.96, 1.04), 6.0)


## Рука или голова пошла вперёд.


func swing(view: CreatureView, at: Vector3, power: float, how := 0) -> void:
	_at(_pick("swing_big" if how in [1, 2, 5, 7] or power > 0.6 else "swing"), at, lerpf(-9.0, 2.0, clampf(power, 0.0, 1.0)) - (4.0 if Strikes.oral(how) else 0.0), lerpf(1.35, 0.72, clampf(power, 0.0, 1.0)) * randf_range(0.93, 1.07))


## Кому попало: зверь рядом с местом удара, но не тот, кто бил.
func _hurt(by: CreatureView, at: Vector3) -> void:
	var best: CreatureView = null
	for v: CreatureView in _beasts:
		if v != by and (best == null or v.global_position.distance_to(at) < best.global_position.distance_to(at)):
			best = v
	if best and best.global_position.distance_to(at) < 3.0 and randf() < 0.7:
		_cry(best, PAIN)


## Удар обо что угодно: "body", "stone", "wood", "grass", "ground", "water". `power` от 0 до 1.
static func hit(at: Vector3, what: String, power: float) -> void:
	if me == null:
		return
	power = clampf(power, 0.0, 1.0)
	# обе руки пришли разом: это один удар
	if not me._may("hit_%s%s" % [what, Vector3i(at)], 0.08) or (what == "body" and not me._may("hit_body", 0.05)):
		return
	var db := lerpf(-15.0, 3.0, sqrt(power))
	var pitch := lerpf(1.30, 0.78, power) * randf_range(0.94, 1.07)
	if what == "grass":
		me._at(me._pick("step_grass"), at, db + 5.0, pitch)
		me._at(me._pick("step_grass"), at, db + 2.0, pitch * 0.8)
	else:
		me._at(me._pick(HIT.get(what, "hit_ground")), at, db, pitch, 6.0)
		if what == "ground" and under(at) == "grass":
			me._at(me._pick("step_grass"), at, db + 3.0, pitch * 0.85)


## Голос зверя: 0 бормочет, 1 рад, 2 рык, 3 толкнулся, 4 тяжело сел, 5 больно, 6 зовёт, 7 огрызнулся, 8 испугался, 9 угрожает.
static func cry(view: CreatureView, what: int) -> void:
	if me and view:
		me._cry(view, what)


func _cry(view: CreatureView, what: int, db := 0.0) -> void:
	var b := _beast(view)
	var list: Array = b.cries[clampi(what, 0, CRIES - 1)]
	if list.is_empty():
		return
	# рык, боль и испуг перебивают, остальное ждёт, пока зверь договорит
	if b.mouth and b.mouth.playing and b.mouth.get_meta("whose", null) == view:
		if what in [MURMUR, GLAD, EFFORT, OOF, CALL, SNARL, GROWL] or b.mouth.get_meta("what", 0) in ([what, PAIN, ROAR] if what == FEAR else [what]):
			return
		b.mouth.stop()
	var i := randi() % list.size()
	if list.size() > 1 and i == b.was:
		i = (i + 1) % list.size()
	b.was = i
	b.murmur = randf_range(9.0, 20.0)
	if what in [FEAR, GROWL, SNARL, ROAR]:
		b.fret = maxf(b.fret, randf_range(1.8, 3.6)) # не частит
	played["cry%d" % what] = played.get("cry%d" % what, 0) + 1
	var head := view.global_transform * (view.body.nodes()[0] as Vector3)
	# рот открыт, пока зверь кричит: на рыке во всю ширь, на бормотании чуть-чуть
	view.body.say([0.22, 0.5, 1.0, 0.35, 0.5, 0.85, 0.9, 0.7, 0.4, 0.25][clampi(what, 0, CRIES - 1)], list[i].get_length() / b.tone)
	b.mouth = _at(list[i], head, db, b.tone * randf_range(0.96, 1.04), 14.0 if what == ROAR else 10.0 if what == CALL else 8.0 if what == FEAR else 6.0)
	if b.mouth:
		b.mouth.set_meta("whose", view)
		b.mouth.set_meta("what", what)


## Тело изменилось: узнать вес и подобрать голос. Пока лепят, ждём.
func _learn(view: CreatureView, b: Dictionary, dt: float) -> void:
	if b.tune <= 0.0:
		return
	if view == main.mine and main.hud.editor.busy():
		return
	b.tune -= dt
	if b.tune > 0.0:
		return
	if not view.body.settled():
		b.tune = 0.05 # вес известен только у достроенного тела
		return
	b.tune = 0.0
	var bytes := view.body.bytes()
	if bytes == b.bytes:
		return
	b.bytes = bytes
	b.kilos = view.body.measures().z
	b.heavy = _heavy(b.kilos)
	b.legs = maxi(view.body.soles().size() / 7, 1)
	var many := view.body.parts()
	if view != main.mine and b.parts >= 0 and many > b.parts:
		# сосед что-то прилепил: слышно и у тебя
		_at(_pick("clay_stick"), view.global_position + Vector3.UP * 0.8, -4.0)
	b.parts = many
	b.plume = Voice.feathered(bytes)
	_give(b, _voice_of(Voice.mouth(bytes), b.kilos))


## Кто травоядный, тот не рычит: голос идёт ото рта, а от веса, чей именно.
static func _voice_of(mouth: int, kilos: float) -> String:
	var fur := mouth >= 10
	match mouth % 10:
		0: return "fowl" if kilos < 55.0 else "crane"
		1: return "trunk"
		2: return "fox" if kilos < 35.0 else "dog" if kilos < 130.0 else "beast"
		3: return "frog" if kilos < 70.0 else "seal"
		4:
			for w: Array in [[14.0, "squirrel", "squirrel"], [45.0, "goat", "goat"], [80.0, "sheep", "goat"], [210.0, "deer", "deer"], [420.0, "horse", "deer"]]:
				if kilos < w[0]: return w[1] if fur else w[2]
			return "bison" if fur else "cow"
	return "frog"


func _give(b: Dictionary, who: String) -> void:
	b.who = who
	b.tone = clampf(pow(VOICES[who] / maxf(b.kilos, 0.5), 0.24), 0.6, 1.7)
	b.cries = []
	for w: String in WORDS:
		b.cries.append(_all("voice/%s_%s" % [who, w]))


## То же для дикого: вид известен, голос у вида свой, а детёныш просто легче и пищит выше.
func _learn_kin(view: CreatureView, b: Dictionary, dt: float) -> void:
	b.tune = maxf(b.tune - dt, 0.0)
	if b.get("known", false) or b.tune > 0.0:
		return
	b.known = true
	b.kilos = main.life.kilos(view)
	b.heavy = _heavy(b.kilos)
	b.legs = maxi(view.body.soles().size() / 7, 1)
	b.plume = Voice.feathered(view.body.bytes())
	_give(b, KIN_VOICE[b.kin.x])


func _live(view: CreatureView, b: Dictionary, air: bool, pace: float, dt: float) -> void:
	var moving := pace > 0.4
	var y := view.global_position.y
	var up: float = (y - b.high) / maxf(dt, 0.001)
	b.high = y
	if air and not b.air and up > 0.4:
		_take_off(view)
	b.air = air
	_drag(view, b, pace, air, dt)
	_mood(view, b, dt)
	# на берегу зверь подаёт голос и сам: стоя чаще, на бегу реже
	b.murmur -= dt * (0.0 if view.anger > 0.3 or view.fear > 0.3 else 0.4 if moving or air else 1.0)
	if b.murmur <= 0.0:
		b.murmur = randf_range(9.0, 20.0)
		if view == main.mine and main.walk.on and randf() < 0.45:
			call_out(CALL)
		elif not moving and not air:
			_cry(view, MURMUR)


## Лицо и голос заодно: испугался, и сразу пискнул, злится, и глухо рычит. Настроение у всех на экранах одно, поэтому по сети это не шлём.
func _mood(view: CreatureView, b: Dictionary, dt: float) -> void:
	b.fret -= dt
	var jolt: bool = view.fear > 0.6 and b.was_fear <= 0.6
	b.was_fear = view.fear
	if jolt:
		b.fret = randf_range(0.10, 0.35) # сначала вздрогнул, потом пискнул
	if b.fret > 0.0:
		return
	if view.fear > 0.35:
		_cry(view, FEAR, lerpf(-7.0, 0.0, view.fear))
	elif view.anger > 0.35:
		_cry(view, GROWL, lerpf(-7.0, 0.0, view.anger))
	else:
		return
	b.fret = maxf(b.fret, randf_range(1.8, 3.6))


## Мой зверь подаёт голос, и сосед слышит то же самое.
func call_out(what: int) -> void:
	_cry(main.mine, what)
	called.emit(what)


## Сосед подал голос. На рык мой зверь отзывается, но зовом, а не рыком: иначе они перекликались бы без конца.
func _heard(slot: int, what: int) -> void:
	var v: CreatureView = main.views.get(slot)
	cry(v, what)
	if what == ROAR and v and main.walk.on and v.global_position.distance_to(main.mine.global_position) < 30.0 and _may("answer", 5.0):
		_reply = randf_range(0.7, 1.4)


## Увидел соседа рядом: здоровается. Снова поздоровается, только если они разошлись и встретились опять.
func _meet_friends(dt: float) -> void:
	if _reply > 0.0:
		var b := _beast(main.mine)
		if _reply > dt or not (b.mouth and b.mouth.playing): _reply -= dt # сперва договорит
		if _reply <= 0.0 and main.walk.on:
			call_out(CALL)
	for slot: int in main.far:
		var f: FarWalk = main.far[slot]
		var far := INF if f.home or not main.walk.on else f.view.global_position.distance_to(main.mine.global_position)
		if far > 16.0:
			_met.erase(slot)
		elif far < 10.0 and slot not in _met:
			_met[slot] = true
			if _reply <= 0.0 and _may("greet", 12.0):
				_reply = randf_range(0.3, 0.9)


# --- берег

func _shore(dt: float) -> void:
	var cam := get_viewport().get_camera_3d()
	if cam == null:
		return
	var ear := cam.global_position
	# ищем ближайшую воду понемногу: по лучу за кадр
	var a := _look_round * TAU / 24.0
	var land := Land.water()
	for r: float in [0.0, 1.5, 3.0, 5.0, 7.5, 11.0, 16.0, 24.0, 36.0]:
		if r >= _found:
			break
		var p := ear + Vector3(cos(a) * r, 0, sin(a) * r)
		if Land.height(p.x, p.z) < land:
			_found = r
			_found_at = Vector3(p.x, land, p.z)
			break
	_look_round = (_look_round + 1) % 24
	if _look_round == 0:
		_sea = minf(_found, 48.0)
		if _found < INF:
			_edge = _found_at
		_found = INF
	var high := maxf(ear.y - land - 2.0, 0.0)
	var soft := 1.0 - exp(-dt * 1.6)
	var k := smoothstep(0.0, 40.0, _sea + high)
	var open := clampf(Land.grass(ear.x, ear.z), 0.0, 1.0)
	var sky: Weather = main.weather
	var dark := sky.dark()
	var out: bool = main.walk.on
	# воздух в ушах: на лету, в прыжке с высоты и в чужих лапах
	var rush: float = main.walk.velocity.length() if out and main.walk.air else 0.0
	var fast := smoothstep(3.0, 13.0, rush)
	var want := {air = lerpf(-60.0, -7.0, sqrt(fast)), night = lerpf(-60.0, -15.0, sqrt(dark)) + 4.0 * k - 22.0 * sky.rain, surf = lerpf(-7.0, -21.0, sqrt(k)), wind = lerpf(-15.0, -9.0, k) + (1.8 * main.updraft.lift(main.walk.position) if main.walk.fly else 0.0), insects = lerpf(-33.0, -21.0, open * k) - 30.0 * dark - 25.0 * sky.rain, rain = lerpf(-60.0, -8.0 if out else -17.0, sqrt(sky.rain))}
	for what: String in _rings:
		var p: AudioStreamPlayer = _rings[what]
		p.volume_db = lerpf(p.volume_db, want[what], 1.0 - exp(-dt * 5.0) if what == "air" else soft)
	(_rings.air as AudioStreamPlayer).pitch_scale = lerpf(0.75, 1.45, fast)
	_lap.position = _lap.position.lerp(_edge, soft)
	_lap.volume_db = lerpf(_lap.volume_db, -10.0, soft)
	# кто-то живёт вдали и иногда подаёт голос
	_far_in -= dt
	if _far_in <= 0.0:
		_far_in = randf_range(6.0, 19.0) if randf() < 0.75 else randf_range(0.7, 1.8)
		var night := dark > 0.45
		if night:
			_far_in = randf_range(9.0, 24.0)
		elif sky.hour > 5.0 and sky.hour < 8.0:
			_far_in *= 0.45 # на рассвете поют все сразу
		if sky.rain > 0.3:
			_far_in *= 2.5 # в дождь прячутся
		var way := Vector3(randf_range(0.2, 1.0), 0, randf_range(-1.0, 1.0)).normalized()
		var p := Vector3(ear.x, 0, ear.z) + way * randf_range(16.0, 42.0)
		p.y = Land.height(p.x, p.z) + randf_range(2.0, 7.0)
		# днём голос идёт оттуда, где птица и правда есть; никого рядом нет, значит, поёт кто-то в кронах
		var bird: Vector3 = main.critters.singer(ear) if not night else Vector3.INF
		if bird.distance_to(ear) < 55.0: p = bird
		if p.y > land + 2.0:
			_at(_pick("dark" if night else "far"), p, randf_range(-13.0, -6.0), randf_range(0.90, 1.12), 11.0, 2)

	# гром: сначала ливень разойдётся, потом загремит. Вспышки не видно, гроза за горами
	if sky.rain > 0.7:
		_thunder_in -= dt
		if _thunder_in <= 0.0:
			_thunder_in = randf_range(16.0, 48.0)
			var a2 := randf() * TAU
			_at(_pick("thunder"), ear + Vector3(cos(a2) * 50.0, 22.0, sin(a2) * 50.0), randf_range(-9.0, 0.0) - (0.0 if out else 9.0), randf_range(0.78, 1.08), 55.0, 2)
	else:
		_thunder_in = maxf(_thunder_in, 5.0)
	# дождь кончился, а с листьев капает, всё реже
	if out and sky.soaked > 0.15 and sky.rain < 0.35:
		_drip_in -= dt
		if _drip_in <= 0.0:
			_drip_in = randf_range(0.12, 0.7) / sky.soaked
			var q := ear + Vector3(randf_range(-6.0, 6.0), 0, randf_range(-6.0, 6.0))
			q.y = maxf(Land.height(q.x, q.z), land)
			_at(_pick("drip"), q, randf_range(-15.0, -4.0), randf_range(0.8, 1.3), 3.0, 2)


var _thunder_in := 9.0
var _drip_in := 0.0


# --- мастерская

func _meet_all(n: Node) -> void:
	_meet(n)
	for c in n.get_children(true):
		_meet_all(c)


## На экране появилось что-то новое: если это можно нажать, оно зазвучит.
func _meet(n: Node) -> void:
	if not n is Control or n.has_meta("звук"):
		return
	if n is BaseButton:
		n.set_meta("звук", true)
		n.pressed.connect(func() -> void: _desk("ui_tap", -3.0))
		n.mouse_entered.connect(_hover)
	elif n is Slider:
		n.set_meta("звук", true)
		n.value_changed.connect(func(_v: float) -> void: _notch())
	elif n.has_signal("pressed") or n.has_signal("taken"):
		n.set_meta("звук", true)
		if n.has_signal("hovered"):
			n.connect("hovered", func(on: bool) -> void:
				if on:
					_hover())
		if n.has_signal("pressed"):
			n.connect("pressed", func() -> void: _pressed(n))
		if n.has_signal("taken"):
			# что именно везёт сигнал, звуку всё равно
			var tail: int = n.get_signal_list().filter(func(s: Dictionary) -> bool: return s.name == "taken")[0].args.size()
			n.connect("taken", (func() -> void:
				if _paint(n):
					_desk("brush")).unbind(tail))


static func _paint(n: Node) -> bool:
	var s := String(n.name)
	return s.begins_with("cover") or s.begins_with("pattern") or s.begins_with("palette") or s.begins_with("color")


func _hover() -> void:
	if _may("hover", 0.045):
		_desk("ui_hover", -4.0)


func _notch() -> void:
	if _may("notch", 0.045):
		_desk("ui_notch", -5.0)


func _pressed(n: Control) -> void:
	var s := String(n.name)
	if n.get("disabled"):
		return
	if s in ["undo", "redo"]:
		if _may(s, 0.03):
			_desk(s, -2.0)
	elif s == "dice":
		_desk("rattle")
	elif s.begins_with("beast"):
		_desk("clay_stick", -3.0, 0.8)
	elif _paint(n):
		_desk("brush")
	elif s != "paw" and s != "trash":
		_desk("ui_tap", -3.0)


## Что сейчас делают руки на столе. Редактор ничего не сообщает, всё видно по нему самому.
func _hands(dt: float) -> void:
	var e: Editor = main.hud.editor
	var was: int = _hand.mode
	var now: int = e.mode
	var carry := now == Editor.CARRY or now == Editor.END
	var held := was == Editor.CARRY or was == Editor.END
	var parts := e.body().parts()
	if carry and not held:
		_desk("clay_take" if e._look >= 0 else "clay_pluck")
	elif held and not carry:
		if e.part >= 0:
			_desk("clay_stick")
			if _hand.look >= 0 and randf() < 0.55:
				_cry(main.mine, GLAD, -3.0)
		else:
			_desk("clay_toss")
	elif not held and not carry and parts < _hand.parts and _hand.part >= 0 and e.part < 0:
		_desk("clay_toss")
	elif carry and e._landed and not _hand.landed:
		if _may("notch", 0.09):
			_desk("ui_notch", -3.0, 0.8)
	var at := e._mouse
	if now in [Editor.NODE, Editor.SKIN, Editor.TIP, Editor.JOINT, Editor.RING]:
		_hand.went += at.distance_to(_hand.at)
		var ring := now == Editor.RING
		if _hand.went > (15.0 if ring else 24.0):
			var fast := clampf(_hand.went / maxf(dt, 0.004) / 2500.0, 0.0, 1.0)
			_hand.went = 0.0
			if ring:
				_notch()
			elif _may("pull", 0.085):
				_desk("clay_pull", lerpf(-8.0, 0.0, fast), lerpf(0.88, 1.2, fast))
	else:
		_hand.went = 0.0
	if e._wheel != _hand.wheel and e._wheel_quiet > 0.0:
		_notch()
	_hand.wheel = e._wheel
	_hand.mode = now
	_hand.look = e._look
	_hand.part = e.part
	_hand.landed = e._landed
	_hand.at = at
	_hand.parts = parts


# --- каждый кадр

var _reply := 0.0 # через сколько отозваться
var _met := {} # с кем уже поздоровался
var _walking := false
var _friends := 1
var _tugs := 0

func _process(dt: float) -> void:
	_clock += dt
	_shore(dt)
	var walk: Walk = main.walk
	for v: CreatureView in main.views.values():
		var b := _beast(v)
		_learn(v, b, dt)
		if v == main.mine:
			_live(v, b, walk.on and walk.air, walk.speed if walk.on else 0.0, dt)
		elif main.views.find_key(v) in main.far:
			var f: FarWalk = main.far[main.views.find_key(v)]
			_live(v, b, f.air, 0.0 if f.home else f.pace, dt)
		else:
			_live(v, b, false, 0.0, dt)
	if main.life.visible:
		# ближайшие дикие: шаги приходят сигналами, здесь голос, шорох брюха и плеск
		for v in main.life.near(6, 26.0):
			var b := _beast(v)
			_learn_kin(v, b, dt)
			_live(v, b, false, main.life.pace(v), dt)
	# рвётся из чужих лап
	var tugs: int = walk._tugs if walk.carrier.is_valid() else 0
	if tugs > _tugs:
		_at(_pick("swing"), walk.position + Vector3.UP * 0.4, -6.0, 1.1)
		_cry(main.mine, EFFORT)
	_tugs = tugs
	_meet_friends(dt)
	if walk.on != _walking:
		_walking = walk.on
		_desk("go_out" if _walking else "go_home", -4.0)
	if not _walking:
		_hands(dt)
	var friends: int = main.net.players()
	if friends != _friends:
		_desk("friend_in" if friends > _friends else "friend_out")
		_friends = friends


func _unhandled_key_input(e: InputEvent) -> void:
	if not e is InputEventKey or not e.pressed or e.echo or get_viewport().gui_get_focus_owner() is LineEdit:
		return
	if e.physical_keycode == KEY_M and not e.is_command_or_control_pressed():
		mute = not mute
		_apply()
		save()
	elif e.physical_keycode == KEY_R and main.walk.on:
		if _may("roar", 1.1):
			call_out(ROAR)
			main.life.roar()
	elif e.is_command_or_control_pressed() and not main.walk.on and e.physical_keycode in [KEY_Z, KEY_Y]:
		var back: bool = e.physical_keycode == KEY_Z and not e.shift_pressed
		if (main.mine.body.can_undo() if back else main.mine.body.can_redo()) and _may("undo" if back else "redo", 0.03):
			_desk("undo" if back else "redo", -2.0)
