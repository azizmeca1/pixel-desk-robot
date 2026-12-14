"""Link to Pixel's body (Raspberry Pi) through MQTT."""
import paho.mqtt.client as mqtt

BROKER = "10.227.83.118"   # Mosquitto tourne sur le Pi
PORT = 1883

_client: mqtt.Client | None = None


def _connecter() -> mqtt.Client:
    """Se connecte au broker au premier besoin, puis réutilise la connexion."""
    global _client
    if _client is None:
        _client = mqtt.Client(mqtt.CallbackAPIVersion.VERSION2, client_id="pixel-cerveau")
        _client.connect(BROKER, PORT, keepalive=30)
        _client.loop_start()
    return _client


def etat(nom: str) -> None:
    """Annonce l'état de la conversation : ecoute, reflechit, parle, repos."""
    _connecter().publish("robot/etat", nom, qos=1)


def regarder(angle: float) -> None:
    """Demande au robot de tourner la tête vers cet angle absolu (repère du servo)."""
    _connecter().publish("robot/regarder", f"{angle:.2f}", qos=1)


def stop() -> None:
    """Arrête le regard sur l'objet : le robot revient au suivi du visage."""
    _connecter().publish("robot/stop", "", qos=1)