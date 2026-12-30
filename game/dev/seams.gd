extends Node
# Стыки крупно, на ровном фоне: суставы ног, корни частей, глаза, рога. Всё в одном листе на зверя.
#   tools/robot.sh seams=папка [seeds=p0,p1,7] [cover=0..2] [parts=3,5] [pose=бег]
#   held=1     каждая часть снята ещё раз, пока за неё взялись: она рисуется отдельным слоем
#   moved=1    и посреди жеста: нога согнута, мелочь повёрнута, а точное тело ещё не построено
#   carry=1    и ещё раз, пока её несут на новое место
#   lawn=1     на берегу, в самой густой траве и осоке: не протыкают ли стебли зверя
#   layers=1   слой частей подкрашен: видно, где два слоя лежат на одном месте
var main: Node3D
var args := {}
var bot: Node
var ed: Editor
var b: Sculptor
var v: CreatureView
var _tiles: Array[Image] = []
var _sun: DirectionalLight3D
var _shake := Callable()
const SIDE := Vector2i(560, 420)


func _ready() -> void:
	bot = get_parent()
	ed = main.hud.editor
	v = main.mine
	b = v.body
	main.hud.visible = false
	main.shore.visible = "lawn" in args
	main.shore.grade(int(args.get("grade", "2")))
	ed.set_process(false)
	main.camera.set_process(false)
	v.gaze = Vector3(0, 1.2, 9) # не вертит головой: кадры до и после можно сравнить
	v.calm = true
	if "lawn" not in args: _studio()
	get_tree().root.size = SIDE
	DirAccess.make_dir_recursive_absolute(args.seams)
	for who: String in args.get("seeds", "p0").split(","):
		if who.begins_with("p"): b.preset(int(who.substr(1)))
		elif who.begins_with("/"): b.show(FileAccess.get_file_as_bytes(who))
		else: b.surprise(int(who))
		if "cover" in args: b.dye("cover", int(args.cover), Color.BLACK)
		await bot.settle(v)
		_tiles.clear()
		if "lawn" in args:
			for kind in [0, 1, 3]: await _lawn(kind)
			_sheet("%s/%s.jpg" % [args.seams, who.get_file()])
			continue
		var only: PackedStringArray = args.parts.split(",") if "parts" in args else PackedStringArray()
		var tags: Array[int] = []
		for i in b.parts():
			if not only or str(i) in only: tags.append(b.tag_of(i))
		for tag in tags:
			var i := _where(tag)
			await _part(i, "")
			if "held" in args:
				b.hold(i)
				for k in 30: await get_tree().process_frame
				await _part(i, "взята")
				b.hold(-1)
				await bot.settle(v)
			if "moved" in args:
				await _moved(i)
			if "carry" in args:
				await _carried(i)
		_sheet("%s/%s.jpg" % [args.seams, who.get_file()])
	get_tree().quit()


## Ставит зверя туда, где такого растения больше всего, и смотрит на лапы и живот.
func _lawn(kind: int) -> void:
	var p := Land.plant(kind)
	var cells := {}
	for k in range(0, p.size(), 16):
		var c := Vector2i(roundi(p[k + 3]), roundi(p[k + 11]))
		if Vector2(c).length() < 35.0 and Land.height(c.x, c.y) > Land.water(): cells[c] = cells.get(c, 0) + 1
	var best: Vector2i = cells.keys().reduce(func(a: Vector2i, b_: Vector2i) -> Vector2i: return a if cells[a] >= cells[b_] else b_)
	v.home = Vector3(best.x, Land.height(best.x, best.y), best.y)
	v.at_home()
	print("кадр трава ", kind, " у ", v.home)
	for i in 3: await get_tree().process_frame
	var f := b.soles()
	await _snap("весь", Vector3(0, 0.5, 0), 2.6, Vector3(1, 0.35, 0.4))
	await _snap("лапа", Vector3(f[0], f[1], f[2]), 0.9, Vector3(signf(f[0]) * 0.8, 0.6, 0.6))
	await _snap("живот", Vector3(0, b.nodes()[4].y - 0.2, 0), 1.2, Vector3(1, 0.05, 0.1))
	await _snap("сверху", b.nodes()[5], 1.6, Vector3(0.5, 1.2, 0.0))


## Номер части по бирке: после отмены список может стоять иначе.
func _where(tag: int) -> int:
	for i in b.parts():
		if b.tag_of(i) == tag: return i
	return -1


## Ровный серый фон и солнце из-за плеча.
func _studio() -> void:
	for n in main.shore.get_children():
		if n is WorldEnvironment:
			n.environment.background_mode = Environment.BG_COLOR
			n.environment.background_color = Color(0.30, 0.33, 0.36)
			n.environment.volumetric_fog_enabled = false
			n.environment.fog_enabled = false
			n.environment.ambient_light_energy = 1.1
	_sun = DirectionalLight3D.new()
	var sun := _sun
	sun.light_color = Color(1.0, 0.89, 0.74)
	sun.light_energy = 3.0
	sun.shadow_enabled = true
	sun.directional_shadow_max_distance = 12.0
	add_child(sun)


func _until(ok: Callable) -> void:
	for i in 600:
		if ok.call(): break
		await get_tree().process_frame
	await get_tree().process_frame


## Места части, на которые стоит посмотреть: где, размах кадра, откуда глядеть.
func _part(i: int, how: String) -> void:
	var h := b.handles(i, false)
	if h.is_empty(): return
	var name_ := Look.part_name(b.part_look(i)) + (" " + how if how else "")
	var j: PackedVector3Array = h.joints
	var out: Vector3 = Vector3(signf(h.at.x) if absf(h.at.x) > 0.01 else 1.0, 0.25, 0.35)
	if j:
		await _snap(name_ + ": корень", h.at, h.wide * 4.6, out)
		await _snap(name_ + ": колено спереди", j[1], h.wide * 3.2, Vector3(out.x, 0.1, 0.9))
		await _snap(name_ + ": колено сзади", j[1], h.wide * 3.2, Vector3(out.x, 0.1, -0.9))
		await _snap(name_ + ": щиколотка", j[2], h.wide * 2.8, Vector3(out.x, 0.2, -0.5))
		await _snap(name_ + ": стопа", j[3], h.reach * 3.2, Vector3(out.x * 0.7, 0.5, 0.8))
	else:
		var at: Vector3 = h.at + h.axis * h.reach * 0.35
		await _snap(name_ + ": корень", h.at, maxf(h.wide * 3.6, 0.12), out)
		await _snap(name_ + ": спереди", at, maxf(h.reach * 2.4, 0.15), Vector3(out.x * 0.35, 0.15, 1.0))
		await _snap(name_ + ": сзади", h.at, maxf(h.wide * 3.6, 0.12), Vector3(out.x * 0.8, 0.5, -0.8))


## Посреди жеста: часть чуть шевелится каждый кадр, поэтому точное тело всё время откладывается. Потом то же, но готовое.
func _moved(i: int) -> void:
	var h := b.handles(i, false)
	b.hold(i)
	b.grab()
	var push := func(k: int) -> void:
		var e := 0.0004 * (k % 2)
		if h.joints: b.bend(i, false, 3 if h.stand else 2, Vector3(e, 0.0, 0.10 + e))
		else: b.aim(i, false, h.at + (h.axis + h.up * (0.35 + e)).normalized() * h.reach, 1.12)
	_shake = push
	for k in 40:
		_shake.call(k)
		await get_tree().process_frame
	await _part(i, "посреди жеста")
	_shake = Callable()
	b.hold(-1)
	b.release()
	await bot.settle(v)
	await _part(i, "готово")
	b.undo()
	await bot.settle(v)


## Несём часть вдоль спины вниз-назад и снимаем на полпути.
func _carried(i: int) -> void:
	var h := b.handles(i, false)
	var n := b.nodes()
	b.hold(i)
	for k in 30: await get_tree().process_frame
	b.carry_part(i, false)
	b.hold(-1)
	var tag := b.tag_of(i)
	var to: Vector3 = (h.at as Vector3).lerp(n[n.size() / 2], 0.35)
	var from := to + Vector3(signf(h.at.x + 0.001) * 3.0, 0.6, 0.0)
	_shake = func(k: int) -> void: b.carry_to(from + Vector3(0, 0.002 * (k % 2), 0), (to - from).normalized(), false)
	for k in 40:
		_shake.call(k)
		await get_tree().process_frame
	print("кадр в руке: на теле ", b.carried() >= 0)
	if b.carried() >= 0: await _part(b.carried(), "в руке")
	_shake = Callable()
	b.carry_end()
	await bot.settle(v)
	await _part(_where(tag), "села")
	b.undo()
	await bot.settle(v)


func _snap(what: String, at: Vector3, wide: float, from: Vector3) -> void:
	var c: Camera3D = main.camera
	var d := wide * 0.5 / tan(deg_to_rad(c.fov * 0.5))
	c.near = 0.01
	c.look_at_from_position(v.global_transform * at + from.normalized() * d, v.global_transform * at)
	if _sun: _sun.look_at_from_position(c.global_basis * Vector3(-0.7, 0.8, 0.75), Vector3.ZERO)
	if "layers" in args:
		for n in v._layers[1].parts:
			if n.mesh: n.material_overlay = _tint()
	for k in int(args.get("frames", "6")):
		if _shake: _shake.call(k)
		await get_tree().process_frame
	await RenderingServer.frame_post_draw
	var img := get_viewport().get_texture().get_image()
	img.convert(Image.FORMAT_RGB8)
	_tiles.append(img)
	print("кадр ", _tiles.size(), " ", what)


static var _over: StandardMaterial3D

static func _tint() -> Material:
	if _over == null:
		_over = StandardMaterial3D.new()
		_over.albedo_color = Color(1, 0, 1, 0.45)
		_over.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	return _over


func _sheet(path: String) -> void:
	if _tiles.is_empty(): return
	const ROW := 4
	var s := _tiles[0].get_size()
	var img := Image.create_empty(s.x * ROW, s.y * ceili(_tiles.size() / float(ROW)), false, Image.FORMAT_RGB8)
	for i in _tiles.size():
		img.blit_rect(_tiles[i], Rect2i(Vector2i.ZERO, s), Vector2i(i % ROW, i / ROW) * s)
	img.save_jpg(path, 0.92)
	print("кадр ", path)
