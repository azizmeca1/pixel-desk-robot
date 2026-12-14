# Pixel — the brain 🧠

Voice + vision AI for **Pixel**, a desk robot with OLED eyes and a camera on a servo.
This repository runs on the **PC** (GPU). The robot body (Raspberry Pi, Rust) is here:
👉 [pixel-robot-body](https://github.com/azizmeca1/pixel-robot-body)

## Architecture

```
PC (brain, Python)                              Raspberry Pi 4 (body, Rust)
──────────────────                              ───────────────────────────
Mic → Silero VAD → Whisper → "Pixel, ..."        Pi Camera → YuNet face tracking
      intent routing                            Servo SG90 + OLED eyes
      Moondream 2B (describe / locate)  ◄─HTTP─ GET /photo (image + servo angle)
      Piper TTS → speaker               ─MQTT─► robot/etat, robot/regarder, robot/stop
```

## Features
- Wake word **"Pixel"** (Whisper + keyword), voice activity detection (Silero VAD)
- **"Pixel, what do you see?"** → scene description (Moondream 2B)
- **"Pixel, look at the cup"** → object localisation, the head turns to the object,
  then a second photo checks and corrects the aim (closed loop)
- Pre-written answers for small talk, offline text-to-speech (Piper)
- 100 % local: no cloud API, runs on a laptop GPU

## Setup

Requirements: Ubuntu, NVIDIA GPU (tested on RTX 4060 Laptop, 8 GB), Python 3.10+.

```bash
sudo apt install -y libportaudio2
python3 -m venv venv
source venv/bin/activate
pip install -r requirements.txt
```

### Download the models (not included in this repo)

**Moondream 2B** (≈ 3.9 GB):
```bash
hf download vikhyatk/moondream2 --revision 2025-06-21 --include "*.py" "*.json" "*.txt" --local-dir moondream2
wget -c -O moondream2/model.safetensors \
  "https://huggingface.co/vikhyatk/moondream2/resolve/2025-06-21/model.safetensors"
```

**Piper voice**:
```bash
python3 -m piper.download_voices en_GB-alan-medium
```

**Whisper** (`openai/whisper-small.en`) and **Silero VAD** download automatically on first run.

## Run

1. Start the robot body on the Raspberry Pi (see the other repository).
2. Set the Pi address in `pixel.py` (`URL_PHOTO`) and `corps.py` (`BROKER`).
3. Run:
```bash
python pixel.py
```

## Voice commands

| Say | Pixel does |
|---|---|
| "Pixel, what do you see?" | Describes the scene |
| "Pixel, is there a cup?" | Answers about the image |
| "Pixel, look at the phone" | Turns its head to the phone |
| "Pixel, stop" | Looks back at you |
| "Pixel, how are you?" | Pre-written answer |

## Files

| File | Role |
|---|---|
| `pixel.py` | Main loop: listen → understand → act → answer |
| `oreilles.py` | VAD + Whisper + wake word |
| `yeux_ia.py` | Moondream: describe, answer, locate |
| `voix.py` | Piper text-to-speech |
| `corps.py` | MQTT link to the robot body |
| `reponses.py` | Pre-written demo answers |