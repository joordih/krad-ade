use super::*;
use std::net::TcpListener;

const REMOTE: &str = "remote.test";

struct Bench<P> {
    worker: Worker<P>,
    messages: Receiver<Message>,
    profile: Profile,
}

fn silent(request: &Cancellation) -> io::Result<WebAccess> {
    if request.wait(NEVER) {
        return Err(io::ErrorKind::Interrupted.into());
    }
    Err(io::ErrorKind::TimedOut.into())
}

fn remote_access() -> Result<WebAccess, Box<dyn std::error::Error>> {
    let mut access = loopback()?;
    access.bind = TcpListener::bind(access.bind)?.local_addr()?;
    access.names = vec![REMOTE.to_owned()];
    let deadline = Instant::now() + PROMPT;
    while is_open(&access) {
        assert!(Instant::now() < deadline, "the address was not freed");
    }
    Ok(access)
}

fn connect(profile: &Profile) -> Result<Connect, Box<dyn std::error::Error>> {
    let client = InProcess::new(Runtime::start(RuntimeSetup::default())?);
    Ok(Connect::new(client.handle().clone(), &profile.0)?)
}

fn restarted(profile: &Profile) -> Result<Connect, Box<dyn std::error::Error>> {
    let mut connect = connect(profile)?;
    connect.resume();
    Ok(connect)
}

fn is_open(access: &WebAccess) -> bool {
    TcpStream::connect(access.bind).is_ok()
}

fn block_writes(profile: &Profile) -> io::Result<PathBuf> {
    let name = format!(".web-access.json.tmp.{}", std::process::id());
    let blocked = profile.saved().join(name);
    std::fs::create_dir(&blocked)?;
    Ok(blocked)
}

fn bench<P>(name: &str, tailnet: P) -> Result<Bench<P>, Box<dyn std::error::Error>>
where
    P: Fn(&Cancellation) -> io::Result<WebAccess> + Clone + Send + 'static,
{
    let profile = Profile::create(name)?;
    let (answers, messages) = channel();
    let worker = Worker {
        connect: connect(&profile)?,
        tailnet,
        answers,
        preparing: None,
        offered: None,
    };
    Ok(Bench {
        worker,
        messages,
        profile,
    })
}

impl<P> Bench<P>
where
    P: Fn(&Cancellation) -> io::Result<WebAccess> + Clone + Send + 'static,
{
    fn serve_locally(&mut self) -> TestResult {
        write_web_access(&self.profile.saved(), &loopback()?)?;
        self.worker.connect.resume();
        assert!(self.address().is_some());
        Ok(())
    }

    fn address(&self) -> Option<String> {
        self.worker.connect.address().map(str::to_owned)
    }

    fn saved(&self) -> Result<Option<WebAccess>, Box<dyn std::error::Error>> {
        Ok(read_web_access(&self.profile.saved())?)
    }

    fn ask(&mut self) -> Cancellation {
        let request = Cancellation::default();
        let order = Order::TurnOnTailnet(request.clone());
        assert_eq!(self.worker.follow(order), None);
        request
    }

    fn prepared(&self) -> Result<Prepared, Box<dyn std::error::Error>> {
        match self.messages.recv_timeout(PROMPT)? {
            Message::Prepared(prepared) => Ok(prepared),
            Message::Order(_) | Message::Stop => Err("tailscale did not answer".into()),
        }
    }

    fn offer(&mut self) -> Result<Cancellation, Box<dyn std::error::Error>> {
        let request = self.ask();
        let prepared = self.prepared()?;
        let ready = Some(Update::Ready(request.clone()));
        assert_eq!(self.worker.finish(prepared), ready);
        Ok(request)
    }

    fn confirm(&mut self, request: &Cancellation) -> Option<Update> {
        self.worker.follow(Order::ServeTailnet(request.clone()))
    }

    fn cancel(&mut self, request: &Cancellation) {
        request.cancel();
        let order = Order::CancelTailnet(request.clone());
        assert_eq!(self.worker.follow(order), None);
    }
}

#[test]
fn a_cancel_before_the_answer_is_followed_serves_nothing_remote() -> TestResult {
    let remote = remote_access()?;
    let answer = remote.clone();
    let mut bench = bench("before", move |_: &Cancellation| Ok(answer.clone()))?;
    bench.serve_locally()?;
    let local = bench.address();
    let request = bench.ask();
    let prepared = bench.prepared()?;
    request.cancel();
    assert_eq!(bench.worker.finish(prepared), None);
    bench.cancel(&request);
    assert_eq!(bench.confirm(&request), None);
    assert_eq!(bench.address(), local);
    assert_eq!(bench.saved()?, Some(loopback()?));
    assert!(!is_open(&remote));
    Ok(())
}

#[test]
fn a_cancel_after_the_answer_serves_nothing_remote_even_when_nothing_can_be_written() -> TestResult
{
    let remote = remote_access()?;
    let answer = remote.clone();
    let mut bench = bench("after", move |_: &Cancellation| Ok(answer.clone()))?;
    bench.serve_locally()?;
    let local = bench.address();
    let request = bench.offer()?;
    assert!(!is_open(&remote));
    assert_eq!(bench.saved()?, Some(loopback()?));
    let blocked = block_writes(&bench.profile)?;
    bench.cancel(&request);
    assert_eq!(bench.confirm(&request), None);
    assert_eq!(bench.address(), local);
    assert!(!is_open(&remote));

    let Bench {
        worker, profile, ..
    } = bench;
    drop(worker);
    let restarted = restarted(&profile)?;
    assert!(restarted.is_local() && restarted.address().is_some());
    assert!(!is_open(&remote));
    assert_eq!(read_web_access(&profile.saved())?, Some(loopback()?));
    std::fs::remove_dir(blocked)?;
    Ok(())
}

#[test]
fn a_cancel_after_the_answer_keeps_off_what_was_off_after_a_restart() -> TestResult {
    let remote = remote_access()?;
    let answer = remote.clone();
    let mut bench = bench("after-off", move |_: &Cancellation| Ok(answer.clone()))?;
    let request = bench.offer()?;
    bench.cancel(&request);
    assert_eq!(bench.confirm(&request), None);
    assert_eq!(bench.address(), None);
    let Bench {
        worker, profile, ..
    } = bench;
    drop(worker);
    assert_eq!(restarted(&profile)?.address(), None);
    assert!(!is_open(&remote));
    Ok(())
}

#[test]
fn an_answer_nobody_confirmed_is_not_served_after_a_restart() -> TestResult {
    let remote = remote_access()?;
    let answer = remote.clone();
    let mut bench = bench("unconfirmed", move |_: &Cancellation| Ok(answer.clone()))?;
    bench.serve_locally()?;
    bench.offer()?;
    let Bench {
        worker, profile, ..
    } = bench;
    drop(worker);
    let restarted = restarted(&profile)?;
    assert!(restarted.is_local() && restarted.address().is_some());
    assert!(!is_open(&remote));
    Ok(())
}

#[test]
fn a_confirmed_answer_that_cannot_be_saved_is_explained_and_can_be_asked_again() -> TestResult {
    let remote = remote_access()?;
    let answer = remote.clone();
    let mut bench = bench("unsaved", move |_: &Cancellation| Ok(answer.clone()))?;
    bench.serve_locally()?;
    let local = bench.address();
    let request = bench.offer()?;
    let blocked = block_writes(&bench.profile)?;
    assert!(matches!(
        bench.confirm(&request),
        Some(Update::Failed(Operation::Serving, _))
    ));
    assert_eq!(bench.address(), local);
    assert_eq!(bench.saved()?, Some(loopback()?));
    assert!(!is_open(&remote));

    std::fs::remove_dir(blocked)?;
    let again = bench.offer()?;
    assert_eq!(bench.confirm(&again), None);
    assert_eq!(bench.saved()?, Some(remote.clone()));
    assert!(is_open(&remote));
    Ok(())
}

#[test]
fn an_old_cancel_leaves_the_next_request_alone() -> TestResult {
    let mut bench = bench("next", silent)?;
    let first = bench.ask();
    let second = bench.ask();
    assert!(first.is_cancelled());
    let stale = bench.prepared()?;
    assert_eq!(stale.request, first);
    assert_eq!(bench.worker.finish(stale), None);
    bench.cancel(&first);
    assert!(!second.is_cancelled());
    assert!(bench.worker.preparing.is_some());
    Ok(())
}

#[test]
fn an_old_cancel_or_confirmation_leaves_a_later_answer_alone() -> TestResult {
    let remote = remote_access()?;
    let answer = remote.clone();
    let mut bench = bench("later", move |_: &Cancellation| Ok(answer.clone()))?;
    let first = bench.offer()?;
    let second = bench.offer()?;
    assert_eq!(bench.confirm(&first), None);
    assert_eq!(bench.address(), None);
    bench.cancel(&first);
    assert_eq!(bench.confirm(&second), None);
    assert_eq!(bench.saved()?, Some(remote.clone()));
    assert!(is_open(&remote));
    bench.cancel(&first);
    assert!(is_open(&remote));

    let third = bench.offer()?;
    assert_eq!(bench.worker.follow(Order::TurnOff), None);
    assert_eq!(bench.confirm(&third), None);
    assert_eq!(bench.address(), None);
    bench.serve_locally()?;
    let local = bench.address();
    bench.cancel(&second);
    bench.cancel(&third);
    assert_eq!(bench.address(), local);
    Ok(())
}

#[test]
fn a_request_cancelled_while_it_waits_its_turn_never_asks_tailscale() -> TestResult {
    let mut bench = bench("queued", silent)?;
    let request = Cancellation::default();
    request.cancel();
    assert_eq!(bench.worker.follow(Order::TurnOnTailnet(request)), None);
    assert!(bench.worker.preparing.is_none());
    Ok(())
}
