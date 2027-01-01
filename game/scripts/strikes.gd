class_name Strikes
extends Node3D
# Удар на берегу: левая кнопка мыши, X на геймпаде. Укус: правая кнопка, Y. Держишь кнопку, зверь бьёт подряд.
# Удар никогда не ртом: рукой, передней лапой, крылом, ногой или хвостом, что есть. Кусает рот: клюв, пасть или хобот.
# И то и другое летит туда, куда смотрит камера: если зверь стоит к этому боком или спиной, он сперва разворачивается.
# Движение рук считает crates/motion/src/strike.rs, здесь решается, когда бить, куда и во что попал.
# В соседа попадает тот, кто бил: он видел, как рука дошла. Остальным об этом говорит сеть.

## Начал удар или укус, ещё на замахе. `how`: 0 рука, 1 обе сверху, 2 хвост, 3 клюв, 4 пасть, 5 хобот, 6 рта нет, только фыркнул, 7 крыло.
signal began(view: CreatureView, how: int)
## Рука, хвост или рот пошли вперёд. `how` тот же.
signal swung(view: CreatureView, at: Vector3, power: float, how: int)
## Попал. `way`: куда шёл удар.
signal landed(view: CreatureView, at: Vector3, way: Vector3, power: float, what: int)
## Рот сомкнулся: на том, что поймал, или впустую. `how`: 3 клюв, 4 пасть, 5 хобот.
signal snapped(view: CreatureView, at: Vector3, power: float, how: int)

enum { BODY, STONE, TREE, BUSH, SAND, WATER }

const SOLID := 1 | 4 | 8
const LIFT: Array[float] = [0.22, 0.10, 0.30, 0.12, 0.16, 0.26, 0.0, 0.34] # насколько вверх подбрасывает удар, по `how`
const AIDE := 0.30 # насколько мимо взгляда может стоять цель, чтобы удар сам довернулся, рад

var main: Node3D
var last := [] # куда бил в прошлый раз, для проверок
# первое про удар, второе про укус
var _held := [false, false]
var _pad := [false, false]
var _want := [0.0, 0.0] # щелчок помнится, пока не кончился прошлый удар
var _wait := 0.0
var _rest := 9.0
var _turn := 0.0 # сколько уже разворачивается к тому, на что смотрит
var _count := 0
var _live := {} # кто бьёт прямо сейчас -> что уже задел
var _late: Array[Dictionary] = [] # попадания, до которых рука соседа на моём экране ещё не дошла


## `bite`: кусает, а не бьёт рукой.
func press(on: bool, bite := false) -> void:
	# в полёте руки заняты крыльями: левая кнопка тянет лапы за добычей
	if not bite and main.walk.fly and main.prey.able():
		main.prey.press(on)
		return
	_held[int(bite)] = on
	if on:
		_want[int(bite)] = 0.30
		_want[int(not bite)] = 0.0


## Окно ушло из-под рук: отпущенную там кнопку игра уже не увидит.
func _notification(what: int) -> void:
	if what == NOTIFICATION_APPLICATION_FOCUS_OUT or what == NOTIFICATION_WM_WINDOW_FOCUS_OUT:
		press(false)
		press(false, true)
		_want = [0.0, 0.0]


func _process(dt: float) -> void:
	dt = minf(dt, 0.05)
	var walk: Walk = main.walk
	_want = [_want[0] - dt, _want[1] - dt]
	_wait -= dt
	_rest += dt
	if walk.on:
		for i in 2:
			var x := Input.is_joy_button_pressed(0, [JOY_BUTTON_X, JOY_BUTTON_Y][i])
			if x != _pad[i]:
				_pad[i] = x
				press(x, i == 1)
		if _wait <= 0.0:
			# свежий щелчок важнее той кнопки, которую держат
			var bite: bool = _want[1] > 0.0 or _held[1] and _want[0] <= 0.0
			if bite or _want[0] > 0.0 or _held[0]:
				if _facing(dt):
					_strike(bite)
				else:
					_want[int(bite)] = maxf(_want[int(bite)], 0.1)
	else:
		_held = [false, false]
		_want = [0.0, 0.0]
		_turn = 0.0
	if _wait < -0.05 and _turn == 0.0:
		walk.face = NAN
	for v: Variant in _live.keys(): # сосед мог уйти посреди удара, поэтому без типа
		if not is_instance_valid(v) or v.body.blow() < 0:
			_live.erase(v)
		else:
			_follow(v, _live[v], dt)
	for m: Dictionary in _late.duplicate():
		m.wait -= dt
		var v: CreatureView = main.views.get(m.who)
		if v == null or m.wait <= 0.0 or v not in _live or _live[v].seen:
			_late.erase(m)
			_far_hit(m)


## Бьёт ли этот удар ртом.
static func oral(how: int) -> bool:
	return how >= 3 and how <= 6


## Повернулся ли зверь к тому, на что смотрит игрок, хотя бы настолько, чтобы достать. Если нет, разворачивается.
func _facing(dt: float) -> bool:
	var walk: Walk = main.walk
	var look: float = main.camera.yaw + PI
	if walk.steed or absf(angle_difference(walk.yaw, look)) < (0.6 if _turn == 0.0 else 0.12) or _turn > 0.6:
		_turn = 0.0
		return true
	_turn += dt
	walk.face = look
	return false


## Куда бить: туда, куда смотрит камера. Если почти там кто-то стоит, удар доворачивается точно в него.
func _strike(bite := false) -> void:
	var walk: Walk = main.walk
	if walk.steed:
		_want = [0.0, 0.0]
		_wait = 0.3
		main.life.bid()
		return
	var body: Sculptor = main.mine.body
	var size := body.frame()
	_count = 0 if _rest > 1.4 else (_count + 1) % 252
	_rest = 0.0
	var ahead: float = main.camera.yaw + PI
	var look := ahead
	# камера смотрит круто вниз или вверх: бьёт по тому, что под ногами или над головой
	var up := (-0.12 if bite else 0.2) if main.camera.pitch > 0.45 else size.z * 1.25 if main.camera.pitch < 0.0 else NAN
	var gap := 9.0
	var best := 9.0
	for v in _foes():
		var to: Vector3 = v.position - walk.position
		var far := Vector2(to.x, to.z).length()
		# вплотную большой зверь занимает полвзгляда: мимо считается от его бока, а не от середины
		var off := absf(angle_difference(look, atan2(to.x, to.z))) - atan2(0.35 * minf(v.box().size.x, v.box().size.z), maxf(far, 0.2))
		if off > minf(best, AIDE) or far > _reach(NAN, bite) + v.box().size.length() * 0.5 + 1.3:
			continue
		var spot := _spot(v, atan2(to.x, to.z), far, bite)
		if spot.y < 1.3:
			best = off
			gap = spot.y
			ahead = atan2(to.x, to.z)
			up = spot.x
	var ball: Variant = main.games.reach(look, _reach(NAN, bite)) if gap > 8.0 else null
	if ball != null:
		ahead = atan2(ball.x, ball.z)
		up = maxf(ball.y, 0.25)
		gap = Vector2(ball.x, ball.z).length() - Games.R - _reach(up, bite)
	var side := angle_difference(walk.yaw, ahead)
	# стоя поворачивается к цели всем телом и делает короткий шаг, на бегу доводит рукой
	if walk.speed < 0.35 * body.paces().y:
		walk.face = ahead
		side -= clampf(side, -0.6, 0.6)
		# столько не хватает руке: зверь срывается с места ровно на это расстояние
		# длинная шея с лишним шагом пронесла бы рот за спину соседа
		var step := clampf(gap + (0.14 if bite else 0.34), 0.0, 1.15) if gap < 9.0 else 0.04 * size.y
		walk.speed = maxf(walk.speed, sqrt(32.0 * step))
	else:
		walk.face = NAN
	var aim := Vector2(clampf(side, -1.1, 1.1), up)
	last = [aim, gap]
	_want = [0.0, 0.0]
	_wait = begin(main.mine, _count, aim, bite)
	if bite:
		main.net.bite(_count, aim)
	else:
		main.net.blow(_count, aim)


## В кого можно целиться: соседи на берегу и дикие звери рядом. Своих друзей удар сам не ищет.
func _foes() -> Array[CreatureView]:
	var all: Array[CreatureView] = []
	for f: FarWalk in main.far.values():
		if not f.home: all.append(f.view)
	for b in main.life.near(8, 12.0):
		if not main.life.is_friend(b): all.append(b)
	return all


func _reach(y: float, bite: bool) -> float:
	return main.mine.body.bite_reach(y) if bite else main.mine.body.reach_out(y)


## Куда в соседа проще попасть: на какой высоте и сколько до этого места не хватает руке.
func _spot(foe: CreatureView, yaw: float, far: float, bite := false) -> Vector2:
	var into: Transform3D = foe.global_transform.affine_inverse()
	var from: Vector3 = main.walk.position
	var way := Vector3(sin(yaw), 0, cos(yaw))
	var middle: float = foe.position.y - from.y + foe.body.frame().z * 0.75
	var best := Vector2(NAN, 9.0)
	var worth := 9.0
	for i in 11:
		var y := 0.25 + 0.22 * i
		var d := 0.0
		for k in 14:
			var near: float = foe.body.touch(into * (from + way * d + Vector3.UP * y)).w
			if near < 0.04 or d > far + 1.0:
				break
			d += near
		if d > far + 1.0:
			continue
		# при прочих равных бьёт в середину, а не по ногам: тонкую лодыжку рот легко проносит мимо
		var gap := d - _reach(y, bite)
		var cost := maxf(gap, 0.0) + (0.6 if bite else 0.3) * absf(y - middle)
		if cost < worth:
			worth = cost
			best = Vector2(y, gap)
	return best


## Зверь начинает удар или укус: свой или соседский.
func begin(v: CreatureView, n: int, aim: Vector2, bite := false) -> float:
	_live[v] = {seen = false, touched = {}, wet = false, sand = false}
	var next := v.body.bite_out(n, aim) if bite else v.body.hit_out(n, aim)
	began.emit(v, v.body.blow())
	return next


func _follow(v: CreatureView, e: Dictionary, dt: float) -> void:
	var c := v.body.cuts()
	var power := minf(v.body.punch() * (main.tale.grit() if v == main.mine else 1.0), 1.0)
	if c.is_empty():
		# рот долетел и ничего не поймал
		if e.seen:
			_shut(v, e, e.at, power)
		return
	e.at = Vector3(c[7], c[8], c[9])
	var mine: bool = v == main.mine
	if not e.seen:
		e.seen = true
		swung.emit(v, Vector3(c[7], c[8], c[9]), power, v.body.blow())
	for k in range(0, c.size(), 12):
		var limb := int(c[k])
		if limb in e.touched:
			continue
		var root := Vector3(c[k + 1], c[k + 2], c[k + 3])
		var from := Vector3(c[k + 4], c[k + 5], c[k + 6])
		var to := Vector3(c[k + 7], c[k + 8], c[k + 9])
		var r := c[k + 10]
		var way := (to - from).normalized()
		if mine and "мяч" not in e.touched and main.games.strike(root, from, to, r, power):
			e.touched["мяч"] = 1
			_shut(v, e, to, power)
			main.camera.bump(1.5 + 2.0 * power)
		if mine and _players(v, e, limb, from, to, r, way, power, dt):
			continue
		_things(v, e, limb, root, to, to - from, r, way, power, c[k + 11] > 0.5)


func _players(v: CreatureView, e: Dictionary, limb: int, from: Vector3, to: Vector3, r: float, way: Vector3, power: float, dt: float) -> bool:
	# большой зверь не обязан попадать с точностью до пальца
	var slack: float = 0.03 + 0.06 * v.body.frame().z
	# дикие звери идут под номерами от десяти
	var who := {}
	for slot: int in main.views: who[slot] = main.views[slot]
	for b in main.life.near(8, 12.0): who[10 + main.life.id_of(b)] = b
	for slot: int in who:
		var o: CreatureView = who[slot]
		if o == v or o.position.distance_to(to) > o.box().size.length() + 0.5:
			continue
		var into := o.global_transform.affine_inverse()
		for i in 6:
			var f := (i + 1) / 6.0
			var p := from.lerp(to, f)
			var t := o.body.touch(into * p)
			if t.w > r + slack:
				continue
			e.touched[limb] = 1
			_shut(v, e, p, power)
			var at := p - o.global_basis * Vector3(t.x, t.y, t.z) * t.w
			power = minf(power * (1.0 + 0.4 * main.walk.speed / main.walk.view.body.paces().z), 1.0)
			v.body.bounce(limb, (1.0 - f) * dt, 0.04 + 0.05 * power)
			if slot + 100 not in e.touched:
				# вторая рука того же удара уже ничего не добавляет
				e.touched[slot + 100] = 1
				var out := o.position - v.position
				var push := (Vector3(out.x, 0, out.z).normalized() * 0.8 + Vector3(way.x, 0, way.z) * 0.45).normalized()
				var lift: float = LIFT[v.body.blow()] + 0.15 * power
				push = (push + Vector3.UP * lift) * (1.4 + 4.6 * power)
				if slot >= 10:
					main.life.strike(slot - 10, at, push, power, oral(v.body.blow()))
				elif not (slot in main.far and main.far[slot].home):
					main.net.hit(slot, at, push, power)
					main.games.struck(main.net.slot, slot)
				feel(o, at, push, power)
			landed.emit(v, at, way, power, BODY)
			main.camera.bump(2.0 + 5.0 * power)
			return true
	return false


## Челюсти или клюв сошлись: один раз за укус.
func _shut(v: CreatureView, e: Dictionary, at: Vector3, power: float) -> void:
	if oral(v.body.blow()) and "shut" not in e:
		e.shut = true
		snapped.emit(v, at, power, v.body.blow())


## Камни, стволы, кусты, песок и вода. Они у всех одинаковые, поэтому каждый считает их сам.
func _things(v: CreatureView, e: Dictionary, limb: int, root: Vector3, to: Vector3, step: Vector3, r: float, way: Vector3, power: float, low: bool) -> void:
	var traces: Traces = main.shore.traces
	var arm := to - root
	# морда и хвост летят быстро: камень замечают на кадр раньше, чтобы не войти в него
	var tip := to + (arm.normalized() * r + step if limb < 0 else arm.normalized() * r * 0.5)
	var q := PhysicsRayQueryParameters3D.create(root, tip, SOLID)
	var hit := get_world_3d().direct_space_state.intersect_ray(q)
	# в землю бьют обеими руками или ртом
	var slam: bool = v.body.blow() == 1 or oral(v.body.blow())
	if hit:
		var p: Vector3 = hit.position
		var ground: bool = hit.normal.y > 0.6 and absf(p.y - Land.height(p.x, p.z)) < 0.06 and not hit.collider is RigidBody3D
		if not ground:
			e.touched[limb] = 1
			_shut(v, e, p, power)
			v.body.bounce(limb, 0.0, 0.03 + 0.04 * power)
			var wood: bool = hit.collider is CollisionObject3D and hit.collider.collision_layer & 8 != 0
			if hit.collider is RigidBody3D:
				hit.collider.apply_impulse((way + Vector3.UP * 0.3) * power * 60.0, p - hit.collider.global_position)
			traces.burst(p, hit.normal, 5 + int(9 * power), r, Color(0.34, 0.27, 0.20, 0.5) if wood else Color(0.62, 0.60, 0.56, 0.6))
			if wood:
				main.shore.shake(p, power)
			landed.emit(v, p, way, power, TREE if wood else STONE)
			if v == main.mine:
				main.camera.bump(1.5 + 3.5 * power)
				# камень крепче: отдача отодвигает того, кто бил
				main.walk.shove(-Vector3(way.x, 0, way.z) * (0.5 + 1.3 * power))
			return
	var land := Land.height(to.x, to.z)
	if to.y - r < Land.water() and land < Land.water() - 0.04:
		if not e.wet:
			e.wet = true
			landed.emit(v, Vector3(to.x, Land.water(), to.z), way, power, WATER)
	elif low and slam:
		e.touched[limb] = 1
		_shut(v, e, to, power)
		v.body.bounce(limb, 0.0, 0.03 + 0.05 * power)
		if not e.sand:
			e.sand = true
			var p := Vector3(to.x, land, to.z)
			var sand := 1.0 - Land.grass(p.x, p.z)
			traces.burst(p, Vector3.UP, 12 + int(26 * power), maxf(r, 0.09), Color(0.62, 0.53, 0.40, 0.30 + 0.50 * sand))
			main.shore.shake(p, 0.5 * power)
			landed.emit(v, p, way, power, SAND)
			if v == main.mine:
				main.camera.bump(2.0 + 5.0 * power)
	if "bush" not in e:
		var c := Vector2i(floori(to.x * 0.5), floori(to.z * 0.5))
		for i in 9:
			for b: Vector4 in main.shore.valley.bushes.get(c + Vector2i(i % 3 - 1, i / 3 - 1), []):
				if Vector2(b.x - to.x, b.z - to.z).length() < b.w * 0.8 + r and to.y < b.y + b.w * 1.2:
					e.bush = true
					var p := Vector3(b.x, b.y + b.w * 0.6, b.z)
					main.shore.shake(Vector3(to.x, b.y, to.z), 0.4 + 0.6 * power)
					traces.leaves(p, way, 4 + int(8 * power), b.w)
					landed.emit(v, p, way, power, BUSH)
					return


## Зверь получил удар: качнулся, зажмурился, а если это мой, то и отлетел.
func feel(v: CreatureView, at: Vector3, push: Vector3, power: float) -> void:
	v.body.jolt(v.global_basis.inverse() * push, power)
	v.wince()
	var h := v.body.hide()
	main.shore.traces.burst(at, push.normalized(), 6 + int(8 * power), 0.13, Color((h.back as Color).lerp(Color(0.72, 0.64, 0.52), 0.6), 0.6))
	if v == main.mine and main.walk.on:
		main.walk.shove(push)
		main.camera.bump(2.5 + 5.0 * power)


## Сосед ударил или попал, и это уже видно у меня на экране.
func far_event(m: Dictionary) -> void:
	var v: CreatureView = main.views.get(m.who)
	if v == null or v == main.mine:
		return
	if m.kind == "rise":
		main.birth.far_rise(m)
		return
	if m.kind != "hit":
		begin(v, m.n, m.aim, m.kind == "bite")
		return
	# удар мог задержаться в пути и начаться у меня позже: попадание ждёт руку, но недолго
	if v in _live and not _live[v].seen:
		m.wait = 0.30
		_late.append(m)
	else:
		_far_hit(m)


func _far_hit(m: Dictionary) -> void:
	var v: CreatureView = main.views.get(m.who)
	var o: CreatureView = main.views.get(m.whom)
	if v == null or o == null:
		return
	# рука соседа останавливается там же, где у него
	var c := v.body.cuts()
	for k in range(0, c.size(), 12):
		if Vector3(c[k + 7], c[k + 8], c[k + 9]).distance_to(m.at) < 0.9:
			v.body.bounce(int(c[k]), 0.0, 0.04 + 0.05 * m.power)
			if v in _live:
				_live[v].touched[int(c[k])] = 1
				_shut(v, _live[v], m.at, m.power)
	feel(o, m.at, m.push, m.power)
	landed.emit(v, m.at, (m.push as Vector3).normalized(), m.power, BODY)
