use opencv::{
    core::{Mat, Rect, Scalar, Vector},
    imgcodecs, imgproc,
    objdetect::FaceDetectorYN,
    prelude::*,
};
use std::time::Instant;

fn main() -> opencv::Result<()> {
    // 1. Charger la photo
    let image = imgcodecs::imread("photo.jpg", imgcodecs::IMREAD_COLOR)?;
    if image.cols() == 0 {
        panic!("photo.jpg introuvable");
    }
    let taille = image.size()?;
    println!("Image : {}x{}", taille.width, taille.height);

    // 2. Créer le détecteur YuNet
    let mut detecteur = FaceDetectorYN::create(
        "models/face_detection_yunet_2023mar.onnx", // modèle
        "",                                         // pas de fichier de config
        taille,                                     // taille des images à analyser
        0.8,  // seuil de confiance : on garde les visages sûrs à 80 % ou plus
        0.3,  // seuil NMS : fusionne les détections qui se chevauchent
        5000, // nombre max de candidats examinés
        0,    // backend : par défaut (CPU)
        0,    // cible : CPU
    )?;

    // 3. Détecter (en mesurant le temps)
    let mut visages = Mat::default();
    let debut = Instant::now();
    detecteur.detect(&image, &mut visages)?;
    println!("Détection en {} ms", debut.elapsed().as_millis());
    println!("Visages détectés : {}", visages.rows());

    // 4. Afficher et dessiner chaque visage
    let mut resultat = image.try_clone()?;
    for i in 0..visages.rows() {
        let x = *visages.at_2d::<f32>(i, 0)?;
        let y = *visages.at_2d::<f32>(i, 1)?;
        let l = *visages.at_2d::<f32>(i, 2)?;
        let h = *visages.at_2d::<f32>(i, 3)?;
        let score = *visages.at_2d::<f32>(i, 14)?;
        println!(
            "  Visage {} : x={:.0} y={:.0} largeur={:.0} hauteur={:.0} confiance={:.2}",
            i + 1,
            x,
            y,
            l,
            h,
            score
        );

        imgproc::rectangle(
            &mut resultat,
            Rect::new(x as i32, y as i32, l as i32, h as i32),
            Scalar::new(0.0, 255.0, 0.0, 0.0), // vert (en BGR)
            2,
            imgproc::LINE_8,
            0,
        )?;
    }

    // 5. Enregistrer l'image annotée
    imgcodecs::imwrite("resultat.jpg", &resultat, &Vector::<i32>::new())?;
    println!("Image enregistrée : resultat.jpg");
    Ok(())
}
