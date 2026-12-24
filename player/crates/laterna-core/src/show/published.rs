//! `Published`: a finished value handed from the one thread that makes it to those that read it. The one that makes it keeps
//! the `Published`; a thread that reads gets a `Reader`, which cannot change it and never waits.

use std::sync::Arc;

use arc_swap::ArcSwap;

/// The writer's end.
#[derive(Default)]
pub struct Published<T>(Arc<ArcSwap<T>>);

/// A reader's end. Clones read the same.
pub struct Reader<T>(Arc<ArcSwap<T>>);

impl<T> Published<T> {
    pub fn new(value: T) -> Published<T> {
        Published(Arc::new(ArcSwap::from_pointee(value)))
    }

    /// The readers get `value` from now on.
    pub fn set(&self, value: Arc<T>) {
        self.0.store(value);
    }

    /// The readers get `value` from now on; an equal one they have already stays the same `Arc`.
    pub fn set_if_new(&self, value: T)
    where
        T: PartialEq,
    {
        if **self.0.load() != value {
            self.set(Arc::new(value));
        }
    }

    pub fn get(&self) -> Arc<T> {
        self.0.load_full()
    }

    pub fn reader(&self) -> Reader<T> {
        Reader(self.0.clone())
    }
}

impl<T> Reader<T> {
    /// The value as it was last published, whole.
    pub fn get(&self) -> Arc<T> {
        self.0.load_full()
    }
}

impl<T> Clone for Reader<T> {
    fn clone(&self) -> Reader<T> {
        Reader(self.0.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readers_get_what_was_published_last() {
        let published = Published::new(1);
        let reader = published.reader();
        let before = reader.get();
        published.set_if_new(1);
        assert!(Arc::ptr_eq(&before, &reader.clone().get()), "an equal one: the same");
        published.set(Arc::new(2));
        assert_eq!((*before, *reader.get(), *published.get()), (1, 2, 2), "what somebody holds stays as it is");
    }
}
