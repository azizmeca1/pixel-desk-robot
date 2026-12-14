"""Pixel's voice: text-to-speech with Piper, played on the PC speaker."""
from pathlib import Path

import numpy as np
import sounddevice as sd
from piper_tts import PiperVoice

FICHIER_VOIX = Path(__file__).parent / "en_US-lessac-medium.onnx"

_voix: PiperVoice | None = None   # chargée une seule fois, au premier appel


def _charger() -> PiperVoice:
    """Charge la voix au premier besoin, puis renvoie toujours la même."""
    global _voix
    if _voix is None:
        _voix = PiperVoice.load(str(FICHIER_VOIX))
    return _voix


def parler(texte: str) -> None:
    """Synthétise le texte et le joue sur le haut-parleur (bloquant)."""
    voix = _charger()
    morceaux = []
    frequence = 22050
    for chunk in voix.synthesize(texte):
        frequence = chunk.sample_rate
        morceaux.append(np.frombuffer(chunk.audio_int16_bytes, dtype=np.int16))
    if not morceaux:          # texte vide : rien à dire
        return
    sd.play(np.concatenate(morceaux), samplerate=frequence)
    sd.wait()                 # le micro ne doit pas écouter pendant que Pixel parle


if __name__ == "__main__":
    parler("Hello, I am Pixel. This is my voice module.")