class_name TaleHud
extends Control
# Цель на виду: слева вверху глава и что сделать, в мире знак, куда идти, и мелкие знаки у забегов и янтаря.

var tale: Tale
var _in := 0.0
var _last := ""
var _fresh := 0.0 # новая цель первые секунды ярче


func _ready() -> void:
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	mouse_filter = MOUSE_FILTER_IGNORE


func _process(dt: float) -> void:
	if not visible or tale.quiet: return
	var g := tale.goal()
	if g.text != _last:
		_last = g.text
		_fresh = 6.0
	_fresh = maxf(_fresh - dt, 0.0)
	_in = move_toward(_in, 0.0 if tale.main.hud.paging() or tale.main.life.faint > 0.0 else 1.0, dt * 3.0)
	queue_redraw()


func _draw() -> void:
	if _in <= 0.0: return
	var g := tale.goal()
	for a in tale.around(): _mark(a.at, a.icon, a.text, false)
	if g.at != null: _mark(g.at + Vector3.UP * (0.0 if tale.run >= 0 else 2.6), g.icon, "", true)
	_sheet(g)


func _sheet(g: Dictionary) -> void:
	var bold := Look.font(true)
	var plain := Look.font()
	var head: String = "%s · %s" % [g.name, Tale.STAGES[tale.stage].to_lower()]
	var text: String = g.text
	if g.need > 1: text += "  %d / %d" % [g.now, g.need]
	if tale.run >= 0: text += "  ·  %.1f с" % maxf(tale.left, 0.0)
	elif "clock" in g: text += "  ·  %d с" % ceili(g.clock)
	var wide := maxf(bold.get_string_size(head, HORIZONTAL_ALIGNMENT_LEFT, -1, Look.SMALL).x, plain.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, Look.MID).x)
	var how: String = g.get("how", "")
	if how: wide = maxf(wide, plain.get_string_size(how, HORIZONTAL_ALIGNMENT_LEFT, -1, 20).x)
	var r := Rect2(26, 26, wide + 92, 116 if how else 84)
	Look.plate(self, r, (0.72 + 0.28 * minf(_fresh, 1.0)) * _in)
	Look.icon(self, g.icon, Vector2(58, 68), 34 + 5.0 * absf(sin(_fresh * 2.5)), Color(Look.OCHRE, _in))
	draw_string(bold, Vector2(90, 57), head, HORIZONTAL_ALIGNMENT_LEFT, -1, Look.SMALL, Color(Look.OCHRE, _in))
	draw_string(plain, Vector2(90, 93), text, HORIZONTAL_ALIGNMENT_LEFT, -1, Look.MID, Color(Look.PAPER, _in))
	if how: draw_string(plain, Vector2(90, 124), how, HORIZONTAL_ALIGNMENT_LEFT, -1, 20, Color(Look.PAPER, 0.72 * _in))
	var y := r.end.y + 10.0
	var more := PackedStringArray()
	if tale.amber: more.append("янтарь %d / %d" % [tale.amber.size(), Tale.AMBER])
	if tale.best: more.append("забеги %d / %d" % [tale.best.size(), Tale.RUNS.size()])
	if more and tale.run < 0:
		var s := "  ·  ".join(more)
		var w := plain.get_string_size(s, HORIZONTAL_ALIGNMENT_LEFT, -1, 20).x
		Look.plate(self, Rect2(26, y, w + 28, 34), 0.6 * _in)
		draw_string(plain, Vector2(40, y + 24), s, HORIZONTAL_ALIGNMENT_LEFT, -1, 20, Color(Look.PAPER, 0.85 * _in))


## Знак над местом. Главный, если его не видно, прижимается к краю экрана и показывает, куда повернуть.
func _mark(at: Vector3, icon: String, text: String, main_: bool) -> void:
	var cam := get_viewport().get_camera_3d()
	if cam == null: return
	var me: Vector3 = tale.main.walk.position
	var far := Vector2(at.x - me.x, at.z - me.z).length()
	var back := cam.is_position_behind(at)
	var k := size / get_viewport().get_visible_rect().size
	var p := cam.unproject_position(at) * k
	# сверху строка и слова, снизу клавиши: туда знак не лезет
	var room := Rect2(70, 170, size.x - 140, size.y - 380)
	if not main_:
		if back or not Rect2(Vector2.ZERO, size).has_point(p): return
		var a := _in * clampf(1.0 - far / 60.0 + 0.35, 0.0, 0.9)
		Look.icon(self, icon, p, 26, Color(Look.PAPER, a))
		if far < 18.0: _word(p + Vector2(0, 36), text, 20, a)
		return
	var seen := not back and Rect2(Vector2.ZERO, size).has_point(p)
	if seen: p = p.clamp(room.position, room.end)
	elif not room.has_point(p) or back:
		var local := cam.global_transform.affine_inverse() * at
		var way := Vector2(local.x, 0.0 if back else -local.y)
		if way.length() < 0.01: way = Vector2.RIGHT
		way = way.normalized()
		var mid := room.get_center()
		var s := minf(room.size.x * 0.5 / maxf(absf(way.x), 0.001), room.size.y * 0.5 / maxf(absf(way.y), 0.001))
		p = mid + way * s
		var side := way.orthogonal()
		draw_colored_polygon(PackedVector2Array([p + way * 46, p + way * 30 + side * 12, p + way * 30 - side * 12]), Color(Look.OCHRE, _in))
	draw_circle(p, 25.0, Color(Look.NIGHT, 0.72 * _in), true, -1.0, true)
	draw_arc(p, 25.0, 0.0, TAU, 40, Color(Look.OCHRE, 0.9 * _in), 2.5, true)
	Look.icon(self, icon, p, 27, Color(Look.PAPER, _in))
	if far > 4.0: _word(p + Vector2(0, 54), "%d м" % roundi(far), 22, _in)


func _word(p: Vector2, s: String, big: int, a: float) -> void:
	var f := Look.font(true)
	var w := f.get_string_size(s, HORIZONTAL_ALIGNMENT_LEFT, -1, big).x
	draw_string_outline(f, p - Vector2(w * 0.5, 0), s, HORIZONTAL_ALIGNMENT_LEFT, -1, big, 7, Color(Look.NIGHT, 0.7 * a))
	draw_string(f, p - Vector2(w * 0.5, 0), s, HORIZONTAL_ALIGNMENT_LEFT, -1, big, Color(Look.PAPER, a))
