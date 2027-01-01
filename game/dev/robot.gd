extends Node
# Робот для проверок. В сборку для игроков не попадает.
#   -- shots=папка [seeds=p0,1,b0] [views=side,front] [ui] [drawer=9]   кадры; b0..b3 звери, собранные мышью
#      ещё joints=2 или 3: столько суставов у каждой ноги и руки, работает и с run, fists, ui
#   -- hands                                   мышь: делает ли жест то, что должен
#   -- clip=папка build=0                      кадры сборки одного зверя подряд
#   -- seams=папка [seeds=p0,7] [held=1]      стыки кожи крупно: суставы, корни частей, глаза, рога (dev/seams.gd)
#   -- poses=папка [who=p0] [pose=lie,limp]   долгие позы и жесты (dev/poses.gd)
#   -- host | seek | join=адрес                два экземпляра: одно и то же ли у них тело
## Пустое место справа от полки и слева от зверя.
const EMPTY := Vector2(700, 300)

var main: Node3D
var args := {}
var ed: Editor
var tray: Tray
var b: Sculptor
var _film := ""
var _shot := 0
var _cursor := Vector2.ZERO


func _ready() -> void:
	for a in OS.get_cmdline_user_args():
		args[a.get_slice("=", 0)] = a.get_slice("=", 1) if "=" in a else "1"
	if args.get("ui", "1") != "1" and "poses" in args:
		# у кадров редактора свои позы, звериные тут ни при чём
		args.which = args.poses
		args.erase("poses")
	ed = main.hud.editor
	tray = main.hud.tray
	b = main.mine.body
	# эти проверки снимают на берегу, а не в студии редактора
	if ["egg", "effects", "bumps", "flight", "exit", "mood", "poses", "fists", "looks", "shots", "prey", "fauna", "things", "diary", "first", "tale", "games", "seams", "chase", "pan", "cost", "world", "round", "ears", "group", "crowd", "flora", "critters"].any(func(k: String) -> bool: return k in args):
		main._studio(false)
	if "count" in args:
		# подбор качества: дорого, дёшево, не туда-сюда
		for t: Array in [[2, 20.0, 0, 1], [1, 20.0, 4, 0], [0, 40.0, 6, 0], [1, 3.0, 4, 1], [0, 3.0, 4, 1], [1, 3.0, 0, 2], [2, 9.0, 0, 2]]:
			print("верно   " if Meter.judge(t[0], t[1], t[2]) == t[3] else "НЕВЕРНО ", "качество ", t)
	var own := ["flora", "critters"].filter(func(k: String) -> bool: return k in args)
	if own:
		var n: Node = load("res://dev/%s.gd" % own[0]).new()
		n.main = main
		n.args = args
		add_child(n)
	elif "shots" in args:
		_shots()
	elif "make" in args:
		get_tree().root.size = Vector2i(1600, 900)
		b.preset(0)
		await _build(int(args.make))
		var f := FileAccess.open(args.out, FileAccess.WRITE)
		f.store_buffer(b.bytes())
		f.close()
		print("кадр ", args.out, " частей ", b.parts())
		get_tree().quit()
	elif "stages" in args:
		_stages()
	elif "clip" in args:
		_clip()
	elif "chase" in args:
		_chase()
	elif "host" in args or "join" in args or "seek" in args:
		_pair()
	elif "group" in args:
		_group()
	elif "hands" in args:
		_hands()
	elif "run" in args:
		_run()
	elif "reach" in args:
		_reach()
	elif "seams" in args:
		var s: Node = load("res://dev/seams.gd").new()
		s.main = main
		s.args = args
		add_child(s)
	elif "effects" in args:
		var fx: Node = load("res://dev/effects.gd").new()
		fx.main = main
		fx.args = args
		add_child(fx)
	elif "flight" in args:
		var f: Node = load("res://dev/flight.gd").new()
		f.main = main
		f.args = args
		add_child(f)
	elif "exit" in args:
		var f: Node = load("res://dev/exit.gd").new()
		f.main = main
		f.args = args
		add_child(f)
	elif "mood" in args:
		var f: Node = load("res://dev/mood.gd").new()
		f.main = main
		f.args = args
		add_child(f)
	elif "poses" in args:
		var f: Node = load("res://dev/poses.gd").new()
		f.main = main
		f.args = args
		add_child(f)
	elif "prey" in args:
		var f: Node = load("res://dev/prey.gd").new()
		f.main = main
		f.args = args
		add_child(f)
	elif "fauna" in args:
		var f: Node = load("res://dev/fauna.gd").new()
		f.main = main
		f.args = args
		add_child(f)
	elif "diary" in args:
		var f: Node = load("res://dev/diary.gd").new()
		f.main = main
		f.args = args
		add_child(f)
	elif "birth" in args:
		var n: Node = load("res://dev/birth.gd").new()
		n.main = main
		n.args = args
		add_child(n)
	elif "first" in args:
		var f: Node = load("res://dev/first.gd").new()
		f.main = main
		f.args = args
		add_child(f)
	elif "games" in args:
		var f: Node = load("res://dev/games.gd").new()
		f.main = main
		f.args = args
		add_child(f)
	elif "tale" in args:
		var f: Node = load("res://dev/tale.gd").new()
		f.main = main
		f.args = args
		add_child(f)
	elif "things" in args:
		var f: Node = load("res://dev/things.gd").new()
		f.main = main
		f.args = args
		add_child(f)
	elif "egg" in args:
		var f: Node = load("res://dev/egg.gd").new()
		f.main = main
		f.args = args
		add_child(f)
	elif "bumps" in args:
		var n: Node = load("res://dev/bumps.gd").new()
		n.main = main
		n.args = args
		add_child(n)
	elif "crowd" in args:
		var n: Node = load("res://dev/crowd.gd").new()
		n.main = main
		n.args = args
		add_child(n)
	elif "ears" in args:
		var n: Node = load("res://dev/ears.gd").new()
		n.main = main
		n.robot = self
		n.args = args
		add_child(n)
	elif "plant" in args or "storm" in args or "cost" in args or "count" in args or "round" in args or "looks" in args or "fists" in args or "pan" in args or "one" in args or "renew" in args or "world" in args or "marks" in args or "flicker" in args or args.get("ui", "1") != "1":
		var n: Node = load("res://dev/%s.gd" % ("world" if "world" in args else "marks" if "marks" in args else "renew" if "renew" in args else "flicker" if "flicker" in args else "pan" if "pan" in args else "one" if "one" in args else "ui" if args.get("ui", "1") != "1" else "plant" if "plant" in args else "storm" if "storm" in args else "cost" if "cost" in args or "count" in args else "round" if "round" in args else "fists" if "fists" in args else "looks")).new()
		n.main = main
		n.args = args
		add_child(n)


func frames(n: int) -> void:
	for i in n:
		await get_tree().process_frame
		if _film:
			await RenderingServer.frame_post_draw
			var img := get_viewport().get_texture().get_image()
			_draw_cursor(img)
			img.save_jpg("%s/%04d.jpg" % [_film, _shot], 0.9)
			_shot += 1


## На кадрах без настоящей мыши её не видно: рисуем стрелку сами.
func _draw_cursor(img: Image) -> void:
	var k := float(img.get_width()) / get_viewport().get_visible_rect().size.x
	for y in 24:
		for x in 16:
			var inside := x <= y * 0.72 and y <= 22 - x * 0.35
			var edge := inside and (x < 1.5 or x > y * 0.72 - 2.0 or y > 20 - x * 0.35)
			var p := Vector2i(_cursor * k) + Vector2i(x, y)
			if inside and Rect2i(Vector2i.ZERO, img.get_size()).has_point(p):
				img.set_pixelv(p, Color.BLACK if edge else Color.WHITE)


func settle(v: CreatureView) -> void:
	while not v.body.settled():
		await get_tree().process_frame
	await get_tree().process_frame
	await get_tree().process_frame


## joints=2 или 3: столько суставов каждой ноге и руке.
func more_joints(of: Sculptor) -> void:
	if "joints" in args:
		for i in of.parts(): of.set_joints(i, int(args.joints))


func save(path: String) -> void:
	await RenderingServer.frame_post_draw
	get_viewport().get_texture().get_image().save_png(path)
	print("кадр ", path)


# --- мышь

func mouse(kind: String, at: Vector2, button := MOUSE_BUTTON_LEFT, rel := Vector2.ZERO, mod := "") -> void:
	var e: InputEventMouse
	if kind == "move":
		e = InputEventMouseMotion.new()
		e.relative = rel
	else:
		e = InputEventMouseButton.new()
		e.button_index = button
		e.pressed = kind == "down"
		e.factor = 1.0
	e.position = at
	e.global_position = at
	e.shift_pressed = mod == "shift"
	e.ctrl_pressed = mod == "ctrl"
	e.alt_pressed = mod == "alt"
	_cursor = at
	get_viewport().push_input(e, true)


## Ведёт мышь плавно, как рука.
func glide(to: Vector2, steps := 8, mod := "") -> void:
	var from := _cursor
	for i in steps:
		var p := from.lerp(to, smoothstep(0.0, 1.0, float(i + 1) / steps))
		mouse("move", p, MOUSE_BUTTON_LEFT, p - _cursor, mod)
		await frames(1)


func stroke(from: Vector2, to: Vector2, steps := 10, mod := "") -> void:
	await glide(from, 10 if _film else 2)
	await frames(1)
	mouse("down", from, MOUSE_BUTTON_LEFT, Vector2.ZERO, mod)
	await glide(to, steps, mod)
	await frames(1)
	mouse("up", to, MOUSE_BUTTON_LEFT, Vector2.ZERO, mod)
	await frames(2)


func click(at: Vector2) -> void:
	await glide(at, 10 if _film else 2)
	mouse("down", at)
	await frames(1)
	mouse("up", at)
	await frames(1)


func click_on(c: Control) -> void:
	var up := c.get_parent()
	while up:
		if up is ScrollContainer:
			up.ensure_control_visible(c)
			await frames(2)
		up = up.get_parent()
	await click(c.get_global_rect().get_center())


func wheel(at: Vector2, steps: int, mod := "") -> void:
	await glide(at, 3)
	var k := MOUSE_BUTTON_WHEEL_UP if steps > 0 else MOUSE_BUTTON_WHEEL_DOWN
	for i in absi(steps):
		mouse("down", at, k, Vector2.ZERO, mod)
		mouse("up", at, k, Vector2.ZERO, mod)
		await frames(1)
	await wait(0.5)


func wait(sec: float) -> void:
	if _film:
		await frames(int(sec * 10))
	else:
		await get_tree().create_timer(sec).timeout


## Поворот вида правой кнопкой до нужного угла.
func look(yaw: float, pitch := 0.12, dist := 0.0) -> void:
	var c: Orbit = main.camera
	var from := EMPTY
	await glide(from, 2)
	var by := Vector2((c.yaw - yaw) / 0.006, (pitch - c.pitch) / 0.005)
	mouse("down", from, MOUSE_BUTTON_RIGHT)
	for i in 10:
		mouse("move", from + by * (i + 1) / 10.0, MOUSE_BUTTON_LEFT, by / 10.0)
		await frames(1)
	mouse("up", from + by, MOUSE_BUTTON_RIGHT)
	if dist > 0.0:
		c.dist = dist
	if _film:
		await frames(4)
	else:
		c.snap()
		await frames(2)


## Точка кожи туловища на экране. `up`: 1 спина, 0 бок, -1 живот. `side`: 1 правый бок, -1 левый.
func on_body(node: float, up := 0.0, side := 0.0) -> Vector2:
	var i := clampi(int(node), 0, b.nodes().size() - 2)
	var t := node - i
	var s := b.sections()[i].lerp(b.sections()[i + 1], t)
	var n := b.nodes()[i].lerp(b.nodes()[i + 1], t)
	return ed.screen(n + Vector3(side * s.x * sqrt(maxf(1.0 - up * up, 0.0)), s.z + s.y * up, 0))


## Точка на части: доля пути от корня к кончику.
func on_part(i: int, along: float, up := 0.0, side := 0.0) -> Vector2:
	var h := b.handles(i, false)
	return ed.screen(h.at + h.axis * h.reach * along + (h.up * up + h.side * side) * h.wide)


## Открывает ящик так же, как игрок: сперва «Лепить» или «Красить», потом значок.
func tab(d: int) -> void:
	if tray.painting() != (d >= Tray.PAINT):
		await click_on(main.hud._dye if d >= Tray.PAINT else main.hud._sculpt)
	if tray.drawer != d:
		await click_on(tray._tabs[d])


## Берёт с лотка и несёт туда, куда покажет `at` (место считается, когда камера уже подошла).
func stick(which: int, at: Callable, one := false) -> int:
	if tray.drawer != Sculptor.design_group(which):
		await tab(Sculptor.design_group(which))
	# до нужного места в кадре не дотянуться: отходим, как отошёл бы игрок
	await still()
	if not Rect2(620, 90, 1240, 830).has_point(at.call()):
		ed.look_whole()
		await still()
	var t: Control = tray._row.find_child("part%d" % which, false, false)
	ed.one_side = one
	await glide(t.get_global_rect().get_center(), 10 if _film else 2)
	await stroke(t.get_global_rect().get_center(), at.call(), 24 if _film else 12)
	if _film: await frames(5)
	ed.one_side = false
	await settle(main.mine)
	if "dry" in args: await save("%s/%02d-%d.png" % [args.clip, b.parts(), which])
	return ed.part


## Ждёт, пока камера доедет.
func still() -> void:
	if _film:
		await frames(8)
		for k in 24:
			if main.camera._look.distance_to(main.camera.target) < 0.01 and absf(main.camera._now.z - main.camera.dist) < 0.03: break
			await frames(1)
	else:
		main.camera.snap()
		await frames(2)


# --- звери, собранные только мышью

func _build(i: int) -> void:
	await settle(main.mine)
	await look(1.02, 0.10)
	match i:
		0: await _build_ram()
		1: await _build_bird()
		2: await _build_crab()
		3: await _build_silly()
		4: await _build_new()
	ed.select(-1)
	await settle(main.mine)


func _paint(cover: int, pattern: int, palette: int) -> void:
	for n: String in ["cover%d" % cover, "pattern%d" % pattern, "palette%d" % palette]:
		await tab({c = Tray.PAINT, a = Tray.PATTERN}.get("a" if n.begins_with("pattern") else n[0], Tray.SETS))
		await still()
		await click_on(tray._row.find_child(n, true, false))
		await frames(3)
	await glide(EMPTY, 3)
	await settle(main.mine)


## Сорвать лишнее: часть тащат за пределы зверя.
func _strip(looks: Array) -> void:
	for l: int in looks:
		var i := _find(l)
		if i < 0:
			continue
		ed.look_whole()
		await still()
		var h := b.handles(i, false)
		var at := ed.screen(h.joints[1].lerp(h.joints[2], 0.5)) if h.joints else on_part(i, 0.5)
		await stroke(at, Vector2(330, 230), 10)
		if _find(l) >= 0 and _find(l) == i:
			print(">> не оторвал ", Look.part_name(l))
		await settle(main.mine)


## Тянет позвонок на столько метров вверх и вперёд.
func _bend(i: int, up: float, ahead: float) -> void:
	ed.select(-1)
	ed.look_whole()
	await still()
	var n := b.nodes()[i]
	await stroke(ed.screen(n), ed.screen(n + Vector3(0, up, ahead)), 10)
	await settle(main.mine)


func _build_ram() -> void:
	await _strip([15, 31])
	await _bend(1, -0.14, 0.08)
	await stick(22, (func() -> Vector2: return on_part(0, 0.05, 0.9, -0.40)))
	await wheel(on_part(ed.part, 0.3), 4)
	await stick(27, (func() -> Vector2: return on_body(3.3, -0.2, 1)))
	await stick(35, (func() -> Vector2: return ed.screen(b.handles(_find(25), false).joints[3])))
	ed.select(-1)
	ed.look_whole()
	await still()
	await wheel(on_body(4.0, 0.3, 0.6), 6)
	await _paint(2, 0, 6)


func _build_bird() -> void:
	await _strip([7, 31])
	await stick(12, (func() -> Vector2: return on_body(0.0, 0.1, 0.6)))
	await stick(5, (func() -> Vector2: return on_body(0.8, 0.45, 0.8)))
	await wheel(on_part(ed.part, 0.4), 6)
	await stick(43, (func() -> Vector2: return on_body(3.3, 0.35, 0.8)))
	for k in 3:
		await wheel(on_part(ed.part, 0.4), 3)
	await stick(37, (func() -> Vector2: return ed.screen(b.handles(_find(25), false).joints[3])))
	await _paint(2, 2, 3)


func _build_crab() -> void:
	await _strip([7, 31, 25])
	await _bend(0, -0.35, 0.05)
	await _bend(1, -0.25, 0.10)
	await stick(10, (func() -> Vector2: return on_body(0.0, 0.0, 0.5)))
	await stick(4, (func() -> Vector2: return on_part(0, 0.12, 0.85, -0.3)))
	for u: float in [3.0, 4.4, 5.8]:
		await stick(30, (func() -> Vector2: return on_body(u, 0.1, 0.9)))
	await stick(32, (func() -> Vector2: return on_body(2.2, -0.2, 0.9)))
	await stick(41, (func() -> Vector2: return on_body(4.5, 0.97, 0.1)))
	await _paint(1, 0, 5)


## С нуля: из комка глины до зверя, который бегает.
func _build_new() -> void:
	ed.look_whole()
	await still()
	await _tip(0, 0.34, 0.34)
	await _tip(b.nodes().size() - 1, 0.16, -0.62)
	await stick(25, (func() -> Vector2: return on_body(b.nodes().size() - 4.0, -0.2, 0.95)))
	await stick(31, (func() -> Vector2: return on_body(2.6, -0.3, 0.95)))
	await stick(8, (func() -> Vector2: return on_body(0.0, 0.0, 0.5)))
	await stick(1, (func() -> Vector2: return on_body(0.55, 0.40, 0.85)))
	await stick(16, (func() -> Vector2: return on_body(0.75, 0.62, 0.9)))
	await wheel(on_part(ed.part, 0.4), 3)
	await stick(38, (func() -> Vector2: return on_body(4.0, 0.97, 0.05)))
	await _paint(2, 1, 8)


## Тянет голову или хвост за кончик: тело растёт.
func _tip(i: int, up: float, ahead: float) -> void:
	ed.select(-1)
	await still()
	if _film: await frames(14) # камера ещё доезжает, а целиться надо в то место, где она встанет
	var n := b.nodes()[i]
	await stroke(ed.screen(n), ed.screen(n + Vector3(0, up, ahead)), 24 if _film else 12)
	await settle(main.mine)


func _build_silly() -> void:
	await stick(4, (func() -> Vector2: return on_body(4.0, 0.75, 0.6)))
	await stick(4, (func() -> Vector2: return on_body(8.0, 0.6, 0.7)))
	await stick(10, (func() -> Vector2: return on_body(5.0, 0.05, 0.98)), true)
	await stick(16, (func() -> Vector2:
		var j: PackedVector3Array = b.handles(_find(25), false).joints
		return ed.screen(j[1])))
	await stick(33, (func() -> Vector2: return on_part(0, 0.2, 0.7, -0.3)))
	await stick(24, (func() -> Vector2: return on_part(0, 0.75, 0.6, 0.0)))
	await stick(43, (func() -> Vector2: return on_body(9.0, 0.3, 0.9)))
	await _paint(0, 2, 4)


func _find(which: int) -> int:
	for i in b.parts():
		if b.part_look(i) == which:
			return i
	return -1


## Кадры посреди жеста: часть над зверем и часть на звере, ещё в руке.
## Дорогая картинка нужна только для самого кадра.
func fast(on: bool) -> void:
	main.shore.visible = not on
	get_viewport().scaling_3d_scale = 0.25 if on else 1.0


func _stages() -> void:
	fast(true)
	main.camera.snap()
	await settle(main.mine)
	await look(1.0, 0.08)
	if args.get("part", "1") == "1":
		await tab(3)
		await frames(8)
		await glide(tray._row.get_child(2).get_global_rect().get_center(), 3)
		mouse("down", _cursor)
		await glide(on_part(0, 0.15, 0.8, -0.3) + Vector2(-170, -20), 5)
		fast(false)
		await frames(6)
		await save(args.stages + "/v_ruke.png")
		fast(true)
		await glide(on_part(0, 0.12, 0.85, -0.3), 4)
		for i in 6:
			await settle(main.mine)
			await frames(2)
		fast(false)
		await frames(6)
		await save(args.stages + "/na_zvere.png")
		mouse("up", _cursor)
	else:
		await _build_silly()
		await glide(Vector2(420, 330), 3)
		fast(false)
		await frames(8)
		await save(args.stages + "/nelepyi.png")
	get_tree().quit()


func _clip() -> void:
	DirAccess.make_dir_recursive_absolute(args.clip)
	main.camera.snap()
	await settle(main.mine)
	await frames(10)
	if "dry" not in args: _film = args.clip
	if args.get("build") == "4":
		b.preset(3)
		ed.look_whole()
	await _build(int(args.get("build", "0")))
	await look(0.7, 0.08)
	await frames(10)
	if "dry" in args: await save(args.clip + "/dry.png")
	if "go" in args:
		# и сразу побежал: камера плавно уходит вбок
		await click_on(main.hud._ways.get_child(-1))
		main.walk.puppet = Vector4(0, 0, 0, 0)
		await frames(14)
		var ahead: float = main.walk.yaw
		for k in 120:
			# камера обходит зверя сбоку, а он бежит, куда бежал
			main.camera._idle = -99.0
			main.camera.yaw += 0.013 * smoothstep(0, 20, k)
			var way := Vector2(0, 1).rotated(ahead - PI - main.camera.yaw)
			main.walk.puppet = Vector4(way.x, way.y, 1.0 if k in range(50, 100) else 0.0, 1.0 if k in range(74, 78) else 0.0)
			await frames(1)
	get_tree().quit()


func _shots() -> void:
	var c: Orbit = main.camera
	var angles := {
		eye = [1.25, 0.05, 1.0], face = [0.62, 0.02, 1.9], head = [1.15, 0.05, 1.9], hero = [0.92, 0.02, 4.3],
		side = [PI * 0.5, 0.05, 6.0], front = [0.18, 0.08, 6.0], threeq = [0.95, 0.10, 6.0], back = [2.5, 0.22, 6.0],
		top = [1.2, 1.1, 6.0], close = [0.75, 0.12, 2.7], wide = [0.9, 0.09, 10.5], low = [1.25, -0.04, 5.0],
	}
	for who: String in args.get("seeds", "p0").split(","):
		c.home = main.mine.position + Vector3(0, 0.95, -0.1)
		c.target = c.home
		c.dist = 6.2
		if who.begins_with("b"):
			b.show(FileAccess.get_file_as_bytes("/tmp/zver%s" % who.substr(1)))
		elif who.begins_with("p"):
			b.preset(int(who.substr(1)))
		else:
			b.surprise(int(who))
		more_joints(b)
		main.hud.visible = "ui" in args
		if "drawer" in args:
			tray.open(int(args.drawer))
		await settle(main.mine)
		c.set_process(false)
		var box: AABB = main.mine.box()
		var eyes: PackedFloat32Array = b.eyes(Vector3(0, 1, 9))
		var eye := Vector3(eyes[3], eyes[7], eyes[11]) if eyes else box.get_center()
		for view: String in args.get("views", "threeq").split(","):
			var a: Array = angles[view]
			var near := view in ["head", "face", "eye"]
			c.yaw = a[0]
			c.pitch = a[1]
			c.target = main.mine.position + (Vector3(0, eye.y, eye.z) if near else box.get_center())
			c.dist = a[2] * (1.0 if near else maxf(box.size.y * 1.6, box.size.length() * 0.9) / 4.6)
			if "ui" in args and not near:
				# так камеру ставит сама игра
				ed.look_whole()
			c.snap()
			await frames(int(args.get("frames", "14")))
			await save("%s/%s_%s.png" % [args.shots, who, view])
		c.set_process(true)
	get_tree().quit()


## Сколько вести мышь от детали на лотке до её обычного места на звере, в точках экрана 1600 на 900.
func _reach() -> void:
	get_tree().root.size = Vector2i(1600, 900)
	main.shore.visible = false
	var sum := 0.0
	var count := 0
	for who in 3:
		b.preset(who)
		await settle(main.mine)
		ed.look_whole()
		for d in Tray.PAINT:
			tray.drawer = -1
			tray.open(d)
			await frames(1)
			main.camera.snap()
			await frames(3)
			var last := b.nodes().size() - 1
			var c: float = {0: 0.3, 1: 0.0, 2: 0.6, 3: 0.6, 4: last * 0.55, 5: last * 0.35, 7: last * 0.45, 8: last - 0.5}.get(d, 0.0)
			var to := on_body(c, {2: 0.8, 3: 0.9, 4: -0.4, 5: -0.3, 7: 1.0}.get(d, 0.0), 0.8)
			if d == 6:
				for i in b.parts():
					var j: PackedVector3Array = b.handles(i, false).joints
					if j: to = ed.screen(j[3])
			if "film" in args and d in [0, 4, 7]: await save("%s/reach_%d_%d.png" % [args.film, who, d])
			var far := 0.0
			var n := 0
			for t: Control in tray._row.get_children():
				far += t.get_global_rect().get_center().distance_to(to)
				n += 1
			sum += far
			count += n
			print("кадр зверь %d %-18s до места %4.0f точек, место на %s" % [who, Tray.NAMES[d], far / n, Vector2i(to)])
	print("ИТОГ: в среднем %.0f точек" % (sum / count))
	get_tree().quit()


# --- проверка жестов

var bad := 0


func expect(ok: bool, what: String) -> void:
	print("верно   " if ok else "НЕВЕРНО ", what)
	if not ok:
		print(">> частей ", b.parts(), " выбрана ", ed.part, " режим ", ed.mode, " несут ", b.carrying(), " глаз ", b.eyes(Vector3.ZERO).size() / 16, " мышь ", _cursor, " под ней ", ed._hit)
	bad += 0 if ok else 1


func _hands() -> void:
	get_tree().root.size = Vector2i(1600, 900)
	main.shore.visible = false
	main.shore.simple(true)
	get_viewport().scaling_3d_scale = 0.25
	if args.hands == "1" or "a" in args.hands:
		await _clean_desk()
		await _stick_test()
	if args.hands == "1" or "b" in args.hands:
		await _clean_desk()
		await _bend_test()
	if args.hands == "1" or "c" in args.hands:
		await _clean_desk()
		await _body_test()
		await _paint_test()
	if args.hands == "1" or "d" in args.hands:
		await _clean_desk()
		await _names_test()
		await _first_leg_test()
	if args.hands == "1" or "e" in args.hands:
		await _clean_desk()
		await _hold_test()
	if args.hands == "f":
		await _clean_desk()
		await _mouth_test()
	expect(_same(), "описание переживает пересылку")
	print("ИТОГ: ", "всё верно" if bad == 0 else "ошибок %d" % bad)
	get_tree().quit(bad)


## Каждая часть начинает с чистого стола: чужие лапы на спине и открытый список зверей мешали следующей.
func _clean_desk() -> void:
	if main.hud._page: main.hud.turn_page(main.hud._page)
	ed.select(-1)
	b.start_over()
	# без шерсти кадры без видеокарты идут вдвое быстрее
	b.dye("cover", 0, Color.BLACK)
	main.camera.snap()
	await settle(main.mine)
	await look(1.02, 0.10)


func _same() -> bool:
	var other := Sculptor.new()
	return other.show(b.bytes()) and other.bytes() == b.bytes()


func _stick_test() -> void:
	var start := b.bytes()
	var n := b.parts()
	var eye := await stick(3, (func() -> Vector2: return on_body(4.5, 0.5, 1)))
	expect(b.parts() == n + 1 and eye >= 0 and b.part_look(eye) == 3, "глаз с лотка садится на бок")
	expect(b.eyes(Vector3.ZERO).size() / 16 == 4, "и сразу с парой на другой стороне")
	var h := b.handles(eye, false)
	expect(ed.screen(h.at).distance_to(_cursor) < 25, "ровно туда, куда донесли: мимо на %d точек" % ed.screen(h.at).distance_to(_cursor))
	var at: Vector3 = h.at
	await stroke(on_part(eye, 0.3), on_part(eye, 0.3) + Vector2(120, 0)) # камера близко: 120 точек это сантиметров десять
	expect(b.handles(ed.part, false).at.distance_to(at) > 0.08 and b.parts() == n + 1, "глаз можно переставить")
	main.hud.back()
	await settle(main.mine)
	expect(b.handles(eye, false).at.distance_to(at) < 0.045, "отмена возвращает на место одним шагом")
	await settle(main.mine)
	await stroke(on_part(eye, 0.3), on_part(eye, 0.3) + Vector2(80, 0), 10, "ctrl")
	expect(b.parts() == n + 2, "Ctrl делает копию")
	main.hud.back()
	await settle(main.mine)
	await click(on_part(eye, 0.3))
	await stroke(ed._tip_bead(), ed._tip_bead() + Vector2(40, -40))
	expect(b.handles(eye, false).axis.angle_to(h.axis) > 0.15 and b.handles(eye, false).at.distance_to(at) < 0.03, "за бусину глаз поворачивается, а не едет")
	main.hud.back()
	await settle(main.mine)
	await wheel(on_part(eye, 0.3), 4)
	expect(b.handles(eye, false).wide > h.wide * 1.2, "колесо растит часть")
	main.hud.back()
	await settle(main.mine)
	await stroke(on_part(eye, 0.3), Vector2(200, 150))
	expect(b.parts() == n, "часть, которую оторвали от тела, исчезает")
	main.hud.back()
	await settle(main.mine)
	await click(on_part(eye, 0.3))
	main.hud.editor.throw_away()
	expect(b.parts() == n, "Delete убирает выбранную")
	main.hud.back()
	main.hud.back()
	expect(b.bytes() == start, "отмена до самого начала частей")
	await settle(main.mine)
	await stick(3, (func() -> Vector2: return Vector2(200, 150)))
	expect(b.parts() == n and b.bytes() == start, "мимо зверя: ничего не прилипло")
	await look(1.0, 0.9)
	await stick(0, (func() -> Vector2: return on_body(4.0, 0.99, 0.0)))
	expect(b.eyes(Vector3.ZERO).size() / 16 == 3, "по середине спины глаз садится один")
	main.hud.back()
	await settle(main.mine)
	await look(1.02, 0.1)
	await stick(0, (func() -> Vector2: return on_body(4.5, 0.3, 1)), true)
	expect(b.eyes(Vector3.ZERO).size() / 16 == 3, "с Shift: только с одной стороны")
	main.hud.back()
	await settle(main.mine)


func _bend_test() -> void:
	var start := b.bytes()
	var n := b.parts()
	var h := {}
	var horn := await stick(21, (func() -> Vector2: return on_part(0, 0.15, 0.8, -0.3)))
	expect(horn > 0, "рог садится на голову")
	if horn >= 0:
		expect(ed.part == horn, "и остаётся выбранным")
		ed.select(horn) # ручки нужны с той стороны, по которой ходит проверка
		h = b.handles(horn, false)
		await stroke(on_part(horn, 1.0), on_part(horn, 1.0) + Vector2(60, -30))
		var k := b.handles(horn, false)
		expect(k.axis.angle_to(h.axis) > 0.1, "за кончик рог поворачивается: %.2f" % k.axis.angle_to(h.axis))
		var body_before := b.nodes()
		await stroke(ed.screen(b.nodes()[1]), ed.screen(b.nodes()[1]) + Vector2(0, -70))
		expect(b.nodes()[0].distance_to(body_before[0]) > 0.05 or b.nodes()[1].distance_to(body_before[1]) > 0.05, "шею можно тянуть за позвонок")
		expect(b.handles(horn, false).at.distance_to(k.at) > 0.03, "и рог едет вместе с головой")
		main.hud.back()
		main.hud.back()
		main.hud.back()
	await settle(main.mine)
	await tab(4)
	await still()
	var leg := _find(25)
	h = b.handles(leg, false)
	await click(ed.screen(h.joints[1].lerp(h.joints[2], 0.5)))
	expect(ed.part == leg, "щелчок выбирает ногу")
	var foot := ed.screen(h.joints[3])
	await stroke(foot, foot + Vector2(-60, 0))
	expect(b.handles(leg, false).joints[3].distance_to(h.joints[3]) > 0.08, "стопу можно переставить")
	main.hud.back()
	await settle(main.mine)
	await click(ed.screen(b.handles(leg, false).joints[1].lerp(b.handles(leg, false).joints[2], 0.5)))
	await stroke(foot, foot + Vector2(0, 50))
	expect(b.nodes()[5].y > 0.02 + _rest_y(start, 5), "стопу тянут вниз: зверь становится выше")
	main.hud.back()
	await settle(main.mine)
	await _joints_test(leg)
	await stick(35, (func() -> Vector2: return foot))
	expect(b.toes(leg) > 0 and b.parts() == n and b.bytes() != start, "копыто с лотка надевается на ногу")
	main.hud.back()
	expect(b.bytes() == start, "и снимается отменой")
	await settle(main.mine)
	for i in 8:
		await stick(26, (func() -> Vector2: return on_body(3.0 + 0.4 * i, -0.2, 1)))
	expect(b.parts() <= n + 6, "ног не больше шести пар: частей %d" % b.parts())


## Кнопка карточки: сперва дождаться, пока карточка нарисуется.
func card_button(name_: String) -> void:
	await frames(2)
	await click_on(main.hud.card.find_child(name_, true, false))
	await settle(main.mine)
	await still()


## Суставы ноги: добавить кнопкой, потянуть новый, утолстить колесом, убрать, отменить.
func _joints_test(leg: int) -> void:
	var start := b.bytes()
	ed.select(leg)
	await frames(2)
	var minus: RoundButton = main.hud.card.find_child("joints_minus", true, false)
	var plus: RoundButton = main.hud.card.find_child("joints_plus", true, false)
	expect(b.joints(leg) == 1 and minus.disabled and not plus.disabled, "у обычной ноги один сустав, и убрать его нельзя")
	var h := b.handles(leg, false)
	await card_button("joints_plus")
	var k := b.handles(leg, false)
	expect(b.joints(leg) == 2 and k.joints.size() == 5 and ed.part == leg, "плюс добавляет сустав, нога остаётся выбранной")
	expect(k.joints[4].distance_to(h.joints[3]) < 0.03, "стопа стоит, где стояла: %.3f" % k.joints[4].distance_to(h.joints[3]))
	await card_button("joints_plus")
	expect(b.joints(leg) == 3 and plus.disabled, "третий сустав последний: плюс погас")
	await card_button("joints_plus")
	expect(b.joints(leg) == 3, "погасшая кнопка ничего не делает")
	k = b.handles(leg, false)
	for j: int in [2, 3]:
		var was := b.bytes()
		ed.select(leg) # отмена снимает выбор
		await frames(2)
		var at := ed.screen(b.handles(leg, false).joints[j])
		await stroke(at, at + Vector2(45, 0))
		var now := b.handles(leg, false)
		expect(now.joints[j].distance_to(k.joints[j]) > 0.03, "лишний сустав %d тянется: %.3f" % [j, now.joints[j].distance_to(k.joints[j])])
		expect(now.joints[5].distance_to(k.joints[5]) < 0.03 and now.joints[0].distance_to(k.joints[0]) < 0.03, "а стопа и бедро на месте: %.3f %.3f" % [now.joints[5].distance_to(k.joints[5]), now.joints[0].distance_to(k.joints[0])])
		main.hud.back()
		await settle(main.mine)
		expect(b.bytes() == was, "отмена возвращает сустав")
		ed.select(leg)
		await still()
		was = b.bytes()
		await wheel(ed.screen(b.handles(leg, false).joints[j]), 4)
		expect(b.bytes() != was and b.handles(leg, false).joints[5].distance_to(k.joints[5]) < 0.03, "колесо меняет толщину сустава")
		main.hud.back()
		await settle(main.mine)
		await still()
		expect(b.bytes() == was, "и отменяется одним шагом")
	ed.select(leg)
	await card_button("joints_minus")
	expect(b.joints(leg) == 2, "минус убирает сустав")
	main.hud.back()
	expect(b.joints(leg) == 3, "отмена возвращает убранный")
	main.hud.forth()
	expect(b.joints(leg) == 2, "повтор убирает снова")
	expect(_same(), "нога с лишним суставом переживает пересылку")
	for i in 3: main.hud.back()
	await settle(main.mine)
	expect(b.bytes() == start, "отмена до обычной ноги")


## Позвонки: выбрать щелчком, добавить и убрать кнопками.
func _vertebra_test() -> void:
	var start := b.bytes()
	ed.select(-1)
	await still()
	var n := b.nodes().size()
	await glide(ed.screen(b.nodes()[3]))
	await frames(3)
	expect(main.hud.card.find_child("vertebrae_plus", true, false) != null, "навёл на позвонок: внизу их число")
	await glide(EMPTY)
	await frames(3)
	expect(main.hud.card.find_child("vertebrae_plus", true, false) == null, "увёл мышь: строка пропала")
	await click(ed.screen(b.nodes()[3]))
	expect(ed.node == 3 and b.bytes() == start, "щелчок выбирает позвонок и ничего не двигает")
	# в покое: в позе голова поворачивается за мышью
	var rest := b.rest_nodes()
	await card_button("vertebrae_plus")
	expect(b.nodes().size() == n + 1 and ed.node in [3, 4], "плюс: позвонков %d -> %d" % [n, b.nodes().size()])
	expect(b.rest_nodes()[0].distance_to(rest[0]) < 0.02 and b.rest_nodes()[n].distance_to(rest[n - 1]) < 0.02, "голова и хвост на месте")
	main.hud.back()
	expect(b.bytes() == start, "отмена убирает новый позвонок")
	main.hud.forth()
	await settle(main.mine)
	await click(ed.screen(b.nodes()[4]))
	await card_button("vertebrae_minus")
	expect(b.nodes().size() == n and ed.node >= 0, "минус убирает выбранный")
	for i in 14:
		if (main.hud.card.find_child("vertebrae_plus", true, false) as RoundButton).disabled: break
		await card_button("vertebrae_plus")
	expect(not b.can_vertebra(true) and b.nodes().size() <= 16, "сверху предел: позвонков %d" % b.nodes().size())
	for i in 14:
		if (main.hud.card.find_child("vertebrae_minus", true, false) as RoundButton).disabled: break
		await card_button("vertebrae_minus")
	expect(not b.can_vertebra(false) and b.nodes().size() >= 4, "и снизу: %d" % b.nodes().size())
	while b.can_undo() and b.bytes() != start: main.hud.back()
	expect(b.bytes() == start, "отмена до самого начала")
	await click(EMPTY)
	expect(ed.node == -1, "щелчок по пустоте снимает выбор")
	await settle(main.mine)


func _rest_y(bytes: PackedByteArray, i: int) -> float:
	var o := Sculptor.new()
	o.show(bytes)
	return o.rest_nodes()[i].y


func _body_test() -> void:
	ed.select(-1)
	var n0 := b.rest_nodes()
	var s0 := b.sections()
	await stroke(on_body(5), on_body(5) + Vector2(0, -50))
	expect(b.rest_nodes()[5].y > n0[5].y + 0.05, "позвонок едет вверх за мышью")
	main.hud.back()
	expect(b.rest_nodes() == n0, "и возвращается")
	await settle(main.mine)
	await wheel(on_body(5, 0.45), 4)
	expect(b.sections()[5].x > s0[5].x * 1.2, "колесо утолщает")
	main.hud.back()
	expect(b.sections() == s0, "весь поворот колеса отменяется одним шагом")
	await settle(main.mine)
	await wheel(on_body(5, 0.45), 4, "shift")
	expect(b.sections()[5].x < s0[5].x * 0.88, "Shift + колесо сплющивает")
	main.hud.back()
	await settle(main.mine)
	var count := b.nodes().size()
	main.camera.zoom(-3.0)
	await still()
	await stroke(on_body(count - 1), on_body(count - 1) + Vector2(110, 10))
	expect(b.nodes().size() > count, "хвост вытягивается: позвонков %d -> %d" % [count, b.nodes().size()])
	main.hud.back()
	await settle(main.mine)
	await _vertebra_test()
	var d0: float = main.camera.dist
	await wheel(EMPTY, 3)
	expect(main.camera.dist < d0 and b.rest_nodes() == n0, "колесо в пустоте только приближает")
	main.camera.dist = d0
	main.camera.target = main.camera.home
	var y0: float = main.camera.yaw
	await stroke(EMPTY, EMPTY + Vector2(90, 0))
	expect(absf(main.camera.yaw - y0) > 0.2 and b.rest_nodes() == n0, "тянуть пустоту: поворот вида")


func _paint_test() -> void:
	await tab(Tray.PAINT)
	await frames(3)
	var was: int = b.hide().cover
	var t: Control = tray._row.find_child("cover1", true, false)
	await glide(t.get_global_rect().get_center(), 3)
	await frames(2)
	expect(b.hide().cover == 1, "навёл на чешую: зверь её примерил")
	await glide(EMPTY, 3)
	await frames(2)
	expect(b.hide().cover == was, "увёл мышь: прежняя кожа")
	await click_on(t)
	await glide(EMPTY, 3)
	expect(b.hide().cover == 1, "нажал: осталась")
	await tab(Tray.DYES)
	await click_on(tray._row.find_child("pot_back", true, false))
	await frames(2)
	var c: RoundButton = tray._row.find_child("color21", true, false)
	var dye := c.paint[0]
	await click_on(c)
	await frames(2)
	expect(b.hide().back.is_equal_approx(dye), "краска из баночки ложится на спину")
	main.hud.back()
	main.hud.back()
	expect(b.hide().cover == was, "и всё отменяется")
	await click_on(main.hud._icons.beasts)
	await frames(2)
	await click_on(main.hud.herd.find_child("beast1", true, false))
	expect(b.part_look(0) == 8, "готовый зверь ставится кнопкой")
	await settle(main.mine)
	expect(main.mine.count(CreatureView.FUR) == 0, "и он в чешуе")


## Первая нога поднимает лежачее тело. Оно не должно уйти из-под мыши, пока её несут.
func _first_leg_test() -> void:
	# того же зверя выбрали второй раз: редактор не должен остаться ждать новую кожу
	for who: int in [1, 1, 3, 3]:
		b.preset(who)
		var t0 := Time.get_ticks_msec()
		while not b.settled() and Time.get_ticks_msec() - t0 < 9000: await get_tree().process_frame
		expect(b.settled(), "зверь %d готов, даже если его выбрали дважды" % who)
	b.preset(1)
	b.preset(3)
	await settle(main.mine)
	for look_: int in [25, 28, 30]:
		for u: float in [1.0, 1.6, 2.4]:
			b.preset(3)
			await _slow_stick(look_, u, "комок")


## То же на готовых зверях: деталь, которую ведут медленно, не дрожит и не отлипает.
func _hold_test() -> void:
	for who: String in args.get("beasts", "0,1,2,4,5,6,7,8").split(","):
		for look_: int in [28, 31, 0, 15, 20]:
			for u: float in [0.25, 0.6]:
				b.preset(int(who))
				await _slow_stick(look_, u * (b.nodes().size() - 1), who)


## Рот садится туда, куда его поднесли, а не только на нос.
func _mouth_test() -> void:
	for who: String in args.get("beasts", "3,0,2,5").split(","):
		for look_: int in ([int(args.look)] if "look" in args else [8, 12, 14]):
			for place: Array in [[0.3, 0.1, 0.9], [0.55, 0.5, 0.8], [0.8, -0.1, 0.9], [0.5, 0.97, 0.0]]:
				b.preset(int(who))
				var u: float = place[0] * (b.nodes().size() - 1)
				await _slow_stick(look_, u, who, place[1], place[2])
				var k := b.parts() - 1
				var off := minf(ed.screen(b.handles(k, false).at).distance_to(_cursor), ed.screen(b.handles(k, true).at).distance_to(_cursor))
				# посередине рот садится ровно на хребет, поэтому сверху допуск шире
				expect(b.parts() > 0 and off < (45.0 if place[2] == 0.0 else 25.0), "%s: рот %d в месте %.1f, выше %.1f: мимо на %.0f точек" % [who, look_, u, place[1], off])


func _slow_stick(look_: int, u: float, name_: String, up := 0.1, side := 0.9) -> void:
	await settle(main.mine)
	var n := b.parts()
	await tab(Sculptor.design_group(look_))
	ed.look_whole()
	await still()
	await still() # кадр сдвигается вслед за полкой, целиться надо после этого
	var to := on_body(u, up, side)
	var t: Control = tray._row.find_child("part%d" % look_, false, false)
	var from := t.get_global_rect().get_center()
	await glide(from, 2)
	mouse("down", from)
	var lost := 0
	var was := false
	var jump := 0.0
	var at := Vector2.INF
	for k in 24:
		mouse("move", from.lerp(to, minf(k / 12.0, 1.0)), MOUSE_BUTTON_LEFT, Vector2(3, 1))
		await frames(3)
		if k > 13 and was and not ed._landed: lost += 1 # по пути мышь может пройти над мордой и сойти с неё
		was = ed._landed
		if k > 13 and ed._landed:
			var p := ed.screen(b.handles(b.carried(), false).at)
			if at != Vector2.INF: jump = maxf(jump, p.distance_to(at))
			at = p
	mouse("up", to)
	await settle(main.mine)
	expect(b.parts() == n + 1 and lost == 0 and jump < 12.0, "%s: деталь %d в месте %.1f: частей %d из %d, отлипала %d, дрожит на %.0f точек" % [name_, look_, u, b.parts(), n + 1, lost, jump])


## Звери по именам и копия выбранной детали кнопкой.
func _names_test() -> void:
	var herd: Herd = main.hud.herd
	var n0 := Herd.names().size()
	var mine := b.bytes()
	await click_on(main.hud._icons.beasts)
	await frames(2)
	herd._name.text = "Проверка / робота?"
	await click_on(herd.find_child("beast_keep", true, false))
	await frames(4)
	expect("Проверка / робота?" in Herd.names() and Herd.names().size() == n0 + 1, "зверь сохраняется под именем, даже со знаками")
	await click_on(herd.find_child("beast2", true, false))
	expect(b.bytes() != mine, "на столе другой зверь")
	await settle(main.mine)
	var card_: Control = null
	for c in herd._list.get_children():
		if c.title == "Проверка / робота?": card_ = c
	expect(card_ != null, "сохранённый виден в списке")
	await click_on(card_)
	expect(b.bytes() == mine, "и открывается таким же")
	await settle(main.mine)
	main.hud.back()
	expect(b.bytes() != mine, "отмена возвращает того, кто был до него")
	main.hud.forth()
	await settle(main.mine)
	var bin: Vector2 = card_.get_global_rect().position + Herd.Picture.BIN.get_center()
	await click(bin)
	expect(Herd.names().size() == n0 + 1, "одно нажатие на корзину ещё ничего не удаляет")
	await click(bin)
	await frames(2)
	expect(Herd.names().size() == n0, "второе удаляет")
	await click(EMPTY)
	expect(main.hud._page == "", "щелчок мимо закрывает колонку")
	var eye := range(b.parts()).filter(func(i: int) -> bool: return Sculptor.design_group(b.part_look(i)) == 0)[0] as int
	ed.look_for(0)
	await still()
	ed.select(eye)
	await frames(3)
	var parts := b.parts()
	await click_on(main.hud.card.find_child("copy", true, false))
	await glide(on_body(4.5, 0.4, 1), 10)
	await click(on_body(4.5, 0.4, 1))
	await settle(main.mine)
	expect(b.parts() == parts + 1, "значок копии даёт такую же деталь в руку: частей %d из %d" % [b.parts(), parts + 1])
	main.hud.back()


# --- два компьютера

func _pair() -> void:
	if DisplayServer.get_name() == "headless":
		get_tree().root.size = Vector2i(1600, 900)
	var net: Net = main.net
	var hosting := "host" in args
	var name_ := "хозяин" if hosting else "гость"
	b.preset(1 if hosting else 0)
	var came := [0]
	net.body_came.connect(func(_s: int, _b: PackedByteArray) -> void: came[0] += 1)
	net.left.connect(func(why: String) -> void: print(name_, ": отключился. ", why))
	if hosting:
		print(name_, ": ", net.host())
	elif "join" in args:
		print(name_, ": ", net.join(args.join))
	else:
		while net.games.is_empty():
			await frames(1)
		var at: String = net.games.keys()[0]
		print(name_, ": сам нашёл игру «%s»" % net.games[at].name)
		net.join(at)
	while net.players() < 2 or main.views.size() < 2:
		await frames(1)
	var other: int = 1 if hosting else 0
	print(name_, ": вижу соседа, моё место ", net.slot)
	await settle(main.mine)
	main.camera.snap()
	await look(1.02, 0.10)
	# лепим мышью, пока сосед лепит своё
	var before: int = came[0]
	await stick(22 if hosting else 20, (func() -> Vector2: return on_part(0, 0.15, 0.8, -0.3)))
	await stick(4 if hosting else 3, (func() -> Vector2: return on_body(4.5, 0.6, 1)))
	await stroke(on_body(5), on_body(5) + Vector2(20, -40))
	await stick(43, (func() -> Vector2: return on_body(5.0, 0.2, 1)))
	await _paint(2 if hosting else 1, 2, 5 if hosting else 4)
	print(name_, ": частей ", b.parts(), ", пока лепил, пришло изменений соседа: ", came[0] - before)
	await get_tree().create_timer(float(args.get("wait", "8"))).timeout
	await settle(main.mine)
	if other not in main.views:
		print(name_, ": сосед ушёл раньше времени")
		get_tree().quit(1)
		return
	await settle(main.views[other])
	print(name_, ": моё ", hash(b.bytes()), "/", b.print(), " чужое ", hash(main.views[other].body.bytes()), "/", main.views[other].body.print())
	if "shot" in args:
		await frames(8)
		await save(args.shot)
	await get_tree().create_timer(20.0 if hosting else 1.0).timeout
	get_tree().quit()


## Пробежка: шаг, бег, поворот, рывок, прыжок, остановка. run=check проверяет, run=папка снимает кадры.
const PATH := [[0.6, 0, 0, 0, 0], [1.4, 0, 0.45, 0, 0], [1.6, 0, 1, 0, 0], [1.2, 0.8, 0.8, 0, 0], [1.6, 0, 1, 1, 0], [0.25, 0, 1, 1, 1], [1.6, 0, 1, 1, 0], [1.2, 0, 0, 0, 0]]

const FILM := [[0.8, 0, 0, 0, 0], [1.3, 0, 0.45, 0, 0], [1.5, 0, 1, 0, 0], [1.7, 0, 1, 1, 0], [0.2, 0, 1, 1, 1], [1.7, 0, 1, 1, 0], [1.5, 0, 0, 0, 0]]

func _run() -> void:
	if args.run == "check":
		get_tree().root.size = Vector2i(1600, 900)
	var who: String = args.get("who", "p0")
	if who.begins_with("b"):
		b.show(FileAccess.get_file_as_bytes("/tmp/zver%s" % who.substr(1)))
	elif who != "last": # last: тот, кого игрок лепил последним
		b.preset(int(who.substr(1)))
	more_joints(b)
	await settle(main.mine)
	main.go(true)
	if "bald" in args: # без травы видно ноги
		main.shore.valley.bald()
	var w: Walk = main.walk
	var c: Orbit = main.camera
	if "film" in args:
		main.hud.visible = false # для ролика без надписей
	if "side" in args:
		c._idle = -99.0
		c.yaw = float(args.side)
	c.dist *= float(args.get("zoom", "1"))
	c.pitch = float(args.get("pitch", str(c.pitch)))
	c.snap()
	var turn0 := float(args.get("turn", "0"))
	w.yaw = turn0
	if "side" not in args:
		c.yaw = turn0 + PI
		c.snap()
	var shots: bool = args.run != "check"
	if shots:
		DirAccess.make_dir_recursive_absolute(args.run)
		await frames(2)
		get_viewport().use_taa = false
		get_viewport().screen_space_aa = Viewport.SCREEN_SPACE_AA_FXAA
		RenderingServer.render_loop_enabled = false
	var each := int(args.get("each", "1"))
	var from := float(args.get("from", "0"))
	var till := float(args.get("till", "99"))
	var t := 0.0
	var n := 0
	var worst := {speed = 0.0, high = -9.0, low = 9.0, jump = 0.0, cam = 0.0, near = 99.0}
	var was_cam := c.global_position
	var was := w.position
	for leg: Array in (FILM if "film" in args else PATH):
		var left: float = leg[0]
		while left > 0.0:
			# путь задан от того места, куда камера смотрела на старте, чтобы её доводка его не меняла
			var way := Vector2(leg[1], leg[2]).rotated(turn0 - PI - c.yaw) if "side" in args else Vector2(leg[1], leg[2])
			w.puppet = Vector4(way.x, way.y, leg[3], leg[4])
			if "film" in args:
				# камера не спеша обходит зверя, на рывке оказывается сбоку
				c.yaw = float(args.side) + float(args.film) * t
				c._idle = -99.0
			await get_tree().process_frame
			var dt := get_process_delta_time()
			left -= dt
			t += dt
			worst.speed = maxf(worst.speed, w.speed)
			var up := w.position.y - Land.height(w.position.x, w.position.z)
			worst.high = maxf(worst.high, up)
			worst.low = minf(worst.low, up)
			worst.jump = maxf(worst.jump, w.position.distance_to(was) / maxf(dt, 0.001))
			worst.cam = maxf(worst.cam, c.global_position.distance_to(was_cam) / maxf(dt, 0.001))
			worst.near = minf(worst.near, c.global_position.distance_to(w.position + Vector3(0, b.frame().z * 0.8, 0)))
			was = w.position
			was_cam = c.global_position
			if shots and t >= from and t <= till:
				if "live" in args and n % each >= each - int(args.live):
					RenderingServer.render_loop_enabled = true
				if n % each == 0:
					# рисуем только те кадры, что сохраняем: остальные считаются, но не рисуются
					RenderingServer.render_loop_enabled = true
					await RenderingServer.frame_post_draw
					get_viewport().get_texture().get_image().save_jpg("%s/%04d.jpg" % [args.run, n / each], 0.92)
					RenderingServer.render_loop_enabled = int(args.get("live", "0")) >= each
				n += 1
			if t > till:
				break
		if t > till:
			break
		print(">> ", leg, " место ", w.position.snapped(Vector3.ONE * 0.01), " скорость ", snappedf(w.speed, 0.01), " в воздухе ", w.air)
	if shots:
		print("кадр ", args.run, " всего ", n / each)
		get_tree().quit()
		return
	var pace := b.paces()
	expect(worst.speed > pace.z * 0.9, "рывок разгоняется до полной: %.1f из %.1f м/с" % [worst.speed, pace.z])
	expect(worst.high > 0.6 * pace.w * pace.w / 19.6, "прыгает на %.2f м" % worst.high)
	expect(worst.low > -0.12, "не проваливается: ниже земли на %.2f м" % -worst.low)
	expect(w.speed < 0.05 and not w.air, "останавливается")
	expect(worst.near > 0.9, "камера не лезет в зверя: ближе всего %.1f м" % worst.near)
	expect(worst.cam < worst.jump * 2.2 + 3.0, "камера не прыгает: быстрее всего %.1f м/с при скорости %.1f" % [worst.cam, worst.jump])
	# в озеро и за край мира не уходит
	for way: Array in [[-PI * 0.5, "в озеро"], [PI * 0.5, "в холмы"]]:
		w.start(Shore.place(0), way[0])
		var goal: float = way[0]
		if goal > 0.0: # к дальнему краю пешком минуту: начнём ближе к нему
			var far := Land.bounds().x + Land.bounds().y - 20.0
			main.shore.arrive(Vector3(far, 0, 0))
			w.start(Vector3(far, Land.height(far, 0.0), 0.0), goal)
		for i in 1500:
			c.yaw = goal + PI
			w.puppet = Vector4(0, 1, 1, 0)
			await get_tree().process_frame
		var deep := Land.water() - w.position.y
		expect(deep < 1.7 and Land.edge(w.position.x, w.position.z) > -2.0, "%s: глубина %.1f м, от дома %.0f м" % [way[1], deep, w.position.length()])
	main.go(false)
	await frames(3)
	expect(main.mine.position.distance_to(Shore.place(0)) < 0.01 and tray.visible, "Tab возвращает к лепке")
	print("ИТОГ: ", "всё верно" if bad == 0 else "ошибок %d" % bad)
	get_tree().quit(bad)


## Бег по сети: chase=run бежит кругами, chase=адрес смотрит на него со второй копии.
func _chase() -> void:
	Engine.max_fps = 60
	get_tree().root.size = Vector2i(1600, 900)
	var net: Net = main.net
	var runs: bool = args.chase == "run"
	b.preset(1 if runs else 0)
	if runs:
		net.host()
	else:
		net.join(args.chase)
	while net.players() < 2 or main.views.size() < 2:
		await frames(1)
	await settle(main.mine)
	if runs:
		main.go(true)
		var w: Walk = main.walk
		var t := 0.0
		while t < 14.0:
			var turn := 0.35 if t < 9.0 else 0.0
			w.puppet = Vector4(turn, 1, float(t > 5.0 and t < 8.0), float(t > 3.0 and t < 3.1)) if t < 11.0 else Vector4.ZERO
			main.camera.yaw = w.yaw + PI
			await get_tree().process_frame
			t += get_process_delta_time()
		print("кадр хозяин остановился в ", w.position.snapped(Vector3.ONE * 0.01), " поворот ", snappedf(w.yaw, 0.01))
		await get_tree().create_timer(3.0).timeout
		get_tree().quit()
		return
	while 0 not in main.far or main.far[0].home:
		await frames(1)
	var v: CreatureView = main.views[0]
	var was := v.position
	var pace := 0.0
	var worst := 0.0
	var fast := 0.0
	var stuck := 0
	var still := 0.0
	var top := -9.0
	while still < 1.0 and 0 in main.views:
		await get_tree().process_frame
		var dt := maxf(get_process_delta_time(), 0.001)
		var now := v.position.distance_to(was) / dt
		if pace > 2.0:
			worst = maxf(worst, absf(now - pace) * dt)
			stuck += int(now < 0.2)
		pace = lerpf(pace, now, 0.3)
		fast = maxf(fast, pace)
		top = maxf(top, v.position.y - Land.height(v.position.x, v.position.z))
		still = still + dt if now < 0.05 and fast > 2.0 else 0.0
		was = v.position
	print("кадр сосед остановился в ", v.position.snapped(Vector3.ONE * 0.01), " поворот ", snappedf(angle_difference(0.0, v.rotation.y), 0.01))
	expect(fast > b.paces().y, "сосед бежит на моём экране, до %.1f м/с" % fast)
	expect(worst < 0.10, "и бежит без рывков: худший скачок %.0f мм, замер кадров %d" % [worst * 1000.0, stuck])
	expect(top > 0.3, "и прыгает на %.2f м" % top)
	print("ИТОГ: ", "всё верно" if bad == 0 else "ошибок %d" % bad)
	get_tree().quit(bad)


## Общий план: по зверю на каждом месте.
func _group() -> void:
	main.hud.visible = false
	var c: Orbit = main.camera
	c.set_process(false)
	var who: PackedStringArray = args.get("who", "p0,p2,p1").split(",")
	for i in who.size():
		var v: CreatureView = main.mine if i == 0 else main._view(i)
		if who[i].begins_with("p"):
			v.body.preset(int(who[i].substr(1)))
		else:
			v.body.surprise(int(who[i]))
		var turns: PackedStringArray = args.get("turn", "0.55,0.30,0.05,0.2").split(",")
		v.rotation.y = float(turns[i % turns.size()])
		if "spots" in args: # spots=x/z,x/z: кто где стоит, если не на местах игроков
			var spot: String = args.spots.split(",")[i]
			var x := float(spot.get_slice("/", 0))
			var z := float(spot.get_slice("/", 1))
			v.home = Vector3(x, Land.height(x, z), z)
			v.at_home()
	for i in who.size():
		await settle(main.views[i])
	var at: PackedStringArray = args.get("cam", "9.0,1.2,3.5,0.9,1.22,-2.4").split(",")
	c.fov = float(args.get("fov", "23"))
	c.look_at_from_position(Vector3(float(at[0]), float(at[1]), float(at[2])), Vector3(float(at[3]), float(at[4]), float(at[5])))
	await frames(int(args.get("frames", "8")))
	await save(args.group)
	get_tree().quit()
