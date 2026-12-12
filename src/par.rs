//! Threads. Natively these are `std::thread` itself (re-exported, so nothing changes). The
//! web build (wasm32) has no threads: one core is reported, a spawned job runs at once on
//! the calling thread (its result is ready when `spawn` returns), and `sleep` returns
//! immediately. Work that counts on a background thread therefore blocks the page while it
//! runs there; the results are the same as with one thread natively.

#[cfg(not(target_arch = "wasm32"))]
pub use std::thread::{available_parallelism, scope, sleep, spawn};

/// This process's id (0 in the web build, which has no processes).
pub fn pid() -> u32 {
    #[cfg(not(target_arch = "wasm32"))]
    return std::process::id();
    #[cfg(target_arch = "wasm32")]
    return 0;
}

#[cfg(target_arch = "wasm32")]
pub use web::*;

#[cfg(target_arch = "wasm32")]
mod web {
    use std::marker::PhantomData;
    use std::num::NonZeroUsize;

    pub fn available_parallelism() -> std::io::Result<NonZeroUsize> {
        Ok(NonZeroUsize::MIN)
    }

    pub fn sleep(_: std::time::Duration) {}

    pub struct JoinHandle<T>(Option<T>);

    impl<T> JoinHandle<T> {
        pub fn join(mut self) -> std::thread::Result<T> {
            Ok(self.0.take().expect("joined once"))
        }
        pub fn is_finished(&self) -> bool {
            true
        }
    }

    pub fn spawn<F: FnOnce() -> T + Send + 'static, T: Send + 'static>(f: F) -> JoinHandle<T> {
        JoinHandle(Some(f()))
    }

    pub struct Scope<'scope, 'env: 'scope> {
        _s: PhantomData<&'scope mut &'scope ()>,
        _e: PhantomData<&'env mut &'env ()>,
    }

    pub struct ScopedJoinHandle<'scope, T>(Option<T>, PhantomData<&'scope ()>);

    impl<T> ScopedJoinHandle<'_, T> {
        pub fn join(mut self) -> std::thread::Result<T> {
            Ok(self.0.take().expect("joined once"))
        }
        pub fn is_finished(&self) -> bool {
            true
        }
    }

    impl<'scope> Scope<'scope, '_> {
        pub fn spawn<F: FnOnce() -> T + Send + 'scope, T: Send + 'scope>(
            &'scope self,
            f: F,
        ) -> ScopedJoinHandle<'scope, T> {
            ScopedJoinHandle(Some(f()), PhantomData)
        }
    }

    pub fn scope<'env, F, T>(f: F) -> T
    where
        F: for<'scope> FnOnce(&'scope Scope<'scope, 'env>) -> T,
    {
        f(&Scope { _s: PhantomData, _e: PhantomData })
    }
}
