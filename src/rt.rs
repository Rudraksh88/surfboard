//! The host's main loop: calloop, in place of the GLib main context the GTK
//! host ran on (docs/gtk-free-host.md).
//!
//! Everything the host does on its main thread goes through these few calls,
//! which keep GLib's semantics where the host relied on them:
//!
//! - [`spawn`] runs a `!Send` future on the main thread, first polled on the
//!   next loop iteration (`glib::spawn_future_local`);
//! - [`timeout_once`] calls a closure once after a delay; its [`TimerId`]
//!   cancels it (`glib::timeout_add_local_once`, `SourceId::remove`), and
//!   removing one that already fired does nothing (calloop's tokens are
//!   versioned);
//! - [`invoke`] runs a closure on the main thread from any thread
//!   (`MainContext::invoke`);
//! - [`sleep`] and [`with_timeout`] are `glib::timeout_future` and
//!   `glib::future_with_timeout`.
//!
//! Worker threads hand results over through async channels whose receivers
//! are awaited in [`spawn`]ed futures, as before; the executor's wakeups are
//! a calloop ping, so a wake from any thread reaches the loop.

use std::cell::RefCell;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::Duration;

use calloop::futures::Scheduler;
use calloop::ping::Ping;
use calloop::timer::{TimeoutAction, Timer};
use calloop::{EventLoop, LoopHandle, LoopSignal, RegistrationToken};

type Invoked = Box<dyn FnOnce() + Send>;

struct Runtime {
    handle: LoopHandle<'static, ()>,
    scheduler: Scheduler<()>,
    signal: LoopSignal,
}

thread_local! {
    static RUNTIME: RefCell<Option<Runtime>> = const { RefCell::new(None) };
}

/// Closures from other threads, run on the main thread on the next ping.
struct Invoker {
    queue: Mutex<Vec<Invoked>>,
    ping: Ping,
}

static INVOKER: Mutex<Option<Arc<Invoker>>> = Mutex::new(None);

/// Run the main loop on this thread: `init` first (inside the loop, so it can
/// spawn and arm timers), then events until [`quit`].
pub fn run(init: impl FnOnce()) {
    let mut event_loop: EventLoop<'static, ()> = EventLoop::try_new().expect("the main loop can start");
    install(&event_loop);
    init();
    let _ = event_loop.run(None, &mut (), |_| {});
    RUNTIME.with(|runtime| runtime.borrow_mut().take());
}

/// Set up the executor and the cross-thread queue on `event_loop`'s thread.
fn install(event_loop: &EventLoop<'static, ()>) {
    let handle = event_loop.handle();
    let (executor, scheduler) = calloop::futures::executor::<()>().expect("the executor can start");
    handle
        .insert_source(executor, |(), _, _| {})
        .expect("the executor can be inserted");
    let (ping, ping_source) = calloop::ping::make_ping().expect("the main loop can be woken");
    let invoker = Arc::new(Invoker { queue: Mutex::new(Vec::new()), ping });
    let queued = invoker.clone();
    handle
        .insert_source(ping_source, move |_, _, _| {
            let calls = std::mem::take(&mut *queued.queue.lock().unwrap());
            for call in calls {
                call();
            }
        })
        .expect("the wake source can be inserted");
    *INVOKER.lock().unwrap() = Some(invoker);
    let signal = event_loop.get_signal();
    RUNTIME.with(|runtime| *runtime.borrow_mut() = Some(Runtime { handle, scheduler, signal }));
}

/// Stop [`run`] after the current iteration.
pub fn quit() {
    RUNTIME.with(|runtime| {
        if let Some(runtime) = runtime.borrow().as_ref() {
            runtime.signal.stop();
            runtime.signal.wakeup();
        }
    });
}

/// The loop's handle, for sources of the host's own (the edge surface's
/// Wayland queue). Main thread only, inside [`run`].
pub fn handle() -> LoopHandle<'static, ()> {
    RUNTIME.with(|runtime| runtime.borrow().as_ref().expect("inside rt::run").handle.clone())
}

/// Run `future` on the main thread, first polled on the next iteration.
pub fn spawn(future: impl Future<Output = ()> + 'static) {
    RUNTIME.with(|runtime| {
        let runtime = runtime.borrow();
        let runtime = runtime.as_ref().expect("rt::spawn outside rt::run");
        let _ = runtime.scheduler.schedule(future);
    });
}

/// A pending [`timeout_once`]; [`TimerId::remove`] cancels it.
#[derive(Debug)]
pub struct TimerId(RegistrationToken);

impl TimerId {
    /// Cancel the timer. A timer that already fired is gone already.
    pub fn remove(self) {
        RUNTIME.with(|runtime| {
            if let Some(runtime) = runtime.borrow().as_ref() {
                runtime.handle.remove(self.0);
            }
        });
    }
}

/// Call `callback` once, `delay` from now, on the main thread.
pub fn timeout_once(delay: Duration, callback: impl FnOnce() + 'static) -> TimerId {
    let mut callback = Some(callback);
    let token = RUNTIME.with(|runtime| {
        let runtime = runtime.borrow();
        let runtime = runtime.as_ref().expect("rt::timeout_once outside rt::run");
        runtime
            .handle
            .insert_source(Timer::from_duration(delay), move |_, _, _| {
                if let Some(callback) = callback.take() {
                    callback();
                }
                TimeoutAction::Drop
            })
            .expect("a timer can be inserted")
    });
    TimerId(token)
}

/// Run `call` on the main thread; callable from any thread. Before [`run`]
/// has started (or after it ended) the call is dropped.
pub fn invoke(call: impl FnOnce() + Send + 'static) {
    let invoker = INVOKER.lock().unwrap().clone();
    if let Some(invoker) = invoker {
        invoker.queue.lock().unwrap().push(Box::new(call));
        invoker.ping.ping();
    }
}

/// A future that completes `delay` from now.
pub fn sleep(delay: Duration) -> impl Future<Output = ()> {
    let (done, wait) = async_channel::bounded::<()>(1);
    let timer = timeout_once(delay, move || {
        let _ = done.try_send(());
    });
    Sleep { wait: Box::pin(async move { wait.recv().await.ok(); }), timer: Some(timer) }
}

struct Sleep {
    wait: Pin<Box<dyn Future<Output = ()>>>,
    timer: Option<TimerId>,
}

impl Future for Sleep {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
        let poll = self.wait.as_mut().poll(context);
        if poll.is_ready() {
            self.timer = None;
        }
        poll
    }
}

impl Drop for Sleep {
    fn drop(&mut self) {
        if let Some(timer) = self.timer.take() {
            timer.remove();
        }
    }
}

/// `future`'s output, or `Err(())` when `limit` passes first.
pub async fn with_timeout<F: Future>(limit: Duration, future: F) -> Result<F::Output, ()> {
    let mut future = std::pin::pin!(future);
    let mut timer = std::pin::pin!(sleep(limit));
    std::future::poll_fn(move |context| {
        if let Poll::Ready(output) = future.as_mut().poll(context) {
            return Poll::Ready(Ok(output));
        }
        if timer.as_mut().poll(context).is_ready() {
            return Poll::Ready(Err(()));
        }
        Poll::Pending
    })
    .await
}

/// Run `work` on a worker thread; the future resolves with its result
/// (`gio::Subprocess`'s async completion, for the journal read).
pub fn unblock<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> impl Future<Output = Option<T>> {
    let (done, wait) = async_channel::bounded::<T>(1);
    std::thread::spawn(move || {
        let _ = done.send_blocking(work());
    });
    async move { wait.recv().await.ok() }
}

#[cfg(test)]
pub mod test {
    //! A loop for unit tests: run futures and timers until a condition holds.

    use super::*;

    /// Run `init` inside a fresh loop until `done` holds or `limit` passes;
    /// returns whether `done` held.
    pub fn run_until(limit: Duration, init: impl FnOnce(), done: impl Fn() -> bool) -> bool {
        let mut event_loop: EventLoop<'static, ()> = EventLoop::try_new().unwrap();
        install(&event_loop);
        init();
        let deadline = std::time::Instant::now() + limit;
        let held = loop {
            if done() {
                break true;
            }
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            if left.is_zero() {
                break false;
            }
            let _ = event_loop.dispatch(Some(left.min(Duration::from_millis(20))), &mut ());
        };
        RUNTIME.with(|runtime| runtime.borrow_mut().take());
        held
    }

    #[test]
    fn timers_fire_in_order_and_cancelled_ones_never() {
        let fired = std::rc::Rc::new(RefCell::new(Vec::new()));
        let (a, b, c) = (fired.clone(), fired.clone(), fired.clone());
        let check = fired.clone();
        let held = run_until(
            Duration::from_secs(2),
            move || {
                timeout_once(Duration::from_millis(30), move || b.borrow_mut().push("b"));
                timeout_once(Duration::from_millis(10), move || a.borrow_mut().push("a"));
                let cancelled = timeout_once(Duration::from_millis(20), move || c.borrow_mut().push("c"));
                cancelled.remove();
            },
            move || check.borrow().len() == 2,
        );
        assert!(held);
        assert_eq!(*fired.borrow(), ["a", "b"]);
    }

    #[test]
    fn futures_sleep_time_out_and_take_calls_from_other_threads() {
        let log = std::rc::Rc::new(RefCell::new(Vec::<String>::new()));
        let (from_thread, ran) = (Arc::new(Mutex::new(false)), log.clone());
        let flag = from_thread.clone();
        let check = log.clone();
        let held = run_until(
            Duration::from_secs(3),
            move || {
                spawn(async move {
                    sleep(Duration::from_millis(20)).await;
                    ran.borrow_mut().push("slept".into());
                    let late = with_timeout(Duration::from_millis(10), sleep(Duration::from_secs(5))).await;
                    ran.borrow_mut().push(format!("timed out: {}", late.is_err()));
                    let quick = with_timeout(Duration::from_secs(5), async { 7 }).await;
                    ran.borrow_mut().push(format!("quick: {quick:?}"));
                    let worked = unblock(|| 6 * 7).await;
                    ran.borrow_mut().push(format!("worked: {worked:?}"));
                });
                std::thread::spawn(move || invoke(move || *flag.lock().unwrap() = true));
            },
            move || check.borrow().len() == 4 && *from_thread.lock().unwrap(),
        );
        assert!(held, "{:?}", log.borrow());
        assert_eq!(*log.borrow(), ["slept", "timed out: true", "quick: Ok(7)", "worked: Some(42)"]);
    }
}
