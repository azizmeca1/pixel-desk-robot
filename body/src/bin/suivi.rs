use face_track::mqtt::{self, Ordre};
use face_track::serveur::{self, Etagere, Partage};
use face_track::yeux::{tache_yeux, Commande, Expression};
use opencv::{
    core::{Mat, Point, Rect, Scalar, Size, Vector, CV_8UC1},
    imgcodecs, imgproc,
    objdetect::FaceDetectorYN,
    prelude::*,
};
use rppal::pwm::{Channel, Polarity, Pwm};
use std::error::Error;
use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

// --- Image ---
const LARGEUR: i32 = 640;
const HAUTEUR: i32 = 480;
const TAILLE_IMAGE: usize = (LARGEUR * HAUTEUR * 3 / 2) as usize;
const ECHELLE: f32 = 2.0; // détection en 320x240

// --- Servo ---
const PERIODE: Duration = Duration::from_millis(20);
const ANGLE_MIN: f32 = 0.0;
const ANGLE_MAX: f32 = 50.0;

// --- Suivi du visage ---
const ZONE_MORTE: f32 = 30.0;
const KP: f32 = 0.05;
const SENS: f32 = -1.0;

// --- Regard vers un objet ---
const GAIN_REGARD: f32 = 0.2;   // fraction de l'écart corrigée à chaque image
const PAS_MAX: f32 = 1.0;       // degrés max par image (≈ 20°/s à 20 images/s)
const PRECISION: f32 = 0.3;     // écart (°) en dessous duquel on considère la cible atteinte
const DUREE_OBJET: Duration = Duration::from_secs(10);

// --- Regard ---
const DEGREES_PAR_PIXEL: f32 = 62.0 / 640.0;
const DEMI_CHAMP: f32 = 31.0;
const DECALAGE_MAX: f32 = 14.0;
const SENS_YEUX: f32 = 1.0;

// --- Comportement ---
const TOLERANCE: Duration = Duration::from_millis(300);
const DUREE_PERDU: Duration = Duration::from_millis(1500);
const DUREE_SURPRIS: Duration = Duration::from_millis(500);
const DUREE_TROUVE: Duration = Duration::from_millis(1500);
const VITESSE_RECHERCHE: f32 = 0.5;

/// Les 4 états du suivi de visage.
#[derive(Debug, Clone, Copy)]
enum Etat {
    Suivi,
    Perdu { depuis: Instant },
    Recherche { sens_balayage: f32 },
    Trouve { depuis: Instant },
}

impl Etat {
    fn nom(&self) -> &'static str {
        match self {
            Etat::Suivi => "SUIVI",
            Etat::Perdu { .. } => "PERDU",
            Etat::Recherche { .. } => "RECHERCHE",
            Etat::Trouve { .. } => "TROUVE !",
        }
    }
}

/// Qui possède le servo : le visage OU un objet, jamais les deux.
#[derive(Debug, Clone, Copy)]
enum Cible {
    Visage,
    Objet { direction: f32, depuis: Instant }, // direction absolue de l'objet (repère du servo)
}

fn impulsion_pour_angle(angle: f32) -> Duration {
    Duration::from_micros((500.0 + angle * 1900.0 / 180.0) as u64)
}

fn pupille_pour(direction: f32) -> i32 {
    let mini = ANGLE_MIN - DEMI_CHAMP;
    let maxi = ANGLE_MAX + DEMI_CHAMP;
    let milieu = (mini + maxi) / 2.0;
    let demi_plage = (maxi - mini) / 2.0;
    let p = (direction - milieu) / demi_plage * DECALAGE_MAX * SENS_YEUX;
    (p.round() as i32).clamp(-(DECALAGE_MAX as i32), DECALAGE_MAX as i32)
}

fn main() -> Result<(), Box<dyn Error>> {
    // --- Tâche des yeux ---
    let (vers_yeux, reception_yeux) = mpsc::channel::<Commande>();
    thread::spawn(move || tache_yeux(reception_yeux));

    // --- Ordres du cerveau (MQTT) ---
    let (vers_boucle, ordres) = mpsc::channel::<Ordre>();
    mqtt::lancer(vers_boucle);

    // --- Servo ---
    let mut angle = (ANGLE_MIN + ANGLE_MAX) / 2.0;
    let servo = Pwm::with_period(
        Channel::Pwm0, PERIODE, impulsion_pour_angle(angle), Polarity::Normal, true,
    )?;

    // --- Mémoire du robot ---
    let mut etat = Etat::Recherche { sens_balayage: 1.0 };
    let mut cible = Cible::Visage;
    let mut fige = false;
    let mut dernier_vu = Instant::now();
    let mut derniere_erreur: f32 = 0.0;

    // --- Détecteur YuNet (320x240) ---
    let mut detecteur = FaceDetectorYN::create(
        "models/face_detection_yunet_2023mar.onnx", "",
        Size::new(LARGEUR / 2, HAUTEUR / 2),
        0.8, 0.3, 5000, 0, 0,
    )?;

    // --- Serveur web (dans son propre thread) ---
    let partage: Etagere = Arc::new(Mutex::new(Partage::default()));
    serveur::lancer("0.0.0.0:8080", Arc::clone(&partage))?;
    println!("Flux vidéo      : http://<adresse-du-pi>:8080/stream");
    println!("Photo pour l'IA : http://<adresse-du-pi>:8080/photo");

    // --- Caméra : démarrée une seule fois, tourne en permanence ---
    let mut camera = Command::new("rpicam-vid")
        .args([
            "-t", "0", "-n",
            "--mode", "1640:1232",
            "--width", "640", "--height", "480",
            "--framerate", "20",
            "--rotation", "180",
            "--codec", "yuv420",
            "-o", "-",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let mut flux_camera = camera.stdout.take().expect("Pas de sortie caméra");

    let mut octets = vec![0u8; TAILLE_IMAGE];
    let mut yuv = Mat::new_rows_cols_with_default(HAUTEUR * 3 / 2, LARGEUR, CV_8UC1, Scalar::all(0.0))?;
    let mut image = Mat::default();
    let mut petite = Mat::default();
    let mut visages = Mat::default();

    let vert = Scalar::new(0.0, 255.0, 0.0, 0.0);
    let jaune = Scalar::new(0.0, 255.0, 255.0, 0.0);
    let bleu = Scalar::new(255.0, 128.0, 0.0, 0.0);
    let rouge = Scalar::new(0.0, 0.0, 255.0, 0.0);
    let centre_image = LARGEUR as f32 / 2.0;

    loop {
        // 1. Lire une image
        if flux_camera.read_exact(&mut octets).is_err() {
            println!("Caméra arrêtée");
            break;
        }
        let debut = Instant::now();
        let maintenant = debut;

        // 2. YUV → BGR, copie brute pour l'IA, réduction
        yuv.data_bytes_mut()?.copy_from_slice(&octets);
        imgproc::cvt_color(&yuv, &mut image, imgproc::COLOR_YUV2BGR_I420, 0)?;
        let angle_photo = angle;
        let brute = image.try_clone()?;
        imgproc::resize(&image, &mut petite, Size::new(LARGEUR / 2, HAUTEUR / 2),
            0.0, 0.0, imgproc::INTER_LINEAR)?;

        // 3. Ordres reçus du cerveau (sans bloquer)
        while let Ok(ordre) = ordres.try_recv() {
            match ordre {
                Ordre::Etat(e) => {
                    fige = e == "reflechit";
                    println!("[cerveau] état : {e}");
                }
                Ordre::Regarder(direction) => {
                    cible = Cible::Objet { direction, depuis: maintenant };
                    fige = false; // on tourne tout de suite vers l'objet
                    let _ = vers_yeux.send(Commande::Expression(Expression::Neutre));
                    println!("[cerveau] regarder vers {direction:.1}°");
                }
                Ordre::Stop => {
                    cible = Cible::Visage;
                    etat = Etat::Recherche { sens_balayage: 1.0 };
                    println!("[cerveau] retour au visage");
                }
            }
        }

        // 4. Comportement
        if fige {
            // Pixel réfléchit : on ne bouge rien, la scène doit rester celle de la photo
        } else {
            match cible {
                // ===== MODE OBJET : le visage est ignoré =====
                Cible::Objet { direction, depuis } => {
                    // Les yeux regardent l'objet tout de suite...
                    let _ = vers_yeux.send(Commande::Regard(pupille_pour(direction)));

                    // ... et la tête tourne doucement vers lui (consigne absolue, vitesse limitée)
                    let consigne = direction.clamp(ANGLE_MIN, ANGLE_MAX);
                    let ecart = consigne - angle;
                    if ecart.abs() > PRECISION {
                        angle += (ecart * GAIN_REGARD).clamp(-PAS_MAX, PAS_MAX);
                        servo.set_pulse_width(impulsion_pour_angle(angle))?;
                    }

                    // Repère rouge : où se trouve l'objet dans l'image actuelle
                    let x_objet = centre_image + (direction - angle) / (DEGREES_PAR_PIXEL * SENS);
                    if (0.0..LARGEUR as f32).contains(&x_objet) {
                        let x = x_objet as i32;
                        imgproc::line(&mut image, Point::new(x, 0), Point::new(x, HAUTEUR),
                            rouge, 2, imgproc::LINE_8, 0)?;
                    }

                    // Fin du regard : retour au visage
                    if maintenant.duration_since(depuis) > DUREE_OBJET {
                        println!("Fin du regard sur l'objet : retour au visage");
                        cible = Cible::Visage;
                        etat = Etat::Recherche { sens_balayage: 1.0 };
                    }
                }

                // ===== MODE VISAGE (comme avant) =====
                Cible::Visage => {
                    detecteur.detect(&petite, &mut visages)?;

                    let mut meilleur: Option<(f32, f32, f32, f32, f32)> = None;
                    for i in 0..visages.rows() {
                        let x = *visages.at_2d::<f32>(i, 0)? * ECHELLE;
                        let y = *visages.at_2d::<f32>(i, 1)? * ECHELLE;
                        let l = *visages.at_2d::<f32>(i, 2)? * ECHELLE;
                        let h = *visages.at_2d::<f32>(i, 3)? * ECHELLE;
                        let score = *visages.at_2d::<f32>(i, 14)?;
                        let plus_sur = match meilleur {
                            None => true,
                            Some((_, _, _, _, s)) => score > s,
                        };
                        if plus_sur {
                            meilleur = Some((x, y, l, h, score));
                        }
                    }

                    match meilleur {
                        Some((x, y, l, h, score)) => {
                            dernier_vu = maintenant;
                            let centre_visage = x + l / 2.0;
                            let erreur = centre_visage - centre_image;
                            derniere_erreur = erreur;

                            if erreur.abs() > ZONE_MORTE {
                                angle = (angle + KP * erreur * SENS).clamp(ANGLE_MIN, ANGLE_MAX);
                                servo.set_pulse_width(impulsion_pour_angle(angle))?;
                            }

                            let direction = angle + erreur * DEGREES_PAR_PIXEL * SENS;
                            let _ = vers_yeux.send(Commande::Regard(pupille_pour(direction)));

                            match etat {
                                Etat::Recherche { .. } => {
                                    let _ = vers_yeux.send(Commande::Expression(Expression::Surpris));
                                    etat = Etat::Trouve { depuis: maintenant };
                                }
                                Etat::Perdu { .. } => {
                                    etat = Etat::Suivi;
                                }
                                Etat::Trouve { depuis } => {
                                    let ecoule = maintenant.duration_since(depuis);
                                    if ecoule > DUREE_TROUVE {
                                        let _ = vers_yeux.send(Commande::Expression(Expression::Neutre));
                                        etat = Etat::Suivi;
                                    } else if ecoule > DUREE_SURPRIS {
                                        let _ = vers_yeux.send(Commande::Expression(Expression::Content));
                                    }
                                }
                                Etat::Suivi => {}
                            }

                            imgproc::rectangle(&mut image, Rect::new(x as i32, y as i32, l as i32, h as i32),
                                vert, 2, imgproc::LINE_8, 0)?;
                            imgproc::circle(&mut image, Point::new(centre_visage as i32, (y + h / 2.0) as i32),
                                5, vert, -1, imgproc::LINE_8, 0)?;
                            imgproc::put_text(&mut image, &format!("{:.2}  erreur {:+.0} px", score, erreur),
                                Point::new(x as i32, y as i32 - 5), imgproc::FONT_HERSHEY_SIMPLEX, 0.5,
                                vert, 1, imgproc::LINE_8, false)?;
                        }

                        None => {
                            let absent = maintenant.duration_since(dernier_vu);
                            match etat {
                                Etat::Suivi | Etat::Trouve { .. } => {
                                    if absent > TOLERANCE {
                                        let _ = vers_yeux.send(Commande::Expression(Expression::Neutre));
                                        etat = Etat::Perdu { depuis: maintenant };
                                    }
                                }
                                Etat::Perdu { depuis } => {
                                    let cote = if derniere_erreur >= 0.0 { 1.0 } else { -1.0 };
                                    angle = (angle + cote * SENS * VITESSE_RECHERCHE).clamp(ANGLE_MIN, ANGLE_MAX);
                                    servo.set_pulse_width(impulsion_pour_angle(angle))?;
                                    let _ = vers_yeux.send(Commande::Regard(
                                        pupille_pour(angle + cote * SENS * DEMI_CHAMP),
                                    ));
                                    if maintenant.duration_since(depuis) > DUREE_PERDU {
                                        etat = Etat::Recherche { sens_balayage: cote * SENS };
                                    }
                                }
                                Etat::Recherche { sens_balayage } => {
                                    let mut s = sens_balayage;
                                    angle += s * VITESSE_RECHERCHE;
                                    if angle >= ANGLE_MAX {
                                        angle = ANGLE_MAX;
                                        s = -1.0;
                                    }
                                    if angle <= ANGLE_MIN {
                                        angle = ANGLE_MIN;
                                        s = 1.0;
                                    }
                                    servo.set_pulse_width(impulsion_pour_angle(angle))?;
                                    let _ = vers_yeux.send(Commande::Regard(pupille_pour(angle + s * 15.0)));
                                    etat = Etat::Recherche { sens_balayage: s };
                                }
                            }
                        }
                    }
                }
            }
        }

        // 5. Repères + mode affiché
        let c = centre_image as i32;
        let zm = ZONE_MORTE as i32;
        imgproc::line(&mut image, Point::new(c, 0), Point::new(c, HAUTEUR), jaune, 1, imgproc::LINE_8, 0)?;
        imgproc::line(&mut image, Point::new(c - zm, 0), Point::new(c - zm, HAUTEUR), bleu, 1, imgproc::LINE_8, 0)?;
        imgproc::line(&mut image, Point::new(c + zm, 0), Point::new(c + zm, HAUTEUR), bleu, 1, imgproc::LINE_8, 0)?;

        let mode = if fige {
            "REFLECHIT"
        } else if matches!(cible, Cible::Objet { .. }) {
            "OBJET"
        } else {
            etat.nom()
        };
        let ms = debut.elapsed().as_millis();
        imgproc::put_text(&mut image, &format!("{} ms   servo {:.1} deg   {}", ms, angle, mode),
            Point::new(10, 25), imgproc::FONT_HERSHEY_SIMPLEX, 0.6, jaune, 2, imgproc::LINE_8, false)?;

        // 6. Dépôt sur l'étagère partagée (lue par le serveur)
        let mut jpeg = Vector::<u8>::new();
        imgcodecs::imencode(".jpg", &image, &mut jpeg, &Vector::new())?;
        {
            let mut p = partage.lock().unwrap();
            p.brute = brute;
            p.annotee = jpeg.to_vec();
            p.angle = angle_photo;
            p.numero += 1;
        }
    }

    let _ = camera.kill();
    let _ = camera.wait();
    Ok(())
}