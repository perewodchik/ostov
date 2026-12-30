class_name Look
# Полевой дневник: бумага, карандаш, тонкие линии.
const PAPER := Color(0.914, 0.875, 0.784)
const INK := Color(0.169, 0.165, 0.157)
const PENCIL := Color(0.169, 0.165, 0.157, 0.55)
const OCHRE := Color(0.769, 0.333, 0.176)
const HAND := preload("res://fonts/neucha-Neucha.ttf")
const TEXT := preload("res://fonts/ptserif-PT_Serif-Web-Regular.ttf")


static func paper(alpha := 0.93, pad := 14.0) -> StyleBoxFlat:
	var s := StyleBoxFlat.new()
	s.bg_color = Color(PAPER, alpha)
	s.border_color = Color(INK, 0.45)
	s.set_border_width_all(1)
	s.set_content_margin_all(pad)
	s.shadow_color = Color(0, 0, 0, 0.22)
	s.shadow_size = 7
	s.shadow_offset = Vector2(0, 3)
	return s


static func line(bg: Color, border: Color, width := 1) -> StyleBoxFlat:
	var s := StyleBoxFlat.new()
	s.bg_color = bg
	s.border_color = border
	s.border_width_bottom = width
	s.content_margin_left = 10
	s.content_margin_right = 10
	s.content_margin_top = 5
	s.content_margin_bottom = 6
	return s


static func theme() -> Theme:
	var t := Theme.new()
	t.default_font = TEXT
	t.default_font_size = 17
	t.set_stylebox("panel", "PanelContainer", paper())
	for kind in ["Label", "Button", "LineEdit"]:
		t.set_color("font_color", kind, INK)
	t.set_stylebox("normal", "Button", line(Color(INK, 0.05), Color(INK, 0.55)))
	t.set_stylebox("hover", "Button", line(Color(OCHRE, 0.16), OCHRE, 2))
	t.set_stylebox("pressed", "Button", line(Color(OCHRE, 0.32), OCHRE, 2))
	t.set_stylebox("hover_pressed", "Button", line(Color(OCHRE, 0.38), OCHRE, 2))
	t.set_stylebox("disabled", "Button", line(Color(INK, 0.02), Color(INK, 0.18)))
	t.set_stylebox("focus", "Button", StyleBoxEmpty.new())
	t.set_color("font_hover_color", "Button", INK)
	t.set_color("font_pressed_color", "Button", INK)
	t.set_color("font_focus_color", "Button", INK)
	t.set_color("font_disabled_color", "Button", Color(INK, 0.35))
	t.set_stylebox("normal", "LineEdit", line(Color(1, 1, 1, 0.25), Color(INK, 0.55)))
	t.set_stylebox("focus", "LineEdit", line(Color(1, 1, 1, 0.45), OCHRE, 2))
	t.set_color("caret_color", "LineEdit", INK)
	t.set_color("font_placeholder_color", "LineEdit", Color(INK, 0.45))
	var groove := StyleBoxLine.new()
	groove.color = Color(INK, 0.55)
	groove.thickness = 2
	t.set_stylebox("slider", "HSlider", groove)
	t.set_stylebox("grabber_area", "HSlider", StyleBoxEmpty.new())
	t.set_stylebox("grabber_area_highlight", "HSlider", StyleBoxEmpty.new())
	var knob := _knob(INK)
	t.set_icon("grabber", "HSlider", knob)
	t.set_icon("grabber_highlight", "HSlider", _knob(OCHRE))
	t.set_icon("grabber_disabled", "HSlider", knob)
	return t


static func _knob(c: Color) -> ImageTexture:
	var img := Image.create(18, 18, false, Image.FORMAT_RGBA8)
	for y in 18:
		for x in 18:
			var d := Vector2(x - 8.5, y - 8.5).length()
			img.set_pixel(x, y, Color(c, clampf(7.5 - d, 0.0, 1.0)))
	return ImageTexture.create_from_image(img)


static func press(text: String, act: Callable) -> Button:
	var b := Button.new()
	b.text = text
	b.focus_mode = Control.FOCUS_NONE
	b.pressed.connect(act)
	return b


static func hand(text: String, size := 24, color := INK) -> Label:
	var l := Label.new()
	l.text = text
	l.add_theme_font_override("font", HAND)
	l.add_theme_font_size_override("font_size", size)
	l.add_theme_color_override("font_color", color)
	return l


static func note(text: String, size := 15) -> Label:
	var l := Label.new()
	l.text = text
	l.add_theme_font_size_override("font_size", size)
	l.add_theme_color_override("font_color", Color(INK, 0.75))
	l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	return l
