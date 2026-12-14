use opencv::{
    core::{CV_8UC1, Mat, Point, Rect, Scalar, Size, Vector},
    imgcodecs, imgproc,
    objdetect::FaceDetectorYN,
    prelude::*,
};
use std::error::Error;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::{Command, Stdio};
use std::time::Instant;

const LARGEUR: i32 = 640;
const HAUTEUR: i32 = 480;
// Une image YUV420 = 1 octet par pixel (luminosité) + 0,5 octet par pixel (couleur)
const TAILLE_IMAGE: usize = (LARGEUR * HAUTEUR * 3 / 2) as usize;
const ECHELLE: f32 = 2.0; // l'image de détection est 2 fois plus petite (320x240)

fn main() -> Result<(), Box<dyn Error>> {
    // --- Détecteur YuNet, prévu pour des images 320x240 ---
    let mut detecteur = FaceDetectorYN::create(
        "models/face_detection_yunet_2023mar.onnx",
        "",
        Size::new(LARGEUR / 2, HAUTEUR / 2),
        0.8,
        0.3,
        5000,
        0,
        0,
    )?;

    // --- Serveur web ---
    let serveur = TcpListener::bind("0.0.0.0:8080")?;
    println!("Ouvre http://<adresse-du-pi>:8080 dans le navigateur du PC");

    for connexion in serveur.incoming() {
        let mut client = connexion?;
        println!("Navigateur connecté");

        // Lire la requête du navigateur (on ignore son contenu)
        let mut requete = [0u8; 1024];
        let _ = client.read(&mut requete);

        // Réponse : « je vais t'envoyer une suite d'images JPEG »
        client.write_all(
            b"HTTP/1.1 200 OK\r\nContent-Type: multipart/x-mixed-replace; boundary=image\r\n\r\n",
        )?;

        // --- Démarrer la caméra : images brutes YUV420 envoyées sur stdout ---
        let mut camera = Command::new("rpicam-vid")
            .args([
                "-t",
                "0",
                "-n",
                "--mode",
                "1640:1232",
                "--width",
                "640",
                "--height",
                "480",
                "--framerate",
                "20",
                "--rotation",
                "180",
                "--codec",
                "yuv420",
                "-o",
                "-",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let mut flux_camera = camera.stdout.take().expect("Pas de sortie caméra");

        let mut octets = vec![0u8; TAILLE_IMAGE];
        let mut yuv =
            Mat::new_rows_cols_with_default(HAUTEUR * 3 / 2, LARGEUR, CV_8UC1, Scalar::all(0.0))?;
        let mut image = Mat::default();
        let mut petite = Mat::default();
        let mut visages = Mat::default();
        let mut numero: u64 = 0;

        loop {
            let debut = Instant::now();

            // 1. Lire exactement une image depuis la caméra
            if flux_camera.read_exact(&mut octets).is_err() {
                println!("Caméra arrêtée");
                break;
            }

            // 2. Convertir YUV420 → BGR (le format d'OpenCV)
            yuv.data_bytes_mut()?.copy_from_slice(&octets);
            imgproc::cvt_color(&yuv, &mut image, imgproc::COLOR_YUV2BGR_I420, 0)?;

            // 3. Réduire l'image puis détecter (4 fois moins de pixels)
            imgproc::resize(
                &image,
                &mut petite,
                Size::new(LARGEUR / 2, HAUTEUR / 2),
                0.0,
                0.0,
                imgproc::INTER_LINEAR,
            )?;
            detecteur.detect(&petite, &mut visages)?;

            // 4. Dessiner un rectangle vert + le score pour chaque visage
            //    (coordonnées multipliées par 2 pour revenir en 640x480)
            for i in 0..visages.rows() {
                let x = (*visages.at_2d::<f32>(i, 0)? * ECHELLE) as i32;
                let y = (*visages.at_2d::<f32>(i, 1)? * ECHELLE) as i32;
                let l = (*visages.at_2d::<f32>(i, 2)? * ECHELLE) as i32;
                let h = (*visages.at_2d::<f32>(i, 3)? * ECHELLE) as i32;
                let score = *visages.at_2d::<f32>(i, 14)?;

                imgproc::rectangle(
                    &mut image,
                    Rect::new(x, y, l, h),
                    Scalar::new(0.0, 255.0, 0.0, 0.0),
                    2,
                    imgproc::LINE_8,
                    0,
                )?;
                imgproc::put_text(
                    &mut image,
                    &format!("{:.2}", score),
                    Point::new(x, y - 5),
                    imgproc::FONT_HERSHEY_SIMPLEX,
                    0.6,
                    Scalar::new(0.0, 255.0, 0.0, 0.0),
                    2,
                    imgproc::LINE_8,
                    false,
                )?;
            }

            // 5. Afficher le temps de traitement sur l'image
            let ms = debut.elapsed().as_millis().max(1);
            imgproc::put_text(
                &mut image,
                &format!("{} ms  ({} img/s)", ms, 1000 / ms),
                Point::new(10, 25),
                imgproc::FONT_HERSHEY_SIMPLEX,
                0.7,
                Scalar::new(0.0, 255.0, 255.0, 0.0),
                2,
                imgproc::LINE_8,
                false,
            )?;

            // 6. Encoder en JPEG et envoyer au navigateur
            let mut jpeg = Vector::<u8>::new();
            imgcodecs::imencode(".jpg", &image, &mut jpeg, &Vector::new())?;
            let entete = format!(
                "--image\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\n\r\n",
                jpeg.len()
            );
            let envoi = client
                .write_all(entete.as_bytes())
                .and_then(|_| client.write_all(jpeg.as_slice()))
                .and_then(|_| client.write_all(b"\r\n"));
            if envoi.is_err() {
                println!("Navigateur déconnecté");
                break;
            }

            numero += 1;
            if numero % 30 == 0 {
                println!("Image {} : {} visage(s), {} ms", numero, visages.rows(), ms);
            }
        }

        // Arrêter la caméra avant d'attendre un nouveau navigateur
        let _ = camera.kill();
        let _ = camera.wait();
    }
    Ok(())
}
