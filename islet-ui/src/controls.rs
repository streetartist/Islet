//! Stateful behaviour is shared by enum-based applications and callback
//! widgets. Components use the same sizing, styling and semantic roles.
use crate::*;
use std::ops::RangeInclusive;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slider {
    pub min: f32,
    pub max: f32,
    pub value: f32,
    pub step: f32,
}
impl Slider {
    pub fn new(value: f32, range: RangeInclusive<f32>, step: f32) -> Self {
        let a = *range.start();
        let b = *range.end();
        let (min, max) = if a.is_finite() && b.is_finite() {
            (a.min(b), a.max(b))
        } else {
            (0., 1.)
        };
        let step = if step.is_finite() && step > 0. {
            step
        } else {
            (max - min).max(f32::EPSILON) / 100.
        };
        let mut model = Self {
            min,
            max,
            value: min,
            step,
        };
        model.value = model.snap(value);
        model
    }
    pub fn snap(self, x: f32) -> f32 {
        if !x.is_finite() || x <= self.min {
            return self.min;
        }
        if x >= self.max {
            return self.max;
        }
        (self.min + ((x - self.min) / self.step).round() * self.step).clamp(self.min, self.max)
    }
    pub fn fraction(self) -> f32 {
        if self.max <= self.min {
            0.
        } else {
            (self.value - self.min) / (self.max - self.min)
        }
    }
    pub fn at(self, r: Rect, p: Point) -> f32 {
        let track = r.pad(10., 0.);
        let f = ((p.x - track.x) / track.w.max(1.)).clamp(0., 1.);
        self.snap(self.min + (self.max - self.min) * f)
    }
}
pub fn slider<'a, A: Clone + PartialEq>(
    action: A,
    model: Slider,
    label: impl Into<String>,
) -> Element<'a, A> {
    canvas(move |s: &mut Scene<A>, r, hot| {
        let t = s.palette();
        let track = r.pad(10., 0.).center((r.w - 20.).max(1.), 5.);
        let v = model.fraction() * track.w;
        let track_corner = s.theme().radius_for("Slider", 3.);
        let knob = s.theme().radius_for("SliderThumb", 15.);
        s.fill(track, track_corner, t.raised);
        if v > 0. {
            s.fill(rect(track.x, track.y, v, track.h), track_corner, t.accent)
        }
        let x = track.x + v;
        let at = |r: f32, dy: f32| rect(x - r, track.cy() - r + dy, r * 2., r * 2.);
        if hot.hovered || hot.pressed {
            s.fill(at(14., 0.), knob, t.accent.alpha(0.14))
        }
        s.fill(at(9., 1.), knob, rgb(0).alpha(0.09));
        s.fill(at(8.8, 0.), knob, t.accent);
        s.fill(
            at(if hot.pressed { 4. } else { 5.7 }, 0.),
            knob,
            t.on_accent,
        );
    })
    .height(34.)
    .min_width(48.)
    .named("Slider")
    .action(action, Role::Slider(model), label)
}
pub fn checkbox<'a, A: Clone + PartialEq>(
    action: A,
    on: bool,
    label: impl Into<String>,
) -> Element<'a, A> {
    let title = label.into();
    let mark = canvas(move |s: &mut Scene<A>, r, _| {
        let t = s.palette();
        let b = r.center(18., 18.);
        let corner = s.theme().radius_for("Checkbox", 5.);
        if on {
            s.fill(b, corner, t.accent);
            s.line(
                pt(b.x + 4., b.cy()),
                pt(b.x + 7.7, b.cy() + 3.5),
                1.8,
                t.on_accent,
            );
            s.line(
                pt(b.x + 7.7, b.cy() + 3.5),
                pt(b.right() - 3.5, b.y + 5.),
                1.8,
                t.on_accent,
            );
        } else {
            s.outline(b, corner, 1.4, t.muted)
        }
    })
    .square(21.);
    row![mark, text(&title).flex(1.)]
        .named("Checkbox")
        .gap(9.)
        .min_height(34.)
        .action(action, Role::Check(on), title)
}
pub fn progress<'a, A: Clone + PartialEq>(value: f32) -> Element<'a, A> {
    canvas(move |s: &mut Scene<A>, b, _| {
        let t = s.palette();
        let corner = s.theme().radius_for("Progress", b.h / 2.);
        s.fill(b, corner, t.raised);
        if value > 0. {
            s.fill(rect(b.x, b.y, b.w * value.min(1.), b.h), corner, t.accent)
        }
    })
    .height(6.)
    .named("Progress")
}
pub fn segments<'a, A: Clone + PartialEq, L: Into<String>>(
    key: impl std::hash::Hash,
    options: impl IntoIterator<Item = (A, L)>,
    selected: usize,
) -> Element<'a, A> {
    let id = crate::timeline::hash(key);
    let plate = canvas(|s: &mut Scene<A>, b, _| {
        s.fill(b, s.theme().radius_for("Segments", 15.), s.palette().raised)
    })
    .fraction(1., 1.);
    let choices = row()
        .gap(3.)
        .padding(4.)
        .fill_width()
        .indicator(selected, |s: &mut Scene<A>, b| {
            s.fill(b, s.theme().radius_for("Segment", 12.), s.palette().card);
        })
        .children(options.into_iter().enumerate().map(|(i, (action, title))| {
            let label = title.into();
            let active = i == selected;
            stack()
                .key(i)
                .flex(1.)
                .height(36.)
                .default_radius(12.)
                .class("Segment")
                .child(
                    text(&label)
                        .font(font(13.5).center())
                        .when(active, |v| v.bold())
                        .when(!active, |v| v.secondary())
                        .padding((5., 0.)),
                )
                .action(action, Role::Radio(active), label)
        }));
    stack![plate, choices].key(id).named("Segments").height(44.)
}
pub fn validation<'a, A>(
    field: Element<'a, A>,
    issue: Option<impl Into<String>>,
    ink: Color,
) -> Element<'a, A> {
    column()
        .gap(5.)
        .child(field.when(issue.is_some(), |v| v.border(ink, 1.3)))
        .maybe(issue.map(|msg| text(msg).caption().ink(ink).wrap()))
        .named("FormGroup")
}
impl Scope<'_> {
    pub fn slider(
        &self,
        label: impl Into<String>,
        value: &Signal<f32>,
        range: RangeInclusive<f32>,
        step: f32,
    ) -> Widget {
        let state = value.clone();
        let id = self.handler(("slider", state.identity()), move |e| {
            if let Interaction::Adjust(v) = e {
                state.set(v);
            }
        });
        slider(id, Slider::new(value.get(), range, step), label)
    }
    pub fn checkbox(&self, label: impl Into<String>, state: &Signal<bool>) -> Widget {
        let v = state.clone();
        let key = (self.id(), "checkbox", state.identity());
        checkbox(Handler::click(key, move || v.toggle()), state.get(), label)
    }
    pub fn segments<L: Into<String>>(
        &self,
        labels: impl IntoIterator<Item = L>,
        selected: &Signal<usize>,
    ) -> Widget {
        let id = (self.id(), "segments", selected.identity());
        segments(
            id,
            labels.into_iter().enumerate().map(|(i, label)| {
                let state = selected.clone();
                (
                    Handler::click((id, i), move || {
                        state.set(i);
                    }),
                    label,
                )
            }),
            selected.get(),
        )
    }
}
