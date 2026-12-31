class_name Editor
extends Control
# Руки скульптора. Берут часть с лотка или со зверя, несут по коже, поворачивают и гнут за ручки,
# тянут само тело. Карандаш рисует поверх только то, за что можно взяться прямо сейчас.

signal used
signal selected(part: int)

const NEAR := 22.0
## Где на экране стоит то, что показывает камера: весь зверь или близко то место, куда лепят.
const WHOLE := 1090.0
const CLOSE := 930.0
const BESIDE := 985.0
var centre := WHOLE
var _check := 0.0
var _spine := PackedVector3Array() # каким хребет был в прошлую проверку
var _fit := -1.0 # каким кадром показан весь зверь; меньше нуля, если кадр выбрал игрок

var view: CreatureView
var camera: Orbit
var tray: Tray
## Слой поверх лотка: там рисуется то, что в руке.
var over: Control

enum { IDLE, TURN, SLIDE, NODE, SKIN, PRESS, CARRY, END, TIP, RING, JOINT }
var mode := IDLE
var part := -1 # выбранная часть
var part_flip := false
var node := -1 # выбранный позвонок: части тогда не выбраны
var _mouse := Vector2.ZERO
var _was := Vector2.ZERO # где нажали
var _hit := {} # что под мышью
var _grip := "" # ручка под мышью: tip, ring, joint1..5, node3
var _from := Vector3.ZERO
var _plane := Vector3.ZERO
var _node := 0
var _node_from := Vector3.ZERO
var _angle := 0.0
var _off := Vector2.ZERO # от мыши до корня части, если взялись не за корень
var _look := -1 # что несут с лотка
var _tile: Tile
var _sticky := false # взяли щелчком: кнопка отпущена, часть всё ещё в руке
var _late := false # отпустили раньше, чем появилось тело
var _landed := false
var _limb := -1
var _swing := 0.0
var _ghost := 0.0
var _wheel := 0.0
var _wheel_quiet := 0.0
var _wheel_on := ""
var _wheel_at := 0.0
var _handles := {}
var _seen := 0.0
var _glance := 0.0 # ещё столько секунд зверь смотрит на новую часть
var _glance_at := Vector3.ZERO
var _puffs: Array[Dictionary] = []
var _hand := TextureRect.new()
var _seen_at := Vector2.ZERO
var skeleton := false


func _ready() -> void:
	set_anchors_and_offsets_preset(PRESET_FULL_RECT)
	mouse_filter = MOUSE_FILTER_STOP
	over.draw.connect(_draw_over)
	_hand.mouse_filter = MOUSE_FILTER_IGNORE
	_hand.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	_hand.material = CanvasItemMaterial.new()
	_hand.material.blend_mode = CanvasItemMaterial.BLEND_MODE_PREMULT_ALPHA
	_hand.visible = false
	over.add_child(_hand)


## Отойти и показать всего зверя.
## `beside`: справа открыт список, и места остаётся меньше.
func look_whole(beside := false) -> void:
	var box := view.box()
	var high := box.position.y + box.size.y
	centre = BESIDE if beside else WHOLE
	_fit = _whole(box)
	camera.frame(view.home + Vector3(0, high * 0.5, box.get_center().z), _fit)
	_spine = body().rest_nodes()


## Прилепили ноги, и зверь встал вдвое выше: камера, которая показывала его целиком, отходит сама.
## Если игрок сам приблизил или сдвинул кадр, не мешаем.
func _grown() -> void:
	_follow()
	if _fit < 0.0 or mode != IDLE or not is_visible_in_tree():
		return
	var r := _whole(view.box())
	if r > _fit * 1.08 or r < _fit * 0.7:
		look_whole(centre == BESIDE)


## Зверь целиком поднялся или опустился: ему дали ноги или забрали. Близкий кадр едет вместе с ним.
func _follow() -> void:
	var now := body().rest_nodes()
	var was := _spine
	if mode != IDLE: return
	_spine = now
	if _fit >= 0.0 or now.size() != was.size() or now.is_empty(): return
	var up := now[0].y - was[0].y
	if absf(up) < 0.03: return
	for i in now.size():
		if absf(now[i].y - was[i].y - up) > 0.02: return
	camera.target.y += up


## Какой радиус вмещает всего зверя: по высоте впритык, по длине с учётом того, что экран широкий.
func _whole(box: AABB) -> float:
	var screen_ := camera.get_viewport().get_visible_rect().size
	var free := maxf(screen_.y - camera.covered - camera.roof, 1.0)
	var wide := 2.0 * (minf(centre, WHOLE) - Tray.WIDE - 10.0) / free
	# у многонога ноги расставлены шире, чем тело длинное
	var across := (box.size.z * absf(sin(camera.yaw)) + box.size.x * absf(cos(camera.yaw))) * 0.5
	return maxf((box.position.y + box.size.y) * 0.51, maxf(box.size.z * 0.44, across) / wide)


## Ящик открыли: камера подходит к тому месту, куда эти части лепят, чтобы нести было недалеко.
func look_for(drawer: int) -> void:
	var n := body().nodes()
	var last := n.size() - 1
	var box := view.box()
	var high := box.position.y + box.size.y
	var at := Vector3(0, high * 0.5, box.get_center().z)
	centre = CLOSE if drawer in [0, 1, 2, 3, 8, 9] else WHOLE
	var r := _whole(box)
	_fit = r if drawer not in [0, 1, 2, 3, 7, 8, 9] else -1.0
	var long := n[0].distance_to(n[last])
	# ноги, руки и стопы ставят на зверя целиком: видно, достанут ли до земли
	var low := 0.0
	# к полке поворачивается тот конец зверя, к которому несут: морда или хвост
	var tail := drawer == 8
	if drawer in [0, 1, 2, 3, 8, 9] and (sin(camera.yaw) > 0.0) == tail:
		camera.swing(-camera.yaw)
	match drawer:
		9: # гривы и хохолки сажают на голову и шею
			at = Vector3(0, n[1].y, n[1].z).lerp(Vector3(0, n[3].y, n[3].z), 0.5)
			r = minf(maxf(long * 0.30, maxf(high * 0.34, 0.30)), r)
		0, 1, 2, 3:
			var head := n[0]
			var size := 0.0
			for i in body().parts():
				if Sculptor.design_group(body().part_look(i)) == 1:
					var h := body().handles(i, false)
					size = maxf(size, h.reach)
					head = h.at + h.axis * h.reach * 0.3
					break
			at = Vector3(0, head.y - 0.06, head.z - 0.12)
			r = clampf(maxf(size * 1.25, n[0].distance_to(n[3]) * 0.68), 0.26, 1.2)
		7:
			var c: Vector3 = n[int(last * 0.45)]
			at = Vector3(0, c.y, c.z)
			r = minf(maxf(long * 0.28, maxf(high * 0.36, 0.30)), r) # иначе между камерой и спиной высокого зверя окажется его морда
		8:
			at = Vector3(0, n[last].y, n[last].z).lerp(Vector3(0, n[last - 3].y, n[last - 3].z), 0.5)
			r = minf(maxf(long * 0.24, maxf(high * 0.28, 0.30)), r)
	if drawer in [0, 1, 2, 3, 7, 8, 9] and r < high * 0.55: low = r * (0.42 if drawer != 7 else 0.25) # само место ниже середины, ближе к деталям
	camera.frame(view.home + at + Vector3(0, low, 0), r)
	_spine = body().rest_nodes()


func body() -> Sculptor:
	return view.body


func _ray(at: Vector2) -> Array:
	var inv := view.global_transform.affine_inverse()
	return [inv * camera.project_ray_origin(at), (inv.basis * camera.project_ray_normal(at)).normalized()]


func screen(p: Vector3) -> Vector2:
	return camera.unproject_position(view.global_transform * p)


func busy() -> bool:
	return mode not in [IDLE, TURN, SLIDE, PRESS]


func select(i: int, flipped := false) -> void:
	part = i
	part_flip = flipped
	node = -1
	_handles = body().handles(i, flipped) if i >= 0 else {}
	selected.emit(i)


func select_node(i: int) -> void:
	select(-1)
	node = i


## Про какой позвонок речь: выбранный или тот, что под мышью. Когда выбрана часть, ни про какой.
func vertebra() -> int:
	if part >= 0 or _look >= 0: return -1
	return node if node >= 0 else int(_grip.substr(4)) if _grip.begins_with("node") else -1


## Добавить позвонок рядом с выбранным или убрать его.
func change_vertebra(add: bool) -> void:
	if node < 0 or busy() or body().waking() or not body().can_vertebra(add):
		return
	node = body().change_vertebra(node, add)
	used.emit()


## Точка под мышью на плоскости через `p`.
func _on_plane(p: Vector3, normal: Vector3, at := _mouse) -> Vector3:
	var r := _ray(at)
	var hit: Variant = Plane(normal, p.dot(normal)).intersects_ray(r[0], r[1])
	if hit == null:
		hit = Plane(-normal, -p.dot(normal)).intersects_ray(r[0], r[1])
	return p if hit == null else p + (hit - p).limit_length(6.0)


## Точек экрана в метре на том расстоянии, где стоит зверь.
func _scale_here() -> float:
	return get_viewport_rect().size.y / (2.0 * tan(deg_to_rad(camera.fov * 0.5)) * maxf(camera.global_position.distance_to(view.position + body().nodes()[0]), 0.1))


func _hand_size() -> float:
	return clampf(tray.shelf.held_size() * _scale_here(), 60.0, 520.0)


# --- с лотка

func take(look: int, tile: Tile, at: Vector2) -> void:
	let_go()
	select(-1)
	_look = look
	_tile = tile
	tray.shelf.take(look)
	_mouse = at
	_was = at
	_sticky = false
	_landed = false
	_swing = 0.0
	_ghost = 0.0
	if Sculptor.design_group(look) == 6:
		mode = END
		_limb = -1
		body().grab()
	else:
		mode = CARRY
		_off = Vector2.ZERO
		body().carry_new(look)


## Пока часть с лотка в руке, мышь слушаем раньше всех остальных: она начала путь над лотком.
func _input(e: InputEvent) -> void:
	if _late or _look < 0 or mode not in [CARRY, END] or not e is InputEventMouse:
		return
	_mouse = e.position
	if e is InputEventMouseButton:
		if e.button_index == MOUSE_BUTTON_LEFT and not e.pressed:
			if not _sticky and _mouse.distance_to(_was) < 8.0:
				_sticky = true
			else:
				_drop()
		elif e.button_index == MOUSE_BUTTON_RIGHT and e.pressed:
			let_go()
		elif e.pressed and e.button_index in [MOUSE_BUTTON_WHEEL_UP, MOUSE_BUTTON_WHEEL_DOWN]:
			body().carry_grow(1.08 if e.button_index == MOUSE_BUTTON_WHEEL_UP else 1.0 / 1.08)


func _over_tray() -> bool:
	return _mouse.x < Tray.WIDE - 60.0


# --- мышь по зверю

func _gui_input(e: InputEvent) -> void:
	if view == null or _look >= 0:
		return
	if e is InputEventMouseMotion:
		_mouse = e.position
		match mode:
			TURN: camera.turn(e.relative)
			SLIDE:
				_fit = -1.0
				camera.slide(e.relative)
			PRESS:
				if _mouse.distance_to(_was) > 5.0:
					_lift(e.ctrl_pressed or e.meta_pressed, e.alt_pressed)
	elif e is InputEventMouseButton:
		_mouse = e.position
		_button(e)
		accept_event()


func _button(e: InputEventMouseButton) -> void:
	var steps := e.factor if e.factor > 0.0 else 1.0
	match e.button_index:
		MOUSE_BUTTON_LEFT when e.pressed:
			_end_wheel()
			_point()
			_was = _mouse
			if e.double_click:
				mode = IDLE
				if _hit:
					_fit = -1.0
					camera.frame(view.position + _hit.pos, 0.42)
				else:
					look_whole()
				return
			_press()
		MOUSE_BUTTON_LEFT:
			_release()
		MOUSE_BUTTON_RIGHT:
			if not busy():
				mode = TURN if e.pressed else IDLE
		MOUSE_BUTTON_MIDDLE:
			if not busy():
				mode = SLIDE if e.pressed else IDLE
		MOUSE_BUTTON_WHEEL_UP when e.pressed:
			_roll(steps, e.shift_pressed)
		MOUSE_BUTTON_WHEEL_DOWN when e.pressed:
			_roll(-steps, e.shift_pressed)
		# с зажатым Shift некоторые мыши и Mac крутят колесо вбок
		MOUSE_BUTTON_WHEEL_LEFT when e.pressed and e.shift_pressed:
			_roll(1.0, true)
		MOUSE_BUTTON_WHEEL_RIGHT when e.pressed and e.shift_pressed:
			_roll(-1.0, true)


## Что под мышью: ручка выбранной части, позвонок, часть или кожа.
func _point() -> void:
	_grip = ""
	if body().waking():
		_hit = {}
		return
	var r := _ray(_mouse)
	_hit = body().pick(r[0], r[1])
	var best := NEAR
	if part >= 0 and _handles:
		var joints: PackedVector3Array = _handles.joints
		for j in range(1, joints.size()):
			var d := screen(joints[j]).distance_to(_mouse)
			if d < best:
				best = d
				_grip = "joint%d" % j
		if joints.is_empty():
			var d := _tip_bead().distance_to(_mouse)
			if d < best:
				best = d
				_grip = "tip"
			# кольцо видно с ребра прямо поперёк части: посередине берут саму часть, а не кольцо
			var on_it: bool = _hit.get("part", -1) == part and _mouse.distance_to(screen(_waist())) < _ring_wide() * 0.65
			if _grip == "" and not on_it and _ring_near() < 12.0:
				_grip = "ring"
	if _grip == "" and _hit.get("part", -1) < 0:
		var nodes := body().nodes()
		for i in nodes.size():
			var d := screen(nodes[i]).distance_to(_mouse)
			if d < best:
				best = d
				_grip = "node%d" % i


func _tip() -> Vector3:
	return _handles.at + _handles.axis * _handles.reach


## Середина части: вокруг неё кольцо.
func _waist() -> Vector3:
	return _handles.at + _handles.axis * _handles.reach * 0.30


## Кольцо не бывает мельче, чем можно ухватить.
func _ring_grow() -> float:
	var c := _waist()
	var px := screen(c).distance_to(screen(c + camera.global_basis.x * view.global_basis * _handles.wide))
	return maxf(1.0, 38.0 / maxf(px, 1.0))


func _ring_wide() -> float:
	var c := _waist()
	return screen(c).distance_to(screen(c + camera.global_basis.x * view.global_basis * _handles.wide)) * _ring_grow()


## Бусина кончика на экране. У короткой части, например у глаза, кончик лежал бы прямо на ней,
## и взять её было бы не за что, поэтому бусина отъезжает за кольцо.
func _tip_bead() -> Vector2:
	var c := screen(_waist())
	var by := screen(_tip()) - c
	var least := _ring_wide() + 26.0
	return c + by if by.length() > least else c + (by.normalized() if by.length() > 4.0 else Vector2.UP) * least


func _ring() -> PackedVector3Array:
	var v := PackedVector3Array()
	var c := _waist()
	var k := _ring_grow()
	for i in 41:
		var a := i * TAU / 40.0
		v.append(c + (_handles.up * cos(a) + _handles.side * sin(a)) * _handles.wide * k)
	return v


func _ring_near() -> float:
	var best := 1e9
	var pen := _ring()
	for i in pen.size() - 1:
		best = minf(best, _mouse.distance_to(Geometry2D.get_closest_point_to_segment(_mouse, screen(pen[i]), screen(pen[i + 1]))))
	return best


func _press() -> void:
	var b := body()
	if _grip.begins_with("node"):
		mode = NODE
		_node = int(_grip.substr(4))
		_from = b.nodes()[_node]
		_node_from = b.rest_nodes()[_node]
		b.grab()
	elif _grip == "tip":
		mode = TIP
		_plane = -(_ray(_mouse)[1] as Vector3)
		_from = _tip()
		_off = screen(_from) - _mouse
		b.grab()
	elif _grip == "ring":
		mode = RING
		_angle = _ring_angle()
		b.grab()
	elif _grip:
		mode = JOINT
		_plane = -(_ray(_mouse)[1] as Vector3)
		_from = _handles.joints[int(_grip.substr(5))]
		b.grab()
	elif _hit.get("part", -1) >= 0:
		mode = PRESS
		select(_hit.part, _hit.flip)
	elif _hit:
		mode = SKIN
		_from = _hit.pos
		b.grab()
	else:
		mode = TURN


## Часть, на которую нажали, потянули: она отрывается и едет за мышью.
func _lift(copy: bool, turn: bool) -> void:
	if turn:
		if _handles.joints.is_empty():
			mode = TIP
			_plane = -(_ray(_mouse)[1] as Vector3)
			_from = _tip()
			_off = screen(_from) - _mouse
			_was = _mouse
			body().grab()
		return
	_off = screen(_handles.at) - _was
	mode = CARRY
	_landed = true
	body().carry_part(part, copy)


func _release() -> void:
	match mode:
		CARRY:
			_drop()
			return
		NODE, SKIN, TIP, RING, JOINT:
			body().release()
			used.emit()
			# щёлкнули по позвонку, а не потянули: выбран он. Если ничего другого не выбрано, то и после того, как потянули
			if mode == NODE and (part < 0 or _mouse.distance_to(_was) < 4.0):
				select_node(int(_grip.substr(4)))
			elif part >= 0:
				select(part, part_flip)
		TURN:
			if _mouse.distance_to(_was) < 4.0:
				select(-1)
	mode = IDLE


func _drop() -> void:
	var b := body()
	if b.waking():
		# нового тела ещё нет: деталь подождёт его там, где её отпустили
		_late = true
		return
	_late = false
	var got := -1
	var left := false
	if mode == END:
		if _limb >= 0:
			got = _limb
			b.release()
			b.idle(0.0, true, view._skeletons)
		else:
			b.revert()
	else:
		if _look >= 0 and _over_tray():
			b.carry_to(Vector3(0, 90, 0), Vector3.UP, false)
		else:
			_carry()
		left = b.carry_left()
		got = b.carry_end()
	mode = IDLE
	_look = -1
	_tile = null
	tray.shelf.give_back()
	select(got, left)
	if got >= 0 and _handles:
		view.pop(_handles.at)
		_glance_at = _handles.at
		_glance = 1.1
		_puff(screen(_handles.at), true)
	else:
		_puff(_mouse, false)
	used.emit()


## Всё бросить: часть возвращается, откуда взяли.
func let_go() -> void:
	_late = false
	if busy():
		body().revert()
	mode = IDLE
	_look = -1
	_limb = -1
	_tile = null
	tray.shelf.give_back()
	if part >= body().parts():
		select(-1)


## Такая же вторая: сразу в руке, осталось показать место.
func copy_part() -> void:
	if part < 0 or busy() or body().waking() or not body().room_for(body().part_look(part)):
		return
	var from := part
	let_go()
	_look = body().part_look(from)
	tray.shelf.take(_look)
	_was = _mouse
	_sticky = true
	_landed = false
	_ghost = 0.0
	_off = Vector2.ZERO
	select(-1)
	mode = CARRY
	body().carry_part(from, true)


func throw_away() -> void:
	if part >= 0 and not busy() and not body().waking():
		if _handles: _puff(screen(_handles.at), false)
		body().remove_part(part)
		select(-1)
		used.emit()


func _carry() -> void:
	var r := _ray(_mouse + _off)
	var on: bool = body().carry_to(r[0], r[1], Input.is_key_pressed(KEY_SHIFT) or one_side)
	if on and not _landed:
		_puff(_mouse + _off, true)
	_landed = on
	part = body().carried()
	if part >= 0:
		_handles = body().handles(part, false)


## Для проверок: будто держат Shift.
var one_side := false


func _drag() -> void:
	var b := body()
	match mode:
		CARRY:
			if _look >= 0 and _over_tray():
				if _landed:
					b.carry_to(Vector3(0, 90, 0), Vector3.UP, false)
				_landed = false
				part = -1
			else:
				_carry()
		END:
			var r := _ray(_mouse)
			var was := _limb
			_limb = -1 if _over_tray() else b.limb_near(r[0], r[1])
			if _limb != was:
				b.try_end(_limb, _look)
				if _limb >= 0:
					_puff(_mouse, true)
			_landed = _limb >= 0
		NODE: _drag_node()
		SKIN: _drag_skin()
		TIP:
			var to := _on_plane(_from, _plane, _mouse + _off)
			b.aim(part, part_flip, to, to.distance_to(_handles.at) / maxf(_from.distance_to(_handles.at), 0.01))
		RING: b.spin(part, (_ring_angle() - _angle) * (-1.0 if part_flip else 1.0))
		JOINT: b.bend(part, part_flip, int(_grip.substr(5)), _on_plane(_from, _plane) - _from)


func _ring_angle() -> float:
	var c := screen(_handles.at)
	var turn := (_mouse - c).angle()
	# с изнанки кольцо крутится в другую сторону
	return turn * (-1.0 if _handles.axis.dot(_ray(c)[1]) < 0.0 else 1.0)


func _drag_node() -> void:
	var look := _ray(_was)[1] as Vector3
	var by: Vector3
	if absf(look.x) > 0.3:
		by = _on_plane(_from, Vector3.RIGHT) - _on_plane(_from, Vector3.RIGHT, _was)
	else:
		# смотрим вдоль тела: глубину мышью не показать, поэтому двигаем только вверх и вниз
		by = _on_plane(_from, look) - _on_plane(_from, look, _was)
		by.z = 0.0
	_grip = "node%d" % body().drag(_node, _node_from + by)


func _drag_skin() -> void:
	var eye := -(_ray(_mouse)[1] as Vector3)
	var n: Vector3 = _hit.normal
	var d := _on_plane(_from, eye) - _from
	var facing := smoothstep(0.55, 0.95, n.dot(eye))
	# Бок смотрит прямо в камеру: вытянуть его «на себя» мышью нельзя, поэтому вверх = толще.
	var up_screen := (view.global_transform.basis.inverse() * camera.global_basis.y).normalized()
	var push := d.dot(up_screen) * facing * 0.8
	var side := d.x * signf(_from.x if absf(_from.x) > 0.01 else eye.x) * (1.0 - facing) + push
	body().pull(_hit.node, _hit.up, d.y, side)


# --- колесо

func _roll(steps: float, flat: bool) -> void:
	if mode == CARRY:
		body().carry_grow(pow(1.08, steps))
		return
	if busy():
		return
	if _wheel_quiet <= 0.0:
		_point()
		var on := "part" if _hit.get("part", -1) >= 0 or _grip in ["tip", "ring"] else _grip if _grip.begins_with("joint") else "body" if _hit or _grip else ""
		if on == "":
			_fit = -1.0
			camera.zoom(steps, view.global_transform * _on_plane(camera.home - view.home, -(_ray(_mouse)[1] as Vector3)))
			return
		if on == "part" and _hit.get("part", -1) >= 0:
			select(_hit.part, _hit.flip)
		_wheel_on = on
		_wheel_at = float(int(_grip.substr(4))) if _grip.begins_with("node") else _hit.get("node", 0.0)
		_wheel = 0.0
		body().grab()
	_wheel_quiet = 0.45
	_wheel = clampf(_wheel + steps, -40.0, 40.0)
	match _wheel_on:
		"part": body().scale_part(part, pow(1.07, _wheel))
		"body":
			if flat:
				body().flatten(_wheel_at, _wheel)
			else:
				body().swell(_wheel_at, _wheel)
		_: body().thicken(part, int(_wheel_on.substr(5)) - 1, pow(1.07, _wheel))


func _end_wheel() -> void:
	if _wheel_quiet > 0.0:
		_wheel_quiet = 0.0
		body().release()
		used.emit()


func _process(dt: float) -> void:
	if view == null:
		return
	if _wheel_quiet > 0.0:
		_wheel_quiet -= dt
		if _wheel_quiet <= 0.0:
			_wheel_quiet = 0.01
			_end_wheel()
	skeleton = Input.is_physical_key_pressed(KEY_X) and get_viewport().gui_get_focus_owner() is not LineEdit
	if _late:
		_drop()
	elif busy():
		_drag()
	elif mode == IDLE and _wheel_quiet <= 0.0:
		if get_viewport().gui_get_hovered_control() == self:
			_point()
		else:
			_hit = {}
			_grip = ""
	# мышь уже на ручке или кнопка нажата: часть готовится двигаться, пока рука ещё не пошла
	var ready_ := part if mode in [TIP, RING, JOINT] or mode == IDLE and _grip and not _grip.begins_with("node") else int(_hit.get("part", -1)) if mode == PRESS else -1
	body().hold(ready_)
	if part >= 0 and mode != CARRY:
		_handles = body().handles(part, part_flip)
		if _handles.is_empty():
			select(-1)
	if node >= body().nodes().size():
		node = -1
	# живая реакция: следит за мышью и за тем, что ему лепят
	view.pinned = mode in [CARRY, END]
	view.calm = busy() or _grip != "" or _wheel_quiet > 0.0 or not _hit.is_empty()
	_check -= dt
	if _check < 0.0:
		_check = 0.3
		_grown()
	_glance -= dt
	if _glance > 0.0:
		view.gaze = _glance_at + (_glance_at - Vector3(0, _glance_at.y, 0)).normalized() * 0.5
	else:
		var r := _ray(_mouse)
		var head: Vector3 = body().nodes()[0]
		view.gaze = r[0] + r[1] * maxf((head - r[0]).dot(r[1]) - 0.9, 0.3)
	view.hot = part if mode == CARRY else -1 if busy() else _limb if mode == END else _hit.get("part", -1)
	if mode == END:
		view.hot = _limb
	var want: float = 1.0 if skeleton or busy() or _wheel_quiet > 0.0 or _hit or _grip or part >= 0 or node >= 0 else 0.0
	_seen = move_toward(_seen, want, dt * 6.0)
	_ghost = move_toward(_ghost, 0.0 if _landed else 1.0, dt * 7.0)
	_swing = lerpf(_swing, clampf((_mouse.x - _seen_at.x) / maxf(dt, 0.004) * 0.0006, -0.6, 0.6), 1.0 - exp(-dt * 8.0))
	_seen_at = _mouse
	tray.shelf.busy = busy() or _wheel_quiet > 0.0
	if _look >= 0 and _ghost > 0.0:
		tray.shelf.carry(_hand_size(), _swing)
	for p in _puffs:
		p.age += dt
	_puffs = _puffs.filter(func(p: Dictionary) -> bool: return p.age < 0.6)
	mouse_default_cursor_shape = CURSOR_DRAG if busy() else CURSOR_POINTING_HAND if _grip or _hit.get("part", -1) >= 0 else CURSOR_ARROW
	queue_redraw()
	over.queue_redraw()


# --- карандаш

func _puff(at: Vector2, good: bool) -> void:
	_puffs.append({ at = at, age = 0.0, good = good, turn = randf() * TAU })


func _draw_over() -> void:
	for p in _puffs:
		var t: float = p.age / 0.6
		var c := Color(Look.OCHRE if p.good else Look.PAPER, 1.0 - t)
		for i in 9:
			var d := Vector2.from_angle(p.turn + i * TAU / 9.0)
			var r := lerpf(12.0, 46.0 if p.good else 34.0, ease(t, 0.35))
			if p.good:
				over.draw_line(p.at + d * r, p.at + d * (r + 11.0 * (1.0 - t)), c, 3.0, true)
			else:
				over.draw_circle(p.at + d * r * (0.6 + 0.4 * float(i % 3)), 8.0 * (1.0 - t), Color(c, c.a * 0.7), true, -1.0, true)
	if _look >= 0 and mode in [CARRY, END] and _ghost > 0.01 and tray.shelf.held():
		# сама деталь в руке, того размера, какой станет на звере
		var s := tray.shelf.hand_side() * lerpf(0.7, 1.0, ease(_ghost, 0.5))
		_hand.visible = true
		_hand.texture = tray.shelf.hand_picture()
		_hand.size = Vector2(s, s)
		_hand.position = _mouse - _hand.size * 0.5
		_hand.modulate = Color(_ghost, _ghost, _ghost, _ghost)
	else:
		_hand.visible = false


func _notification(what: int) -> void:
	if what == NOTIFICATION_MOUSE_EXIT and mode == IDLE:
		_hit = {}


func _draw() -> void:
	if view == null or _seen <= 0.01 or mode in [TURN, SLIDE]:
		return
	var nodes := body().nodes()
	var sections := body().sections()
	var trunk: bool = mode in [NODE, SKIN] or node >= 0 or _grip.begins_with("node") or skeleton or (mode == IDLE and _hit.get("part", 0) < 0) or (_wheel_quiet > 0.0 and _wheel_on == "body")
	if trunk:
		var ink := Color(Look.PAPER, 0.85 * _seen)
		var line := PackedVector2Array()
		for p in nodes:
			line.append(screen(p))
		_pencil(line, Color(ink, ink.a * (1.0 if skeleton else 0.45)), 2.6 if skeleton else 1.8)
		if skeleton:
			for i in nodes.size():
				_hoop(nodes, sections, i, Color(ink, ink.a * 0.7), 1.2)
		if _grip.begins_with("node"):
			_hoop(nodes, sections, int(_grip.substr(4)), Color(Look.OCHRE, _seen), 3.0)
		elif _hit.has("node"):
			_hoop(nodes, sections, _wheel_at if _wheel_quiet > 0.0 else float(_hit.node), Color(Look.OCHRE, _seen), 3.0)
		if node >= 0 and _grip != "node%d" % node and mode != NODE:
			_hoop(nodes, sections, node, Color(Look.OCHRE, _seen), 3.0)
		for i in line.size():
			_bead(line[i], 9.0 if _grip == "node%d" % i or i == node else 6.0, _grip == "node%d" % i or i == node or i == 0 or i == line.size() - 1)
	if part < 0 or _handles.is_empty() or mode in [NODE, SKIN]:
		return
	var joints: PackedVector3Array = _handles.joints
	if joints:
		var line := PackedVector2Array()
		for p in joints:
			line.append(screen(p))
		_pencil(line, Color(Look.PAPER, 0.8 * _seen), 2.6)
		for j in range(1, joints.size()):
			_bead(line[j], 12.0 if _grip == "joint%d" % j else 9.0, _grip == "joint%d" % j or j == joints.size() - 1)
	elif mode != CARRY:
		var ring := PackedVector2Array()
		for p in _ring():
			ring.append(screen(p))
		_pencil(ring, Color(Look.OCHRE if _grip == "ring" else Look.PAPER, 0.95 * _seen), 4.4 if _grip == "ring" else 2.8)
		var tip := _tip_bead()
		_pencil(PackedVector2Array([screen(_handles.at), tip]), Color(Look.PAPER, 0.7 * _seen), 2.4)
		_bead(tip, 13.0 if _grip == "tip" else 10.0, true)


func _bead(at: Vector2, r: float, warm: bool) -> void:
	draw_circle(at + Vector2(0, 1.5), r + 1.8, Color(Look.INK, 0.5 * _seen), true, -1.0, true)
	draw_circle(at, r, Color(Look.OCHRE if warm else Look.PAPER, _seen), true, -1.0, true)
	draw_circle(at + Vector2(-0.3, -0.35) * r, r * 0.26, Color(1, 1, 1, 0.55 * _seen), true, -1.0, true)


func _pencil(points: PackedVector2Array, color: Color, width: float) -> void:
	draw_polyline(points, Color(Look.INK, color.a * 0.5), width + 2.0, true)
	draw_polyline(points, color, width, true)


## Кольцо вокруг тела в месте `at`. Дальняя половина бледнее.
func _hoop(nodes: PackedVector3Array, sections: PackedVector3Array, at: float, color: Color, width: float) -> void:
	var i := clampi(int(at), 0, nodes.size() - 2)
	var t := at - i
	var s := sections[i].lerp(sections[i + 1], t)
	var way := (nodes[mini(i + 1 + int(t > 0.5), nodes.size() - 1)] - nodes[maxi(i - int(t <= 0.5), 0)]).normalized()
	var side := Vector3.UP.cross(way).normalized() if absf(way.y) < 0.95 else Vector3.RIGHT
	var up := way.cross(side)
	var c := nodes[i].lerp(nodes[i + 1], t) + up * s.z
	var eye := view.global_transform.affine_inverse() * camera.global_position
	var front := PackedVector2Array()
	var back := PackedVector2Array()
	var dots: Array[Vector2] = []
	var facing: Array[bool] = []
	const N := 48
	for k in N + 1:
		var a := k * TAU / N
		var o := side * sin(a) * s.x * 1.09 + up * cos(a) * s.y * 1.09
		dots.append(screen(c + o))
		facing.append(o.dot(eye - c - o) > 0.0)
	for k in N:
		var into := front if facing[k] else back
		into.append(dots[k])
		into.append(dots[k + 1])
	if back.size() >= 2:
		draw_multiline(back, Color(color, color.a * 0.28), width)
	if front.size() >= 2:
		draw_multiline(front, Color(Look.INK, color.a * 0.35), width + 1.6)
		draw_multiline(front, color, width)
