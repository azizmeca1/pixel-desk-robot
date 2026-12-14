use embedded_graphics::{
    pixelcolor::BinaryColor,
    prelude::*,
    primitives::{Circle, PrimitiveStyle, Rectangle},
};
use linux_embedded_hal::I2cdev;
use ssd1306::{I2CDisplayInterface, Ssd1306, prelude::*};
use std::sync::mpsc::Receiver;
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Les expressions que les yeux savent afficher.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Expression {
    Neutre,
    Surpris,
    Content,
}

/// Les ordres envoyés par la détection à la tâche des yeux.
#[derive(Debug)]
pub enum Commande {
    Regard(i32),            // décalage horizontal des pupilles (-14 à +14)
    Expression(Expression), // changer d'expression
}

/// Petit générateur de nombres pseudo-aléatoires (xorshift), comme sur microcontrôleur.
struct Alea(u32);

impl Alea {
    fn nouveau() -> Self {
        let graine = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(12345);
        Alea(graine | 1) // jamais zéro, sinon xorshift resterait bloqué à 0
    }

    fn suivant(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }

    /// Nombre entre min (inclus) et max (exclu).
    fn entre(&mut self, min: u32, max: u32) -> u32 {
        min + self.suivant() % (max - min)
    }
}

/// Dessine une expression sur n'importe quel écran noir et blanc.
fn dessiner<D: DrawTarget<Color = BinaryColor>>(
    ecran: &mut D,
    expression: Expression,
    regard: i32,
    ferme: bool,
) {
    let blanc = PrimitiveStyle::with_fill(BinaryColor::On);
    let noir = PrimitiveStyle::with_fill(BinaryColor::Off);
    let _ = ecran.clear(BinaryColor::Off);

    // Paupières fermées (pendant un clignement)
    if ferme {
        for x in [20, 68] {
            let _ = Rectangle::new(Point::new(x, 30), Size::new(40, 4))
                .into_styled(blanc)
                .draw(ecran);
        }
        return;
    }

    match expression {
        Expression::Neutre => {
            for x in [20, 68] {
                let _ = Circle::new(Point::new(x, 12), 40)
                    .into_styled(blanc)
                    .draw(ecran);
                let _ = Circle::new(Point::new(x + 14 + regard, 26), 12)
                    .into_styled(noir)
                    .draw(ecran);
            }
        }
        Expression::Surpris => {
            for x in [10, 68] {
                let _ = Circle::new(Point::new(x, 7), 50)
                    .into_styled(blanc)
                    .draw(ecran);
                let _ = Circle::new(Point::new(x + 21 + regard / 2, 28), 8)
                    .into_styled(noir)
                    .draw(ecran);
            }
        }
        Expression::Content => {
            for x in [20, 68] {
                let _ = Circle::new(Point::new(x, 12), 40)
                    .into_styled(blanc)
                    .draw(ecran);
                let _ = Circle::new(Point::new(x, 24), 40)
                    .into_styled(noir)
                    .draw(ecran);
            }
        }
    }
}

/// Tâche des yeux : reçoit des commandes, gère seule le clignement.
pub fn tache_yeux(reception: Receiver<Commande>) {
    let i2c = I2cdev::new("/dev/i2c-1").expect("Impossible d'ouvrir /dev/i2c-1");
    let interface = I2CDisplayInterface::new(i2c);
    let mut display = Ssd1306::new(interface, DisplaySize128x64, DisplayRotation::Rotate0)
        .into_buffered_graphics_mode();
    display.init().expect("Échec de l'initialisation de l'OLED");

    let mut alea = Alea::nouveau();
    let mut expression = Expression::Neutre;
    let mut regard = 0;
    let mut a_redessiner = true;
    let mut prochain_clignement =
        Instant::now() + Duration::from_millis(alea.entre(2000, 6000) as u64);

    loop {
        // 1. Lire tous les ordres en attente
        while let Ok(commande) = reception.try_recv() {
            match commande {
                Commande::Regard(r) => {
                    if r != regard {
                        regard = r;
                        a_redessiner = true;
                    }
                }
                Commande::Expression(e) => {
                    if e != expression {
                        expression = e;
                        a_redessiner = true;
                    }
                }
            }
        }

        // 2. Clignement aléatoire (seulement en expression neutre)
        if Instant::now() >= prochain_clignement {
            if expression == Expression::Neutre {
                // 1 fois sur 5 : double clignement
                let fois = if alea.entre(0, 5) == 0 { 2 } else { 1 };
                for _ in 0..fois {
                    dessiner(&mut display, expression, regard, true);
                    let _ = display.flush();
                    sleep(Duration::from_millis(120));
                    dessiner(&mut display, expression, regard, false);
                    let _ = display.flush();
                    sleep(Duration::from_millis(150));
                }
            }
            prochain_clignement =
                Instant::now() + Duration::from_millis(alea.entre(2000, 6000) as u64);
        }

        // 3. Redessiner si quelque chose a changé
        if a_redessiner {
            dessiner(&mut display, expression, regard, false);
            if let Err(e) = display.flush() {
                eprintln!("Erreur OLED : {:?}", e);
            }
            a_redessiner = false;
        }

        sleep(Duration::from_millis(20));
    }
}
