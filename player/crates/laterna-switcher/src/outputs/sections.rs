//! `Sections`: the parts of an ME's picture that outputs with a section show, each cut into a picture of the output's own
//! size: turned upright, sharp at its pixels.

use laterna_base_gl::{Beyond, Cut, Cutter, Gl, GLuint, OffscreenGlContext, Picture, RenderTarget};
use laterna_core::show::routing::route::{Feed, Route, Shown, Sink};
use laterna_core::show::routing::section::Section;

use super::outputs::Outputs;

/// The largest side of a picture made for an output without a size of its own.
const LARGEST: f64 = 8192.0;

struct Part {
    sink: Sink,
    size: (i32, i32),
    target: RenderTarget,
}

#[derive(Default)]
pub(super) struct Sections {
    /// made for the first section
    cutter: Option<Cutter>,
    parts: Vec<Part>,
    /// why there is none of these pictures; logged once
    failed: Option<String>,
}

impl Outputs {
    /// Cuts the outputs' sections out of their feeds of `size` (`feed`: the route's, as a texture; the grid while that is
    /// asked for), before the frame is presented.
    pub fn cut_sections(&mut self, gl: &OffscreenGlContext, size: (i32, i32), feed: impl Fn(&Route) -> Option<GLuint>) {
        let part = |(route, own): (&Route, Option<(i32, i32)>)| {
            let section = route.section?;
            Some((route.clone(), section, own.unwrap_or_else(|| size_of(&section))))
        };
        let wanted: Vec<_> = self.destinations().filter_map(part).filter(|(_, _, (width, height))| *width > 0 && *height > 0).collect();
        self.sections.keep(&gl.gl, &wanted);
        for (route, section, own) in wanted {
            let Some(texture) = self.identify.grid(&route).or_else(|| feed(&route)) else { continue };
            if let Err(e) = self.sections.cut(&gl.gl, (texture, size), (&route, &section), own) {
                if self.sections.failed.replace(e.clone()).is_none() {
                    log::warn!("{}: sections: {} (the outputs show the whole picture)", self.name(), e);
                }
            }
        }
    }
}

impl Sections {
    /// What `route`'s output shows, if it is a section.
    pub(super) fn of(&self, route: &Route) -> Option<Picture> {
        route.section?;
        let part = self.parts.iter().find(|part| part.sink.is(&route.sink))?;
        Some(Picture::whole(part.target.fbo, part.size))
    }

    /// Lets go of the pictures none of `wanted` has any more, or in another size.
    fn keep(&mut self, g: &Gl, wanted: &[(Route, Section, (i32, i32))]) {
        let (keep, gone): (Vec<Part>, Vec<Part>) = std::mem::take(&mut self.parts).into_iter().partition(|part| wanted.iter().any(|(route, _, size)| route.sink.is(&part.sink) && *size == part.size));
        self.parts = keep;
        for part in gone {
            part.target.delete(g);
        }
    }

    fn cut(&mut self, g: &Gl, source: (GLuint, (i32, i32)), (route, section): (&Route, &Section), size: (i32, i32)) -> Result<(), String> {
        if self.cutter.is_none() {
            self.cutter = Some(Cutter::new(g)?);
        }
        if !self.parts.iter().any(|part| part.sink.is(&route.sink)) {
            self.parts.push(Part { sink: route.sink.clone(), size, target: RenderTarget::new(g, size.0, size.1)? });
        }
        let part = self.parts.iter().find(|part| part.sink.is(&route.sink));
        if let (Some(part), Some(cutter)) = (part, &self.cutter) {
            let cut = Cut { centre: section.centre(), size: section.size(), angle: section.angle().get() };
            cutter.draw(g, source, &cut, beyond(route), (part.target.fbo, size));
        }
        Ok(())
    }

    pub(super) fn delete(&mut self, g: &Gl) {
        self.keep(g, &[]);
        if let Some(cutter) = self.cutter.take() {
            cutter.delete(g);
        }
    }
}

/// The picture's size of an output without one of its own: the section's.
fn size_of(section: &Section) -> (i32, i32) {
    let side = |v: f64| v.round().clamp(1.0, LARGEST) as i32;
    (side(section.size().0), side(section.size().1))
}

/// Beyond the ME's picture there is nothing: black, and transparent where the feed is keyed over something.
fn beyond(route: &Route) -> Beyond {
    match route.shows {
        Shown::Me { feed: Feed::Dsk(_) | Feed::Dsks, .. } => Beyond::Transparent,
        _ => Beyond::Black,
    }
}
