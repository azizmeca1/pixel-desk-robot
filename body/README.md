# Pixel — the body

Embedded side of **Pixel**, written in **Rust** on a Raspberry Pi 4.
It runs the real-time loop: camera, face tracking, servo and OLED eyes.
The AI brain (voice and vision, Python on a PC) lives in [`../brain`](../brain).
See the [main README](../README.md) for the full architecture.

## Features

- **Face tracking**: Pi Camera v2 → YuNet (OpenCV) → proportional controller with a dead zone → SG90 servo
- **Animated OLED eyes** (SSD1306): gaze, random blinks (sometimes double), surprised and happy expressions
- **Behaviour state machine**: `RECHERCHE` (search) → `TROUVE` (found!) → `SUIVI` (tracking) → `PERDU` (lost).
  When it loses you, it first looks toward the side where you left.
- **"Eyes first, head second"**: the pupils move instantly, then the head follows smoothly
- **Object gaze** on request from the brain: absolute target angle, rate-limited servo, back to your face after 10 s
- **HTTP server**: `/stream` (annotated MJPEG for a browser) and `/photo` (clean JPEG + `X-Servo-Angle` header)
- **MQTT orders**: `robot/etat`, `robot/regarder`, `robot/stop`
- **Concurrency**: camera loop, OLED task, HTTP server (one thread per client) and MQTT client
  run in separate threads, sharing data through `Arc<Mutex<…>>` and `mpsc` channels

## Hardware

| Part | Connection |
|---|---|
| Raspberry Pi 4 | — |
| Pi Camera v2 | CSI ribbon |
| SG90 servo | Signal on **GPIO18** (hardware PWM0), **separate 5 V supply**, common ground |
| SSD1306 OLED 128×64 | I2C (`/dev/i2c-1`) |

## Setup

System packages:
```bash
sudo apt install -y libopencv-dev clang libclang-dev rpicam-apps mosquitto mosquitto-clients
```

Enable I2C (`sudo raspi-config`) and hardware PWM: add `dtoverlay=pwm` to `/boot/firmware/config.txt`, then reboot.

MQTT broker, in `/etc/mosquitto/conf.d/listener.conf`:
```
listener 1883 0.0.0.0
allow_anonymous true
```
```bash
sudo systemctl restart mosquitto
```

### Face detection model (not included)
```bash
mkdir -p models
wget -P models https://github.com/opencv/opencv_zoo/raw/main/models/face_detection_yunet/face_detection_yunet_2023mar.onnx
```

## Run

```bash
cargo run --release
```
`suivi` is the default binary. The first build takes a while, because the `opencv` crate generates its bindings.

- Video stream: `http://<pi-ip>:8080/stream`
- Photo for the AI: `http://<pi-ip>:8080/photo`

Debug the MQTT link:
```bash
mosquitto_sub -h localhost -t "robot/#" -v
```

## MQTT messages

| Topic | Payload | Effect |
|---|---|---|
| `robot/etat` | `ecoute`, `reflechit`, `parle`, `repos` | `reflechit` freezes the servo while the brain analyses the photo |
| `robot/regarder` | angle in degrees, e.g. `23.40` | Pupils look at the object, the head turns toward it |
| `robot/stop` | (empty) | Back to face tracking |

## Code structure

| File | Role |
|---|---|
| `src/bin/suivi.rs` | Main program: camera loop, face tracking, state machine, object gaze |
| `src/yeux.rs` | OLED eyes task (expressions, blinking) |
| `src/serveur.rs` | HTTP server (`/stream`, `/photo`) |
| `src/mqtt.rs` | MQTT orders from the brain |
| `src/bin/servo_hw.rs` | Early test: hardware PWM servo sweep |
| `src/bin/test_photo.rs` | Early test: YuNet face detection on a photo |
| `src/bin/live.rs` | Early test: live face detection streamed to a browser |

Run an early test with `cargo run --bin <name>`.
