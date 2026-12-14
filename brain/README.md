# Pixel — the brain

Voice and vision AI for **Pixel**, running on a **PC with an NVIDIA GPU**.
The robot body (Raspberry Pi, Rust) lives in [`../body`](../body).
See the [main README](../README.md) for the full architecture.

## Features

- Wake word **"Pixel"** (Whisper + keyword in the first three words)
- Voice activity detection with **Silero VAD**: listens until you stop talking, ignores background noise
- **"Pixel, what do you see?"**: scene description with **Moondream 2B**
- **"Pixel, look at the cup"**: object localisation. The head turns to the object, then a second photo
  checks and corrects the aim (closed loop, with Moondream as the sensor)
- Pre-written answers for small talk, offline text-to-speech with **Piper**
- 100 % local: no cloud API

## Setup

Tested on Ubuntu 22.04, RTX 4060 Laptop (8 GB), Python 3.10.

```bash
sudo apt install -y libportaudio2
python3 -m venv venv
source venv/bin/activate
pip install -r requirements.txt
```

### Models (not included)

**Moondream 2B** (≈ 3.9 GB):
```bash
hf download vikhyatk/moondream2 --revision 2025-06-21 --include "*.py" "*.json" "*.txt" --local-dir moondream2
wget -c -O moondream2/model.safetensors \
  "https://huggingface.co/vikhyatk/moondream2/resolve/2025-06-21/model.safetensors"
```
`wget -c` resumes the download if it is interrupted.

**Piper voice**:
```bash
python3 -m piper.download_voices en_GB-alan-medium
```

**Whisper** (`openai/whisper-small.en`) and **Silero VAD** download automatically on first run.

## Run

Start the body on the Raspberry Pi first, then:
```bash
PIXEL_PI_HOST=<pi-ip> python pixel.py
```
Without `PIXEL_PI_HOST`, the default address from `config.py` is used.

Each module can also be tested on its own:
```bash
python oreilles.py                  # VAD + Whisper + wake word
python voix.py                      # text-to-speech
python yeux_ia.py photo.jpg cup     # Moondream on a local image
python reponses.py                  # pre-written answers
```

## Files

| File | Role |
|---|---|
| `pixel.py` | Main loop: listen → understand → act → answer |
| `oreilles.py` | Ears: Silero VAD, Whisper, wake word |
| `yeux_ia.py` | Visual brain: Moondream (describe, answer, locate) |
| `voix.py` | Voice: Piper text-to-speech |
| `corps.py` | MQTT link to the body (`etat`, `regarder`, `stop`) |
| `reponses.py` | Pre-written demo answers |
| `config.py` | Pi address and ports |

## Notes

- `transformers` is pinned below 5: Moondream's remote code is not compatible with version 5.
- `yeux_ia.py` copies Moondream's `.py` files into the Transformers module cache before loading.
  This works around nested relative imports not being copied when loading from a local folder.
