"""Pixel's pre-written answers for the demo (no LLM)."""
import random

# (déclencheurs, réponses possibles) : une réponse est tirée au hasard
REPONSES = [
    (("how are you", "how you are", "how are u", "how do you feel"), [
        "I'm doing great, thanks for asking! My eyes are working perfectly today.",
        "I feel awesome. My camera is clean and my servo is ready to move!",
        "Pretty good! I've been watching your desk all day.",
    ]),
    (("your name", "who are you"), [
        "I'm Pixel, a little desk robot. My eyes are made of pixels!",
    ]),
    (("what can you do", "help"), [
        "I can follow your face, tell you what I see, and look at objects. "
        "Try saying: Pixel, what do you see?",
    ]),
    (("thank you", "thanks"), [
        "You're welcome!",
        "Anytime!",
    ]),
    (("hello", "good morning", "good evening"), [
        "Hello! Nice to see you.",
        "Hi there! I was waiting for you.",
    ]),
    (("goodbye", "bye", "good night"), [
        "Goodbye! I'll keep an eye on your desk.",
    ]),
]


def contient(commande: str, declencheur: str) -> bool:
    """Vrai si le déclencheur est dans la commande, en respectant les mots entiers."""
    if " " in declencheur:                  # expression de plusieurs mots
        return f" {declencheur} " in f" {commande} "
    return declencheur in commande.split()  # mot seul : doit être un mot entier


def reponse_ecrite(commande: str) -> str | None:
    """Renvoie une réponse écrite à l'avance, ou None si aucune ne correspond."""
    for declencheurs, reponses in REPONSES:
        if any(contient(commande, d) for d in declencheurs):
            return random.choice(reponses)
    return None


if __name__ == "__main__":
    for essai in ["how are you", "how you are today", "what's your name",
                  "thanks a lot", "this is a phone", "what do you see"]:
        print(f"{essai!r:25} → {reponse_ecrite(essai)}")