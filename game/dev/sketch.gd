extends SceneTree
# Три наброска интерфейса поверх настоящего берега: godot --path game -s res://dev/sketch.gd -- which=shelf|case|cord
# Подложки снимают dev/looks.gd и dev/shelf.gd, картинки частей dev/bake.gd с colors=0. Всё лежит в папке at.

var at := "/tmp/ui"


class Sheet extends Control:
	var which := ""
	var at := ""
	var fonts := {}
	var pics := {}

	func font(name_: String, weight := 400) -> Font:
		var key := name_ + str(weight)
		if key not in fonts:
			var f := FontFile.new()
			f.load_dynamic_font("%s/fonts/%s.ttf" % [at, name_])
			f.antialiasing = TextServer.FONT_ANTIALIASING_GRAY
			var v := FontVariation.new()
			v.base_font = f
			v.variation_opentype = {TextServerManager.get_primary_interface().name_to_tag("wght"): weight}
			fonts[key] = v
		return fonts[key]

	func pic(path: String) -> Texture2D:
		if path not in pics:
			var i := Image.load_from_file("%s/%s" % [at, path])
			i.generate_mipmaps()
			pics[path] = ImageTexture.create_from_image(i)
		return pics[path]

	func part(i: int) -> Texture2D:
		return pic("th/part%02d.png" % i)

	func say(f: Font, p: Vector2, text: String, size: int, c: Color, align := 0, turn := 0.0) -> float:
		var w := f.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, size).x
		if turn != 0.0:
			draw_set_transform(p, turn)
			draw_string(f, Vector2(-w * 0.5 * align, 0), text, HORIZONTAL_ALIGNMENT_LEFT, -1, size, c)
			draw_set_transform(Vector2.ZERO)
		else:
			draw_string(f, p - Vector2(w * 0.5 * align, 0), text, HORIZONTAL_ALIGNMENT_LEFT, -1, size, c)
		return w

	## Стрелка мыши.
	func arrow(p: Vector2) -> void:
		var v := PackedVector2Array([Vector2(0, 0), Vector2(0, 30), Vector2(7, 23.5), Vector2(12, 35), Vector2(17, 33), Vector2(12, 21.5), Vector2(21.5, 21)])
		var a := PackedVector2Array()
		for q in v: a.append(p + q)
		draw_colored_polygon(a, Color.WHITE)
		a.append(a[0])
		draw_polyline(a, Color(0.05, 0.05, 0.06), 2.0, true)

	func _draw() -> void:
		match which:
			"shelf": shelf()
			"case": case_()
			"cord": cord()

	# --- 1. Камень у воды

	func shelf() -> void:
		draw_texture_rect(pic("c/bg_shelf.png"), Rect2(0, 0, 1920, 1080), false)
		draw_texture_rect(pic("shelf.png"), Rect2(0, 0, 1920, 1080), false)
		var f := font("Commissioner", 700)
		var g := font("Commissioner", 500)
		var chalk := Color(0.93, 0.94, 0.90)
		# разделы словами, выбранный крупнее
		var words := ["Глаза", "Рты", "Уши", "Рога", "Ноги", "Руки", "Стопы", "Шипы", "Хвосты", "Краски"]
		var x := 96.0
		for i in words.size():
			var on := i == 1
			var s := 46 if on else 33
			var w := f.get_string_size(words[i], HORIZONTAL_ALIGNMENT_LEFT, -1, s).x
			for d: Vector2 in [Vector2(0, 2), Vector2(0, 3)]:
				say(f if on else g, Vector2(x, 1036) + d, words[i], s, Color(0, 0, 0, 0.45))
			say(f if on else g, Vector2(x, 1036), words[i], s, chalk if on else Color(chalk, 0.80))
			x += w + (58 if on else 54)
		# имя того, на что навели
		var p := Vector2(1062, 742)
		var name_ := "Саблезубая пасть"
		var w := f.get_string_size(name_, HORIZONTAL_ALIGNMENT_LEFT, -1, 30).x
		draw_string_outline(f, p - Vector2(w * 0.5, 0), name_, HORIZONTAL_ALIGNMENT_LEFT, -1, 30, 10, Color(0.05, 0.07, 0.08, 0.55))
		say(f, p, name_, 30, Color.WHITE, 1)
		arrow(Vector2(1078, 800))
		_corner(f, g)

	func _corner(f: Font, g: Font) -> void:
		var y := 62.0
		for r: Array in [[60.0, "Отменить", 0], [226.0, "Вернуть", 0], [1720.0, "Побегать", 0]]:
			var big: bool = r[1] == "Побегать"
			draw_string_outline(f if big else g, Vector2(r[0], y), r[1], HORIZONTAL_ALIGNMENT_LEFT, -1, 34 if big else 26, 9, Color(0.05, 0.10, 0.16, 0.42))
			say(f if big else g, Vector2(r[0], y), r[1], 34 if big else 26, Color.WHITE)
		for r: Array in [[1420.0, "Мои звери"], [1580.0, "Вдвоём"]]:
			draw_string_outline(g, Vector2(r[0], y), r[1], HORIZONTAL_ALIGNMENT_LEFT, -1, 26, 9, Color(0.05, 0.10, 0.16, 0.42))
			say(g, Vector2(r[0], y), r[1], 26, Color.WHITE)

	# --- 2. Открытый кейс

	func box(r: Rect2, c: Color, round_ := 0.0, line := Color.TRANSPARENT, w := 0) -> void:
		var s := StyleBoxFlat.new()
		s.bg_color = c
		s.set_corner_radius_all(int(round_))
		s.corner_detail = 16
		s.border_color = line
		s.set_border_width_all(w)
		draw_style_box(s, r)

	## Гнездо в поролоне: вырез по форме части, а в нём она сама.
	func nest(i: int, r: Rect2, empty := false) -> void:
		var t := part(i)
		var m := r.size.x * 0.055
		for a in 16:
			var d := Vector2.from_angle(a * TAU / 16.0) * m
			draw_texture_rect(t, Rect2(r.position + d + Vector2(0, 2.5), r.size), false, Color(3.4, 4.2, 4.6, 0.10) * Color(0.13, 0.13, 0.13, 1.0))
		for a in 16:
			var d := Vector2.from_angle(a * TAU / 16.0) * m
			draw_texture_rect(t, Rect2(r.position + d, r.size), false, Color(0.0, 0.0, 0.0, 0.42))
		if empty:
			return
		draw_texture_rect(t, Rect2(r.position + Vector2(0, 4), r.size), false, Color(0, 0, 0, 0.6))
		draw_texture_rect(t, r, false)

	func case_() -> void:
		draw_texture_rect(pic("c/bg_case.png"), Rect2(0, 0, 1920, 1080), false)
		var f := font("SofiaSansExtraCondensed", 800)
		var g := font("SofiaSansExtraCondensed", 600)
		var shell := Color("#e8a21c")
		var foam := Color("#2b3338")
		# корпус
		for i in 14: box(Rect2(24 - i, 30 - i * 0.4, 800 + i * 2, 1030 + i * 1.6), Color(0, 0, 0, 0.035), 46 + i)
		box(Rect2(24, 24, 800, 1032), shell, 44)
		box(Rect2(24, 24, 800, 1032), Color.TRANSPARENT, 44, Color(1, 0.86, 0.5, 0.55), 2)
		box(Rect2(46, 46, 756, 988), Color("#8a5a08"), 26)
		box(Rect2(50, 50, 748, 980), foam, 24)
		draw_texture_rect(grain(), Rect2(52, 52, 744, 976), true, Color(1, 1, 1, 0.05))
		var ink := Color(0.93, 0.95, 0.94, 0.92)
		# глаза
		var y := 64.0
		_group(f, ink, "ГЛАЗА", y, 94); _line(range(0, 7), 142, y, 94, 92); y += 98
		_group(f, ink, "РТЫ", y, 206); _line(range(7, 11), 142, y - 16, 138, 161); _line(range(11, 15), 142, y + 84, 126, 161); y += 210
		_group(f, ink, "УШИ", y, 112); _line(range(15, 20), 142, y - 2, 118, 129); y += 116
		_group(f, ink, "РОГА", y, 106); _line([20, 21, 22, 23, 24, 46], 142, y, 110, 107); y += 112
		_group(f, ink, "НОГИ", y, 144); _line(range(25, 31), 142, y - 6, 154, 107); y += 148
		_group(f, ink, "СТОПЫ", y, 100); _line(range(34, 40), 142, y, 100, 107); y += 104
		_group(f, ink, "РУКИ", y, 84); _line(range(31, 34), 142, y - 8, 106, 104)
		say(f, Vector2(478, y + 51), "ХВОСТ", 27, ink); _line(range(43, 46), 548, y - 4, 86, 82); y += 90
		_group(f, ink, "СПИНА", y, 86); _line(range(40, 43), 142, y - 44, 126, 160)
		# рычажок с разделом красок на торце
		for q: Array in [[Vector2(824, 300), "ДЕТАЛИ", true], [Vector2(824, 520), "КРАСКИ", false], [Vector2(824, 740), "МОИ ЗВЕРИ", false]]:
			var on: bool = q[2]
			var w := 56.0 if on else 48.0
			box(Rect2(q[0] - Vector2(14, 96), Vector2(w + 14, 192)), shell if on else Color("#b9790c"), 14)
			say(f, q[0] + Vector2(w * 0.5 + 9, 0) - Vector2(5, 0), q[1], 31, Color("#2b1c02") if on else Color(1, 0.93, 0.78), 1, -PI * 0.5)
		# в руке
		var hand := Vector2(960, 178)
		draw_texture_rect(part(22), Rect2(hand - Vector2(96, 96), Vector2(192, 192)), false)
		arrow(hand + Vector2(6, 4))
		_tape(f, Vector2(960, 72), "БАРАНИЙ РОГ")
		# снизу: крупные клавиши
		var keys := [["Z", "ОТМЕНИТЬ"], ["R", "СЛУЧАЙНЫЙ"], ["TAB", "ПОБЕГАТЬ"]]
		var x := 1880.0
		for i in range(keys.size() - 1, -1, -1):
			var k: Array = keys[i]
			var main := i == 2
			var w := f.get_string_size(k[1], HORIZONTAL_ALIGNMENT_LEFT, -1, 40).x
			var kw := g.get_string_size(k[0], HORIZONTAL_ALIGNMENT_LEFT, -1, 28).x
			var full := w + kw + 74
			x -= full
			box(Rect2(x, 988, full, 66), shell if main else foam, 14)
			say(f, Vector2(x + 22, 1035), k[1], 40, Color("#2b1c02") if main else ink)
			say(g, Vector2(x + 22 + w + 24, 1032), k[0], 28, Color("#2b1c02", 0.65) if main else Color(ink, 0.55))
			x -= 14

	func _group(f: Font, c: Color, name_: String, y: float, h: float) -> void:
		say(f, Vector2(70, y + h * 0.5 + 9), name_, 27, c)

	func _line(which_: Array, x: float, y: float, s: float, step: float, _up := 0) -> void:
		for i in which_.size():
			nest(which_[i], Rect2(x + step * i + (step - s) * 0.5, y, s, s), which_[i] == 22)

	## Лента из этикеточной машинки.
	func _tape(f: Font, p: Vector2, text: String) -> void:
		var w := f.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, 36).x
		draw_rect(Rect2(p.x - w * 0.5 - 16, p.y - 35, w + 32, 48), Color(0, 0, 0, 0.25))
		draw_rect(Rect2(p.x - w * 0.5 - 16, p.y - 38, w + 32, 48), Color("#f3f1ea"))
		say(f, p, text, 36, Color("#1c2023"), 1)

	var _grain: ImageTexture
	func grain() -> Texture2D:
		if _grain == null:
			var i := Image.create(256, 256, false, Image.FORMAT_LA8)
			var r := RandomNumberGenerator.new()
			r.seed = 4
			for yy in 256:
				for xx in 256:
					i.set_pixel(xx, yy, Color(1, 1, 1, r.randf() * r.randf()))
			_grain = ImageTexture.create_from_image(i)
		return _grain

	# --- 3. Бечёвка

	## Где у картинки начинается часть посередине: за это место её и подвязали.
	func top(i: int) -> float:
		var img := part(i).get_image()
		img.clear_mipmaps()
		for yy in img.get_height():
			if img.get_pixel(img.get_width() / 2, yy).a > 0.6: return yy / float(img.get_height())
		return 0.3

	func rope(a: Vector2, b: Vector2, sag: float, w: float, c := Color("#d9c49a")) -> PackedVector2Array:
		var v := PackedVector2Array()
		var n := int(a.distance_to(b) / 5.0) + 2
		for i in n + 1:
			var t := i / float(n)
			v.append(a.lerp(b, t) + Vector2(0, sag * 4.0 * t * (1.0 - t)))
		var under := PackedVector2Array()
		for q in v: under.append(q + Vector2(0, w * 0.35))
		draw_polyline(under, Color(0.16, 0.11, 0.05, 0.75), w * 1.25, true)
		draw_polyline(v, c, w, true)
		if w > 3.0:
			# витки
			for i in range(0, v.size() - 1):
				var d := (v[i + 1] - v[i]).normalized()
				var s := d.orthogonal()
				draw_line(v[i] + s * w * 0.5 - d * w * 0.35, v[i] - s * w * 0.5 + d * w * 0.35, Color(0.42, 0.30, 0.14, 0.75), 1.3, true)
		return v

	func knot(p: Vector2, r: float, c := Color("#d9c49a")) -> void:
		draw_circle(p + Vector2(0, r * 0.25), r * 1.12, Color(0.16, 0.11, 0.05, 0.8), true, -1, true)
		draw_circle(p, r, c, true, -1, true)
		for i in 3:
			draw_arc(p + Vector2(-r * 0.2, 0), r * (0.35 + 0.25 * i), -1.0, 1.0, 10, Color(0.42, 0.30, 0.14, 0.7), 1.4, true)

	func cord() -> void:
		draw_texture_rect(pic("c/bg_cord.png"), Rect2(0, 0, 1920, 1080), false)
		var f := font("YanoneKaffeesatz", 500)
		var b := font("YanoneKaffeesatz", 700)
		var head := heads
		# нить от головы к верёвке, на которой висит всё, что к голове подходит
		var main := rope(Vector2(-20, 96), Vector2(1940, 84), 62, 8)
		var on := func(x: float) -> Vector2:
			var best := main[0]
			for q in main:
				if absf(q.x - x) < absf(best.x - x): best = q
			return best
		var from: Vector2 = on.call(332.0)
		rope(head, from, 26, 3.4, Color("#e6533a"))
		knot(from, 9, Color("#e6533a"))
		var looks := range(7, 15)
		var x := 470.0
		for i in looks.size():
			var s := 176.0 if i != 4 else 214.0
			var q: Vector2 = on.call(x + 88.0)
			var drop := 26.0 + 16.0 * absf(sin(i * 2.1))
			rope(q, q + Vector2(2, drop + 30), 0, 2.4)
			knot(q, 6)
			var r := Rect2(q + Vector2(-s * 0.5, drop + 24 - top(looks[i]) * s), Vector2(s, s))
			draw_texture_rect(part(looks[i]), r, false)
			if i == 4:
				var name_ := "Саблезубая пасть"
				_label(b, Vector2(q.x, r.end.y + 26), name_, 34)
				arrow(r.get_center() + Vector2(14, 10))
			x += 178.0
		# бирки разделов висят на той же верёвке
		var tx := 62.0
		for t: Array in [["Глаза", false], ["Рты", true], ["Уши", false], ["Рога", false]]:
			tx = tx
			var q: Vector2 = on.call(tx)
			_tag(f if not t[1] else b, q, t[0], t[1])
			tx += 74.0
		# узелки на теле: за какой потянешь, то и повиснет наверху
		for k: Array in spots:
			var p: Vector2 = k[0]
			knot(p, 11 if k[1] != "Голова" else 15, Color("#d9c49a") if k[1] != "Голова" else Color("#e6533a"))
			if k[1] != "Голова":
				_label(f, p + k[2], k[1], 32)
		var y := 1040.0
		_label(b, Vector2(1800, y), "Побегать", 46)
		_label(f, Vector2(1640, y), "Мои звери", 34)
		_label(f, Vector2(1520, y), "Краски", 34)
		_label(f, Vector2(96, y), "Отменить", 34)
		_label(f, Vector2(220, y), "Вернуть", 34)

	var heads := Vector2.ZERO
	var spots := []

	func _label(f: Font, p: Vector2, text: String, s: int) -> void:
		var w := f.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, s).x
		draw_string_outline(f, p - Vector2(w * 0.5, 0), text, HORIZONTAL_ALIGNMENT_LEFT, -1, s, 11, Color(0.10, 0.10, 0.08, 0.55))
		say(f, p, text, s, Color("#fff8e6"), 1)

	func _tag(f: Font, p: Vector2, text: String, on: bool) -> void:
		var h := 150.0 if on else 118.0
		rope(p, p + Vector2(0, 34), 0, 2.4)
		knot(p, 6)
		var w := 58.0 if on else 48.0
		var o := p + Vector2(0, 32)
		var c := Color("#e6533a") if on else Color("#efe3c4")
		var v := PackedVector2Array([o + Vector2(-w * 0.28, 0), o + Vector2(w * 0.28, 0), o + Vector2(w * 0.5, 16), o + Vector2(w * 0.5, h), o + Vector2(-w * 0.5, h), o + Vector2(-w * 0.5, 16)])
		var sh := PackedVector2Array()
		for q in v: sh.append(q + Vector2(3, 5))
		draw_colored_polygon(sh, Color(0, 0, 0, 0.28))
		draw_colored_polygon(v, c)
		draw_circle(o + Vector2(0, 13), 4.5, Color(0.2, 0.15, 0.1), true, -1, true)
		say(f, o + Vector2(11 if on else 9, h * 0.5 + 13), text, 38 if on else 31, Color("#fff8e6") if on else Color("#3a2c1a"), 1, -PI * 0.5)


func _initialize() -> void:
	var args := {}
	for a in OS.get_cmdline_user_args(): args[a.get_slice("=", 0)] = a.get_slice("=", 1)
	at = args.get("at", at)
	for which: String in args.get("which", "shelf,case,cord").split(","):
		var vp := SubViewport.new()
		vp.size = Vector2i(1920, 1080)
		vp.disable_3d = true
		vp.canvas_item_default_texture_filter = Viewport.DEFAULT_CANVAS_ITEM_TEXTURE_FILTER_LINEAR_WITH_MIPMAPS
		vp.render_target_update_mode = SubViewport.UPDATE_ALWAYS
		root.add_child(vp)
		var s := Sheet.new()
		s.which = which
		s.at = at
		s.size = Vector2(1920, 1080)
		if FileAccess.file_exists(at + "/spots.json"):
			var j: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(at + "/spots.json"))
			s.heads = Vector2(j.head[0], j.head[1])
			for k: Array in j.spots: s.spots.append([Vector2(k[0], k[1]), k[2], Vector2(k[3], k[4])])
		vp.add_child(s)
		for i in 3: await process_frame
		await RenderingServer.frame_post_draw
		vp.get_texture().get_image().save_png("%s/out_%s.png" % [at, which])
		vp.queue_free()
	quit()
