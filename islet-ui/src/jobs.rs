//! Optional background jobs for keyed components. Scopes and signals stay
//! on the UI thread. Only plain inputs, cancellation tokens and results travel.
use crate::{Scope, Signal};
use std::{
    any::Any,
    cell::{Cell, RefCell},
    collections::{HashMap, VecDeque},
    hash::Hash,
    rc::{Rc, Weak},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Condvar, Mutex,
    },
};

/// Check in long loops or between I/O requests. The UI will also discard
/// a result that races with a changed dependency or a removed component.
#[derive(Clone, Debug, Default)]
pub struct Cancellation(Arc<AtomicBool>);
impl Cancellation {
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
    fn cancel(&self) {
        self.0.store(true, Ordering::Release)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Resource<T> {
    /// An offscreen snapshot without a TaskHub does not start background work.
    Idle,
    Pending,
    Ready(Rc<T>),
    Failed(Rc<str>),
}
impl<T> Clone for Resource<T> {
    fn clone(&self) -> Self {
        match self {
            Self::Idle => Self::Idle,
            Self::Pending => Self::Pending,
            Self::Ready(value) => Self::Ready(value.clone()),
            Self::Failed(reason) => Self::Failed(reason.clone()),
        }
    }
}
type Job = Box<dyn FnOnce() + Send>;
type ResultValue = Result<Box<dyn Any + Send>, String>;
type Reply = (u64, ResultValue);
type Completion = Box<dyn FnOnce(ResultValue)>;
#[derive(Default)]
struct QueueState {
    closed: bool,
    waiting: VecDeque<(Cancellation, Job)>,
}
#[derive(Default)]
struct Queue {
    state: Mutex<QueueState>,
    available: Condvar,
}
impl Queue {
    fn run(&self) {
        loop {
            let (token, job) = {
                let mut state = self.state.lock().unwrap();
                loop {
                    if state.closed {
                        return;
                    }
                    if let Some(job) = state.waiting.pop_front() {
                        break job;
                    }
                    state = self.available.wait(state).unwrap();
                }
            };
            if !token.is_cancelled() {
                job()
            }
        }
    }
}
struct Inner {
    queue: Arc<Queue>,
    started: Cell<bool>,
    next: Cell<u64>,
    receivers: RefCell<HashMap<u64, Completion>>,
    tx: mpsc::Sender<Reply>,
    rx: mpsc::Receiver<Reply>,
    wake: Arc<dyn Fn() + Send + Sync>,
}
impl Inner {
    fn submit(&self, cancel: Cancellation, job: Job) -> Result<(), String> {
        if !self.started.get() {
            for i in 0..2 {
                let queue = self.queue.clone();
                match std::thread::Builder::new()
                    .name(format!("islet-worker-{i}"))
                    .spawn(move || queue.run())
                {
                    Ok(_) => self.started.set(true),
                    Err(e) if i == 0 => return Err(e.to_string()),
                    Err(_) => break,
                }
            }
        }
        let mut state = self.queue.state.lock().unwrap();
        state.waiting.retain(|(t, _)| !t.is_cancelled());
        if state.waiting.len() >= 64 {
            return Err("Background queue is full".into());
        }
        state.waiting.push_back((cancel, job));
        drop(state);
        self.queue.available.notify_one();
        Ok(())
    }
}
impl Drop for Inner {
    fn drop(&mut self) {
        let mut state = self.queue.state.lock().unwrap();
        state.closed = true;
        let pending = std::mem::take(&mut state.waiting);
        drop(state);
        self.queue.available.notify_all();
        drop(pending);
    }
}
/// The window launcher installs one automatically. For an Application,
/// send a small wake message via Proxy, call drain() on receipt, and
/// wrap the mount call with enter(). Workers are started on demand.
#[derive(Clone)]
pub struct TaskHub(Rc<Inner>);
thread_local! {static ACTIVE:RefCell<Vec<TaskHub>>=const{RefCell::new(Vec::new())};}
impl TaskHub {
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
        let (tx, rx) = mpsc::channel();
        Self(Rc::new(Inner {
            queue: Arc::default(),
            next: Cell::new(0),
            started: Cell::new(false),
            receivers: RefCell::default(),
            tx,
            rx,
            wake: Arc::new(wake),
        }))
    }
    pub fn enter<R>(&self, body: impl FnOnce() -> R) -> R {
        struct Exit;
        impl Drop for Exit {
            fn drop(&mut self) {
                ACTIVE.with(|slot| {
                    slot.borrow_mut().pop();
                });
            }
        }
        ACTIVE.with(|slot| slot.borrow_mut().push(self.clone()));
        let _exit = Exit;
        body()
    }
    pub fn drain(&self) -> usize {
        let mut delivered = 0;
        while let Ok((id, value)) = self.0.rx.try_recv() {
            let handle = self.0.receivers.borrow_mut().remove(&id);
            if let Some(f) = handle {
                f(value);
                delivered += 1
            }
        }
        delivered
    }
    pub fn pending(&self) -> usize {
        self.0.receivers.borrow().len()
    }
}
struct Ticket {
    owner: Weak<Inner>,
    id: u64,
    token: Cancellation,
}
impl Drop for Ticket {
    fn drop(&mut self) {
        self.token.cancel();
        if let Some(hub) = self.owner.upgrade() {
            hub.receivers.borrow_mut().remove(&self.id);
        }
    }
}
struct Slot<D, T> {
    deps: D,
    state: Signal<Resource<T>>,
    ticket: Ticket,
}
impl Scope<'_> {
    /// Start work at mount and restart only when dependencies change. The
    /// current component subscribes to the result. No polling is necessary.
    pub fn resource<D, T>(
        &mut self,
        key: impl Hash,
        deps: D,
        work: impl FnOnce(D, Cancellation) -> Result<T, String> + Send + 'static,
    ) -> Resource<T>
    where
        D: PartialEq + Clone + Send + 'static,
        T: Send + 'static,
    {
        let Some(hub) = ACTIVE.with(|s| s.borrow().last().cloned()) else {
            return Resource::Idle;
        };
        let cached = self.remember(key, || None::<Slot<D, T>>);
        let owned = Rc::downgrade(&hub.0);
        if let Some(v) = cached
            .as_ref()
            .filter(|v| v.deps == deps && Weak::ptr_eq(&owned, &v.ticket.owner))
        {
            return v.state.get();
        }
        // Old callbacks are unregistered before queuing the replacement.
        drop(cached.take());
        let id = hub.0.next.get();
        hub.0.next.set(id.wrapping_add(1));
        let token = Cancellation::default();
        let ticket = Ticket {
            owner: owned,
            id,
            token: token.clone(),
        };
        let state = Signal::new(Resource::Pending);
        let output = state.clone();
        hub.0.receivers.borrow_mut().insert(
            id,
            Box::new(move |reply| {
                output.replace(match reply {
                    Ok(value) => {
                        Resource::Ready(Rc::new(*value.downcast::<T>().expect("typed reply")))
                    }
                    Err(reason) => Resource::Failed(reason.into()),
                });
            }),
        );
        let tx = hub.0.tx.clone();
        let wake = hub.0.wake.clone();
        let args = deps.clone();
        let queued = hub.0.submit(
            token.clone(),
            Box::new(move || {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    work(args, token.clone())
                }))
                .unwrap_or_else(|_| Err("Background task panicked".into()))
                .map(|value| Box::new(value) as Box<dyn Any + Send>);
                if !token.is_cancelled() && tx.send((id, result)).is_ok() {
                    wake()
                }
            }),
        );
        if let Err(e) = queued {
            hub.0.receivers.borrow_mut().remove(&id);
            state.replace(Resource::Failed(e.into()));
        }
        let result = state.get();
        *cached = Some(Slot {
            deps,
            state,
            ticket,
        });
        result
    }
}
