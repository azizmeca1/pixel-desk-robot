# Pixel — the body 🤖

Embedded side of **Pixel**, a desk robot written in **Rust** on a Raspberry Pi 4.
The AI brain (voice + vision, Python on PC) is here:
👉 [pixel-robot-brain](https://github.com/azizmeca1/pixel-robot-brain)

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
- Real-time face tracking: Pi Camera v2 → YuNet (OpenCV) → proportional controller → SG90 servo
- Animated OLED eyes (SSD1306): gaze, random blinks, surprised / happy expressions
- Behaviour state machine: **search → found! → tracking → lost** (remembers where you left)
- "Eyes first, head second": pupils move instantly, the head follows smoothly
- Object gaze on request from the brain (absolute target angle, rate-limited servo)
- HTTP server: `/stream` (annotated MJPEG) and `/photo` (raw JPEG + `X-Servo-Angle` header)
- MQTT control: `robot/etat`, `robot/regarder`, `robot/stop`
- Concurrency: camera loop, OLED task, HTTP server and MQTT client in separate threads
  (`Arc<Mutex<…>>`, `mpsc` channels)

## Hardware
- Raspberry Pi 4 + Pi Camera v2 (CSI)
- SG90 servo on **GPIO18** (hardware PWM0), separate 5 V supply, common ground
- SSD1306 OLED 128×64 on I2C (`/dev/i2c-1`)

## Setup

```bash
sudo apt install -y libopencv-dev clang libclang-dev rpicam-apps mosquitto mosquitto-clients
```
Enable I2C and hardware PWM (`dtoverlay=pwm` in `/boot/firmware/config.txt`).

MQTT broker, `/etc/mosquitto/conf.d/listener.conf`:
```
listener 1883 0.0.0.0
allow_anonymous true
```

### Download the face detection model (not included in this repo)
```bash
mkdir -p models
wget -P models https://github.com/opencv/opencv_zoo/raw/main/models/face_detection_yunet/face_detection_yunet_2023mar.onnx
```

## Run
```bash
cargo run --release --bin suivi
```
- Video stream: `http://<pi-ip>:8080/stream`
- Photo for the AI: `http://<pi-ip>:8080/photo`

## Code structure

| File | Role |
|---|---|
| `src/bin/suivi.rs` | Main loop: camera, face tracking, state machine, object gaze |
| `src/yeux.rs` | OLED eyes task (expressions, blinking) |
| `src/serveur.rs` | HTTP server (`/stream`, `/photo`) |
| `src/mqtt.rs` | MQTT orders from the brain |
| `src/bin/servo_hw.rs`, `src/bin/live.rs` | Earlier hardware tests (servo, camera) |