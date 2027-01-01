class_name Games
extends Node3D
# Игры на поляне у гнёзд: мяч, салки, царь горы, а ещё парные круги по долине и общий рёв.
# Мяч и счёт ведёт хозяин игры (Net.rules), толкнул ли мяч, решает тот, кто толкал: он видел, как дошла лапа.
# Круги и рёв каждый считает сам: для них хватает того, что видно на экране.

enum { NONE, TAG, HILL }

const R := 0.5 # радиус мяча, м
const GATES := 6
const GOAL := 2.3 # насколько близко к середине круга надо закатить
const DRAG := 0.25
const KEEP := 9.0 # через сколько секунд без касаний пасы забываются
const TAG_FOR := 90.0
const HILL_FOR := 60.0
const ENOUGH := 20.0 # столько секунд на горе, и ты царь
const SAFE := 1.5 # только что осаленный не может сразу осалить в ответ
const PEAK := 3.2
const PAIR := 2.3
const PAIRS := ["кости", "луг", "лес", "источники"]
const PACK_FOR := 10.0
const PACK := 1.15

var main: Node3D
var quiet := false # в проверках не про игры мяч под ногами не мешается

# мяч
var at := Vector3.ZERO
var vel := Vector3.ZERO
var hits := 0 # сколько раз подряд подбросили, не уронив
var passes := 0
var goals := 0
var gate := 0
var last := -1 # кто трогал последним
# общая игра
var what := NONE
var who := -1
var left := 0.0
var score := [0.0, 0.0, 0.0, 0.0]

var _spots := {}
var _ball: Node3D
var _skin: MeshInstance3D
var _rings := {} # имя -> круг света
var _slip := Vector3.ZERO # насколько нарисованный мяч ещё не догнал настоящий
var _mine_in := 0.0 # сам только что толкнул: хозяин об этом ещё не знает
var _bump_in := 0.0
var _idle := 99.0 # давно ли трогали
var _tell_in := 0.0
var _say_in := 0.0
var _safe := 0.0
var _rest := 0.0
var _wet := 0.0
var _roars := {} # кто -> когда ревел
var _pack := 0.0
var _both := 0.0
var _pair_rest := {}
var _asked := false


func _init() -> void:
	var args := OS.get_cmdline_user_args()
	quiet = not args.is_empty() and not Array(args).any(func(a: String) -> bool: return a.begins_with("games"))


func _ready() -> void:
	if quiet: return
	at = spot("мяч") + Vector3.UP * (R + 0.02)
	main.net.ball_came.connect(_ball_came)
	main.net.play_came.connect(_play_came)
	main.net.ran_came.connect(_ran_came)
	main.net.arrived.connect(func(slot: int) -> void:
		main.net.tell(_ball_bytes(), slot)
		main.net.tell(_play_bytes(), slot))
	main.net.player_gone.connect(func(slot: int) -> void:
		_roars.erase(slot)
		if what != NONE and main.net.rules(): _over() if folk().size() < 2 else _pass_on(slot))
	main.net.joined.connect(func(slot: int) -> void: if slot > 0: _stop())
	main.net.left.connect(func(_why: String) -> void: _stop())
	main.net.cry_came.connect(func(slot: int, cry: int) -> void: if cry == Sounds.ROAR: roared(slot))
	main.net.strike_came.connect(func(slot: int, m: Dictionary) -> void: if m.kind == "hit": struck(slot, m.whom))
	main.sounds.called.connect(func(cry: int) -> void: if cry == Sounds.ROAR: roared(main.net.slot))


# --- места: одинаковые у всех, потому что считаются только по земле, камням и стволам

func spot(name_: String) -> Vector3:
	if name_ in _spots: return _spots[name_]
	var home: Vector3 = Land.sites()["лагуна"][0]
	var p := Vector3.ZERO
	match name_:
		"мяч": p = _open(home, 9.0, [])
		"салки": p = _open(spot("мяч"), 7.0, [spot("мяч")])
		"гора": p = _open(spot("мяч"), 16.0, [spot("салки")])
		_:
			if name_.begins_with("круг"):
				var i := int(name_.substr(4))
				var a := TAU * i * 2.0 / GATES + (0.5 if i >= GATES / 2 else 0.0)
				var off := [spot("мяч"), spot("гора"), spot("салки")]
				for k in i: off.append(spot("круг%d" % k))
				p = _open(spot("мяч") + Vector3(sin(a), 0, cos(a)) * 15.0, 0.0, off)
			else:
				# «пара0а» и «пара0б»: второй круг в семи шагах от первого
				var s: Array = Land.sites()[PAIRS[int(name_.substr(4, 1))]]
				if name_.ends_with("а"): p = _open(s[0], 9.0, [])
				else: p = _open(spot(name_.trim_suffix("б") + "а"), 7.0, [])
	_spots[name_] = p
	return p


## Сухое ровное место не ближе `from` от `to` и в стороне от `off`.
func _open(to: Vector3, from: float, off: Array) -> Vector3:
	if "твёрдое" not in _spots:
		var hard: Array[Vector3] = []
		for s: Array in Land.stones():
			if s[1].y > 0.35: hard.append(Vector3(s[0].x, s[1].x * 0.5, s[0].z))
		var trees := Land.plant(4)
		for k in range(0, trees.size(), 16): hard.append(Vector3(trees[k + 3], 0.3, trees[k + 11]))
		for i in 4: hard.append(Vector3(Land.place(i).x, 2.5, Land.place(i).z))
		_spots["твёрдое"] = hard
	var near: Array = _spots["твёрдое"].filter(func(h: Vector3) -> bool: return Vector2(h.x - to.x, h.z - to.z).length() < from + 20.0)
	var best := to
	var least := INF
	for k in 120:
		var r := from + 0.13 * k
		var p := to + Vector3(sin(k * 2.4), 0, cos(k * 2.4)) * r
		var y := Land.height(p.x, p.z)
		var steep := 0.0
		for n in 8: steep = maxf(steep, absf(Land.height(p.x + 2.0 * sin(n * TAU / 8.0), p.z + 2.0 * cos(n * TAU / 8.0)) - y))
		var bad := steep * 3.0 + maxf(Land.water() + 0.35 - y, 0.0) * 30.0 + (r - from) * 0.12
		for h: Vector3 in near: bad += maxf(h.y + 2.2 - Vector2(h.x - p.x, h.z - p.z).length(), 0.0) * 3.0
		for o: Vector3 in off: bad += maxf(7.0 - Vector2(o.x - p.x, o.z - p.z).length(), 0.0) * 3.0
		if bad < least:
			least = bad
			best = Vector3(p.x, y, p.z)
	return best


# --- для остальных

func pace() -> float: return PACK if _pack > 0.0 else 1.0


## Кто сейчас на берегу: номер -> где стоит.
func folk() -> Dictionary:
	var out := {}
	if main.walk.on: out[main.net.slot] = main.walk.position
	for s: int in main.far:
		if not main.far[s].home and main.views.get(s): out[s] = main.views[s].position
	return out


func named(slot: int) -> String:
	return "ты" if slot == main.net.slot else "сосед" if main.net.players() < 3 else "игрок %d" % (slot + 1)


## Идёт общая игра: её цель важнее главы.
func goal() -> Dictionary:
	if quiet or what == NONE: return {}
	var rows := PackedStringArray()
	for s: int in folk(): rows.append("%s %d" % [named(s), roundi(score[s])])
	var line := "  ·  ".join(rows)
	var near: Variant = null
	if what == TAG:
		var me: bool = who == main.net.slot
		if me:
			var far := INF
			for s: int in folk():
				if s != who and folk()[s].distance_to(main.walk.position) < far:
					far = folk()[s].distance_to(main.walk.position)
					near = folk()[s]
		elif who in folk(): near = folk()[who]
		return {name = "Салки", text = "Ты водишь! Догони и ударь" if me else "Убегай: водит %s" % named(who), now = 0, need = 1, at = near, icon = "claw" if me else "foot", how = "Кто сколько водил, с:  " + line, clock = left}
	return {name = "Царь горы", text = "Гора твоя, держись!" if who == main.net.slot else "Стой в круге один" if who < 0 else "На горе %s. Сбрось!" % named(who), now = 0, need = 1, at = spot("гора") + Vector3.UP, icon = "crown", how = "На горе, с:  " + line, clock = left}


## Знаки для экрана.
func around() -> Array[Dictionary]:
	var out: Array[Dictionary] = []
	if quiet or not main.walk.on: return out
	var me: Vector3 = main.walk.position
	if at.distance_to(me) < 45.0: out.append({icon = "ball", at = at + Vector3.UP * 1.1, text = "мяч: бей, толкай" if _idle > 20.0 else "пасов %d" % passes if passes else "мяч"})
	if _idle < 25.0 and at.distance_to(me) < 45.0: out.append({icon = "keep", at = spot("круг%d" % gate) + Vector3.UP * 2.4, text = "закати сюда: +%d" % (1 + passes)})
	if what == NONE and folk().size() > 1:
		if spot("салки").distance_to(me) < 45.0: out.append({icon = "claw", at = spot("салки") + Vector3.UP * 2.2, text = "салки: коснись"})
		if spot("гора").distance_to(me) < 45.0: out.append({icon = "crown", at = spot("гора") + Vector3.UP * 2.4, text = "царь горы: встаньте вдвоём"})
	for i in PAIRS.size():
		var far := spot("пара%dа" % i).distance_to(me)
		if far > 30.0: continue
		# подпись у того круга, что дальше: на ближнем уже стоят
		var first := far > spot("пара%dб" % i).distance_to(me)
		for side: String in ["а", "б"]:
			out.append({icon = "people", at = spot("пара%d%s" % [i, side]) + Vector3.UP * 1.8, text = "нужен второй: игрок или друг-зверь" if (side == "а") == first else ""})
	return out


# --- мяч

## Удар прошёл от `from` до `to`: задел ли мяч. Плечо в `root`.
func strike(root: Vector3, from: Vector3, to: Vector3, r: float, power: float) -> bool:
	if quiet or not _ball or not _ball.visible: return false
	var near := minf(at.distance_to(Geometry3D.get_closest_point_to_segment(at, root, to)), at.distance_to(Geometry3D.get_closest_point_to_segment(at, from, to)))
	if near > R + r + 0.25: return false
	# летит туда, куда смотрит игрок, и немного вверх: так пасуют и бьют по кругу
	var look: float = main.camera.yaw + PI
	var side: Vector3 = at - main.walk.position
	var way := (Vector3(sin(look), 0, cos(look)) + Vector3(side.x, 0, side.z).limit_length(1.0) * 0.25).normalized()
	_kick(way * (5.0 + 8.5 * power) + Vector3.UP * (3.4 + 2.6 * power + (1.4 if at.y > Land.height(at.x, at.z) + R + 0.3 else 0.0)))
	return true


## Где мяч, если до него можно достать: туда и целит удар.
func reach(look: float, far: float) -> Variant:
	if quiet or not _ball or not _ball.visible: return null
	var to: Vector3 = at - main.walk.position
	var gap := Vector2(to.x, to.z).length() - R
	return to if gap < far + 1.0 and absf(angle_difference(look, atan2(to.x, to.z))) < 0.6 else null


func _kick(v: Vector3) -> void:
	_sound(v.length())
	_mine_in = 0.3
	if main.net.rules(): _touched(main.net.slot, at, v)
	else:
		vel = v
		_idle = 0.0
		main.net.kick(at, v)


## Хозяин: мяч толкнули.
func _touched(slot: int, from: Vector3, v: Vector3) -> void:
	if slot != last and last >= 0 and _idle < KEEP: passes = mini(passes + 1, 99)
	elif _idle >= KEEP: passes = 0
	last = slot
	at = from
	vel = v
	_idle = 0.0
	hits += 1
	if hits >= 3: _high(hits)
	_send_ball(true)


func _high(n: int) -> void:
	if main.walk.on and at.distance_to(main.walk.position) < 40.0: main.hud.tell("Мяч в воздухе: %d подряд%s" % [n, ", рекорд!" if main.tale.juggled(n) else ""], 1.6)


func _sound(speed: float) -> void:
	main.sounds._at(main.sounds._pick("hit_body"), at, lerpf(-14.0, -2.0, clampf(speed / 14.0, 0.0, 1.0)), randf_range(1.25, 1.4))


func _ball_bytes() -> PackedByteArray:
	return Wire.ball(maxi(last, 0), at, vel, hits, passes, goals, gate)


func _send_ball(sure := false) -> void:
	_tell_in = 0.066 if vel.length() > 0.05 else 1.0
	main.net.tell(_ball_bytes(), -1, sure)


func _ball_came(slot: int, m: Dictionary) -> void:
	if quiet: return
	if main.net.rules():
		if (m.at as Vector3).distance_to(at) < 5.0: _touched(slot, m.at, m.vel)
		return
	if m.goals > goals: _scored(m.goals - goals, m.who)
	if m.hits > hits and m.hits >= 3: _high(m.hits)
	if m.who != last or m.hits > hits:
		_idle = 0.0
		if m.who != main.net.slot: _sound((m.vel as Vector3).length())
	last = m.who
	hits = m.hits
	passes = m.pass
	goals = m.goals
	gate = m.gate
	if _mine_in > 0.0: return
	_slip = (_slip + at - m.at) if at.distance_to(m.at) < 4.0 else Vector3.ZERO
	at = m.at
	vel = m.vel


func _fly(dt: float) -> void:
	var land := Land.height(at.x, at.z)
	var sea := Land.water()
	var floor_ := land + R
	var low := at.y <= floor_ + 0.02
	vel.y -= Walk.GRAVITY * 0.8 * dt
	if land < sea and at.y < sea + R * 0.4:
		# плавает, как сухой плод
		vel.y += (Walk.GRAVITY * 0.8 + 14.0 * (sea + R * 0.2 - at.y)) * dt
		vel *= exp(-1.6 * dt)
	vel *= exp(-(0.75 if low else DRAG) * dt)
	var step := vel * dt
	if step.length() > 0.001:
		var q := PhysicsRayQueryParameters3D.create(at, at + step.normalized() * (step.length() + R), Strikes.SOLID)
		var hit := get_world_3d().direct_space_state.intersect_ray(q)
		if hit and hit.normal.y < 0.75 and vel.dot(hit.normal) < 0.0:
			if vel.length() > 2.0: _sound(vel.length() * 0.7)
			vel = vel.bounce(hit.normal) * 0.62
			step = vel * dt
	at += step
	land = Land.height(at.x, at.z)
	if at.y < land + R:
		at.y = land + R
		var n := Vector3(Land.height(at.x - 0.3, at.z) - Land.height(at.x + 0.3, at.z), 0.6, Land.height(at.x, at.z - 0.3) - Land.height(at.x, at.z + 0.3)).normalized()
		var into := vel.dot(n)
		if into < 0.0:
			vel -= n * into * (1.58 if into < -1.6 else 1.0)
			if into < -2.5: _sound(-into)
		if main.net.rules() and hits and _idle > 0.25: hits = 0
		if vel.length() < 0.25 and n.y > 0.985: vel = Vector3.ZERO


## Мяч задевает телом тот, кто идёт; чужих зверей считает хозяин.
func _bumps(dt: float) -> void:
	_bump_in -= dt
	if _bump_in > 0.0: return
	var all: Array[CreatureView] = []
	if main.walk.on and main.walk.steed == null: all.append(main.mine)
	if main.net.rules(): all.append_array(main.life.near(6, 14.0))
	for v in all:
		if v.position.distance_to(at) > v.box().size.length() + 1.5: continue
		var t: Vector4 = v.body.touch(v.global_transform.affine_inverse() * at)
		if t.w > R: continue
		var out := v.global_basis * Vector3(t.x, t.y, t.z)
		var flat := Vector3(out.x, 0, out.z).normalized()
		var run: Vector3 = main.walk.velocity if v == main.mine else v.global_basis.z * 1.5
		var push := maxf(Vector3(run.x, 0, run.z).dot(flat), 0.0) * 1.25 + 0.8
		at += out * (R - t.w)
		at.y = maxf(at.y, Land.height(at.x, at.z) + R)
		if vel.dot(flat) < push:
			var v2 := flat * push + Vector3.UP * (0.28 * push + maxf(out.y, 0.0) * 1.5)
			_bump_in = 0.12
			if push > 1.6:
				if v == main.mine: _kick(v2)
				else: _touched(maxi(last, 0), at, v2)
			else:
				vel = v2
				if not main.net.rules():
					_mine_in = 0.2
					main.net.kick(at, v2)
				else: _send_ball()
		return


func _goal_in() -> void:
	var p := spot("круг%d" % gate)
	if _idle > 20.0 or Vector2(at.x - p.x, at.z - p.z).length() > GOAL or at.y > p.y + 2.2: return
	var plus := 1 + passes
	goals += plus
	gate = (gate + 1 + randi() % (GATES - 1)) % GATES
	passes = 0
	hits = 0
	vel *= 0.3
	_scored(plus, last)
	_send_ball(true)


func _scored(plus: int, slot: int) -> void:
	if not main.walk.on or at.distance_to(main.walk.position) > 60.0: return
	main.tale._sparks(at + Vector3.UP * 0.6, 22)
	main.sounds._desk("friend_in", -3.0, 1.2)
	main.hud.tell("Гол! %s: +%d%s. Всего %d" % ["Ты" if slot == main.net.slot else named(slot).capitalize(), plus, " за пасы" if plus > 1 else "", goals + (0 if main.net.rules() else plus)], 3.0)
	if folk().get(slot, Vector3.INF).distance_to(main.walk.position) < 40.0 and main.views.get(slot): Sounds.cry(main.views[slot], Sounds.GLAD)


# --- салки и гора

## Кто-то из игроков ударил игрока. Говорит хозяину.
func struck(by: int, whom: int) -> void:
	if quiet or not main.net.rules() or what != TAG or by != who or whom == by or _safe > 0.0: return
	who = whom
	_safe = SAFE
	_news()
	_say()


func _begin(game: int, first: int) -> void:
	what = game
	who = first
	left = TAG_FOR if game == TAG else HILL_FOR
	score = [0.0, 0.0, 0.0, 0.0]
	_safe = SAFE
	_hail()
	_say()


func _hail() -> void:
	if not main.walk.on: return
	main.sounds._desk("friend_in", -3.0, 0.8)
	main.hud.tell("Салки! %s" % ("Водишь ты" if who == main.net.slot else "Водит %s" % named(who)) if what == TAG else "Царь горы: %d секунд в круге" % roundi(ENOUGH), 3.0)


func _news() -> void:
	if not main.walk.on or what != TAG: return
	main.sounds._desk("friend_in", -6.0, 0.7 if who == main.net.slot else 1.3)
	main.hud.tell("Тебя осалили! Теперь водишь ты" if who == main.net.slot else "Теперь водит %s" % named(who), 2.2)


## Игрок вышел посреди игры: если водил он, водит другой.
func _pass_on(slot: int) -> void:
	if who != slot: return
	who = -1 if what == HILL else folk().keys()[0]
	_say()


func _over() -> void:
	_result()
	_stop()
	_rest = 8.0
	_say()


func _stop() -> void:
	what = NONE
	who = -1
	left = 0.0


## Кто победил: в салках кто меньше водил, на горе кто дольше стоял.
func _result() -> void:
	if not main.walk.on: return
	var best := -1
	for s: int in folk():
		if best < 0 or (score[s] < score[best] if what == TAG else score[s] > score[best]): best = s
	if best < 0 or folk().size() < 2: return
	var mine: bool = best == main.net.slot
	main.tale._tell("Ты победил!" if mine else "Победил %s" % named(best), ("Водил всего %d с" if what == TAG else "Продержался на горе %d с") % roundi(score[best]))
	main.sounds._desk("friend_in", -2.0, 1.25 if mine else 0.9)
	if mine: main.tale._sparks(main.mine.position + Vector3.UP * main.mine.body.frame().z, 26)
	if main.views.get(best): Sounds.cry(main.views[best], Sounds.ROAR if mine else Sounds.GLAD)


func _play_bytes() -> PackedByteArray:
	return Wire.play(what, who, left, PackedFloat32Array(score))


func _say() -> void:
	_say_in = 1.0
	main.net.tell(_play_bytes())


func _play_came(m: Dictionary) -> void:
	if quiet: return
	var was := what
	var had := who
	if m.what == NONE and was != NONE:
		if left < 1.5 or score.max() >= ENOUGH - 1.5: _result()
		_stop()
		return
	what = m.what
	who = m.who
	left = m.left
	score = Array(m.score)
	if what != NONE and was == NONE: _hail()
	elif what == TAG and who != had: _news()


## Хозяин ведёт счёт.
func _referee(dt: float) -> void:
	var all := folk()
	_safe -= dt
	_rest -= dt
	if what == NONE:
		if all.size() < 2 or _rest > 0.0: return
		var near := 0
		for s: int in all:
			if _flat(all[s], spot("салки")) < 1.6:
				_begin(TAG, s)
				return
			near += int(_flat(all[s], spot("гора")) < PEAK)
		if near > 1: _begin(HILL, -1)
		return
	left -= dt
	if all.size() < 2 or left <= 0.0:
		left = 0.0
		_over()
		return
	if what == TAG:
		if who not in all: _pass_on(who)
		score[who] += dt
	else:
		var up: Array = all.keys().filter(func(s: int) -> bool: return _flat(all[s], spot("гора")) < PEAK and absf(all[s].y - spot("гора").y) < 2.5)
		var king: int = up[0] if up.size() == 1 else -1
		if king >= 0: score[king] += dt
		if king != who:
			who = king
			_say()
		if score.max() >= ENOUGH:
			_over()
			return
	_say_in -= dt
	if _say_in <= 0.0: _say()


static func _flat(a: Vector3, b: Vector3) -> float:
	return Vector2(a.x - b.x, a.z - b.z).length()


# --- парные круги и общий рёв

func roared(slot: int) -> void:
	if quiet: return
	var now := Time.get_ticks_msec() * 0.001
	_roars[slot] = now
	var all := folk()
	if main.net.slot not in all: return
	var with := 0
	for s: int in _roars:
		if s != main.net.slot and now - _roars[s] < 2.0 and s in all and all[s].distance_to(main.walk.position) < 18.0: with += 1
	if with and now - _roars.get(main.net.slot, -9.0) < 2.0 and _pack <= 0.0:
		_pack = PACK_FOR
		main.hud.tell("Рёв стаи! Вы бежите быстрее", 2.6)
		main.tale._sparks(main.mine.position + Vector3.UP * main.mine.body.frame().z, 18)
		main.shore.shake(main.mine.position, 0.9)
		main.camera.bump(5.0)


func _pairs(dt: float) -> void:
	var all: Array = folk().values()
	for b: Beast in main.life.near(8, 16.0):
		if main.life.is_friend(b): all.append(b.position)
	var on := false
	for i in PAIRS.size():
		_pair_rest[i] = _pair_rest.get(i, 0.0) - dt
		if spot("пара%dа" % i).distance_to(main.walk.position) > 20.0: continue
		var held := [false, false]
		for k in 2:
			for p: Vector3 in all: held[k] = held[k] or _flat(p, spot("пара%d%s" % [i, "аб"[k]])) < PAIR
			_ring("пара%d%s" % [i, "аб"[k]], PAIR, Color(1.0, 0.72, 0.3) if held[k] else Color(0.35, 0.75, 1.0), 1.6 if held[k] else 0.7)
		if held[0] and held[1] and _pair_rest[i] <= 0.0:
			on = true
			_both += dt
			if _both > 1.5:
				_pair_rest[i] = 60.0
				_both = 0.0
				for k in 2: main.tale._sparks(spot("пара%d%s" % [i, "аб"[k]]) + Vector3.UP * 0.6, 16)
				Sounds.shell(spot("пара%dа" % i), Sounds.BURST, 0.8)
				main.tale.treasure(i)
	if not on: _both = 0.0


func _ran_came(slot: int, run: int, time: float) -> void:
	if quiet or not main.walk.on or run >= Tale.RUNS.size(): return
	var mine: float = main.tale.best.get(run, INF)
	main.hud.tell("%s пробежал забег «%s» за %.1f с. %s" % [named(slot).capitalize(), Tale.RUNS[run][0], time, "Побей его!" if mine > time else "Твой лучший %.1f с" % mine], 4.5)


# --- вид и ход

## Круг света на земле: его видно издалека по столбу.
func _ring(key: String, r: float, tint: Color, power: float) -> void:
	var n: Node3D = _rings.get(key)
	if n == null:
		n = Node3D.new()
		n.position = spot(key)
		# обод из кусочков лежит по земле, какой бы она ни была
		var mesh := ImmediateMesh.new()
		mesh.surface_begin(Mesh.PRIMITIVE_TRIANGLE_STRIP)
		for k in 49:
			var a := TAU * k / 48.0
			# невысокая завеса света: в траве лежащую полосу не видно
			for top: float in [0.0, 0.6]:
				var p := Vector3(sin(a), 0, cos(a)) * r
				p.y = Land.height(n.position.x + p.x, n.position.z + p.z) - n.position.y + 0.04 + top
				mesh.surface_set_color(Color(1, 1, 1, 0.0 if top else 1.0))
				mesh.surface_add_vertex(p)
		mesh.surface_end()
		var m := MeshInstance3D.new()
		m.mesh = mesh
		var paint := StandardMaterial3D.new()
		paint.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
		paint.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
		paint.cull_mode = BaseMaterial3D.CULL_DISABLED
		paint.vertex_color_use_as_albedo = true
		m.material_override = paint
		m.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		m.name = "rim"
		n.add_child(m)
		var beam := Tale.glow(tint, Vector2(r * 0.9, 7.0), 1.0, 0.3)
		beam.name = "beam"
		n.add_child(beam)
		add_child(n)
		_rings[key] = n
	n.visible = true
	n.set_meta("seen", 0.3)
	((n.get_node("rim") as MeshInstance3D).material_override as StandardMaterial3D).albedo_color = Color(tint, minf(0.22 + 0.16 * power, 0.5))
	var s: ShaderMaterial = (n.get_node("beam") as MeshInstance3D).material_override
	s.set_shader_parameter("tint", tint)
	s.set_shader_parameter("power", 0.28 * power)


func _show() -> void:
	if _ball == null:
		_ball = Node3D.new()
		_skin = MeshInstance3D.new()
		var s := SphereMesh.new()
		s.radius = R
		s.height = R * 2.0
		_skin.mesh = s
		_skin.material_override = ShaderMaterial.new()
		_skin.material_override.shader = load("res://shaders/ball.gdshader")
		_ball.add_child(_skin)
		add_child(_ball)


func _process(dt: float) -> void:
	if quiet: return
	dt = minf(dt, 0.05)
	_show()
	var out: bool = main.walk.on and main.life.visible
	_ball.visible = out and not main.birth.busy
	for n: Node3D in _rings.values():
		n.set_meta("seen", n.get_meta("seen", 0.0) - dt)
		if n.get_meta("seen") <= 0.0 or not out: n.visible = false
	_mine_in -= dt
	_idle += dt
	_pack = maxf(_pack - dt, 0.0)
	# пока на берегу никого, играть некому
	if folk().is_empty(): return
	if vel != Vector3.ZERO or at.y > Land.height(at.x, at.z) + R + 0.03:
		var n := ceili(dt / 0.017)
		for i in n: _fly(dt / n)
		if vel.length() > 0.05:
			var turn := Vector3.UP.cross(vel)
			if turn.length() > 0.01: _skin.global_rotate(turn.normalized(), turn.length() / R * dt)
	_slip *= exp(-dt * 10.0)
	_ball.position = at + _slip
	if out: _bumps(dt)
	if main.net.rules():
		_goal_in()
		_home(dt)
		_referee(dt)
		_tell_in -= dt
		if _tell_in <= 0.0: _send_ball()
	elif what != NONE: left = maxf(left - dt, 0.0)
	if not out: return
	var me: Vector3 = main.walk.position
	if _idle < 25.0: _ring("круг%d" % gate, GOAL, Color(1.0, 0.75, 0.3), 1.3)
	if folk().size() > 1 and spot("мяч").distance_to(me) < 70.0:
		if what != TAG: _ring("салки", 1.4, Color(1.0, 0.4, 0.3), 1.0 if what == NONE else 0.4)
		_ring("гора", PEAK, Color(0.75, 0.55, 1.0) if who < 0 or what != HILL else Color(1.0, 0.8, 0.25), 1.2 if what == HILL else 0.8)
	_pairs(dt)
	if what == TAG and who in main.views: _mark(main.views[who])
	elif _rings.has("водит"): _rings["водит"].visible = false
	if not _asked and main.net.players() > 1 and not main.birth.busy and folk().size() > 1:
		_asked = true
		main.tale._tell("Вместе веселее", "На поляне у гнёзд мяч, салки и царь горы. Ревите вместе (R): побежите быстрее")


## Над тем, кто водит, горит красный огонёк.
func _mark(v: CreatureView) -> void:
	if not _rings.has("водит"):
		_rings["водит"] = Tale.glow(Color(1.0, 0.3, 0.2), Vector2.ONE * 0.8, 0.0, 1.1)
		add_child(_rings["водит"])
	var n: Node3D = _rings["водит"]
	n.visible = true
	n.set_meta("seen", 0.3)
	n.position = v.position + Vector3.UP * (v.body.frame().z + 0.7)


## Укатился в море или далеко: возвращается на поляну сам.
func _home(dt: float) -> void:
	var lost := Land.height(at.x, at.z) < Land.water() - 0.7 or _flat(at, spot("мяч")) > 75.0
	_wet = _wet + dt if lost else 0.0
	if _wet < 7.0: return
	_wet = 0.0
	at = spot("мяч") + Vector3.UP * 3.0
	vel = Vector3.ZERO
	passes = 0
	hits = 0
	_send_ball(true)
