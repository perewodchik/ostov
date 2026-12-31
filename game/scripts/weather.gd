class_name Weather
extends Node
# Время суток и погода. Меняет солнце, небо, туман, воду, дождь и сырость. Подробно: docs/12-weather.md.
# У игроков в одной игре небо общее: его ведёт хозяин.

enum {CLEAR, FOG, RAIN}
const SETTINGS := "user://sky.cfg"
const HOURS := [10.0, 6.3, 12.5, 18.9, 23.5] # «само» начинается с десяти утра
const HOUR_NAMES := ["идёт само", "утро", "день", "закат", "ночь"]
const KIND_NAMES := ["сама", "ясно", "туман", "дождь"]
const PACE := 1.0 / 55.0 # часов игры в секунду: сутки примерно за двадцать минут, ночь короче

## Небо по высоте солнца в градусах. Первая строка это обычный день, на ней подобрано всё остальное.
const SKIES := [
	{at = 24.0, zenith = Color(0.10, 0.27, 0.56), middle = Color(0.34, 0.56, 0.80), haze = Color(0.86, 0.84, 0.78), glow = Color(1.0, 0.86, 0.66), light = Color(1.0, 0.905, 0.79), power = 3.5, ambient = 0.86, fog = Color(0.56, 0.70, 0.86), lit = Color(1.08, 1.02, 0.94), dark = Color(0.50, 0.55, 0.66), sea = Color(0.58, 0.72, 0.84), top = Color(0.20, 0.42, 0.72), hills = Color(0.17, 0.30, 0.36), deep = 1.0, open = 1.0, stars = 0.0, shafts = 0.23},
	{at = 9.0, zenith = Color(0.11, 0.24, 0.50), middle = Color(0.42, 0.52, 0.68), haze = Color(1.0, 0.74, 0.50), glow = Color(1.0, 0.66, 0.36), light = Color(1.0, 0.70, 0.42), power = 3.2, ambient = 0.80, fog = Color(0.72, 0.66, 0.64), lit = Color(1.12, 0.92, 0.72), dark = Color(0.48, 0.46, 0.56), sea = Color(0.86, 0.68, 0.52), top = Color(0.26, 0.38, 0.60), hills = Color(0.20, 0.24, 0.29), deep = 0.8, open = 1.04, stars = 0.0, shafts = 0.32},
	{at = 1.0, zenith = Color(0.085, 0.13, 0.33), middle = Color(0.44, 0.34, 0.46), haze = Color(1.0, 0.46, 0.22), glow = Color(1.0, 0.42, 0.16), light = Color(1.0, 0.44, 0.20), power = 1.5, ambient = 0.85, fog = Color(0.58, 0.40, 0.40), lit = Color(1.10, 0.58, 0.40), dark = Color(0.33, 0.25, 0.36), sea = Color(0.86, 0.46, 0.32), top = Color(0.22, 0.22, 0.42), hills = Color(0.13, 0.13, 0.19), deep = 0.5, open = 1.15, stars = 0.05, shafts = 0.34},
	{at = -7.0, zenith = Color(0.025, 0.05, 0.16), middle = Color(0.10, 0.13, 0.28), haze = Color(0.34, 0.24, 0.32), glow = Color(0.10, 0.05, 0.05), light = Color(0.55, 0.66, 0.95), power = 0.0, ambient = 1.15, fog = Color(0.16, 0.17, 0.27), lit = Color(0.26, 0.22, 0.32), dark = Color(0.09, 0.10, 0.17), sea = Color(0.24, 0.21, 0.31), top = Color(0.06, 0.09, 0.20), hills = Color(0.05, 0.06, 0.10), deep = 0.22, open = 1.45, stars = 0.6, shafts = 0.0},
	{at = -14.0, zenith = Color(0.010, 0.021, 0.062), middle = Color(0.030, 0.056, 0.125), haze = Color(0.075, 0.110, 0.180), glow = Color(0.10, 0.14, 0.22), light = Color(0.56, 0.70, 1.0), power = 0.95, ambient = 1.7, fog = Color(0.055, 0.080, 0.135), lit = Color(0.15, 0.19, 0.28), dark = Color(0.035, 0.048, 0.080), sea = Color(0.070, 0.105, 0.175), top = Color(0.020, 0.035, 0.085), hills = Color(0.018, 0.028, 0.045), deep = 0.10, open = 1.75, stars = 1.0, shafts = 0.05},
]

var shore: Shore
var net: Net
## Который час, от 0 до 24, и что с погодой.
var hour := 10.0
var kind := CLEAR
## Чего хочет игрок: номер в HOUR_NAMES и KIND_NAMES, ноль значит «само».
var want_hour := 0
var want_kind := 0
## Насколько сейчас идёт дождь, стоит туман, затянуто небо и мокро вокруг, от 0 до 1.
var rain := 0.0
var mist := 0.0
var cover := 0.0
var soaked := 0.0
var still := false
var _goal := 10.0
var _runs := true
var _next := 200.0
var _tell := 0.0
var _sky_in := 0.0
var _drops := MultiMeshInstance3D.new()
var _sun_way := Vector3.UP
var _seen := false


func _ready() -> void:
	still = not OS.get_cmdline_user_args().is_empty()
	var c := ConfigFile.new()
	if not still and c.load(SETTINGS) == OK:
		want_hour = clampi(int(c.get_value("небо", "время", 0)), 0, HOUR_NAMES.size() - 1)
		want_kind = clampi(int(c.get_value("небо", "погода", 0)), 0, KIND_NAMES.size() - 1)
	_wish()
	hour = _goal
	_make_drops()
	_settle()
	net.sky_came.connect(func(h: float, k: int, runs: bool) -> void:
		_goal = h
		_runs = runs
		kind = k)
	net.players_changed.connect(func() -> void:
		_tell = 0.0
		if not guest(): _wish())


func guest() -> bool:
	return net.state == Net.GUEST


## Следующее время или погода по кругу. Говорит, что вышло.
func turn(time: bool) -> String:
	if guest():
		return "Небо ведёт хозяин игры"
	if time: want_hour = (want_hour + 1) % HOUR_NAMES.size()
	else: want_kind = (want_kind + 1) % KIND_NAMES.size()
	_wish()
	_tell = 0.0
	if not still:
		var c := ConfigFile.new()
		c.set_value("небо", "время", want_hour)
		c.set_value("небо", "погода", want_kind)
		c.save(SETTINGS)
	return words(time)


func words(time: bool) -> String:
	return "Время: %s" % HOUR_NAMES[want_hour] if time else "Погода: %s" % KIND_NAMES[want_kind]


func _wish() -> void:
	_runs = want_hour == 0 and not still
	if want_hour: _goal = HOURS[want_hour]
	if want_kind: kind = want_kind - 1
	else:
		_next = minf(_next, 60.0)
		if still: kind = CLEAR


## Сразу как надо, без перехода: в начале и для съёмки.
func set_now(h: float, k: int) -> void:
	_goal = h
	hour = h
	kind = k
	_tell = 0.0
	_settle()


func _settle() -> void:
	rain = float(kind == RAIN)
	mist = float(kind == FOG)
	cover = [0.0, 0.55, 1.0][kind]
	soaked = rain
	_paint()


func _process(dt: float) -> void:
	if not guest():
		if want_kind == 0 and not still:
			_next -= dt
			if _next <= 0.0:
				# ясно бывает чаще всего, а после дождя и тумана всегда
				kind = CLEAR if kind != CLEAR else RAIN if randf() < 0.6 else FOG
				_next = randf_range(200.0, 420.0) if kind == CLEAR else randf_range(90.0, 180.0)
		_tell -= dt
		if _tell <= 0.0 and net.state == Net.HOST:
			_tell = 8.0
			net.sky(_goal, kind, _runs)
	if _runs:
		_goal = fposmod(_goal + dt * PACE * (1.8 if _elevation(_goal) < -8.0 else 1.0), 24.0)
	# к нужному часу время бежит вперёд, а мелкую разницу с хозяином догоняет незаметно
	var gap := fposmod(_goal - hour + 1.0, 24.0) - 1.0
	var quick := absf(gap) > 0.12
	hour = fposmod(hour + clampf(gap, -dt * 0.05, dt * maxf(3.2, gap * 0.9)), 24.0) if quick else _goal
	var was := rain + mist + cover
	rain = move_toward(rain, float(kind == RAIN and cover > 0.5), dt / 7.0)
	mist = move_toward(mist, float(kind == FOG), dt / 14.0)
	cover = move_toward(cover, [0.0, 0.55, 1.0][kind], dt / 9.0)
	soaked = move_toward(soaked, float(rain > 0.3), dt / (14.0 if rain > 0.3 else 70.0))
	quick = quick or not is_equal_approx(was, rain + mist + cover)
	_sky_in -= dt
	if shore.visible != _seen:
		_seen = shore.visible
		_sky_in = 0.0
	if _sky_in <= 0.0:
		# небо отражается во всём вокруг, и пересчитывать это каждый кадр дорого
		_sky_in = 0.10 if quick else 1.5
		if _seen: _paint()
		else: RenderingServer.global_shader_parameter_set("soaked", 0.0) # в студии сухо


static func _elevation(h: float) -> float:
	if h > 5.5 and h < 19.5:
		return 40.0 * sin(PI * (h - 5.5) / 14.0)
	return -34.0 * sin(PI * (fposmod(h - 19.5, 24.0)) / 10.0)


static func _aim(azimuth: float, up: float) -> Vector3:
	return Vector3(sin(azimuth) * cos(up), sin(up), cos(azimuth) * cos(up))


## Насколько темно, от 0 днём до 1 ночью.
func dark() -> float:
	return smoothstep(-1.0, -12.0, _elevation(hour))


## Как сильно солнце греет землю, от 0 до 1: от этого поднимается тёплый воздух.
func warmth() -> float:
	return smoothstep(2.0, 14.0, _elevation(hour)) * (1.0 - cover) * (1.0 - mist)


func _paint() -> void:
	var up := _elevation(hour)
	var a: Dictionary = SKIES[0]
	var b := a
	var k := 0.0
	for i in SKIES.size() - 1:
		if up < SKIES[i].at:
			a = SKIES[i]
			b = SKIES[i + 1]
			k = smoothstep(0.0, 1.0, clampf((a.at - up) / (a.at - b.at), 0.0, 1.0))
	var now := {}
	for key: String in a:
		now[key] = lerp(a[key], b[key], k)
	# ночью светит луна. Меняются они местами, пока не светит никто
	var moon := up < -7.0
	_sun_way = _aim(deg_to_rad(-43.0 + (hour - 10.0) * 5.0), deg_to_rad(maxf(up, 1.2)))
	if moon:
		_sun_way = _aim(deg_to_rad(-60.0 + fposmod(hour - 19.5, 24.0) * 8.0), deg_to_rad(24.0 + 14.0 * sin(PI * fposmod(hour - 19.5, 24.0) / 10.0)))
	# тучи и туман: всё сереет и гаснет
	var dull := maxf(cover * 0.9, mist * 0.75)
	var grey := func(c: Color, much: float, dim: float) -> Color:
		var l := c.get_luminance()
		return c.lerp(Color(l * 0.94, l * 0.99, l * 1.06) * dim, much)
	var haze: Color = grey.call(now.haze, dull * 0.85, 0.80)
	var fog: Color = (grey.call(now.fog, dull * 0.8, 0.92) as Color).lerp(haze, mist)
	shore.paint({
		way = _sun_way, moon = moon,
		light = grey.call(now.light, dull * 0.7, 1.0), power = now.power * lerpf(1.0, lerpf(0.16, 0.45, dark()), cover) * lerpf(1.0, 0.75, mist),
		soft = 0.55 + 5.0 * dull, ambient = now.ambient * lerpf(1.0, lerpf(1.15, 1.9, dark()), dull), open = now.open * lerpf(1.0, 1.25, dull * dark()), # в темноте под тучами всё равно должно быть видно, куда идёшь
		fog = fog, thick = 0.0026 + 0.040 * mist + 0.0075 * rain, air = 0.0014 + 0.010 * mist + 0.004 * rain, veil = maxf(mist, rain * 0.6),
		zenith = grey.call(now.zenith, dull * 0.9, 1.5), middle = grey.call(now.middle, dull * 0.9, 0.95), haze = haze, glow = now.glow * (1.0 - 0.9 * cover),
		lit = grey.call(now.lit, cover, 0.62), shade = grey.call(now.dark, cover, 0.62), cover = cover, mist = mist, stars = now.stars * (1.0 - cover) * (1.0 - 0.8 * mist),
		sea = (grey.call(now.sea, dull * 0.9, 0.92) as Color).lerp(haze, mist * 0.8), top = grey.call(now.top, dull * 0.9, 1.25), hills = (grey.call(now.hills, dull * 0.8, 1.0) as Color).lerp(haze, mist * 0.85 + rain * 0.3),
		deep = now.deep * lerpf(1.0, 0.72, cover), shafts = now.shafts * (1.0 - cover) * (1.0 - 0.6 * mist), night = dark(),
	})
	RenderingServer.global_shader_parameter_set("soaked", soaked if shore.visible else 0.0)
	RenderingServer.global_shader_parameter_set("rain", rain)
	# днём ровно как подобрано, к закату теплеет, от луны еле видно, под тучами и в тумане пропадает
	var play: Color = Color(0.9, 0.88, 0.765).lerp(now.light, clampf((24.0 - up) / 20.0, 0.0, 0.8)) * clampf(now.power / 3.5, 0.0, 1.0) * (1.0 - cover) * (1.0 - 0.8 * mist)
	RenderingServer.global_shader_parameter_set("dapple", Vector3(play.r, play.g, play.b))
	_drops.visible = rain > 0.01 and shore.visible
	var m: ShaderMaterial = _drops.multimesh.mesh.surface_get_material(0)
	m.set_shader_parameter("tint", fog.lerp(Color.WHITE, 0.25) * lerpf(1.0, 0.8, now.stars))


## Капли живут в коробке вокруг камеры, как пыльца. Где упадёт каждая, считает видеокарта.
func _make_drops() -> void:
	var q := QuadMesh.new()
	var m := ShaderMaterial.new()
	m.shader = load("res://shaders/rain.gdshader")
	m.render_priority = 5
	q.material = m
	var mm := MultiMesh.new()
	mm.transform_format = MultiMesh.TRANSFORM_3D
	mm.mesh = q
	mm.instance_count = 4600
	var rng := RandomNumberGenerator.new()
	rng.seed = 11
	for i in mm.instance_count:
		mm.set_instance_transform(i, Transform3D(Basis.IDENTITY, Vector3(rng.randf() * 16.0, rng.randf() * 10.0, rng.randf() * 16.0)))
	_drops.multimesh = mm
	_drops.custom_aabb = AABB(Vector3.ONE * -500.0, Vector3.ONE * 1000.0)
	_drops.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	_drops.visible = false
	add_child(_drops)
