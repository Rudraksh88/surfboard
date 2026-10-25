//! The files of a drag over the dock, read natively.
//!
//! WebKit keeps a dropped file list from the page: with files in a drop,
//! `text/uri-list` reads as empty (its file-path privacy) and the only path
//! through is the `text/html` link it generates for the first file. A drop of
//! several files (a Grid selection, Dolphin's) reached the frontend as that one
//! file. A passive drop controller on the web view reads the drag's own file
//! list when the drag enters the dock, and the frontend's drop then stands for
//! that whole list.

use gtk4::prelude::*;
use gtk4::{gdk, gio, glib};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

#[derive(Clone, Default)]
pub struct DroppedFiles(Rc<RefCell<State>>);

#[derive(Default)]
struct State {
    /// Which drag the read in flight belongs to.
    generation: u64,
    uris: Vec<String>,
}

impl DroppedFiles {
    pub fn attach(&self, widget: &impl IsA<gtk4::Widget>) {
        let motion = gtk4::DropControllerMotion::new();
        let state = self.0.clone();
        motion.connect_enter(move |controller, _, _| {
            let generation = {
                let mut state = state.borrow_mut();
                state.generation += 1;
                state.uris.clear();
                state.generation
            };
            let Some(drop) = controller.drop() else {
                return;
            };
            if !drop.formats().contains_type(gdk::FileList::static_type()) {
                return;
            }
            let state = state.clone();
            drop.read_value_async(
                gdk::FileList::static_type(),
                glib::Priority::DEFAULT,
                None::<&gio::Cancellable>,
                move |result| {
                    let Ok(files) = result.and_then(|value| {
                        value
                            .get::<gdk::FileList>()
                            .map_err(|_| glib::Error::new(gio::IOErrorEnum::InvalidData, "no file list"))
                    }) else {
                        return;
                    };
                    let mut state = state.borrow_mut();
                    if state.generation == generation {
                        state.uris = files.files().iter().map(|file| file.uri().to_string()).collect();
                    }
                },
            );
        });
        widget.add_controller(motion);
    }

    /// The URIs a drop stands for, once: the drag's whole file list when it
    /// holds every file the page saw, else what the page saw (a link, or a
    /// drop whose list was still being read).
    pub fn complete(&self, seen: Vec<String>) -> Vec<String> {
        let native = std::mem::take(&mut self.0.borrow_mut().uris);
        expand(native, seen)
    }
}

fn expand(native: Vec<String>, seen: Vec<String>) -> Vec<String> {
    let path = |uri: &str| -> Option<PathBuf> { gio::File::for_uri(uri).path() };
    let paths: Vec<_> = native.iter().map(|uri| path(uri)).collect();
    let covered = !native.is_empty()
        && !seen.is_empty()
        && seen.iter().all(|uri| path(uri).is_some_and(|seen| paths.contains(&Some(seen))));
    if covered {
        native
    } else {
        seen
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn uris(list: &[&str]) -> Vec<String> {
        list.iter().map(|uri| uri.to_string()).collect()
    }

    #[test]
    fn a_drop_stands_for_the_whole_file_list_it_came_from() {
        let native = uris(&["file:///a/one.desktop", "file:///a/two%20x.desktop", "file:///a/three"]);
        assert_eq!(expand(native.clone(), uris(&["file:///a/one.desktop"])), native);
        // The same file however the page spelled it.
        assert_eq!(expand(native.clone(), uris(&["file:///a/two x.desktop"])), native);
    }

    #[test]
    fn otherwise_the_page_decides() {
        let native = uris(&["file:///a/one.desktop", "file:///a/two.desktop"]);
        // A file outside the list: another drag's leftovers.
        assert_eq!(
            expand(native.clone(), uris(&["file:///b/other.desktop"])),
            uris(&["file:///b/other.desktop"])
        );
        assert_eq!(
            expand(native.clone(), uris(&["https://example.org/a"])),
            uris(&["https://example.org/a"])
        );
        // No list read (not files, or not read in time), or nothing seen.
        assert_eq!(expand(vec![], uris(&["file:///a/one.desktop"])), uris(&["file:///a/one.desktop"]));
        assert!(expand(native, vec![]).is_empty());
    }
}
