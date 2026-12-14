"""Network settings shared by the brain modules.

The Raspberry Pi address can be changed without editing the code:
    PIXEL_PI_HOST=192.168.1.42 python pixel.py
"""
import os

PI_HOST = os.environ.get("PIXEL_PI_HOST", "10.227.83.118")  # adresse du Raspberry Pi
URL_PHOTO = f"http://{PI_HOST}:8080/photo"                   # serveur HTTP du corps
MQTT_PORT = 1883                                              # Mosquitto tourne sur le Pi
