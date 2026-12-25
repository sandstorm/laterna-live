//! `Surface`: a distributor in the routing. One feed of an ME goes in, several outputs come out, each showing a section of
//! the ME's picture (`Route::section`). An output on a surface shows the surface's feed: choosing another feed for the
//! surface moves all its outputs. An output without a surface hangs directly on a feed and shows all of the picture.
//!
//! The engine never looks at surfaces: it plays routes. They are kept so (`normalized`) that a route on a surface has the
//! surface's ME and feed, and only such a route has a section.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use laterna_show_types::ids::MeName;
use crate::show::routing::route::{Feed, Route, Shown};

/// A surface's number, unique in the show. As JSON a number.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SurfaceId(pub u32);

/// What the operator calls a surface.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SurfaceName(pub String);

/// A surface as show.json and the pages have it: `{"id": 1, "name": "Wall", "me": "LED", "feed": "program"}`.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Surface {
    pub id: SurfaceId,
    pub name: SurfaceName,
    pub me: MeName,
    #[serde(default)]
    pub feed: Feed,
}

impl Surface {
    /// The surface with this number.
    pub fn find(surfaces: &[Surface], id: SurfaceId) -> Option<&Surface> {
        surfaces.iter().find(|surface| surface.id == id)
    }
}

/// `routes` as `surfaces` have them: a route on a surface shows the surface's ME and feed; a route without one (or of the
/// multiview) has no section. A route on a surface that is not there is left as it is: `check` names it.
pub fn normalized(routes: Vec<Route>, surfaces: &[Surface]) -> Vec<Route> {
    let normal = |mut route: Route| {
        if route.shows == Shown::Multiview {
            route.surface = None;
        }
        match route.surface.map(|id| Surface::find(surfaces, id)) {
            Some(Some(surface)) => {
                if let Shown::Me { me, feed, .. } = &mut route.shows {
                    (*me, *feed) = (surface.me.clone(), surface.feed);
                }
            }
            Some(None) => {}
            None => route.section = None,
        }
        route
    };
    routes.into_iter().map(normal).collect()
}

/// Checks the surfaces against the MEs and the routes: every number once, every ME there, every surface a route names there.
pub fn check(surfaces: &[Surface], routes: &[Route], mes: &[MeName]) -> Result<(), String> {
    let mut ids = HashSet::new();
    for surface in surfaces {
        if !ids.insert(surface.id) {
            return Err(format!("surface {} is there twice", surface.id.0));
        }
        if !mes.contains(&surface.me) {
            return Err(format!("surface \"{}\": there is no ME \"{}\"", surface.name.0, surface.me));
        }
    }
    match routes.iter().find(|route| route.surface.is_some_and(|id| !ids.contains(&id))) {
        Some(route) => Err(format!("output {}: there is no surface {}", crate::show::routing::route::describe(route), route.surface.map_or(0, |id| id.0))),
        None => Ok(()),
    }
}

/// Routes from before surfaces: one that has a section but no surface gets one, a surface for each ME and feed, called after
/// the ME (and the feed, where the ME has several).
pub fn migrated(mut routes: Vec<Route>, mut surfaces: Vec<Surface>) -> (Vec<Route>, Vec<Surface>) {
    let made_before = surfaces.len();
    for route in routes.iter_mut().filter(|route| route.section.is_some() && route.surface.is_none()) {
        let Shown::Me { me, feed, .. } = &route.shows else { continue };
        let made = surfaces[made_before..].iter().find(|surface| surface.me == *me && surface.feed == *feed);
        let id = match made {
            Some(surface) => surface.id,
            None => {
                let id = free_id(&surfaces);
                let name = if surfaces[made_before..].iter().any(|surface| surface.me == *me) { format!("{} {}", me, feed.name()) } else { me.to_string() };
                surfaces.push(Surface { id, name: SurfaceName(name), me: me.clone(), feed: *feed });
                id
            }
        };
        route.surface = Some(id);
    }
    (routes, surfaces)
}

/// A number no surface has.
pub fn free_id(surfaces: &[Surface]) -> SurfaceId {
    SurfaceId(surfaces.iter().map(|surface| surface.id.0 + 1).max().unwrap_or(1))
}

/// `surfaces` with the MEs' new names (old, new).
pub fn on_new_names(surfaces: &[Surface], renamed: &[(MeName, MeName)]) -> Vec<Surface> {
    let follow = |surface: &Surface| match renamed.iter().find(|(old, _)| surface.me == *old) {
        Some((_, new)) => Surface { me: new.clone(), ..surface.clone() },
        None => surface.clone(),
    };
    surfaces.iter().map(follow).collect()
}

#[cfg(test)]
mod tests {
    use crate::show::routing::route::SyphonName;
    use crate::show::settings::FadesWithFtb;
    use super::*;
    use crate::show::routing::route::Sink;
    use crate::show::routing::section::Section;
    use serde_json::json;

    fn wall() -> Surface {
        Surface { id: SurfaceId(1), name: SurfaceName("Wall".into()), me: "LED".into(), feed: Feed::Clean }
    }

    fn on(surface: Option<u32>, me: &str) -> Route {
        Route { surface: surface.map(SurfaceId), section: Some(Section::whole((640, 360))), ..Route::program(Sink::Syphon(SyphonName(format!("{surface:?}"))), &me.into()) }
    }

    #[test]
    fn json_of_a_surface() {
        let text = json!({"id": 1, "name": "Wall", "me": "LED", "feed": "clean"});
        assert_eq!(serde_json::from_value::<Surface>(text.clone()).unwrap(), wall());
        assert_eq!(serde_json::to_value(wall()).unwrap(), text);
        let program: Surface = serde_json::from_value(json!({"id": 2, "name": "Floor", "me": "LED"})).unwrap();
        assert_eq!(program.feed, Feed::Program);
    }

    /// The surface wins: its outputs show its feed; an output on a feed alone shows all of the picture.
    #[test]
    fn routes_follow_their_surface() {
        let routes = normalized(vec![on(Some(1), "STAGE"), on(None, "LED"), Route { surface: Some(SurfaceId(1)), ..Route::floating_multiview(crate::show::routing::output_window::WindowId(3)) }], &[wall()]);
        assert_eq!(routes[0].shows, Shown::Me { me: "LED".into(), feed: Feed::Clean, ftb: FadesWithFtb(true) });
        assert!(routes[0].section.is_some());
        assert_eq!((routes[1].section, routes[1].surface), (None, None));
        assert_eq!(routes[2].surface, None, "the multiview has no surface");
    }

    #[test]
    fn surfaces_checked() {
        let mes = ["LED".into(), "STAGE".into()];
        assert_eq!(check(&[wall()], &[on(Some(1), "LED")], &mes), Ok(()));
        assert!(check(&[wall(), wall()], &[], &mes).unwrap_err().contains("twice"));
        assert!(check(&[Surface { me: "NOPE".into(), ..wall() }], &[], &mes).unwrap_err().contains("NOPE"));
        assert!(check(&[wall()], &[on(Some(2), "LED")], &mes).unwrap_err().contains("no surface 2"));
    }

    /// Sections from before surfaces: one surface per ME and feed, called after the ME.
    #[test]
    fn sections_without_a_surface_get_one() {
        let clean = |route: Route| Route { shows: Shown::Me { me: "LED".into(), feed: Feed::Clean, ftb: FadesWithFtb(true) }, ..route };
        let routes = vec![on(None, "LED"), on(None, "STAGE"), on(None, "LED"), clean(on(None, "LED")), Route { section: None, ..on(None, "LED") }];
        let (routes, surfaces) = migrated(routes, vec![wall()]);
        let names: Vec<(u32, &str)> = surfaces.iter().map(|surface| (surface.id.0, surface.name.0.as_str())).collect();
        assert_eq!(names, [(1, "Wall"), (2, "LED"), (3, "STAGE"), (4, "LED clean")]);
        let ids: Vec<Option<u32>> = routes.iter().map(|route| route.surface.map(|id| id.0)).collect();
        assert_eq!(ids, [Some(2), Some(3), Some(2), Some(4), None]);
    }

    #[test]
    fn surfaces_follow_their_me() {
        assert_eq!(on_new_names(&[wall()], &[("LED".into(), "FLOOR".into())])[0].me, "FLOOR");
        assert_eq!(free_id(&[wall()]), SurfaceId(2));
        assert_eq!(free_id(&[]), SurfaceId(1));
    }
}
