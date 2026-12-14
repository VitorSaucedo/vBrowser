//! Bridge that lets Servo wake the embedder's event loop.

use std::sync::Arc;

/// Wakes the embedder's event loop when Servo has work to do.
///
/// Servo may call it from any thread. The embedder must then call
/// [`crate::Engine::spin`] on the thread that owns the [`crate::Engine`].
#[derive(Clone)]
pub struct EngineWaker(Arc<dyn Fn() + Send + Sync>);

impl EngineWaker {
    /// Wraps a thread-safe callback, usually one that posts an event to the UI loop.
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
        Self(Arc::new(wake))
    }
}

impl servo::EventLoopWaker for EngineWaker {
    fn clone_box(&self) -> Box<dyn servo::EventLoopWaker> {
        Box::new(self.clone())
    }

    fn wake(&self) {
        (self.0)();
    }
}
