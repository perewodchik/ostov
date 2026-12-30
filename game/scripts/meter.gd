class_name Meter
extends Node
# Следит, успевает ли видеокарта, и сам подбирает качество. F3 показывает числа, их можно сфотографировать.
# То же самое раз в десять секунд пишется в user://kadry.log.

signal picked(level: int)

const SETTINGS := "user://settings.cfg"
const NAMES := ["простая", "средняя", "полная"]
const SLOW := 14.5 # мс видеокарты на кадр: дороже этого шестидесяти кадров уже не выходит
const FAST := 5.0

## -1: выбирает сам.
var wish := -1
var level := 2
## В проверках качество никто не трогает.
var still := false
var _low := 0 # с этих уровней уже пришлось уйти: обратно не поднимаемся
var _wait := 4.0
var _gpu := PackedFloat32Array()
var _all := PackedFloat32Array()
var _worst := 0.0
var _worst_shown := 0.0
var _tick := 0.0
var _log_in := 10.0
var _panel := PanelContainer.new()
var _text := Label.new()
var _file: FileAccess


func _ready() -> void:
	var c := ConfigFile.new()
	if not still and c.load(SETTINGS) == OK:
		wish = clampi(c.get_value("picture", "level", -1), -1, 2)
	if wish >= 0:
		level = wish
	RenderingServer.viewport_set_measure_render_time(get_viewport().get_viewport_rid(), true)
	var layer := CanvasLayer.new()
	layer.layer = 50
	add_child(layer)
	var box := StyleBoxFlat.new()
	box.bg_color = Color(0.05, 0.06, 0.07, 0.86)
	box.set_corner_radius_all(6)
	box.set_content_margin_all(14)
	_panel.add_theme_stylebox_override("panel", box)
	_panel.position = Vector2(20, 120)
	_panel.visible = false
	_panel.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_text.add_theme_font_size_override("font_size", 22)
	_text.add_theme_color_override("font_color", Color(0.95, 0.95, 0.92))
	_panel.add_child(_text)
	layer.add_child(_panel)
	picked.emit.call_deferred(level)


func _unhandled_key_input(e: InputEvent) -> void:
	if e is InputEventKey and e.pressed and not e.echo and e.keycode == KEY_F3:
		_panel.visible = not _panel.visible


## Следующий выбор по кругу: сама, полная, средняя, простая.
func next() -> void:
	wish = {-1: 2, 2: 1, 1: 0, 0: -1}[wish]
	if wish >= 0:
		level = wish
	else:
		_low = 0
		level = 2
	_wait = 3.0
	_gpu.clear()
	var c := ConfigFile.new()
	c.set_value("picture", "level", wish)
	c.save(SETTINGS)
	picked.emit(level)


func title() -> String:
	return "Графика: сама (%s)" % NAMES[level] if wish < 0 else "Графика: %s" % NAMES[level]


## Середина ряда: одиночные рывки её не сдвигают.
static func middle(v: PackedFloat32Array) -> float:
	if v.is_empty():
		return 0.0
	var s := v.duplicate()
	s.sort()
	return s[s.size() / 2]


## Какой уровень нужен при такой цене кадра. Считается отдельно, чтобы проверять без видеокарты.
static func judge(now: int, cost: float, low: int) -> int:
	if cost > SLOW and now > 0:
		return now - 1
	if cost < FAST and now < 2 and now + 1 > 0 and (low & (1 << (now + 1))) == 0:
		return now + 1
	return now


func _process(dt: float) -> void:
	var rid := get_viewport().get_viewport_rid()
	var gpu := RenderingServer.viewport_get_measured_render_time_gpu(rid)
	# где видеокарта себя не меряет, судим по длине кадра
	_gpu.append(gpu if gpu > 0.05 else dt * 1000.0 * 0.85)
	_all.append(dt * 1000.0)
	_worst = maxf(_worst, dt * 1000.0)
	_wait -= dt
	if not DisplayServer.window_is_focused():
		_wait = maxf(_wait, 1.5) # свёрнутое окно ни о чём не говорит
		_gpu.clear()
	if _gpu.size() >= 120:
		if _wait <= 0.0 and wish < 0 and not still:
			var to := judge(level, middle(_gpu), _low)
			if to != level:
				if to < level:
					_low |= 1 << level
				level = to
				_wait = 3.0
				picked.emit(level)
		_gpu = _gpu.slice(60)
	_tick -= dt
	if _tick <= 0.0:
		_tick = 1.0
		_worst_shown = _worst
		_worst = 0.0
		if _panel.visible:
			_text.text = report()
		_all = _all.slice(maxi(_all.size() - 240, 0))
	_log_in -= dt
	if _log_in <= 0.0 and not still:
		_log_in = 10.0
		if _file == null:
			_file = FileAccess.open("user://kadry.log", FileAccess.WRITE)
		if _file:
			_file.store_line(Time.get_time_string_from_system() + "  " + report().replace("\n", "; "))
			_file.flush()


func report() -> String:
	var rid := get_viewport().get_viewport_rid()
	var tri := func(kind: int) -> float: return RenderingServer.viewport_get_render_info(rid, kind, RenderingServer.VIEWPORT_RENDER_INFO_PRIMITIVES_IN_FRAME) / 1e6
	var calls := func(kind: int) -> int: return RenderingServer.viewport_get_render_info(rid, kind, RenderingServer.VIEWPORT_RENDER_INFO_DRAW_CALLS_IN_FRAME)
	var size := get_viewport().get_visible_rect().size
	if get_viewport() is Window:
		size = (get_viewport() as Window).size
	var plain := "" if RenderingServer.get_current_rendering_method() == "forward_plus" else ", ЗАПАСНОЙ РЕЖИМ БЕЗ VULKAN"
	return "%s, %dx%d%s\n%s\n%d кадров/с, обычный кадр %.1f мс, самый долгий %.1f мс\nвидеокарта %.1f мс, процессор %.1f мс\nтреугольников %.1f млн и в тенях %.1f млн, вызовов %d и %d" % [
		RenderingServer.get_video_adapter_name(), size.x, size.y, plain, title(), Engine.get_frames_per_second(), middle(_all), _worst_shown,
		middle(_gpu), RenderingServer.viewport_get_measured_render_time_cpu(rid) + RenderingServer.get_frame_setup_time_cpu(),
		tri.call(0), tri.call(1), calls.call(0), calls.call(1)]
