"""Pixel's brain (PC side): listen → understand → act → answer."""
import io
import re
import time
import urllib.request
from pathlib import Path

from PIL import Image

import corps
import oreilles
import voix
import yeux_ia
from reponses import contient, reponse_ecrite

PHOTO_TEST = Path(__file__).parent / "test.jpeg"   # seulement pour la chauffe au démarrage
CHAMP_CAMERA = 62.0       # degrés, Pi Camera v2
URL_PHOTO = "http://10.227.83.118:8080/photo"
SENS = -1.0               # même valeur que dans suivi.rs
VITESSE_SERVO = 20.0      # °/s (PAS_MAX = 1° par image × 20 images/s dans suivi.rs)
TOLERANCE_CENTRE = 0.06   # écart au centre accepté après le mouvement (6 % de l'image)

DECRIRE = ("what do you see", "what can you see", "describe", "look around",
           "what's in front of you")
QUESTIONS = ("is there", "do you see", "can you see", "what color", "how many")
ARRET = ("stop", "look at me", "stop looking")


def prendre_photo() -> tuple[Image.Image, float]:
    """Demande au Pi la photo actuelle et l'angle du servo au moment de la prise."""
    with urllib.request.urlopen(URL_PHOTO, timeout=3) as reponse:
        angle = float(reponse.headers.get("X-Servo-Angle", "nan"))
        image = Image.open(io.BytesIO(reponse.read())).convert("RGB")
    return image, angle


def extraire_objet(commande: str) -> str | None:
    """"look at the red cup" → "red cup" ; None si ce n'est pas un "look at"."""
    if contient(commande, "look at me"):
        return None
    m = re.search(r"look at (?:the |my |a |an |this |that )?(.+)", commande)
    return m.group(1).strip() if m else None


def cote(x: float) -> str:
    """Position horizontale normalisée → phrase, du point de vue de Pixel."""
    if x < 0.4:
        return "on my left"
    if x > 0.6:
        return "on my right"
    return "right in front of me"


def viser(x: float, angle_photo: float) -> float:
    """Angle absolu du servo pour lequel l'objet serait au centre de l'image."""
    return angle_photo + SENS * (x - 0.5) * CHAMP_CAMERA


def regarder_objet(objet: str) -> str:
    """Trouve l'objet, tourne la tête vers lui, vérifie et corrige une fois."""
    # 1. Viser
    image, angle_photo = prendre_photo()
    trouve = yeux_ia.localiser(image, objet)
    if trouve is None:
        return f"Sorry, I don't see any {objet}."
    cible = viser(trouve.x, angle_photo)
    print(f"   → x = {trouve.x:.2f}, servo {angle_photo:.1f}° → cible {cible:.1f}°")
    corps.regarder(cible)

    # 2. Laisser le servo tourner
    time.sleep(abs(cible - angle_photo) / VITESSE_SERVO + 0.5)

    # 3. Vérifier et corriger une fois (boucle fermée avec Moondream comme capteur)
    image, angle_photo = prendre_photo()
    verif = yeux_ia.localiser(image, objet)
    if verif is not None and abs(verif.x - 0.5) > TOLERANCE_CENTRE:
        cible = viser(verif.x, angle_photo)
        print(f"   → correction : x = {verif.x:.2f} → nouvelle cible {cible:.1f}°")
        corps.regarder(cible)

    return f"I see the {objet}, {cote(trouve.x)}."


def traiter(commande: str) -> str:
    """Décide quoi faire de la commande et renvoie la phrase à dire."""
    if commande == "":
        return "Yes?"

    if any(contient(commande, a) for a in ARRET):
        corps.stop()
        return "Okay, I'm looking at you again."

    objet = extraire_objet(commande)
    if objet:
        return regarder_objet(objet)

    if any(contient(commande, d) for d in DECRIRE):
        image, _ = prendre_photo()
        description = yeux_ia.decrire(image)
        return "I see " + description[0].lower() + description[1:]

    if any(contient(commande, q) for q in QUESTIONS):
        image, _ = prendre_photo()
        return yeux_ia.demander(image, commande)

    texte = reponse_ecrite(commande)
    if texte:
        return texte

    return "Sorry, I didn't understand. Try: Pixel, what do you see?"


def main() -> None:
    print("Chargement des modèles...")
    yeux_ia.decrire(Image.open(PHOTO_TEST).convert("RGB"))   # charge et « chauffe » Moondream
    corps.etat("repos")
    voix.parler("Hello, I'm Pixel. I'm ready.")

    while True:
        audio = oreilles.ecouter(
            quand_voix=lambda: corps.etat("ecoute"),
            quand_fin=lambda: corps.etat("reflechit"),
        )
        texte = oreilles.transcrire(audio)
        print(f"[ENTENDU] {texte}")

        commande = oreilles.extraire_commande(texte)
        if commande is None:
            corps.etat("repos")
            continue

        try:
            reponse = traiter(commande)
        except OSError as e:
            print(f"   [erreur caméra] {e}")
            reponse = "Sorry, I can't reach my camera."

        print(f"[PIXEL] {reponse}")
        corps.etat("parle")
        voix.parler(reponse)
        corps.etat("repos")


if __name__ == "__main__":
    try:
        main()
    except KeyboardInterrupt:
        print("\nBye!")