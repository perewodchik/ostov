extends SceneTree
# Пробник сети: хозяин объявляет себя по UDP, гость находит его сам,
# соединяется по ENet и присылает существо. Запуск: -s net.gd -- host | join
const PORT := 47810
const FIND := 47811
var udp := PacketPeerUDP.new()
var peer := ENetMultiplayerPeer.new()
var hosting := false
var sent := false
var t0 := Time.get_ticks_msec()
var last := 0

func _initialize() -> void:
	hosting = "host" in OS.get_cmdline_user_args()
	if hosting:
		peer.create_server(PORT, 3)
		udp.set_broadcast_enabled(true)
		udp.set_dest_address("255.255.255.255", FIND)
	else:
		udp.bind(FIND)

func _process(_d: float) -> bool:
	if Time.get_ticks_msec() - t0 > 15000:
		print("ВРЕМЯ ВЫШЛО"); return true
	if hosting:
		if Time.get_ticks_msec() - last > 300:
			last = Time.get_ticks_msec(); udp.put_packet("OSTOV1".to_utf8_buffer())
		peer.poll()
		if peer.get_available_packet_count() > 0:
			var b := peer.get_packet()
			print("хозяин: принял ", b.size(), " байт, вершин по ним ", BodySpike.vertices_from(b),
				", испорченные байты -> ", BodySpike.vertices_from(b.slice(0, 40)))
			return true
	else:
		var gone := peer.get_connection_status() == MultiplayerPeer.CONNECTION_DISCONNECTED
		if sent and (gone or Time.get_ticks_msec() - last > 1000):
			print("гость: существо отправлено"); return true
		if gone:
			if udp.get_available_packet_count() > 0 and udp.get_packet().get_string_from_utf8() == "OSTOV1":
				print("гость: нашёл игру по адресу ", udp.get_packet_ip())
				peer.create_client(udp.get_packet_ip(), PORT)
		else:
			peer.poll()
			if peer.get_connection_status() == MultiplayerPeer.CONNECTION_CONNECTED:
				if not sent:
					sent = true; peer.set_target_peer(1)
					peer.put_packet(BodySpike.genome_bytes()); last = Time.get_ticks_msec()
	return false
