class_name Herd
extends VBoxContainer
# Звери по именам: сохранить своего, открыть другого. Лежат файлами в папке игры, рядом с каждым его портрет.

signal chosen(act: Callable)

const DIR := "user://beasts/"
## Готовые: номер в Sculptor.preset и имя.
const READY := {3: "С нуля", 0: "Пушистый", 1: "Чешуйчатый", 2: "Голенастый", 4: "Многоног", 5: "Толстокожий", 6: "Бегун", 7: "Прыгун", 8: "Змей", 9: "Птеродактиль", 10: "Жар-птица", 11: "Гривастый", 12: "Панцирник"}

var body: Sculptor
var view: CreatureView
var diary: Diary
var _name := LineEdit.new()
var _list := GridContainer.new()
var _note := Look.note("", 21)
var _sure := "" # чьё удаление ждёт второго нажатия


func _ready() -> void:
	DirAccess.make_dir_recursive_absolute(DIR)
	add_theme_constant_override("separation", 14)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 18)
	_name.placeholder_text = "имя зверя"
	_name.name = "beast_name"
	_name.max_length = 24
	_name.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_name.text_submitted.connect(func(_t: String) -> void: keep())
	row.add_child(_name)
	var b := Look.press("Сохранить", keep)
	b.name = "beast_keep"
	row.add_child(b)
	add_child(row)
	add_child(_note)
	var roll := ScrollContainer.new()
	roll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	roll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_list.columns = 2
	_list.add_theme_constant_override("h_separation", 20)
	_list.add_theme_constant_override("v_separation", 18)
	roll.add_child(_list)
	add_child(roll)
	fill()


static func names() -> Array[String]:
	var all: Array[String] = []
	var found := []
	for f in DirAccess.get_files_at(DIR):
		if f.ends_with(".zver"):
			found.append([FileAccess.get_modified_time(DIR + f), f.trim_suffix(".zver").uri_decode()])
	# свежие сверху
	found.sort_custom(func(a: Array, b: Array) -> bool: return a[0] > b[0] or a[0] == b[0] and a[1] < b[1])
	for f: Array in found: all.append(f[1])
	return all


static func path(n: String) -> String:
	return DIR + n.uri_encode()


func keep() -> void:
	var n := _name.text.strip_edges()
	if n == "":
		# без имени тоже сохраняем: первое свободное
		var i := 1
		while "Зверь %d" % i in names(): i += 1
		n = "Зверь %d" % i
	var old := n in names()
	var f := FileAccess.open(path(n) + ".zver", FileAccess.WRITE)
	if f == null:
		_note.text = "Не вышло сохранить: %s" % error_string(FileAccess.get_open_error())
		return
	f.store_buffer(body.bytes())
	f.close()
	_name.text = n
	_name.release_focus()
	_note.text = "%s: сохранён%s" % [n, " поверх прежнего" if old else ""]
	var pic := await portrait(view)
	if pic:
		pic.save_png(path(n) + ".png")
	fill()


func fill() -> void:
	for c in _list.get_children():
		_list.remove_child(c)
		c.queue_free()
	for n in names():
		var pic: Texture2D = null
		if FileAccess.file_exists(path(n) + ".png"):
			var i := Image.load_from_file(path(n) + ".png")
			if i: pic = ImageTexture.create_from_image(i)
		var p := _add(n, pic, func() -> void:
			var bytes := FileAccess.get_file_as_bytes(path(n) + ".zver")
			_name.text = n
			chosen.emit(func() -> void: body.bring(bytes)))
		p.name = "saved " + n
		p.gone.connect(func() -> void:
			DirAccess.remove_absolute(path(n) + ".zver")
			if FileAccess.file_exists(path(n) + ".png"): DirAccess.remove_absolute(path(n) + ".png")
			fill())
	var ready := READY.duplicate()
	# дикие виды, чьи кости изучены
	for k in Diary.KINDS:
		if diary.studied(k) and not diary.open: ready[20 + k] = diary.name_of(k)
	for i: int in ready:
		var p := _add(ready[i], Look.thumb("beast%d" % i), func() -> void: chosen.emit(func() -> void: body.preset(i)))
		p.name = "beast%d" % i
		p.mine = false
	# сверху то, с чего начинают: случайный и комок глины
	var d := _add("Случайный", null, func() -> void: chosen.emit(func() -> void: body.surprise(randi())))
	d.name = "dice"
	d.mine = false
	_list.move_child(d, 0)
	_list.move_child(_list.get_node("beast3"), 1)


func _add(n: String, pic: Texture2D, act: Callable) -> Picture:
	var p := Picture.new()
	p.title = n
	p.pic = pic
	p.pressed.connect(act)
	_list.add_child(p)
	return p


## Снимок зверя в студийном свете на прозрачном фоне. Без экрана снимать нечем.
static func portrait(v: CreatureView, size := Vector2i(380, 260)) -> Image:
	if DisplayServer.get_name() == "headless":
		return null
	var port := SubViewport.new()
	port.size = size
	port.transparent_bg = true
	port.msaa_3d = Viewport.MSAA_4X
	port.world_3d = v.get_world_3d()
	port.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	var c := Camera3D.new()
	c.cull_mask = 2
	c.fov = 24
	var e := Environment.new()
	var s := Sky.new()
	s.sky_material = Stage.new_sky()
	Stage.studio(e, s)
	e.ambient_light_energy = 1.0
	e.tonemap_exposure = 1.7
	e.background_mode = Environment.BG_COLOR
	e.background_color = Color(0, 0, 0, 0)
	c.environment = e
	port.add_child(c)
	v.add_child(port)
	var b := v.box()
	var turn := Basis(Vector3.UP, 1.02) * Basis(Vector3.RIGHT, -0.08)
	# рамка по тому, как углы коробки ложатся на снимок
	var mid := b.get_center()
	var away := 0.0
	for i in 8:
		var q := turn.inverse() * (b.get_endpoint(i) - mid)
		# углы коробки пустые: полностью отходить ради ближнего незачем
		away = maxf(away, q.z * 0.35 + maxf(absf(q.y), absf(q.x) * size.y / size.x) * 1.02 / tan(deg_to_rad(12)))
	c.global_transform = Transform3D(turn, v.global_position + mid + turn.z * away)
	c.current = true
	for i in 3: await v.get_tree().process_frame
	await RenderingServer.frame_post_draw
	var img := port.get_texture().get_image()
	port.queue_free()
	return img


## Портрет с именем. Своего можно удалить: второе нажатие подтверждает.
class Picture:
	extends Control
	signal pressed
	signal hovered(on: bool)
	signal gone
	var title := ""
	var pic: Texture2D
	var mine := true
	var _over := false
	var _sure := false
	const BIN := Rect2(156, 2, 40, 40)

	func _init() -> void:
		custom_minimum_size = Vector2(200, 172)
		mouse_default_cursor_shape = CURSOR_POINTING_HAND
		mouse_entered.connect(func() -> void:
			_over = true
			hovered.emit(true)
			queue_redraw())
		mouse_exited.connect(func() -> void:
			_over = false
			_sure = false
			hovered.emit(false)
			queue_redraw())

	func _gui_input(e: InputEvent) -> void:
		if e is InputEventMouseButton and e.button_index == MOUSE_BUTTON_LEFT and e.pressed:
			accept_event()
			if mine and BIN.has_point(e.position):
				if _sure:
					gone.emit()
				else:
					_sure = true
					queue_redraw()
			else:
				pressed.emit()

	func _draw() -> void:
		var r := Rect2(5, 2, 190, 130)
		if pic:
			var s := Vector2(pic.get_size())
			var k := minf(r.size.x / s.x, r.size.y / s.y) * (1.06 if _over else 1.0)
			draw_texture_rect(pic, Rect2(r.get_center() - s * k * 0.5, s * k), false, Color.WHITE if _over else Color(0.86, 0.86, 0.86))
		else:
			Look.icon(self, "foot" if mine else "dice", r.get_center(), 64, Look.PAPER if _over else Look.SOFT)
		var f := Look.font()
		var text := "Удалить насовсем?" if _sure else title
		draw_string(f, Vector2(0, 160), text, HORIZONTAL_ALIGNMENT_CENTER, 200, 22, Look.OCHRE if _sure else Look.PAPER if _over else Look.SOFT, TextServer.JUSTIFICATION_NONE)
		if mine and _over:
			Look.icon(self, "trash", BIN.get_center(), 28, Look.OCHRE if _sure else Look.PAPER)
