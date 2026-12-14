//! Réception des ordres du cerveau (PC) via MQTT.
use rumqttc::{Client, Event, MqttOptions, Packet, QoS};
use std::sync::mpsc::Sender;
use std::thread;
use std::time::Duration;

/// Les ordres que la boucle caméra peut recevoir.
#[derive(Debug)]
pub enum Ordre {
    Etat(String),   // ecoute, reflechit, parle, repos
    Regarder(f32),  // angle absolu à viser (repère du servo, en degrés)
    Stop,           // revenir au visage
}

/// Lance la réception MQTT dans son propre thread.
pub fn lancer(vers_boucle: Sender<Ordre>) {
    let mut options = MqttOptions::new("pixel-corps", "localhost", 1883);
    options.set_keep_alive(Duration::from_secs(30));
    let (client, mut connexion) = Client::new(options, 10);

    thread::spawn(move || {
        for evenement in connexion.iter() {
            match evenement {
                Ok(Event::Incoming(Packet::ConnAck(_))) => {
                    println!("[mqtt] connecté au broker");
                    let _ = client.try_subscribe("robot/#", QoS::AtLeastOnce);
                }
                Ok(Event::Incoming(Packet::Publish(p))) => {
                    let texte = String::from_utf8_lossy(&p.payload).trim().to_string();
                    let ordre = match p.topic.as_str() {
                        "robot/etat" => Some(Ordre::Etat(texte)),
                        "robot/regarder" => texte.parse::<f32>().ok().map(Ordre::Regarder),
                        "robot/stop" => Some(Ordre::Stop),
                        _ => None,
                    };
                    if let Some(o) = ordre {
                        if vers_boucle.send(o).is_err() {
                            break;
                        }
                    }
                }
                Ok(_) => {}
                Err(e) => {
                    eprintln!("[mqtt] {e} : nouvelle tentative dans 1 s");
                    thread::sleep(Duration::from_secs(1));
                }
            }
        }
    });
}