//! Navegación espacial pura: dado un conjunto de rectángulos y una dirección, elige el
//! vecino. Sin GPUI, para poder probarla (HU-11).

/// Dirección en que se mueve el foco.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    /// Arriba.
    Up,
    /// Abajo.
    Down,
    /// Izquierda.
    Left,
    /// Derecha.
    Right,
}

/// Rectángulo de un elemento en la ventana, en píxeles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    /// Borde izquierdo.
    pub x: f32,
    /// Borde superior.
    pub y: f32,
    /// Ancho.
    pub w: f32,
    /// Alto.
    pub h: f32,
}

impl Rect {
    fn center(self) -> (f32, f32) {
        (self.x + self.w / 2., self.y + self.h / 2.)
    }
}

/// Peso del desvío lateral frente a la distancia en la dirección del movimiento: con 2, un
/// vecino en la misma columna le gana a uno de otra columna que está una fila más cerca.
const CROSS_WEIGHT: f32 = 2.;
/// Diferencia de puntuación, en píxeles, que solo es redondeo.
const TIE: f32 = 0.1;

/// Los rangos de `a` y `b` se solapan en el eje horizontal (`x`) o en el vertical.
fn overlaps(a: Rect, b: Rect, horizontal: bool) -> bool {
    if horizontal {
        a.x < b.x + b.w && b.x < a.x + a.w
    } else {
        a.y < b.y + b.h && b.y < a.y + a.h
    }
}

/// Vecino de `from` en la dirección `dir`, o `None` si no hay ninguno más allá: en el borde
/// el foco se queda donde está, no salta al principio. Un elemento enfrente (que comparte
/// columna o fila con el origen) gana a uno en diagonal aunque este quede más cerca, para que
/// una rejilla de tarjetas altas no salte a la barra de al lado. Lo que pasa justo por
/// delante de una fila ancha, o ella de algo, no está lejos aunque lo esté su centro. Empata el índice menor.
pub fn next(rects: &[Rect], from: usize, dir: Dir) -> Option<usize> {
    let origin = *rects.get(from)?;
    let (fx, fy) = origin.center();
    let vertical = matches!(dir, Dir::Up | Dir::Down);
    let mut best: Option<(usize, bool, f32)> = None;
    for (i, rect) in rects.iter().enumerate().filter(|(i, _)| *i != from) {
        let (cx, cy) = rect.center();
        let (along, cross) = match dir {
            Dir::Up => (fy - cy, (cx - fx).abs()),
            Dir::Down => (cy - fy, (cx - fx).abs()),
            Dir::Left => (fx - cx, (cy - fy).abs()),
            Dir::Right => (cx - fx, (cy - fy).abs()),
        };
        if along <= 0.5 {
            continue;
        }
        let (at, to, a, b) = if vertical {
            (fx, cx, (origin.x, origin.w), (rect.x, rect.w))
        } else {
            (fy, cy, (origin.y, origin.h), (rect.y, rect.h))
        };
        let within = |point: f32, (start, size)| (start..=start + size).contains(&point);
        // Entre varios justo delante solo desempata.
        let cross = if within(at, b) || within(to, a) {
            cross * 0.01
        } else {
            cross
        };
        let score = along + CROSS_WEIGHT * cross;
        let ahead = overlaps(origin, *rect, vertical);
        // Gana el de enfrente, y a igual condición el más cercano. Si empatan salvo por el
        // redondeo a píxeles, el primero.
        if best.is_none_or(|(_, b_ahead, s)| {
            (ahead && !b_ahead) || (ahead == b_ahead && score + TIE < s)
        }) {
            best = Some((i, ahead, score));
        }
    }
    best.map(|(i, ..)| i)
}

/// Diálogo que contiene el foco: el más reciente que espera su primer fotograma o tiene
/// elementos pintados. Un diálogo cuya vista ya no se pinta no atrapa el teclado.
pub fn active_dialog<K>(
    stack: &[Dialog<K>],
    painted: impl Fn(&str) -> bool,
) -> Option<&'static str> {
    stack
        .iter()
        .rev()
        .find(|dialog| !dialog.claimed || painted(dialog.name))
        .map(|dialog| dialog.name)
}

/// Diálogo abierto con el elemento que lo abrió. El origen se fija una sola vez, con el foco
/// real del primer fotograma tras abrirlo, y los clics posteriores no lo cambian.
pub struct Dialog<K> {
    /// Nombre con que se abre y se cierra.
    pub name: &'static str,
    /// Elemento al que vuelve el foco al cerrar.
    pub origin: Option<K>,
    /// Lo que tenía el foco antes de abrir, por si el origen ya no está.
    pub previous: Vec<K>,
    claimed: bool,
}

impl<K> Dialog<K> {
    /// Diálogo recién abierto, sin origen.
    pub fn new(name: &'static str, previous: Vec<K>) -> Self {
        Self {
            name,
            origin: None,
            previous,
            claimed: false,
        }
    }

    /// Indica a qué elemento vuelve el foco al cerrar.
    pub fn set_origin(&mut self, origin: Option<K>) {
        self.origin = origin;
        self.claimed = true;
    }
}

/// Fija el origen de los diálogos recién abiertos con el foco real `live`, que solo se
/// calcula si hay alguno.
pub fn claim<K: Clone>(stack: &mut [Dialog<K>], live: impl FnOnce() -> Option<K>) {
    if stack.iter().all(|d| d.claimed) {
        return;
    }
    let live = live();
    for dialog in stack.iter_mut().filter(|d| !d.claimed) {
        dialog.set_origin(live.clone());
    }
}

/// Qué hacer con el foco de partida (AD-44): el elemento preferido si se pinta; si no, el
/// primer elemento pintado, una sola vez, y a partir de ahí esperar.
#[derive(Debug, PartialEq, Eq)]
pub enum Start {
    /// En el elemento preferido, por su posición.
    Preferred(usize),
    /// En el primero.
    First,
    /// Todavía en ninguno.
    Wait,
}

/// Decide dónde empieza el foco: en el preferido si está; si no, en el primero, salvo que ya
/// hubiera foco o no haya elementos.
pub fn start(preferred: Option<usize>, pool_len: usize, landed: bool) -> Start {
    match preferred {
        Some(p) => Start::Preferred(p),
        None if landed || pool_len == 0 => Start::Wait,
        None => Start::First,
    }
}

/// Heredero del foco cuando su elemento deja de pintarse: el siguiente de la lista anterior
/// que sigue pintado, o el anterior si era el último, o el primero. Devuelve un índice de `now`.
pub fn successor<K: PartialEq>(prev: &[K], gone: &K, now: &[K]) -> Option<usize> {
    let at = prev.iter().position(|k| k == gone);
    let after = at.map(|a| &prev[a + 1..]).unwrap_or_default();
    let before = at.map(|a| &prev[..a]).unwrap_or_default();
    after
        .iter()
        .chain(before.iter().rev())
        .find_map(|k| now.iter().position(|n| n == k))
        .or_else(|| (!now.is_empty()).then_some(0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// Regresión: de un perfil hacia abajo, «Editar» y «Eliminar» quedan a la misma distancia y el
    /// redondeo elegía «Eliminar».
    #[test]
    fn a_rounding_tie_goes_to_the_first() {
        let rect = |x, y, w, h| Rect { x, y, w, h };
        let tile = rect(563., 0., 154., 154.);
        let edit = rect(582., 200., 55., 55.);
        let delete = rect(642., 200., 55., 55.);
        assert_eq!(next(&[tile, edit, delete], 0, Dir::Down), Some(1));
    }

    #[test]
    fn a_dialog_origin_is_fixed_when_opened_and_clicks_do_not_change_it() {
        let mut stack = vec![Dialog::new("addons", vec!["film", "field", "add"])];
        claim(&mut stack, || Some("add"));
        stack.push(Dialog::new("torrents", vec!["accept", "decline"]));
        claim(&mut stack, || Some("decline"));
        assert_eq!(stack[0].origin, Some("add"));
        assert_eq!(stack[1].origin, Some("decline"));
    }

    /// Entre la fila entera de un interruptor y unas opciones a la derecha no se salta nada, ni
    /// hacia un botón de más arriba ni hacia la fila de más abajo.
    #[test]
    fn a_wide_row_and_the_options_beside_it_are_not_skipped() {
        let rect = |x, y, w, h| Rect { x, y, w, h };
        let rects = [
            rect(550., 200., 60., 30.),
            rect(0., 100., 640., 50.),
            rect(540., 0., 90., 30.),
            rect(480., 200., 60., 30.),
            rect(0., 300., 640., 50.),
        ];
        assert_eq!(next(&rects, 0, Dir::Up), Some(1));
        assert_eq!(next(&rects, 1, Dir::Down), Some(3));
        assert_eq!(next(&rects, 0, Dir::Down), Some(4));
    }

    #[test]
    fn with_no_preferred_item_the_first_painted_one_takes_the_focus() {
        assert_eq!(start(Some(2), 5, false), Start::Preferred(2));
        assert_eq!(start(None, 3, false), Start::First);
        assert_eq!(start(None, 3, true), Start::Wait);
        assert_eq!(start(None, 0, false), Start::Wait);
    }

    #[test]
    fn a_vanished_focus_goes_to_the_next_then_the_previous_then_the_first() {
        let prev = ["field", "a", "b", "c"];
        assert_eq!(successor(&prev, &"b", &["field", "a", "c"]), Some(2));
        assert_eq!(successor(&prev, &"c", &["field", "a", "b"]), Some(2));
        assert_eq!(successor(&prev, &"a", &["field", "c"]), Some(1));
        assert_eq!(successor(&prev, &"x", &["field"]), Some(0));
        assert_eq!(successor(&prev, &"a", &[]), None);
    }

    #[test]
    fn an_unpainted_dialog_does_not_trap_the_keyboard() {
        let mut stack = [
            Dialog::<&str>::new("addons", vec![]),
            Dialog::new("torrents", vec![]),
        ];
        claim(&mut stack, || None);
        assert_eq!(active_dialog(&stack, |n| n == "addons"), Some("addons"));
        assert_eq!(active_dialog(&stack, |_| true), Some("torrents"));
        assert_eq!(active_dialog(&stack, |_| false), None);
        assert_eq!(active_dialog::<&str>(&[], |_| true), None);
    }

    #[test]
    fn a_new_dialog_blocks_the_previous_scope_before_its_first_frame() {
        let mut stack = vec![Dialog::new("addons", vec!["add"])];
        claim(&mut stack, || Some("add"));
        stack.push(Dialog::new("torrents", vec!["decline"]));
        assert_eq!(
            active_dialog(&stack, |name| name == "addons"),
            Some("torrents")
        );
    }

    #[test]
    fn a_tie_goes_to_the_lowest_index() {
        // Dos celdas simétricas debajo del origen: gana la de menor índice.
        let r = |x| Rect {
            x,
            y: 60.,
            w: 100.,
            h: 50.,
        };
        let cells = [
            Rect {
                x: 110.,
                y: 0.,
                w: 100.,
                h: 50.,
            },
            r(0.),
            r(220.),
        ];
        assert_eq!(next(&cells, 0, Dir::Down), Some(1));
    }

    #[test]
    fn rows_of_different_heights_still_resolve_by_centre() {
        let cells = [
            Rect {
                x: 0.,
                y: 0.,
                w: 100.,
                h: 50.,
            },
            Rect {
                x: 0.,
                y: 60.,
                w: 100.,
                h: 200.,
            },
            Rect {
                x: 110.,
                y: 60.,
                w: 100.,
                h: 50.,
            },
        ];
        assert_eq!(next(&cells, 0, Dir::Down), Some(1));
        assert_eq!(next(&cells, 1, Dir::Up), Some(0));
        assert_eq!(next(&cells, 1, Dir::Right), Some(2));
        assert_eq!(next(&cells, 0, Dir::Right), Some(2));
    }

    #[test]
    fn a_tall_neighbour_ahead_beats_a_closer_one_that_is_offset() {
        // Tarjeta alta con otra debajo, y un botón estrecho a la izquierda, algo más abajo.
        let cells = [
            Rect {
                x: 100.,
                y: 0.,
                w: 160.,
                h: 240.,
            },
            Rect {
                x: 100.,
                y: 300.,
                w: 160.,
                h: 240.,
            },
            Rect {
                x: 0.,
                y: 200.,
                w: 40.,
                h: 40.,
            },
        ];
        assert_eq!(next(&cells, 0, Dir::Down), Some(1));
        assert_eq!(next(&cells, 0, Dir::Left), Some(2));
    }

    /// Rejilla de `rows` x `cols` celdas de 100 x 50 con 10 de separación, por filas.
    fn grid(rows: usize, cols: usize) -> Vec<Rect> {
        (0..rows * cols)
            .map(|i| Rect {
                x: (i % cols) as f32 * 110.,
                y: (i / cols) as f32 * 60.,
                w: 100.,
                h: 50.,
            })
            .collect()
    }

    #[test]
    fn moves_to_the_neighbour_in_each_direction() {
        let cells = grid(3, 3);
        assert_eq!(next(&cells, 4, Dir::Up), Some(1));
        assert_eq!(next(&cells, 4, Dir::Down), Some(7));
        assert_eq!(next(&cells, 4, Dir::Left), Some(3));
        assert_eq!(next(&cells, 4, Dir::Right), Some(5));
    }

    #[test]
    fn stays_put_at_the_edges() {
        let cells = grid(2, 3);
        assert_eq!(next(&cells, 0, Dir::Up), None);
        assert_eq!(next(&cells, 0, Dir::Left), None);
        assert_eq!(next(&cells, 5, Dir::Down), None);
        assert_eq!(next(&cells, 5, Dir::Right), None);
    }

    #[test]
    fn keeps_the_column_when_the_last_row_is_shorter() {
        // Cuatro celdas en dos columnas, más una quinta sola en la columna 0.
        let mut cells = grid(2, 2);
        cells.push(Rect {
            x: 0.,
            y: 120.,
            w: 100.,
            h: 50.,
        });
        assert_eq!(next(&cells, 2, Dir::Down), Some(4));
        // Desde la columna 1 no hay nada debajo: baja a la celda más cercana, no al inicio.
        assert_eq!(next(&cells, 3, Dir::Down), Some(4));
    }

    #[test]
    fn crosses_between_columns_on_the_same_row() {
        let mut cells = grid(3, 1);
        cells.extend(grid(3, 1).into_iter().map(|r| Rect { x: 400., ..r }));
        assert_eq!(next(&cells, 1, Dir::Right), Some(4));
        assert_eq!(next(&cells, 4, Dir::Left), Some(1));
    }

    #[test]
    fn a_missing_origin_or_a_single_item_gives_nothing() {
        assert_eq!(next(&[], 0, Dir::Down), None);
        assert_eq!(next(&grid(1, 1), 0, Dir::Down), None);
        assert_eq!(next(&grid(1, 1), 7, Dir::Down), None);
    }

    proptest! {
        #[test]
        fn grid_moves_are_exact_and_never_wrap(
            rows in 1usize..7, cols in 1usize..7, r in 0usize..7, c in 0usize..7,
        ) {
            let (r, c) = (r % rows, c % cols);
            let cells = grid(rows, cols);
            let at = r * cols + c;
            prop_assert_eq!(next(&cells, at, Dir::Down), (r + 1 < rows).then(|| at + cols));
            prop_assert_eq!(next(&cells, at, Dir::Up), (r > 0).then(|| at - cols));
            prop_assert_eq!(next(&cells, at, Dir::Right), (c + 1 < cols).then(|| at + 1));
            prop_assert_eq!(next(&cells, at, Dir::Left), (c > 0).then(|| at - 1));
        }
    }
}
