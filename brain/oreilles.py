"""Pixel's ears: voice detection (Silero VAD), transcription (Whisper), wake word."""
import collections
import queue
import re
from typing import Callable

import numpy as np
import sounddevice as sd
import torch
from silero_vad import load_silero_vad
from transformers import pipeline

FR = 16000
BLOC = 512            # 32 ms à 16 kHz (taille imposée par Silero)
SEUIL_VOIX = 0.5
SILENCE_FIN = 0.8     # secondes de silence = fin de phrase
PRE_ROLL = 0.3        # secondes gardées avant le début de la voix
DUREE_MAX = 10.0
NOMS = {"pixel", "pixels"}

_vad = None
_whisper = None


def _charger() -> None:
    """Charge la VAD et Whisper au premier besoin."""
    global _vad, _whisper
    if _vad is None:
        _vad = load_silero_vad()
    if _whisper is None:
        _whisper = pipeline(
            "automatic-speech-recognition",
            model="openai/whisper-small.en",
            dtype=torch.float16,
            device="cuda",
        )


def ecouter(
    quand_voix: Callable[[], None] | None = None,
    quand_fin: Callable[[], None] | None = None,
) -> np.ndarray:
    """Attend une voix, enregistre jusqu'au silence, renvoie l'audio de la phrase.

    quand_voix : appelée dès que la voix est détectée (animation ÉCOUTE)
    quand_fin  : appelée à la fin de la phrase (yeux FIGÉS)
    """
    _charger()
    blocs: queue.Queue = queue.Queue()

    def rappel(indata, frames, temps, status):
        blocs.put(indata[:, 0].copy())

    avant = collections.deque(maxlen=int(PRE_ROLL * FR / BLOC))
    phrase = []
    parle = False
    silence = 0.0

    with sd.InputStream(samplerate=FR, channels=1, dtype="float32",
                        blocksize=BLOC, callback=rappel):
        while True:
            bloc = blocs.get()
            proba = _vad(torch.from_numpy(bloc), FR).item()
            
            

            if not parle:
                avant.append(bloc)
                if proba > SEUIL_VOIX:
                    parle = True
                    phrase.extend(avant)
                    if quand_voix:
                        quand_voix()
            else:
                phrase.append(bloc)
                silence = silence + BLOC / FR if proba < SEUIL_VOIX else 0.0
                if silence >= SILENCE_FIN or len(phrase) * BLOC / FR >= DUREE_MAX:
                    if quand_fin:
                        quand_fin()
                    break

    _vad.reset_states()
    return np.concatenate(phrase)


def transcrire(audio: np.ndarray) -> str:
    """Transforme l'audio en texte (anglais)."""
    _charger()
    return _whisper({"raw": audio, "sampling_rate": FR})["text"].strip()


def extraire_commande(texte: str) -> str | None:
    """Commande qui suit le nom de Pixel, "" s'il n'y a que le nom, None si pas pour lui."""
    mots = re.sub(r"[^a-z' ]", " ", texte.lower()).split()
    for i, mot in enumerate(mots[:3]):
        if mot in NOMS:
            return " ".join(mots[i + 1:])
    return None


if __name__ == "__main__":
    print("Parle (Ctrl + C pour quitter)...")
    while True:
        audio = ecouter(
            quand_voix=lambda: print("🎤 écoute"),
            quand_fin=lambda: print("⏸  figé"),
        )
        texte = transcrire(audio)
        print(f"[WHISPER] {texte}  →  commande = {extraire_commande(texte)!r}")