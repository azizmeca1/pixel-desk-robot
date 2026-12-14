# Pixel — an AI desk robot 🤖🧠

**Pixel** is a desk robot with animated OLED eyes and a camera on a servo.
It follows your face, understands voice commands, describes what it sees
and turns its head toward objects you name — all running **locally**.

> "Pixel, what do you see?" · "Pixel, look at the cup." · "Pixel, stop."

## Architecture

```
PC — brain (Python, GPU)                        Raspberry Pi 4 — body (Rust)
────────────────────────                        ────────────────────────────
Mic → Silero VAD → Whisper → "Pixel, ..."        Pi Camera → YuNet face tracking
      intent routing                            Servo SG90 + OLED eyes (SSD1306)
      Moondream 2B (describe / locate)  ◄─HTTP─ GET /photo (image + servo angle)
      Piper TTS → speaker               ─MQTT─► robot/etat, robot/regarder, robot/stop
```

- **Real-time loop on the Pi** (camera, face tracking, servo, eyes) — Rust, multithreaded
- **Heavy AI on the PC** (speech recognition, vision-language model, speech synthesis)
- Only short MQTT messages and one JPEG per question travel over Wi-Fi

## Repository structure

| Folder | Runs on | Language | Details |
|---|---|---|---|
| [`body/`](body) | Raspberry Pi 4 | Rust | Face tracking, state machine, OLED eyes, HTTP photo server, MQTT |
| [`brain/`](brain) | PC with NVIDIA GPU | Python | Wake word, VAD, Whisper, Moondream 2B, Piper TTS |

Each folder has its own README with setup instructions.
**AI models are not included** — download commands are given in each README.

## Quick start

1. **Pi** — start the body:
   ```bash
   cd body
   cargo run --release --bin suivi
   ```
2. **PC** — start the brain:
   ```bash
   cd brain
   source venv/bin/activate
   python pixel.py
   ```
3. Say **"Pixel, what do you see?"**

## Tech stack
Rust · OpenCV (YuNet) · rppal (hardware PWM) · embedded-graphics / SSD1306 · rumqttc ·
Python · PyTorch · Transformers · Whisper · Silero VAD · Moondream 2B · Piper TTS ·
MQTT (Mosquitto) · HTTP