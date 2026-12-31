class_name Mood
extends Node
# Настроение зверей на берегу: злится или боится. Глаза, рот и уши показывают его сами, см. Walker::feel и eye.gdshader.
# По сети ничего не шлём: удары, укусы и хватку видят все, поэтому у всех выходит одно и то же лицо.

const NEAR := 6.0 # дальше злого зверя уже не боятся

var main: Node3D


func _ready() -> void:
	main.strikes.began.connect(func(v: CreatureView, _how: int) -> void: v.anger = maxf(v.anger, 0.75))
	main.strikes.landed.connect(func(by: CreatureView, at: Vector3, _way: Vector3, power: float, what: int) -> void:
		if what == Strikes.BODY:
			_struck(by, at, power))


## Сильный ударил слабого: тот боится. Слабый ударил сильного: тот злится. Равные злятся, пока их не побьют как следует.
func _struck(by: CreatureView, at: Vector3, power: float) -> void:
	var who: CreatureView
	var best := 99.0
	for v: CreatureView in main.views.values() + main.life.near(6, 20.0):
		var far := v.box().get_center().distance_to(v.to_local(at)) / maxf(v.box().size.length(), 0.1)
		if v != by and far < best:
			best = far
			who = v
	if who == null: return
	by.anger = 1.0
	if who in main.life.beasts.values():
		return # что у дикого зверя на душе, говорит хозяин мира
	who.hurt = minf(who.hurt + 0.25 + 0.35 * power, 2.0)
	if who.hurt * heft(by, who) > 1.1:
		who.fear = 1.0
		who.anger *= 0.3
	else:
		who.anger = 1.0


## Во сколько раз `a` тяжелее `b`, без крайностей.
static func heft(a: CreatureView, b: CreatureView) -> float:
	return clampf(sqrt(a.body.measures().z / maxf(b.body.measures().z, 1.0)), 0.5, 2.0)


func _process(dt: float) -> void:
	for slot: int in main.views:
		var v: CreatureView = main.views[slot]
		var out: bool = main.walk.on if v == main.mine else slot in main.far and not main.far[slot].home
		if not out:
			v.anger = 0.0
			v.fear = 0.0
			v.hurt = 0.0
			continue
		v.anger = move_toward(v.anger, 0.0, dt / 5.0)
		v.fear = move_toward(v.fear, 0.0, dt / 5.0)
		v.hurt = move_toward(v.hurt, 0.0, dt / 9.0)
		# его несут в лапах
		if main.walk.carrier.is_valid() if v == main.mine else main.far[slot].pin.is_finite():
			v.fear = 1.0
		# рядом кто-то злой и намного больше
		for o: CreatureView in main.views.values() + main.life.near(3, NEAR * 2.0):
			if o != v and o.anger > 0.5 and o.position.distance_to(v.position) < NEAR and heft(o, v) > 1.3:
				v.fear = maxf(v.fear, 0.7)
