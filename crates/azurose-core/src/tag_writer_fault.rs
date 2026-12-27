use super::TagWriteError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::enum_variant_names)]
pub(crate) enum Point {
    /// Path backend: after the temp copy is edited, before it is renamed over the original.
    BeforeRename,
    /// Both backends: after the tag is edited in memory, before lofty saves it.
    BeforeSave,
    /// fd backend: after the write-back failed, before the restore starts.
    #[cfg(feature = "fd-io")]
    BeforeRestore,
}

#[cfg(test)]
thread_local! {
    static ARMED: std::cell::Cell<Option<Point>> = const { std::cell::Cell::new(None) };
    static HITS: std::cell::RefCell<Vec<Point>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(test)]
pub(crate) fn arm(point: Option<Point>) {
    ARMED.with(|a| a.set(point));
}

#[cfg(test)]
pub(crate) fn take_hits() -> Vec<Point> {
    HITS.with(|h| std::mem::take(&mut *h.borrow_mut()))
}

/// Fails if `point` is armed (and disarms it).
pub(super) fn check(point: Point) -> Result<(), TagWriteError> {
    #[cfg(test)]
    {
        hit(point);
        if ARMED.with(|a| a.get()) == Some(point) {
            ARMED.with(|a| a.set(None));
            return Err(TagWriteError::Lofty(format!("injected failure at {point:?}")));
        }
    }
    let _ = point;
    Ok(())
}

/// Records that `point` was reached.
#[cfg(any(test, feature = "fd-io"))]
pub(super) fn hit(point: Point) {
    #[cfg(test)]
    HITS.with(|h| h.borrow_mut().push(point));
    let _ = point;
}
