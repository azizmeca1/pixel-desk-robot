//! Serveur HTTP du robot : /photo (image brute + angle) et /stream (vidéo annotée).
use opencv::{
    core::{Mat, Vector},
    imgcodecs,
    prelude::*,
};
use std::error::Error;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

/// Ce que la boucle caméra dépose pour le serveur.
#[derive(Default)]
pub struct Partage {
    pub brute: Mat,       // dernière image SANS dessins (pour l'IA)
    pub annotee: Vec<u8>, // dernière image AVEC dessins, déjà en JPEG (pour le navigateur)
    pub angle: f32,       // angle du servo au moment où l'image a été prise
    pub numero: u64,      // compteur d'images : le flux n'envoie que les nouvelles
}

/// La zone partagée entre threads.
pub type Etagere = Arc<Mutex<Partage>>;

/// Lance le serveur dans son propre thread et rend la main tout de suite.
pub fn lancer(adresse: &str, partage: Etagere) -> std::io::Result<()> {
    let serveur = TcpListener::bind(adresse)?;
    thread::spawn(move || {
        for connexion in serveur.incoming() {
            let Ok(client) = connexion else { continue };
            let partage = Arc::clone(&partage);
            // un thread par client : /photo répond même si un navigateur regarde le flux
            thread::spawn(move || {
                if let Err(e) = servir(client, partage) {
                    eprintln!("[serveur] client terminé : {e}");
                }
            });
        }
    });
    Ok(())
}

fn servir(mut client: TcpStream, partage: Etagere) -> Result<(), Box<dyn Error>> {
    let mut requete = [0u8; 1024];
    let n = client.read(&mut requete)?;
    let texte = String::from_utf8_lossy(&requete[..n]);
    if texte.starts_with("GET /photo") {
        envoyer_photo(&mut client, &partage)
    } else {
        envoyer_flux(&mut client, &partage)
    }
}

fn envoyer_photo(client: &mut TcpStream, partage: &Etagere) -> Result<(), Box<dyn Error>> {
    // On copie vite l'image et l'angle, puis on relâche le verrou avant d'encoder
    let (image, angle) = {
        let p = partage.lock().unwrap();
        (p.brute.try_clone()?, p.angle)
    };
    let mut jpeg = Vector::<u8>::new();
    imgcodecs::imencode(".jpg", &image, &mut jpeg, &Vector::new())?;
    let entete = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\n\
         X-Servo-Angle: {:.2}\r\nConnection: close\r\n\r\n",
        jpeg.len(),
        angle
    );
    client.write_all(entete.as_bytes())?;
    client.write_all(jpeg.as_slice())?;
    Ok(())
}

fn envoyer_flux(client: &mut TcpStream, partage: &Etagere) -> Result<(), Box<dyn Error>> {
    client.write_all(
        b"HTTP/1.1 200 OK\r\nContent-Type: multipart/x-mixed-replace; boundary=image\r\n\r\n",
    )?;
    let mut dernier = 0;
    loop {
        let jpeg = {
            let p = partage.lock().unwrap();
            if p.numero == dernier {
                None
            } else {
                dernier = p.numero;
                Some(p.annotee.clone())
            }
        };
        match jpeg {
            Some(j) => {
                let entete = format!(
                    "--image\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\n\r\n",
                    j.len()
                );
                client.write_all(entete.as_bytes())?;
                client.write_all(&j)?;
                client.write_all(b"\r\n")?;
            }
            None => thread::sleep(Duration::from_millis(10)),
        }
    }
}
