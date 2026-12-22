//! The pen over the shell itself. The compositor moves the pointer with it, but tells its tip and
//! its buttons only through the protocol of tablets: here they become those of a pointer.

use std::sync::{Arc, Mutex, PoisonError};

use smithay_client_toolkit::{
    dispatch2::Dispatch2,
    reexports::{
        client::{Connection, QueueHandle, WEnum, backend::ObjectData, protocol::wl_surface::WlSurface},
        protocols::wp::tablet::zv2::client::{
            zwp_tablet_pad_dial_v2::ZwpTabletPadDialV2,
            zwp_tablet_pad_group_v2::{self, ZwpTabletPadGroupV2},
            zwp_tablet_pad_ring_v2::ZwpTabletPadRingV2,
            zwp_tablet_pad_strip_v2::ZwpTabletPadStripV2,
            zwp_tablet_pad_v2::{self, ZwpTabletPadV2},
            zwp_tablet_seat_v2::{self, ZwpTabletSeatV2},
            zwp_tablet_tool_v2::{self, ZwpTabletToolV2},
            zwp_tablet_v2::ZwpTabletV2,
        },
    },
    seat::pointer::{PointerEvent, PointerEventKind},
};

use chili_services::config::PenButton;

use crate::{
    app::{App, Ignore},
    ui::input::LEFT,
};

/// The right button of a mouse, and the buttons at the side of a pen.
const RIGHT: u32 = 0x111;
const FIRST: u32 = 0x14b;
const SECOND: u32 = 0x14c;

/// The tablets of a seat.
pub struct Tablets;

/// One end of a pen: what was told since the last frame, and how it stands.
#[derive(Default)]
pub struct Tool(Mutex<State>);

#[derive(Default)]
struct State {
    eraser: bool,
    surface: Option<WlSurface>,
    at: (f64, f64),
    down: bool,
    /// From 0 to 1.
    pressure: f32,
    /// Each with its place.
    waiting: Vec<(PointerEventKind, (f64, f64))>,
}

impl State {
    fn push(&mut self, kind: PointerEventKind) {
        self.waiting.push((kind, self.at));
    }

    /// What was gathered.
    fn take(&mut self) -> Vec<PointerEvent> {
        let waiting = settled(std::mem::take(&mut self.waiting));
        let Some(surface) = &self.surface else { return Vec::new() };
        waiting.into_iter().map(|(kind, position)| PointerEvent { surface: surface.clone(), position, kind }).collect()
    }
}

/// A pen comes to a surface before its place there is told: it is the next one.
fn settled(mut waiting: Vec<(PointerEventKind, (f64, f64))>) -> Vec<(PointerEventKind, (f64, f64))> {
    for index in 1..waiting.len() {
        if matches!(waiting[index - 1].0, PointerEventKind::Enter { .. }) {
            waiting[index - 1].1 = waiting[index].1;
        }
    }
    waiting
}

/// What a button of the pen does here: the one of the menu is heard elsewhere.
fn button(code: u32, menu: PenButton) -> Option<u32> {
    match code {
        FIRST if menu != PenButton::First => Some(RIGHT),
        SECOND if menu != PenButton::Second => Some(RIGHT),
        _ => None,
    }
}

impl Dispatch2<ZwpTabletSeatV2, App> for Tablets {
    fn event(&self, _: &mut App, _: &ZwpTabletSeatV2, _: zwp_tablet_seat_v2::Event, _: &Connection, _: &QueueHandle<App>) {}

    fn event_created_child(opcode: u16, qh: &QueueHandle<App>) -> Arc<dyn ObjectData> {
        match opcode {
            zwp_tablet_seat_v2::EVT_TABLET_ADDED_OPCODE => qh.make_data::<ZwpTabletV2, _>(Ignore),
            zwp_tablet_seat_v2::EVT_TOOL_ADDED_OPCODE => qh.make_data::<ZwpTabletToolV2, _>(Tool::default()),
            _ => qh.make_data::<ZwpTabletPadV2, _>(Tablets),
        }
    }
}

/// The buttons of a drawing tablet are for the programs, but they are announced to everybody.
impl Dispatch2<ZwpTabletPadV2, App> for Tablets {
    fn event(&self, _: &mut App, _: &ZwpTabletPadV2, _: zwp_tablet_pad_v2::Event, _: &Connection, _: &QueueHandle<App>) {}

    fn event_created_child(_: u16, qh: &QueueHandle<App>) -> Arc<dyn ObjectData> {
        qh.make_data::<ZwpTabletPadGroupV2, _>(Tablets)
    }
}

impl Dispatch2<ZwpTabletPadGroupV2, App> for Tablets {
    fn event(&self, _: &mut App, _: &ZwpTabletPadGroupV2, _: zwp_tablet_pad_group_v2::Event, _: &Connection, _: &QueueHandle<App>) {}

    fn event_created_child(opcode: u16, qh: &QueueHandle<App>) -> Arc<dyn ObjectData> {
        match opcode {
            zwp_tablet_pad_group_v2::EVT_RING_OPCODE => qh.make_data::<ZwpTabletPadRingV2, _>(Ignore),
            zwp_tablet_pad_group_v2::EVT_STRIP_OPCODE => qh.make_data::<ZwpTabletPadStripV2, _>(Ignore),
            _ => qh.make_data::<ZwpTabletPadDialV2, _>(Ignore),
        }
    }
}

impl Dispatch2<ZwpTabletToolV2, App> for Tool {
    fn event(&self, app: &mut App, tool: &ZwpTabletToolV2, event: zwp_tablet_tool_v2::Event, _: &Connection, qh: &QueueHandle<App>) {
        use zwp_tablet_tool_v2::Event;
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        match event {
            Event::Type { tool_type } => state.eraser = tool_type == WEnum::Value(zwp_tablet_tool_v2::Type::Eraser),
            Event::ProximityIn { serial, surface, .. } => {
                state.surface = Some(surface);
                state.push(PointerEventKind::Enter { serial });
            }
            Event::ProximityOut => {
                if std::mem::take(&mut state.down) {
                    state.push(PointerEventKind::Release { time: 0, button: LEFT, serial: 0 });
                }
                state.push(PointerEventKind::Leave { serial: 0 });
            }
            Event::Motion { x, y } => {
                state.at = (x, y);
                state.push(PointerEventKind::Motion { time: 0 });
            }
            Event::Down { serial } => {
                state.down = true;
                state.push(PointerEventKind::Press { time: 0, button: LEFT, serial });
            }
            Event::Up => {
                state.down = false;
                state.push(PointerEventKind::Release { time: 0, button: LEFT, serial: 0 });
            }
            Event::Pressure { pressure } => state.pressure = pressure as f32 / 65535.0,
            Event::Button { serial, button: code, state: pressed } => {
                if let Some(button) = button(code, app.shell.config.pen.button) {
                    state.push(if pressed == WEnum::Value(zwp_tablet_tool_v2::ButtonState::Pressed) {
                        PointerEventKind::Press { time: 0, button, serial }
                    } else {
                        PointerEventKind::Release { time: 0, button, serial }
                    });
                }
            }
            Event::Frame { .. } => {
                let events = state.take();
                if matches!(events.last().map(|e| &e.kind), Some(PointerEventKind::Leave { .. })) {
                    state.surface = None;
                }
                let touch = crate::parts::pad::Touch { down: state.down, pressure: state.pressure, eraser: state.eraser };
                drop(state);
                app.shell.pen.set(touch);
                if !events.is_empty() {
                    app.pen_events(qh, &events);
                }
            }
            Event::Removed => tool.destroy(),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_happens_keeps_its_place() {
        let told = settled(vec![
            (PointerEventKind::Release { time: 0, button: LEFT, serial: 0 }, (9.0, 9.0)),
            (PointerEventKind::Enter { serial: 0 }, (9.0, 9.0)),
            (PointerEventKind::Motion { time: 0 }, (1.0, 2.0)),
        ]);
        assert_eq!(told.iter().map(|t| t.1).collect::<Vec<_>>(), [(9.0, 9.0), (1.0, 2.0), (1.0, 2.0)]);
    }

    #[test]
    fn the_button_of_the_menu_does_nothing_else() {
        assert_eq!(button(FIRST, PenButton::First), None);
        assert_eq!(button(SECOND, PenButton::First), Some(RIGHT));
        assert_eq!(button(FIRST, PenButton::Eraser), Some(RIGHT));
        assert_eq!(button(0x149, PenButton::None), None);
    }
}
