use rune::Tx;
use std::{
    sync::mpsc::{self, Receiver, TryRecvError},
    time::Duration,
};

#[derive(Default)]
pub(crate) enum Load<T> {
    #[default]
    Idle,
    Pending(Receiver<Result<T, String>>),
    Ready(T),
    Failed(String),
}
impl<T: Send + 'static> Load<T> {
    pub(crate) fn start(&mut self, job: impl FnOnce() -> Result<T, String> + Send + 'static) {
        let (sender, receiver) = mpsc::channel();
        *self = match std::thread::Builder::new().spawn(move || {
            let _ = sender.send(job());
        }) {
            Ok(_) => Self::Pending(receiver),
            Err(error) => Self::Failed(error.to_string()),
        };
    }
    pub(crate) fn poll(&mut self, tx: &mut Tx) -> bool {
        let Self::Pending(receiver) = self else {
            return false;
        };
        *self = match receiver.try_recv() {
            Ok(Ok(value)) => Self::Ready(value),
            Ok(Err(message)) => Self::Failed(message),
            Err(TryRecvError::Disconnected) => Self::Failed("Could not load data".into()),
            Err(TryRecvError::Empty) => {
                tx.wake_after(Duration::from_millis(32));
                return false;
            }
        };
        true
    }
}
