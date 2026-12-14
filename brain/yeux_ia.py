"""Pixel's visual brain: Moondream 2B (describe, answer, locate)."""
import shutil
from dataclasses import dataclass
from pathlib import Path

from PIL import Image
from transformers import AutoModelForCausalLM

DOSSIER_MODELE = Path(__file__).parent / "moondream2"
CACHE_MODULES = Path.home() / ".cache/huggingface/modules/transformers_modules/moondream2"

_modele = None


@dataclass
class Objet:
    """Un objet trouvé dans l'image. Coordonnées normalisées entre 0 et 1."""
    x: float          # centre horizontal (0 = gauche, 1 = droite)
    y: float          # centre vertical   (0 = haut,   1 = bas)
    x_min: float
    y_min: float
    x_max: float
    y_max: float


def _charger():
    """Prépare le cache des .py puis charge Moondream au premier besoin."""
    global _modele
    if _modele is None:
        CACHE_MODULES.mkdir(parents=True, exist_ok=True)
        for fichier in DOSSIER_MODELE.glob("*.py"):
            shutil.copy2(fichier, CACHE_MODULES / fichier.name)
        _modele = AutoModelForCausalLM.from_pretrained(
            str(DOSSIER_MODELE),
            trust_remote_code=True,
            device_map={"": "cuda"},
        )
    return _modele


def decrire(image: Image.Image) -> str:
    """Description courte de la scène ("what do you see?")."""
    return _charger().caption(image, length="short")["caption"].strip()


def demander(image: Image.Image, question: str) -> str:
    """Réponse à une question sur l'image."""
    return _charger().query(image, question)["answer"].strip()


def localiser(image: Image.Image, nom: str) -> Objet | None:
    """Trouve l'objet le plus grand portant ce nom, ou None s'il n'est pas visible."""
    boites = _charger().detect(image, nom)["objects"]
    if not boites:
        return None
    b = max(boites, key=lambda o: (o["x_max"] - o["x_min"]) * (o["y_max"] - o["y_min"]))
    return Objet(
        x=(b["x_min"] + b["x_max"]) / 2,
        y=(b["y_min"] + b["y_max"]) / 2,
        x_min=b["x_min"], y_min=b["y_min"], x_max=b["x_max"], y_max=b["y_max"],
    )


if __name__ == "__main__":
    import sys
    chemin = sys.argv[1] if len(sys.argv) > 1 else "test.jpeg"
    nom = sys.argv[2] if len(sys.argv) > 2 else "cup"
    image = Image.open(chemin).convert("RGB")
    print("[DECRIRE]  ", decrire(image))
    print("[DEMANDER] ", demander(image, "What color is it?"))
    print(f"[LOCALISER '{nom}']", localiser(image, nom))