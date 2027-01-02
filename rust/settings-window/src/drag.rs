//! Tools get another place by dragging. A copy of the row follows the pointer, and the others make room where it will land.

use crate::bindings::*;
use crate::page;
use crate::window::{with, Window};
use crate::xaml::{find, load, reported};
use oddsnap_pages::{drag_scroll, drop_place, pages, List};
use std::time::Instant;
use windows_core::{Interface, Ref, Result};
use windows_numerics::Vector3;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// The timer that moves the page while a row is held, and that lands it.
pub const FRAME: usize = 0x64;
const FRAME_MS: u32 = 15;
const SLIDE_MS: u32 = 180;
/// Less than this is a click.
const LEAST: f32 = 4.0;
const SLIDE: &str = "<Vector3Transition Duration=\"0:0:0.18\"/>";

struct Lifted {
    copy: FrameworkElement,
    height: f64,
    /// Where it would land, counted among the others.
    at: (List, usize),
    last_frame: Instant,
}

pub struct Drag {
    id: &'static str,
    from: List,
    pressed: Point,
    pointer: Point,
    /// From the corner of the row to the pointer.
    held: Point,
    lifted: Option<Lifted>,
    is_landing: bool,
}

/// Everything is measured in the room of the page.
pub fn corner(of: &UIElement, room: &UIElement) -> Result<Point> {
    of.TransformToVisual(room)?.TransformPoint(Point::default())
}

fn shift(row: &UIElement, y: f64) -> Result<()> {
    row.SetTranslation(Vector3 { X: 0.0, Y: y as f32, Z: 0.0 })
}

/// `handle` is the part of the row without buttons.
pub fn listen(handle: &UIElement, id: &'static str, from: List) -> Result<()> {
    handle.PointerPressed(&PointerEventHandler::new(move |handle, pointer: Ref<PointerRoutedEventArgs>| {
        let (handle, pointer) = (handle.ok()?.cast::<UIElement>()?, pointer.ok()?);
        reported(with(|window| {
            let room = window.room()?;
            let now = pointer.GetCurrentPoint(&room)?;
            if !now.Properties()?.IsLeftButtonPressed()? || window.drag.borrow().is_some() || !handle.CapturePointer(&pointer.Pointer()?)? {
                return Ok(());
            }
            let pressed = now.Position()?;
            let place = corner(&window.in_list(id)?, &room)?;
            let held = Point { X: pressed.X - place.X, Y: pressed.Y - place.Y };
            window.drag.replace(Some(Drag { id, from, pressed, pointer: pressed, held, lifted: None, is_landing: false }));
            Ok(())
        }));
        Ok(())
    }))?;
    handle.PointerMoved(&PointerEventHandler::new(|_, pointer: Ref<PointerRoutedEventArgs>| {
        let pointer = pointer.ok()?;
        reported(with(|window| window.dragged(pointer.GetCurrentPoint(&window.room()?)?.Position()?)));
        Ok(())
    }))?;
    handle.PointerReleased(&PointerEventHandler::new(|_, _| {
        reported(with(|window| window.drop_tool(true)));
        Ok(())
    }))?;
    handle.PointerCaptureLost(&PointerEventHandler::new(|_, _| {
        reported(with(|window| window.drop_tool(false)));
        Ok(())
    }))?;
    Ok(())
}

impl Window {
    pub fn room(&self) -> Result<UIElement> {
        find(&self.root.borrow(), "page")
    }

    fn slides(&self) -> bool {
        !crate::motion::is_off()
    }

    /// Both lists of tools that a row can be in, and the name of the panel with their rows.
    fn tool_lists(&self) -> Vec<(List, String)> {
        let groups = pages()[self.page.get()].groups.iter().enumerate();
        let rows = groups.flat_map(|(g, group)| group.rows.iter().enumerate().map(move |(r, row)| (format!("l{g}_{r}"), page::list_of(row))));
        rows.filter_map(|(name, list)| list.filter(|list| matches!(list, List::ToolbarTools | List::MoreTools)).map(|list| (list, name))).collect()
    }

    fn page_shown(&self) -> Result<FrameworkElement> {
        self.built.borrow().get(&self.page.get()).cloned().ok_or_else(windows_core::Error::empty)
    }

    fn dragged(&self, to: Point) -> Result<()> {
        let mut drag = self.drag.borrow_mut();
        let Some(drag) = drag.as_mut().filter(|drag| !drag.is_landing) else { return Ok(()) };
        drag.pointer = to;
        if drag.lifted.is_none() {
            if (to.X - drag.pressed.X).abs() < LEAST && (to.Y - drag.pressed.Y).abs() < LEAST {
                return Ok(());
            }
            self.lift(drag)?;
        }
        self.follow(drag)
    }

    fn lift(&self, drag: &mut Drag) -> Result<()> {
        let row: FrameworkElement = self.in_list(drag.id)?;
        let rows = self.values().tool_rows(drag.from);
        let Some(at) = rows.iter().position(|row| row.tool.id == drag.id) else { return Ok(()) };
        let (width, height) = (row.ActualWidth()?, row.ActualHeight()?);
        let copy = self.copy_of_tool(&rows[at], drag.from, width, height)?;
        find::<Panel>(&self.root.borrow(), "over")?.Children()?.Append(&copy)?;
        // It keeps its room, which is the gap that it lands in.
        row.SetOpacity(0.0)?;
        if self.slides() {
            for id in self.tool_lists().into_iter().flat_map(|(list, _)| self.values().tool_rows(list)).map(|row| row.tool.id) {
                self.in_list::<UIElement>(id)?.SetTranslationTransition(&load::<Vector3Transition>(SLIDE)?)?;
            }
        }
        drag.lifted = Some(Lifted { copy, height, at: (drag.from, at), last_frame: Instant::now() });
        self.set_timer(FRAME, FRAME_MS);
        Ok(())
    }

    /// Puts the copy at the pointer, and opens the gap that is nearest to it.
    fn follow(&self, drag: &mut Drag) -> Result<()> {
        let Some(lifted) = &mut drag.lifted else { return Ok(()) };
        let (page, room) = (self.page_shown()?, self.room()?);
        let top = f64::from(drag.pointer.Y - drag.held.Y);
        lifted.copy.SetTranslation(Vector3 { X: (drag.pointer.X - drag.held.X).round(), Y: top.round() as f32, Z: 0.0 })?;
        let middle = top + lifted.height / 2.0;

        let mut nearest: Option<(f64, List, f64)> = None;
        for (list, name) in self.tool_lists() {
            let panel: FrameworkElement = find(&page, &name)?;
            let start = f64::from(corner(&panel.cast()?, &room)?.Y);
            let away = (start - middle).max(middle - start - panel.ActualHeight()?).max(0.0);
            if nearest.is_none_or(|(other, ..)| away < other) {
                nearest = Some((away, list, start));
            }
        }
        let Some((_, list, start)) = nearest else { return Ok(()) };
        let mut others = Vec::new();
        let mut below = 0.0;
        for (n, row) in self.values().tool_rows(list).iter().filter(|row| row.tool.id != drag.id).enumerate() {
            if lifted.at == (list, n) {
                below += lifted.height;
            }
            let height = self.in_list::<FrameworkElement>(row.tool.id)?.ActualHeight()?;
            others.push((below, height));
            below += height;
        }
        // Select stays the first on the toolbar.
        let at = drop_place(others, middle - start).max(usize::from(list == List::ToolbarTools));
        if lifted.at != (list, at) {
            lifted.at = (list, at);
            self.make_room(drag.id, drag.from, lifted.at, lifted.height)?;
        }
        Ok(())
    }

    /// The rows stay in their lists until the end. They only look as if they had moved.
    fn make_room(&self, id: &str, from: List, at: (List, usize), height: f64) -> Result<()> {
        let page = self.page_shown()?;
        for (list, name) in self.tool_lists() {
            let more = f64::from(i8::from(list == at.0) - i8::from(list == from)) * height;
            find::<FrameworkElement>(&page, &name)?.SetMargin(Thickness { Bottom: more, ..Default::default() })?;
            let rows = self.values().tool_rows(list);
            let own = rows.iter().position(|row| row.tool.id == id);
            for (n, row) in rows.iter().filter(|row| row.tool.id != id).enumerate() {
                let up = own.is_some_and(|own| n >= own);
                let down = list == at.0 && n >= at.1;
                shift(&self.in_list(row.tool.id)?, f64::from(i8::from(down) - i8::from(up)) * height)?;
            }
        }
        Ok(())
    }

    /// Goes on while a row is held at the edge of the page, and ends the way to its place.
    pub fn drag_timer(&self) -> Result<()> {
        let is_landing = self.drag.borrow().as_ref().is_some_and(|drag| drag.is_landing);
        if is_landing {
            return self.land(true);
        }
        let mut drag = self.drag.borrow_mut();
        let Some(drag) = drag.as_mut() else { return Ok(()) };
        let Some(lifted) = &mut drag.lifted else { return Ok(()) };
        let seconds = lifted.last_frame.elapsed().as_secs_f64().min(0.1);
        lifted.last_frame = Instant::now();
        let viewer: ScrollViewer = self.page_shown()?.cast()?;
        let speed = drag_scroll(f64::from(drag.pointer.Y), viewer.ActualHeight()?);
        if speed != 0.0 {
            viewer.ScrollToVerticalOffset(viewer.VerticalOffset()? + speed * seconds)?;
            self.follow(drag)?;
        }
        self.set_timer(FRAME, FRAME_MS);
        Ok(())
    }

    /// Without `keep` everything goes back.
    pub fn drop_tool(&self, keep: bool) -> Result<()> {
        {
            let mut drag = self.drag.borrow_mut();
            let Some(held) = drag.as_mut().filter(|drag| !drag.is_landing) else { return Ok(()) };
            let Some(lifted) = &held.lifted else {
                drag.take();
                return Ok(());
            };
            held.is_landing = true;
            if keep && self.slides() {
                let (page, room) = (self.page_shown()?, self.room()?);
                let (list, at) = lifted.at;
                let name = self.tool_lists().into_iter().find(|(other, _)| *other == list).map(|(_, name)| name).unwrap_or_default();
                let start = corner(&find(&page, &name)?, &room)?;
                let mut top = f64::from(start.Y);
                for row in self.values().tool_rows(list).iter().filter(|row| row.tool.id != held.id).take(at) {
                    top += self.in_list::<FrameworkElement>(row.tool.id)?.ActualHeight()?;
                }
                lifted.copy.SetTranslationTransition(&load::<Vector3Transition>(SLIDE)?)?;
                lifted.copy.SetTranslation(Vector3 { X: start.X, Y: top as f32, Z: 0.0 })?;
                self.set_timer(FRAME, SLIDE_MS);
                return Ok(());
            }
        }
        self.land(keep)
    }

    fn land(&self, keep: bool) -> Result<()> {
        let Some(Drag { id, from, lifted: Some(lifted), .. }) = self.drag.take() else { return Ok(()) };
        find::<Panel>(&self.root.borrow(), "over")?.Children()?.Clear()?;
        let page = self.page_shown()?;
        for (list, name) in self.tool_lists() {
            find::<FrameworkElement>(&page, &name)?.SetMargin(Thickness::default())?;
            for row in self.values().tool_rows(list) {
                let row: UIElement = self.in_list(row.tool.id)?;
                row.SetTranslationTransition(None)?;
                shift(&row, 0.0)?;
                row.SetOpacity(1.0)?;
            }
        }
        let (list, at) = lifted.at;
        let was = self.values().tool_rows(from).iter().position(|row| row.tool.id == id);
        if keep && (list != from || was != Some(at)) {
            self.move_tool(id, |values| {
                values.place_tool(id, list == List::ToolbarTools, at);
                true
            })?;
        }
        Ok(())
    }

    /// While a row is held, no key does anything but Escape, which puts it back.
    pub fn drag_takes(&self, message: &MSG) -> bool {
        let is_held = self.moves_button() || self.drag.borrow().as_ref().is_some_and(|drag| drag.lifted.is_some());
        if !is_held || !(WM_KEYFIRST..=WM_KEYLAST).contains(&message.message) {
            return false;
        }
        if message.message == WM_KEYDOWN && message.wParam == usize::from(VK_ESCAPE) {
            reported(self.drop_button(false).and_then(|()| self.drop_tool(false)));
        }
        true
    }
}
