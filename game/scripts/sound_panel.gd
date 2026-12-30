class_name SoundPanel
extends VBoxContainer
# Громкость: общая, звери, берег и лепка. Кладётся в любую карточку, сама находит звук и сама всё запоминает.

const NAMES := ["Громкость", "Звери", "Берег", "Лепка"]
var _dials: Array[Card.Dial] = []


func _ready() -> void:
	add_theme_constant_override("separation", 4)
	for i in NAMES.size():
		var row := HBoxContainer.new()
		var name_ := Look.hand(NAMES[i], 22 if i == 0 else 19)
		name_.custom_minimum_size.x = 104
		row.add_child(name_)
		var d := Card.Dial.new()
		d.name = "volume%d" % i
		d.custom_minimum_size = Vector2(150, 28)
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
		row.add_child(d)
		add_child(row)
		_dials.append(d)
	add_child(Look.note("M выключает и включает звук", 14))


func _process(_dt: float) -> void:
	if Sounds.me and is_visible_in_tree():
		for i in _dials.size():
			_dials[i].show_value(0.0 if Sounds.me.mute else Sounds.me.wish[i])
