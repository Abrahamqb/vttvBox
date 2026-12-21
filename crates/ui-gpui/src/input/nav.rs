//! Navegación espacial pura: dado un conjunto de rectángulos y una dirección, elige el
//! vecino. Sin GPUI, para poder probarla (HU-11).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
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

/// Vecino de `from` en la dirección `dir`, o `None` si no hay ninguno más allá: en el borde
/// el foco se queda donde está, no salta al principio. Empata el índice menor.
pub fn next(rects: &[Rect], from: usize, dir: Dir) -> Option<usize> {
    let (fx, fy) = rects.get(from)?.center();
    let mut best: Option<(usize, f32)> = None;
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
        let score = along + CROSS_WEIGHT * cross;
        if best.is_none_or(|(_, s)| score < s) {
            best = Some((i, score));
        }
    }
    best.map(|(i, _)| i)
}

/// Diálogo que contiene el foco: el más reciente de la pila que tiene algún elemento pintado
/// en el fotograma. Un diálogo cuya vista ya no se pinta (p. ej. una ficha que lo desmontó)
/// no atrapa el teclado.
pub fn active_dialog(
    stack: &[&'static str],
    painted: impl Fn(&str) -> bool,
) -> Option<&'static str> {
    stack.iter().rev().copied().find(|name| painted(name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn an_unpainted_dialog_does_not_trap_the_keyboard() {
        let stack = ["addons", "torrents"];
        assert_eq!(active_dialog(&stack, |n| n == "addons"), Some("addons"));
        assert_eq!(active_dialog(&stack, |_| true), Some("torrents"));
        assert_eq!(active_dialog(&stack, |_| false), None);
        assert_eq!(active_dialog(&[], |_| true), None);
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
