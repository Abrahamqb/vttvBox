//! Campo de texto de una línea (HU-28): cursor, selección con teclado y ratón, copiar, cortar,
//! pegar y entrada por IME (`EntityInputHandler`, como `examples/input.rs` de gpui).
//! Es una entidad: la pantalla la crea, escucha `Submit` y lee o escribe con `text` y `set_text`.

use crate::input::{self, Spot};
use crate::theme;
use gpui::{
    App, Bounds, ClipboardItem, Context, ElementId, ElementInputHandler, Entity,
    EntityInputHandler, EventEmitter, FocusHandle, GlobalElementId, KeyDownEvent, LayoutId,
    MouseButton, MouseDownEvent, MouseMoveEvent, PaintQuad, Pixels, Point, ShapedLine,
    SharedString, Style, TextRun, UTF16Selection, UnderlineStyle, Window, fill, point, prelude::*,
    px, relative, size,
};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

/// Tope de caracteres por inserción (pegado o composición): una dirección de manifiesto cabe
/// de sobra y un portapapeles enorme no se copia ni se normaliza entero.
const MAX_INSERT: usize = 4096;

/// Texto de una línea: recorta al tope antes de normalizar y cada salto (CRLF incluido) pasa a
/// un solo espacio. La misma regla para el pegado y la composición.
fn one_line(text: &str) -> String {
    let head: String = text.chars().take(MAX_INSERT).collect();
    head.replace("\r\n", " ").replace(['\r', '\n'], " ")
}

/// Enter dentro del campo.
pub struct Submit;

/// Campo de texto de una línea.
pub struct TextField {
    focus: FocusHandle,
    spot: &'static str,
    placeholder: SharedString,
    masked: bool,
    content: String,
    selection: Range<usize>,
    reversed: bool,
    marked: Option<Range<usize>>,
    layout: Option<ShapedLine>,
    bounds: Option<Bounds<Pixels>>,
    scroll: Pixels,
    selecting: bool,
    /// Borde de error (la pantalla lo pone cuando el texto fue rechazado).
    pub invalid: bool,
    /// Foco de partida de su pantalla.
    pub initial: bool,
    /// Diálogo al que pertenece, si está en uno.
    pub dialog: Option<&'static str>,
}

impl EventEmitter<Submit> for TextField {}

impl TextField {
    /// Campo vacío. `spot` es su clave de foco y `placeholder`, el texto que se ve mientras está
    /// vacío.
    pub fn new(spot: &'static str, placeholder: &'static str, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            spot,
            placeholder: placeholder.into(),
            masked: false,
            content: String::new(),
            selection: 0..0,
            reversed: false,
            marked: None,
            layout: None,
            bounds: None,
            scroll: px(0.),
            selecting: false,
            invalid: false,
            initial: false,
            dialog: None,
        }
    }

    /// Como `new`, pero oculta lo que se escribe.
    pub fn secret(spot: &'static str, placeholder: &'static str, cx: &mut Context<Self>) -> Self {
        Self {
            masked: true,
            ..Self::new(spot, placeholder, cx)
        }
    }

    fn display_text(&self) -> String {
        if self.masked {
            "*".repeat(self.content.len())
        } else {
            self.content.clone()
        }
    }

    /// Texto escrito.
    pub fn text(&self) -> &str {
        &self.content
    }

    /// Cambia el texto y pone el cursor al final.
    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        self.content = text.to_owned();
        self.selection = self.content.len()..self.content.len();
        self.reversed = false;
        self.marked = None;
        cx.notify();
    }

    /// Escribe en el cursor, como el teclado en pantalla (HU-22).
    pub fn insert(&mut self, text: &str, cx: &mut Context<Self>) {
        self.replace(&one_line(text), cx);
    }

    /// Borra la selección o el grafema anterior al cursor.
    pub fn backspace(&mut self, cx: &mut Context<Self>) {
        if self.selection.is_empty() {
            self.select_to(self.previous(self.selection.start), cx);
        }
        self.replace("", cx);
    }

    /// Pone el foco del teclado en el campo.
    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
    }

    fn cursor(&self) -> usize {
        if self.reversed {
            self.selection.start
        } else {
            self.selection.end
        }
    }

    /// Mueve y borra por grafema: `ñ`, `🙂` y `👩‍💻` son un solo paso.
    fn previous(&self, at: usize) -> usize {
        (self.content[..at].grapheme_indices(true).next_back()).map_or(0, |(i, _)| i)
    }

    fn next(&self, at: usize) -> usize {
        (self.content[at..].graphemes(true).next()).map_or(at, |g| at + g.len())
    }

    fn move_to(&mut self, at: usize, cx: &mut Context<Self>) {
        self.selection = at..at;
        self.reversed = false;
        cx.notify();
    }

    fn select_to(&mut self, at: usize, cx: &mut Context<Self>) {
        if self.reversed {
            self.selection.start = at;
        } else {
            self.selection.end = at;
        }
        if self.selection.end < self.selection.start {
            self.reversed = !self.reversed;
            self.selection = self.selection.end..self.selection.start;
        }
        cx.notify();
    }

    /// Mueve el cursor a `at`, o extiende la selección hasta allí con Mayús.
    fn go(&mut self, at: usize, extend: bool, cx: &mut Context<Self>) {
        if extend {
            self.select_to(at, cx);
        } else {
            self.move_to(at, cx);
        }
    }

    fn selected(&self) -> &str {
        &self.content[self.selection.clone()]
    }

    fn replace(&mut self, text: &str, cx: &mut Context<Self>) {
        if self.masked && !text.is_ascii() {
            return;
        }
        let at = self.selection.start;
        self.content.replace_range(self.selection.clone(), text);
        // Una edición ordinaria cierra la composición: su rango ya no es del texto.
        self.marked = None;
        self.move_to(at + text.len(), cx);
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        let shift = key.modifiers.shift;
        let (start, end) = (self.selection.start, self.selection.end);
        let empty = start == end;
        match (
            key.modifiers.control || key.modifiers.platform,
            key.key.as_str(),
        ) {
            (_, "enter") => cx.emit(Submit),
            (false, "left") if empty || shift => self.go(self.previous(self.cursor()), shift, cx),
            (false, "left") => self.move_to(start, cx),
            (false, "right") if empty || shift => self.go(self.next(self.cursor()), shift, cx),
            (false, "right") => self.move_to(end, cx),
            (false, "home") => self.go(0, shift, cx),
            (false, "end") => self.go(self.content.len(), shift, cx),
            (false, "backspace" | "delete") => {
                if empty {
                    let edge = if key.key == "backspace" {
                        self.previous(start)
                    } else {
                        self.next(end)
                    };
                    self.select_to(edge, cx);
                }
                self.replace("", cx);
            }
            (true, "a") => {
                self.selection = 0..self.content.len();
                self.reversed = false;
                cx.notify();
            }
            (true, "c" | "x") if !empty && !self.masked => {
                cx.write_to_clipboard(ClipboardItem::new_string(self.selected().to_owned()));
                if key.key == "x" {
                    self.replace("", cx);
                }
            }
            (true, "v") => {
                if let Some(clip) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    self.replace(one_line(&clip).trim(), cx);
                }
            }
            _ => return,
        }
        window.notify_text_input_changed(&self.focus);
    }

    /// La última línea pintada, si todavía corresponde al texto: vacía o de otro texto (el
    /// marcador de posición, un fotograma atrasado) daría índices que no existen.
    fn line(&self) -> Option<&ShapedLine> {
        self.layout.as_ref().filter(|line| {
            if self.masked {
                line.text.len() == self.content.len()
            } else {
                line.text.as_ref() == self.content
            }
        })
    }

    fn index_at(&self, position: Point<Pixels>) -> usize {
        let (Some(bounds), Some(line)) = (&self.bounds, self.line()) else {
            return 0;
        };
        line.closest_index_for_x(position.x - bounds.left() + self.scroll)
    }

    fn utf16(&self, at: usize) -> usize {
        self.content[..at].encode_utf16().count()
    }

    fn utf8(&self, at: usize) -> usize {
        let mut units = 0;
        for (i, c) in self.content.char_indices() {
            if units >= at {
                return i;
            }
            units += c.len_utf16();
        }
        self.content.len()
    }

    fn utf16_range(&self, r: &Range<usize>) -> Range<usize> {
        self.utf16(r.start)..self.utf16(r.end)
    }

    fn utf8_range(&self, r: &Range<usize>) -> Range<usize> {
        self.utf8(r.start)..self.utf8(r.end)
    }
}

impl EntityInputHandler for TextField {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        actual: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.utf8_range(&range);
        actual.replace(self.utf16_range(&range));
        Some(self.display_text()[range].to_owned())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.utf16_range(&self.selection),
            reversed: self.reversed,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked.as_ref().map(|r| self.utf16_range(r))
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {
        self.marked = None;
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Enter llega también como texto: es de la pantalla (`Submit`), no del campo.
        if text == "\n" || text == "\r" {
            return;
        }
        let range = (range.as_ref().map(|r| self.utf8_range(r)))
            .or(self.marked.take())
            .unwrap_or(self.selection.clone());
        self.selection = range;
        self.replace(&one_line(text), cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = (range.as_ref().map(|r| self.utf8_range(r)))
            .or(self.marked.take())
            .unwrap_or(self.selection.clone());
        let text = one_line(text);
        let text = text.as_str();
        if self.masked && !text.is_ascii() {
            return;
        }
        let start = range.start;
        self.content.replace_range(range, text);
        self.marked = (!text.is_empty()).then(|| start..start + text.len());
        let inside = selected.map_or(text.len()..text.len(), |s| {
            let base = self.utf16(start);
            self.utf8(base + s.start)..self.utf8(base + s.end)
        });
        self.selection = inside;
        self.reversed = false;
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let line = self.line()?;
        let range = self.utf8_range(&range);
        let left = bounds.left() - self.scroll;
        Some(Bounds::from_corners(
            point(left + line.x_for_index(range.start), bounds.top()),
            point(left + line.x_for_index(range.end), bounds.bottom()),
        ))
    }

    fn character_index_for_point(
        &mut self,
        at: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        let local = self.bounds?.localize(&at)?;
        let line = self.line()?;
        Some(self.utf16(line.closest_index_for_x(local.x + self.scroll)))
    }
}

/// Dibuja el texto, la selección y el cursor, y registra el campo como destino de la entrada de
/// texto del sistema.
struct TextElement(Entity<TextField>);

struct Painted {
    line: ShapedLine,
    scroll: Pixels,
    selection: Option<PaintQuad>,
    cursor: PaintQuad,
}

impl Element for TextElement {
    type RequestLayoutState = ();
    type PrepaintState = Painted;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = window.line_height().into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Painted {
        let field = self.0.read(cx);
        let style = window.text_style();
        let (text, color) = match field.content.is_empty() {
            true => (field.placeholder.clone(), theme::text_disabled().into()),
            false => (SharedString::from(field.display_text()), style.color),
        };
        let run = TextRun {
            len: text.len(),
            font: style.font(),
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let runs: Vec<_> = match &field.marked {
            Some(m) => [
                TextRun {
                    len: m.start,
                    ..run.clone()
                },
                TextRun {
                    len: m.end - m.start,
                    underline: Some(UnderlineStyle {
                        color: Some(color),
                        thickness: px(1.),
                        wavy: false,
                    }),
                    ..run.clone()
                },
                TextRun {
                    len: text.len() - m.end,
                    ..run
                },
            ]
            .into_iter()
            .filter(|r| r.len > 0)
            .collect(),
            None => vec![run],
        };
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line = window
            .text_system()
            .shape_line(text, font_size, &runs, None);

        // Desplaza el texto lo justo para que el cursor quede a la vista.
        let cursor_x = line.x_for_index(field.cursor());
        let room = bounds.size.width - px(2.);
        let scroll = field.scroll.min(cursor_x).max(cursor_x - room);
        let origin = bounds.left() - scroll;
        let (top, bottom) = (bounds.top(), bounds.bottom());
        let selection = (!field.selection.is_empty()).then(|| {
            fill(
                Bounds::from_corners(
                    point(origin + line.x_for_index(field.selection.start), top),
                    point(origin + line.x_for_index(field.selection.end), bottom),
                ),
                theme::selection_fill(),
            )
        });
        let cursor = fill(
            Bounds::new(point(origin + cursor_x, top), size(px(2.), bottom - top)),
            theme::accent(),
        );
        Painted {
            line,
            scroll,
            selection,
            cursor,
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        painted: &mut Painted,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus = self.0.read(cx).focus.clone();
        window.handle_input(&focus, ElementInputHandler::new(bounds, self.0.clone()), cx);
        if let Some(selection) = painted.selection.take() {
            window.paint_quad(selection);
        }
        let origin = point(bounds.left() - painted.scroll, bounds.top());
        // Un fallo al pintar el texto no tiene remedio aquí: el campo sigue siendo editable.
        painted
            .line
            .paint(
                origin,
                window.line_height(),
                gpui::TextAlign::Left,
                None,
                window,
                cx,
            )
            .ok();
        if focus.is_focused(window) {
            window.paint_quad(painted.cursor.clone());
        }
        let line = painted.line.clone();
        let scroll = painted.scroll;
        self.0.update(cx, |field, _| {
            field.layout = Some(line);
            field.bounds = Some(bounds);
            field.scroll = scroll;
        });
    }
}

impl Render for TextField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let border = match (self.invalid, self.focus.is_focused(window)) {
            (true, _) => theme::error(),
            (_, true) => theme::accent(),
            _ => theme::border(),
        };
        let field = gpui::div()
            .id(self.spot)
            .on_key_down(cx.listener(Self::on_key))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|field, event: &MouseDownEvent, window, cx| {
                    window.focus(&field.focus, cx);
                    window.request_virtual_keyboard();
                    field.selecting = true;
                    let at = field.index_at(event.position);
                    field.go(at, event.modifiers.shift, cx);
                }),
            )
            .on_mouse_move(cx.listener(|field, event: &MouseMoveEvent, _, cx| {
                if field.selecting {
                    let at = field.index_at(event.position);
                    field.select_to(at, cx);
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|field, _, _, _| field.selecting = false),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|field, _, _, _| field.selecting = false),
            )
            .px_2()
            .py_1()
            .rounded_md()
            .border_1()
            .border_color(border)
            .bg(theme::bg())
            .overflow_hidden()
            .child(TextElement(cx.entity()));
        let spot = Spot::new(self.spot);
        let spot = if self.initial { spot.initial() } else { spot };
        let spot = match self.dialog {
            Some(name) => spot.in_dialog(name),
            None => spot,
        };
        input::field(field, spot, &self.focus, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{TestAppContext, div};

    struct Page(Entity<TextField>);

    impl Render for Page {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            input::root(div().size_full().child(self.0.clone()), cx)
        }
    }

    fn page(cx: &mut TestAppContext) -> (Entity<TextField>, &mut gpui::VisualTestContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (page, cx) = cx.add_window_view(|_, cx| {
            Page(cx.new(|cx| {
                let mut field = TextField::new("test/field", "ejemplo", cx);
                field.initial = true;
                field
            }))
        });
        let field = page.read_with(cx, |page, _| page.0.clone());
        (field, cx)
    }

    fn state(field: &Entity<TextField>, cx: &gpui::VisualTestContext) -> (String, Range<usize>) {
        field.read_with(cx, |f, _| (f.content.clone(), f.selection.clone()))
    }

    #[gpui::test]
    fn types_moves_the_cursor_and_deletes_at_it(cx: &mut TestAppContext) {
        let (field, cx) = page(cx);
        cx.simulate_input("acd");
        cx.simulate_keystrokes("left left");
        cx.simulate_input("b");
        assert_eq!(state(&field, cx), ("abcd".into(), 2..2));

        cx.simulate_keystrokes("backspace home delete");
        assert_eq!(state(&field, cx), ("cd".into(), 0..0));
        cx.simulate_keystrokes("end");
        assert_eq!(state(&field, cx).1, 2..2);
    }

    #[gpui::test]
    fn shift_selects_and_typing_replaces_the_selection(cx: &mut TestAppContext) {
        let (field, cx) = page(cx);
        cx.simulate_input("hola mundo");
        cx.simulate_keystrokes("shift-left shift-left");
        assert_eq!(state(&field, cx).1, 8..10);
        cx.simulate_input("X");
        assert_eq!(state(&field, cx), ("hola munX".into(), 9..9));

        cx.simulate_keystrokes("ctrl-a");
        assert_eq!(state(&field, cx).1, 0..9);
        cx.simulate_keystrokes("backspace");
        assert_eq!(state(&field, cx), (String::new(), 0..0));
    }

    #[gpui::test]
    fn secret_is_masked_and_cannot_be_copied_or_cut(cx: &mut TestAppContext) {
        let (field, cx) = page(cx);
        field.update(cx, |field, _| field.masked = true);
        cx.simulate_input("abc123");
        assert_eq!(
            field.read_with(cx, |field, _| field.display_text()),
            "******"
        );
        cx.simulate_keystrokes("ctrl-a ctrl-c ctrl-x");
        assert_eq!(state(&field, cx).0, "abc123");
        cx.update(|_, cx| assert!(cx.read_from_clipboard().is_none()));
    }

    #[gpui::test]
    fn copies_cuts_and_pastes_on_one_line(cx: &mut TestAppContext) {
        let (field, cx) = page(cx);
        cx.simulate_input("uno");
        cx.simulate_keystrokes("ctrl-a ctrl-x");
        assert_eq!(state(&field, cx).0, "");

        cx.simulate_keystrokes("ctrl-v ctrl-v");
        assert_eq!(state(&field, cx).0, "unouno");

        cx.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string("a\nb".into())));
        cx.simulate_keystrokes("ctrl-a ctrl-v");
        assert_eq!(state(&field, cx).0, "a b");
    }

    #[gpui::test]
    fn enter_submits_without_editing(cx: &mut TestAppContext) {
        let (field, cx) = page(cx);
        let submitted = std::rc::Rc::new(std::cell::Cell::new(0));
        let count = submitted.clone();
        cx.update(|_, cx| {
            cx.subscribe(&field, move |_, _: &Submit, _| count.set(count.get() + 1))
                .detach();
        });
        cx.simulate_input("x");
        cx.simulate_keystrokes("enter");
        assert_eq!((submitted.get(), state(&field, cx).0), (1, "x".into()));
    }

    #[gpui::test]
    fn multibyte_text_moves_and_deletes_by_character(cx: &mut TestAppContext) {
        let (field, cx) = page(cx);
        cx.simulate_input("añ");
        cx.simulate_keystrokes("left left delete");
        assert_eq!(state(&field, cx), ("ñ".into(), 0..0));
        cx.simulate_keystrokes("end backspace");
        assert_eq!(state(&field, cx).0, "");
    }

    #[gpui::test]
    fn clicking_the_empty_field_does_not_land_inside_the_placeholder(cx: &mut TestAppContext) {
        let (field, cx) = page(cx);
        let at = cx.update(|_, cx| input::center_for_test("test/field", cx));
        cx.simulate_click(at, gpui::Modifiers::default());
        cx.simulate_input("ab");
        assert_eq!(state(&field, cx), ("ab".into(), 2..2));
    }

    #[gpui::test]
    fn moves_and_deletes_by_grapheme(cx: &mut TestAppContext) {
        let (field, cx) = page(cx);
        for text in ["n\u{303}", "🙂", "👩\u{200d}💻"] {
            cx.update(|_, cx| field.update(cx, |f, cx| f.set_text(&format!("a{text}"), cx)));
            cx.simulate_keystrokes("left");
            assert_eq!(state(&field, cx).1, 1..1, "{text:?}");
            cx.simulate_keystrokes("right backspace");
            assert_eq!(state(&field, cx).0, "a", "{text:?}");
        }
    }

    #[gpui::test]
    fn an_edit_ends_the_composition_so_no_range_is_left_outside_the_text(cx: &mut TestAppContext) {
        let (field, cx) = page(cx);
        cx.simulate_input("hola ");
        cx.update(|window, cx| {
            field.update(cx, |f, cx| {
                f.replace_and_mark_text_in_range(None, "かん", None, window, cx)
            })
        });
        assert_eq!(field.read_with(cx, |f, _| f.marked.clone()), Some(5..11));
        cx.simulate_keystrokes("ctrl-a ctrl-x");
        assert_eq!(state(&field, cx).0, "");
        assert_eq!(field.read_with(cx, |f, _| f.marked.clone()), None);
        // Repintar con el estado nuevo no debe salirse del texto.
        cx.simulate_input("x");
        assert_eq!(state(&field, cx).0, "x");
    }

    #[gpui::test]
    fn paste_and_composition_share_the_one_line_rule_and_the_size_limit(cx: &mut TestAppContext) {
        let (field, cx) = page(cx);
        cx.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string("a\r\nb".into())));
        cx.simulate_keystrokes("ctrl-v");
        assert_eq!(state(&field, cx).0, "a b");

        cx.update(|window, cx| {
            field.update(cx, |f, cx| {
                f.replace_and_mark_text_in_range(None, "c\r\nd", None, window, cx)
            })
        });
        assert_eq!(state(&field, cx).0, "a bc d");

        let big = "z".repeat(MAX_INSERT * 3);
        cx.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string(big)));
        cx.simulate_keystrokes("ctrl-a ctrl-v");
        assert_eq!(state(&field, cx).0.len(), MAX_INSERT);
    }
}
