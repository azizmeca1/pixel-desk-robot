# Pixel — an AI desk robot

**Pixel** is a desk robot with animated OLED eyes and a camera on a servo.
It follows your face, understands voice commands, describes what it sees
and turns its head toward objects you name — everything runs **locally**, no cloud API.

> "Pixel, what do you see?" · "Pixel, look at the cup." · "Pixel, stop."

## How it works

```
PC — brain (Python, GPU)                         Raspberry Pi 4 — body (Rust)
────────────────────────                         ────────────────────────────
Mic → Silero VAD → Whisper → "Pixel, ..."         Pi Camera → YuNet face tracking
      intent routing                             SG90 servo + OLED eyes (SSD1306)
      Moondream 2B (describe / locate)   ◄─HTTP─ GET /photo  (JPEG + servo angle)
      Piper TTS → speaker                ─MQTT─► robot/etat · robot/regarder · robot/stop
```

The work is split by timing constraints:

- **The Pi handles the real-time loop** (camera → face detection → servo → eyes, ~20 frames/s).
  It never waits for the network, so tracking stays smooth.
- **The PC handles the heavy AI** (speech recognition, vision-language model, speech synthesis)
  on its GPU.
- **Little data crosses the Wi-Fi link**: short MQTT messages, plus one JPEG per question.

### A conversation, step by step

1. You say **"Pixel, look at the phone"**. The VAD detects your voice and the eyes open wide (`ecoute`).
2. You stop talking. The robot **freezes** (`reflechit`) so the scene matches the photo it is about to send.
3. The PC gets `/photo` and the servo angle. Whisper transcribes, and Moondream finds the phone.
4. The PC computes the **absolute angle** to aim at and sends it over MQTT (`robot/regarder`).
5. The pupils jump to the phone and the head follows smoothly (rate-limited servo).
6. The PC takes a second photo, **checks** that the phone is centred and corrects once (closed loop).
7. Pixel says *"I see the phone, on my left."* After 10 s it goes back to tracking your face.

## Repository structure

```
pixel-desk-robot/
├── body/    Rust · Raspberry Pi 4 — face tracking, state machine, OLED eyes, HTTP, MQTT
└── brain/   Python · PC + NVIDIA GPU — wake word, VAD, Whisper, Moondream 2B, Piper TTS
```

| Folder | Runs on | Details |
|---|---|---|
| [`body/`](body) | Raspberry Pi 4 | [body/README.md](body/README.md) |
| [`brain/`](brain) | PC with NVIDIA GPU | [brain/README.md](brain/README.md) |

**AI models are not included.** Each README gives the download commands.

## Quick start

1. **Pi**: start the body.
   ```bash
   cd body
   cargo run --release
   ```
2. **PC**: start the brain, giving the Pi address.
   ```bash
   cd brain
   source venv/bin/activate
   PIXEL_PI_HOST=<pi-ip> python pixel.py
   ```
3. Wait for *"Hello, I'm Pixel. I'm ready."*, then say **"Pixel, what do you see?"**

## Voice commands

| Say | Pixel does |
|---|---|
| "Pixel, what do you see?" | Describes the scene |
| "Pixel, is there a cup?" | Answers a question about the image |
| "Pixel, look at the phone" | Turns its head toward the phone |
| "Pixel, stop" / "Pixel, look at me" | Goes back to following your face |
| "Pixel, how are you?" | Pre-written small-talk answer |

Sentences that don't start with **"Pixel"** are ignored.

## Tech stack

**Body**: Rust · OpenCV (YuNet) · rppal (hardware PWM) · embedded-graphics / ssd1306 · rumqttc ·
threads with `Arc<Mutex<…>>` and `mpsc` channels

**Brain**: Python · PyTorch · Transformers · Whisper · Silero VAD · Moondream 2B · Piper TTS · paho-mqtt

**Link**: MQTT (Mosquitto) · HTTP
