class_name SoundPanel
extends VBoxContainer
# Громкость: общая, звери, берег и лепка. Кладётся в любую колонку, сама находит звук и сама всё запоминает.

const NAMES := ["Громкость", "Звери", "Берег", "Лепка"]
var _dials: Array[Card.Dial] = []


func _ready() -> void:
	add_theme_constant_override("separation", 8)
	for i in NAMES.size():
		var d := Card.Dial.new(NAMES[i], 400)
		d.name = "volume%d" % i
		d.moved.connect(func(v: float) -> void:
			if Sounds.me:
				Sounds.me.set_wish(i, v))
		d.let_go.connect(func() -> void:
			if Sounds.me:
				Sounds.me.save()
				if i in [0, 1]:
					Sounds.cry(Sounds.me.main.mine, Sounds.GLAD) # сразу слышно, что вышло
				elif i == 3:
					Sounds.me._desk("clay_stick"))
		add_child(d)
		_dials.append(d)
	add_child(Look.note("M выключает и включает звук", 21))


func _process(_dt: float) -> void:
	if Sounds.me and is_visible_in_tree():
		for i in _dials.size():
			_dials[i].show_value(0.0 if Sounds.me.mute else Sounds.me.wish[i])
