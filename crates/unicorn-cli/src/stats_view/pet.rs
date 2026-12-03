//! La mascota: el unicornio en pixel art (medio bloque `▀` en 24 bits), sus cuadros y la
//! secuencia de la animación.

/// El unicornio (`assets/unicorn.pet.png` llevado a 28×26 píxeles). Cada letra es un color de
/// [`color`]; espacio = transparente; `#` = ojo.
const SPRITE: [&str; 26] = [
    "       f                    ",
    "   aa  gf   aa              ",
    "  aaea gf  aaea             ",
    "  aaea ff  aeea             ",
    "  ajjjjgffjaeea             ",
    "  jjlllgffkkeea             ",
    " jjhhhkjffkkada             ",
    " jhhhhkkkkkaaanm            ",
    " hhhiiaaaaaabnmmf           ",
    " hhiaaaaaaaabnmmf           ",
    "   ba#aaa#aabnmffd    dddd  ",
    " aaaaaaaaaaabnmffd   dddddd ",
    "aaaaaaaaaaaaacnffd  ddffffdd",
    "apapaaaaaaaaccffdd  dffffffd",
    "aaaaaaaaaaacccfddcaacfhhhffd",
    " aaaaaaaaaccaafddaaaachhhhfd",
    "  aaaaaacccaaacddaaaaakjhhfd",
    "    ccccaaaaaacddaaaaaajjhf ",
    "    bbbbaaaaaaaccaaaaaajjhf ",
    "    baaaaaaaaaaaaaaaaaajjh  ",
    "    baaaaaaaaaaaaaaaaaajj   ",
    "    bbaaaaaaaaaaaaaaaac     ",
    "     bbbcaaacaaaacaaab      ",
    "     abbcaaacbbbbcaaa       ",
    "     aab aaa bbbb aaa       ",
    "     oo  ooo   oo ooo       ",
];
pub(super) const SPRITE_WIDTH: usize = 28;
/// Filas del cuerpo que bajan un píxel al "respirar" (las patas, desde la 22, quedan quietas).
const BREATH_ROWS: usize = 22;

/// Color de cada letra del sprite; `None` = transparente.
fn color(c: u8) -> Option<(u8, u8, u8)> {
    Some(match c {
        b'a' => (251, 228, 208), // crema
        b'b' => (229, 191, 162), // sombra
        b'c' => (204, 160, 136), // sombra oscura
        b'd' => (248, 84, 154),  // rosa
        b'e' => (248, 130, 178), // rosa claro
        b'f' => (248, 216, 64),  // amarillo
        b'g' => (240, 160, 48),  // naranja
        b'h' => (48, 192, 248),  // celeste
        b'i' => (32, 140, 200),  // azul
        b'j' => (152, 64, 224),  // violeta
        b'k' => (120, 40, 160),  // violeta oscuro
        b'l' => (208, 112, 248), // violeta claro
        b'm' => (112, 224, 192), // verde agua
        b'n' => (58, 168, 144),  // verde agua oscuro
        b'o' => (144, 64, 64),   // pezuñas
        b'p' => (160, 96, 96),   // nariz
        b'#' => (20, 20, 32),    // ojo
        _ => return None,
    })
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Frame {
    Still,
    Breath,
    Blink,
}

/// La animación (~2,5 s): pausa en ms antes de cada cuadro. Termina en el cuadro quieto.
pub(super) const ANIMATION: [(u64, Frame); 6] = [
    (400, Frame::Breath),
    (450, Frame::Still),
    (450, Frame::Blink),
    (160, Frame::Still),
    (350, Frame::Breath),
    (450, Frame::Still),
];

/// Los píxeles de un cuadro: una fila por línea del sprite.
fn frame_rows(frame: Frame) -> Vec<Vec<u8>> {
    let mut rows: Vec<Vec<u8>> = SPRITE.iter().map(|r| r.as_bytes().to_vec()).collect();
    match frame {
        Frame::Still => {}
        Frame::Blink => {
            // los ojos toman el color de la cara
            for c in rows.iter_mut().flatten().filter(|c| **c == b'#') {
                *c = b'c';
            }
        }
        Frame::Breath => {
            // el cuerpo baja un píxel y se compacta sobre las patas
            rows[..BREATH_ROWS].rotate_right(1);
            rows[0] = vec![b' '; SPRITE_WIDTH];
        }
    }
    rows
}

/// El sprite en medios bloques: cada línea son 2 filas de píxeles (letra = arriba, fondo = abajo).
pub(super) fn sprite_lines(frame: Frame) -> Vec<String> {
    let rows = frame_rows(frame);
    rows.chunks(2)
        .map(|pair| {
            let mut line = String::new();
            for x in 0..SPRITE_WIDTH {
                let top = color(pair[0][x]);
                let bottom = pair.get(1).and_then(|r| color(r[x]));
                match (top, bottom) {
                    (None, None) => line.push_str("\x1b[0m "),
                    (Some((r, g, b)), None) => {
                        line.push_str(&format!("\x1b[0m\x1b[38;2;{r};{g};{b}m▀"));
                    }
                    (None, Some((r, g, b))) => {
                        line.push_str(&format!("\x1b[0m\x1b[38;2;{r};{g};{b}m▄"));
                    }
                    (Some((r, g, b)), Some((r2, g2, b2))) => {
                        line.push_str(&format!("\x1b[38;2;{r};{g};{b}m\x1b[48;2;{r2};{g2};{b2}m▀"))
                    }
                }
            }
            line.push_str("\x1b[0m");
            line
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_frame_keeps_the_sprite_size_and_known_colors() {
        for (_, f) in ANIMATION {
            let rows = frame_rows(f);
            assert_eq!(rows.len(), SPRITE.len());
            assert!(rows.iter().all(|r| r.len() == SPRITE_WIDTH));
            assert!(
                rows.iter()
                    .flatten()
                    .all(|&c| c == b' ' || color(c).is_some())
            );
            assert_eq!(sprite_lines(f).len(), SPRITE.len() / 2);
        }
        assert_eq!(ANIMATION.last().map(|a| a.1), Some(Frame::Still));
    }

    #[test]
    fn blinking_only_closes_the_eyes() {
        let (still, blink) = (frame_rows(Frame::Still), frame_rows(Frame::Blink));
        let changed: Vec<(u8, u8)> = still
            .iter()
            .flatten()
            .zip(blink.iter().flatten())
            .filter(|(a, b)| a != b)
            .map(|(a, b)| (*a, *b))
            .collect();
        assert!(!changed.is_empty());
        assert!(changed.iter().all(|&c| c == (b'#', b'c')), "{changed:?}");
    }

    #[test]
    fn breathing_lowers_the_body_and_keeps_the_legs() {
        let (still, breath) = (frame_rows(Frame::Still), frame_rows(Frame::Breath));
        assert_eq!(breath[0], vec![b' '; SPRITE_WIDTH]);
        assert_eq!(breath[1..BREATH_ROWS], still[..BREATH_ROWS - 1]);
        assert_eq!(breath[BREATH_ROWS..], still[BREATH_ROWS..]);
    }
}
