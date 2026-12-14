use rppal::pwm::{Channel, Polarity, Pwm};
use std::thread::sleep;
use std::time::Duration;

const PERIODE: Duration = Duration::from_millis(20); // 50 Hz

// 0° → 0,5 ms ; 180° → 2,4 ms (SG90)
fn impulsion_pour_angle(angle: u32) -> Duration {
    Duration::from_micros(500 + (angle as u64) * 1900 / 180)
}

fn main() {
    // Canal Pwm0 = GPIO18 sur le Pi 4
    let mut servo = Pwm::with_period(
        Channel::Pwm0,
        PERIODE,                 // période (comme ARR)
        impulsion_pour_angle(0), // impulsion de départ (comme CCR)
        Polarity::Normal,
        true, // activé tout de suite
    )
    .expect("PWM matériel indisponible : l'overlay est-il activé ?");

    for angle in [0, 25, 50, 25, 0] {
        println!("Angle : {}°", angle);
        servo
            .set_pulse_width(impulsion_pour_angle(angle))
            .expect("Erreur PWM");
        sleep(Duration::from_secs(1));
    }

    servo.disable().expect("Erreur à l'arrêt du PWM");
    println!("Terminé");
}
