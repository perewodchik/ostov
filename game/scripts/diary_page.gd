class_name DiaryPage
extends VBoxContainer
# Страница дневника: восемь видов портретами. Кого ещё не встретил, тот стоит тенью.

const SHADE := "shader_type canvas_item;
uniform float dark = 1.0;
void fragment() {
	COLOR.rgb = mix(COLOR.rgb, vec3(0.23, 0.28, 0.31), dark);
}"
const ICONS := ["heart", "claw", "bone"]

var diary: Diary
var _count := Look.word("", Look.SMALL, Look.SOFT)
var _grid := GridContainer.new()
var _where := Look.word("", Look.SMALL, Look.PAPER, true)
var _what := Look.note("", 21)
var _over := -1


func _ready() -> void:
	add_theme_constant_override("separation", 12)
	add_child(_count)
	_grid.columns = 2
	_grid.add_theme_constant_override("h_separation", 20)
	_grid.add_theme_constant_override("v_separation", 8)
	add_child(_grid)
	for k in Diary.KINDS:
		var c := Kin.new()
		c.page = self
		c.kind = k
		c.name = "kin%d" % k
		c.hovered.connect(func(on: bool) -> void: if on or _over == k: _tell(k if on else -1))
		_grid.add_child(c)
	add_child(_where)
	_what.custom_minimum_size = Vector2(0, 58)
	add_child(_what)
	diary.changed.connect(func(_k: int, _w: String) -> void: refresh())
	visibility_changed.connect(refresh)
	refresh()


func refresh() -> void:
	if not is_visible_in_tree():
		return
	_count.text = "Найдено %d из %d" % [diary.found(), Diary.KINDS]
	if diary.pals: _count.text += ". С тобой: " + ", ".join(diary.pal_names())
	for c: Kin in _grid.get_children(): c.show_kin()
	_tell(_over)


## Две строки внизу: где живёт и что даёт. Уже полученное не обещает.
func _tell(k: int) -> void:
	_over = k
	if k < 0:
		_where.text = "Наведи на зверя: где живёт и что даёт"
		_where.add_theme_color_override("font_color", Look.SOFT)
		_what.text = ""
		return
	_where.add_theme_color_override("font_color", Look.PAPER)
	_where.text = diary.home_of(k)
	var b := diary.book[k]
	var part := Look.part_name(Diary.GIFT + k).to_lower()
	var words := "Деталь «%s» уже на полке. " % part if b.friend or b.beaten else "Друг или победа: деталь «%s». " % part
	_what.text = words + ("Тело и окрас открыты" if b.bone else "Кость: тело и окрас")


## Один вид: портрет или тень, имя и три отметки.
class Kin:
	extends Control
	signal hovered(on: bool)
	var page: DiaryPage
	var kind := 0
	var _pic := TextureRect.new()
	var _hot := false

	func _init() -> void:
		custom_minimum_size = Vector2(200, 150)
		_pic.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
		_pic.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
		_pic.mouse_filter = MOUSE_FILTER_IGNORE
		_pic.position = Vector2(12, 0)
		_pic.size = Vector2(176, 100)
		_pic.pivot_offset = _pic.size * 0.5
		var m := ShaderMaterial.new()
		m.shader = Shader.new()
		m.shader.code = SHADE
		_pic.material = m
		add_child(_pic)
		mouse_entered.connect(func() -> void: _turn(true))
		mouse_exited.connect(func() -> void: _turn(false))

	func _turn(on: bool) -> void:
		_hot = on
		_pic.scale = Vector2.ONE * (1.06 if on else 1.0)
		hovered.emit(on)
		queue_redraw()

	func show_kin() -> void:
		_pic.texture = Look.thumb("beast%d" % (20 + kind))
		_pic.material.set_shader_parameter("dark", 0.0 if page.diary.has(kind, "seen") else 1.0)
		queue_redraw()

	func _draw() -> void:
		var d := page.diary
		var seen := d.has(kind, "seen")
		var f := Look.font(true)
		var text := d.name_of(kind) if seen else "?"
		draw_string(f, Vector2(0, 122), text, HORIZONTAL_ALIGNMENT_CENTER, 200, 22, Look.PAPER if _hot else Look.SOFT)
		for i in 3:
			var on := d.has(kind, Diary.MARKS[i + 1])
			Look.icon(self, ICONS[i], Vector2(100 + 30 * (i - 1), 140), 18, Look.OCHRE if on else Color(Look.PAPER, 0.22))
