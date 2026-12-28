//! Decides which apps work, and stops those that take too much.
//!
//! Few apps work at once, so that voice keeps a core. App code only runs while
//! it answers. Ending the page is the one way to stop code at once on every
//! system, so that happens whenever something is over a limit. The other apps
//! start again when someone needs them, and are asked again if they were busy.

use std::{
    collections::{HashMap, VecDeque},
    time::Duration,
};

use serde::Serialize;
use serde_json::{Value, json};
use tokio::{
    sync::{mpsc, oneshot},
    time::{Instant, sleep_until},
};
use ts_rs::TS;

/// How often Sideband looks at apps that are working. The fastest one took
/// 12 MB in every millisecond.
const LOOK: Duration = Duration::from_millis(50);
/// Looks that an app may take for one answer: a second. The first can come
/// early. Looks don't count while the computer sleeps.
const MOST_LOOKS: u32 = 20;
/// Bytes that all apps together may add to an empty page.
const MOST_MEMORY: u64 = 512 << 20;
/// Apps that stay ready. More than that, and the one unused longest ends.
const MOST_READY: usize = 20;
/// The worker's own limit, in case an app got around it.
const MOST_TEXT: usize = 262_144;

/// Leave at least half of the cores to voice and everything else. An app needs
/// about a millisecond, so more than four at once only helps those that are
/// stuck. The measurements are in `experiments/app-isolation/README.md`.
pub fn most_working(cores: usize) -> usize {
    (cores / 2).clamp(1, 4)
}

/// Where apps run. Everything in it ends together.
pub trait Page: Send + 'static {
    /// Open an empty page, and settle when it can be told something.
    fn open(&mut self) -> impl Future<Output = bool> + Send;
    fn tell(&self, message: Message<'_>);
    /// Bytes in use, counted in one or more ways. Nothing if the page is gone.
    fn memory(&self) -> Option<Vec<u64>>;
    fn end(&mut self);
}

#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum Message<'a> {
    Ask {
        n: u64,
        app: &'a str,
        question: &'a Value,
    },
    End {
        end: &'a str,
    },
}

pub type Tell = oneshot::Sender<Result<String, AppFailure>>;

pub enum Event {
    Start {
        app: String,
        code: String,
        tell: Tell,
    },
    Ask {
        app: String,
        question: Value,
        tell: Tell,
    },
    Stop {
        app: String,
    },
    Answered {
        n: u64,
        answer: Result<String, String>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct AppFailure {
    why: Why,
    message: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(
    export,
    export_to = "../../src/lib/generated/",
    rename = "AppFailureWhy"
)]
enum Why {
    Failed,
    Time,
    Memory,
    /// No app can run on this computer. The message says what would help, if
    /// anything does.
    Unavailable,
}

impl AppFailure {
    fn new(why: Why, message: &str) -> Self {
        Self {
            why,
            message: message.chars().take(500).collect(),
        }
    }
    pub fn failed(message: &str) -> Self {
        Self::new(Why::Failed, message)
    }
    pub fn unavailable(message: &str) -> Self {
        Self::new(Why::Unavailable, message)
    }
    pub fn stopped() -> Self {
        Self::failed("The app was stopped.")
    }
    fn time() -> Self {
        Self::new(Why::Time, "The app took too long.")
    }
    fn memory() -> Self {
        Self::new(Why::Memory, "The app used too much memory.")
    }
}

enum App {
    /// The question that starts it.
    Runs(Value),
    /// Ended for good, and everything asked of it fails with this.
    Stopped(AppFailure),
}

struct Job {
    app: String,
    /// Without one, the app only starts.
    question: Option<Value>,
    /// Gone when nobody waits for the answer.
    tell: Option<Tell>,
    /// It was busy when memory ran out, so it runs again on an empty page with
    /// nothing beside it. Then there is no doubt about whose memory it is.
    alone: bool,
}

impl Job {
    fn finish(&mut self, answer: Result<String, AppFailure>) {
        if let Some(tell) = self.tell.take() {
            let _ = tell.send(answer);
        }
    }
}

struct Work {
    job: Job,
    n: u64,
    starting: bool,
    looks: u32,
}

struct Runner<P> {
    page: P,
    most: usize,
    /// What an empty page uses. Nothing while no page is open.
    empty: Option<Vec<u64>>,
    apps: HashMap<String, App>,
    /// Apps on the page. The one unused longest comes first.
    ready: Vec<String>,
    jobs: VecDeque<Job>,
    working: Vec<Work>,
    count: u64,
}

pub async fn run<P: Page>(page: P, most: usize, mut events: mpsc::UnboundedReceiver<Event>) {
    let mut runner = Runner {
        page,
        most,
        empty: None,
        apps: HashMap::new(),
        ready: Vec::new(),
        jobs: VecDeque::new(),
        working: Vec::new(),
        count: 0,
    };
    let mut look = Instant::now();
    loop {
        let busy = !runner.working.is_empty();
        tokio::select! {
            biased;
            () = sleep_until(look), if busy => {
                runner.look();
                runner.next().await;
                look = Instant::now() + LOOK;
            }
            event = events.recv() => {
                let Some(event) = event else { return };
                runner.take(event);
                runner.next().await;
                if !busy {
                    look = Instant::now() + LOOK;
                }
            }
        }
    }
}

impl<P: Page> Runner<P> {
    fn take(&mut self, event: Event) {
        match event {
            Event::Start { app, code, tell } => {
                let start = json!({ "kind": "start", "code": code });
                self.apps.insert(app.clone(), App::Runs(start));
                self.add(app, None, tell);
            }
            Event::Ask {
                app,
                question,
                tell,
            } => self.add(app, Some(question), tell),
            Event::Stop { app } => self.stop(&app),
            Event::Answered { n, answer } => self.answered(n, answer),
        }
    }

    fn add(&mut self, app: String, question: Option<Value>, tell: Tell) {
        let mut job = Job {
            app,
            question,
            tell: Some(tell),
            alone: false,
        };
        match self.apps.get(&job.app) {
            Some(App::Runs(_)) => self.jobs.push_back(job),
            Some(App::Stopped(why)) => job.finish(Err(why.clone())),
            None => job.finish(Err(AppFailure::stopped())),
        }
    }

    /// Start as much of the waiting work as may run now.
    async fn next(&mut self) {
        while self.working.len() < self.most && !self.working.iter().any(|work| work.job.alone) {
            let free = |job: &Job| !self.working.iter().any(|work| work.job.app == job.app);
            let Some(index) = self.jobs.iter().position(free) else {
                return;
            };
            let alone = self.jobs[index].alone;
            if self.over() || (alone && !self.ready.is_empty()) {
                // The next look ends the page if something is wrong with it.
                if !self.working.is_empty() {
                    return;
                }
                self.end_page();
                if self.page.open().await {
                    self.empty = self.page.memory();
                }
                if self.empty.is_none() {
                    for mut job in std::mem::take(&mut self.jobs) {
                        job.finish(Err(AppFailure::unavailable("")));
                    }
                    return;
                }
            }
            if let Some(job) = self.jobs.remove(index) {
                self.work(job);
            }
        }
    }

    fn work(&mut self, mut job: Job) {
        let Some(App::Runs(start)) = self.apps.get(&job.app) else {
            return job.finish(Err(AppFailure::stopped()));
        };
        let place = self.ready.iter().position(|app| *app == job.app);
        if let Some(place) = place {
            self.ready.remove(place);
        } else if self.ready.len() >= MOST_READY {
            let busy = |app: &String| self.working.iter().any(|work| work.job.app == *app);
            if let Some(unused) = self.ready.iter().position(|app| !busy(app)) {
                let end = self.ready.remove(unused);
                self.page.tell(Message::End { end: &end });
            }
        }
        self.ready.push(job.app.clone());
        self.count += 1;
        let question = match &job.question {
            Some(question) if place.is_some() => question,
            _ => start,
        };
        self.page.tell(Message::Ask {
            n: self.count,
            app: &job.app,
            question,
        });
        self.working.push(Work {
            n: self.count,
            starting: place.is_none(),
            looks: 0,
            job,
        });
    }

    fn answered(&mut self, n: u64, answer: Result<String, String>) {
        // A page that has ended can still have an answer on its way.
        let Some(index) = self.working.iter().position(|work| work.n == n) else {
            return;
        };
        let work = &mut self.working[index];
        let answer = match answer {
            Ok(text) if text.len() > MOST_TEXT => Err("That is too large.".to_owned()),
            answer => answer,
        };
        if let (true, Ok(_), Some(_), Some(question)) =
            (work.starting, &answer, &work.job.tell, &work.job.question)
        {
            self.count += 1;
            work.n = self.count;
            work.starting = false;
            return self.page.tell(Message::Ask {
                n: work.n,
                app: &work.job.app,
                question,
            });
        }
        let mut work = self.working.remove(index);
        let answer = answer.map_err(|why| AppFailure::failed(&why));
        // An app that can't start is no use later either.
        let broken = answer.as_ref().err().filter(|_| work.starting).cloned();
        if let (Some(why), Some(app)) = (broken, self.apps.get_mut(&work.job.app)) {
            *app = App::Stopped(why);
        }
        if !matches!(self.apps.get(&work.job.app), Some(App::Runs(_))) {
            self.unload(&work.job.app);
        }
        work.job.finish(answer);
    }

    /// Nobody needs the app any more. One that is busy ends when it answers, or
    /// when its time is up.
    fn stop(&mut self, app: &str) {
        self.apps.remove(app);
        self.refuse(app, &AppFailure::stopped());
        let mut busy = false;
        for work in self.working.iter_mut().filter(|work| work.job.app == app) {
            busy = true;
            work.job.finish(Err(AppFailure::stopped()));
        }
        if !busy {
            self.unload(app);
        }
    }

    fn refuse(&mut self, app: &str, why: &AppFailure) {
        self.jobs.retain_mut(|job| {
            let keep = job.app != app;
            if !keep {
                job.finish(Err(why.clone()));
            }
            keep
        });
    }

    fn unload(&mut self, app: &str) {
        if let Some(place) = self.ready.iter().position(|ready| ready == app) {
            self.ready.remove(place);
            self.page.tell(Message::End { end: app });
        }
    }

    /// Whether the page is gone, or uses more than it may.
    fn over(&self) -> bool {
        let (Some(empty), Some(memory)) = (&self.empty, self.page.memory()) else {
            return true;
        };
        let mut added = memory.iter().zip(empty);
        added.any(|(now, empty)| now.saturating_sub(*empty) > MOST_MEMORY)
    }

    fn end_page(&mut self) {
        self.page.end();
        self.empty = None;
        self.ready.clear();
    }

    fn look(&mut self) {
        for work in &mut self.working {
            work.looks += 1;
        }
        let late = |work: &Work| work.looks > MOST_LOOKS;
        let over = self.over();
        if !over && !self.working.iter().any(late) {
            return;
        }
        self.end_page();
        for work in std::mem::take(&mut self.working).into_iter().rev() {
            let why = if late(&work) {
                AppFailure::time()
            } else if over && work.job.alone {
                AppFailure::memory()
            } else {
                let mut job = work.job;
                job.alone |= over;
                if job.tell.is_some() {
                    self.jobs.push_front(job);
                }
                continue;
            };
            let mut job = work.job;
            if let Some(app) = self.apps.get_mut(&job.app) {
                *app = App::Stopped(why.clone());
            }
            self.refuse(&job.app, &why);
            job.finish(Err(why));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use tokio::time::sleep;

    use super::*;

    const MB: u64 = 1 << 20;

    #[derive(Default)]
    struct Seen {
        /// How often a page was opened.
        opened: usize,
        /// What was said to the page that is open now.
        told: Vec<Value>,
        memory: Option<u64>,
        refuses: bool,
    }
    #[derive(Clone, Default)]
    struct FakePage(Arc<Mutex<Seen>>);
    impl Page for FakePage {
        async fn open(&mut self) -> bool {
            sleep(Duration::from_millis(45)).await;
            let mut seen = self.0.lock().unwrap();
            if seen.refuses {
                return false;
            }
            seen.opened += 1;
            seen.told.clear();
            seen.memory = Some(20 * MB);
            true
        }
        fn tell(&self, message: Message<'_>) {
            let message = serde_json::to_value(message).unwrap();
            self.0.lock().unwrap().told.push(message);
        }
        fn memory(&self) -> Option<Vec<u64>> {
            self.0.lock().unwrap().memory.map(|bytes| vec![0, bytes])
        }
        fn end(&mut self) {
            self.0.lock().unwrap().memory = None;
        }
    }

    type Told = oneshot::Receiver<Result<String, AppFailure>>;
    struct Test {
        page: FakePage,
        events: mpsc::UnboundedSender<Event>,
    }
    impl Test {
        fn new() -> Self {
            let page = FakePage::default();
            let (events, asked) = mpsc::unbounded_channel();
            tokio::spawn(run(page.clone(), 2, asked));
            Self { page, events }
        }
        fn start(&self, app: &str) -> Told {
            let (tell, told) = oneshot::channel();
            let (app, code) = (app.to_owned(), format!("code of {app}"));
            let _ = self.events.send(Event::Start { app, code, tell });
            told
        }
        fn ask(&self, app: &str, question: &str) -> Told {
            let (tell, told) = oneshot::channel();
            let _ = self.events.send(Event::Ask {
                app: app.to_owned(),
                question: question.into(),
                tell,
            });
            told
        }
        /// What each app was asked last, in the order they were asked. A start
        /// shows as `+`, and an app that has ended as `-`.
        async fn told(&self) -> Vec<String> {
            sleep(Duration::from_millis(1)).await;
            let seen = self.page.0.lock().unwrap();
            let show = |message: &Value| match (&message["end"], &message["question"]) {
                (Value::String(app), _) => format!("-{app}"),
                (_, Value::String(question)) => format!("{} {question}", text(&message["app"])),
                (_, start) => {
                    let app = text(&message["app"]);
                    assert_eq!(start["code"], format!("code of {app}"));
                    format!("+{app}")
                }
            };
            seen.told.iter().map(show).collect()
        }
        /// Answers the last thing that the app was asked.
        async fn answer(&self, app: &str, answer: Result<&str, &str>) {
            sleep(Duration::from_millis(1)).await;
            let n = {
                let seen = self.page.0.lock().unwrap();
                let mut asked = seen.told.iter().rev();
                let last = asked.find(|message| message["app"] == app);
                last.and_then(|message| message["n"].as_u64())
            };
            let answer = answer.map(str::to_owned).map_err(str::to_owned);
            let _ = self.events.send(Event::Answered {
                n: n.expect("the app was asked nothing"),
                answer,
            });
            sleep(Duration::from_millis(1)).await;
        }
        async fn ready(&self, app: &str) {
            let ready = self.start(app);
            sleep(Duration::from_millis(50)).await;
            self.answer(app, Ok("null")).await;
            ready.await.unwrap().unwrap();
        }
        fn uses(&self, megabytes: u64) {
            self.page.0.lock().unwrap().memory = Some(megabytes * MB);
        }
        fn opened(&self) -> usize {
            self.page.0.lock().unwrap().opened
        }
    }
    fn text(value: &Value) -> &str {
        value.as_str().unwrap()
    }

    #[test]
    fn at_least_half_of_the_cores_stay_free() {
        let most: Vec<_> = [1, 2, 3, 4, 6, 8, 14, 24].map(most_working).into();
        assert_eq!(most, [1, 1, 1, 2, 3, 4, 4, 4]);
    }

    #[tokio::test(start_paused = true)]
    async fn an_app_starts_once_and_answers_one_question_at_a_time() {
        let test = Test::new();
        assert_eq!(test.opened(), 0);
        test.ready("a").await;
        let (first, second) = (test.ask("a", "one"), test.ask("a", "two"));
        assert_eq!(test.told().await, ["+a", "a one"]);
        test.answer("a", Ok("1")).await;
        assert_eq!(first.await.unwrap(), Ok("1".into()));
        assert_eq!(test.told().await, ["+a", "a one", "a two"]);
        test.answer("a", Err("No dice")).await;
        assert_eq!(second.await.unwrap(), Err(AppFailure::failed("No dice")));
        // It can go on after an error.
        let third = test.ask("a", "three");
        test.answer("a", Ok(&"x".repeat(MOST_TEXT + 1))).await;
        assert_eq!(
            third.await.unwrap(),
            Err(AppFailure::failed("That is too large."))
        );
        assert_eq!(test.opened(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn an_app_that_cannot_start_ends() {
        let test = Test::new();
        let ready = test.start("a");
        sleep(Duration::from_millis(50)).await;
        test.answer("a", Err("Unexpected token")).await;
        let why = Err(AppFailure::failed("Unexpected token"));
        assert_eq!(ready.await.unwrap(), why);
        assert_eq!(test.told().await, ["+a", "-a"]);
        assert_eq!(test.ask("a", "one").await.unwrap(), why);
    }

    #[tokio::test(start_paused = true)]
    async fn time_stops_the_slow_app_only_and_the_other_is_asked_again() {
        let test = Test::new();
        test.ready("slow").await;
        test.ready("fine").await;
        let slow = test.ask("slow", "one");
        let waiting = test.ask("slow", "two");
        sleep(Duration::from_millis(600)).await;
        let fine = test.ask("fine", "one");
        let from = Instant::now();
        let why = Err(AppFailure::time());
        assert_eq!(slow.await.unwrap(), why);
        let took = from.elapsed().as_millis();
        assert!((400..=460).contains(&took), "stopped after {took} ms more");
        assert_eq!(waiting.await.unwrap(), why);
        sleep(Duration::from_millis(50)).await;
        assert_eq!(test.opened(), 2);
        // It has to start again first.
        assert_eq!(test.told().await, ["+fine"]);
        test.answer("fine", Ok("null")).await;
        assert_eq!(test.told().await, ["+fine", "fine one"]);
        test.answer("fine", Ok("1")).await;
        assert_eq!(fine.await.unwrap(), Ok("1".into()));
        assert_eq!(test.ask("slow", "three").await.unwrap(), why);
        assert_eq!(test.opened(), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn the_time_counts_again_for_each_answer() {
        let test = Test::new();
        test.ready("a").await;
        for _ in 0..3 {
            let answer = test.ask("a", "one");
            sleep(Duration::from_millis(950)).await;
            test.answer("a", Ok("1")).await;
            assert_eq!(answer.await.unwrap(), Ok("1".into()));
        }
        assert_eq!(test.opened(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn memory_stops_the_app_that_took_it_and_never_another() {
        let test = Test::new();
        test.ready("fine").await;
        test.ready("hog").await;
        let (fine, hog) = (test.ask("fine", "one"), test.ask("hog", "one"));
        test.told().await;
        // As much as is allowed.
        test.uses(532);
        sleep(Duration::from_millis(100)).await;
        assert_eq!(test.opened(), 1);
        test.uses(533);
        sleep(Duration::from_millis(100)).await;
        // Either could have done it, so they go one at a time.
        assert_eq!(test.opened(), 2);
        assert_eq!(test.told().await, ["+fine"]);
        test.answer("fine", Ok("null")).await;
        test.answer("fine", Ok("1")).await;
        assert_eq!(fine.await.unwrap(), Ok("1".into()));
        // The next one gets an empty page, or it could be blamed for this.
        sleep(Duration::from_millis(50)).await;
        assert_eq!(test.opened(), 3);
        assert_eq!(test.told().await, ["+hog"]);
        test.answer("hog", Ok("null")).await;
        test.uses(533);
        assert_eq!(hog.await.unwrap(), Err(AppFailure::memory()));
        let again = test.ask("fine", "two");
        sleep(Duration::from_millis(50)).await;
        assert_eq!(test.told().await, ["+fine"]);
        test.answer("fine", Ok("null")).await;
        test.answer("fine", Ok("2")).await;
        assert_eq!(again.await.unwrap(), Ok("2".into()));
    }

    #[tokio::test(start_paused = true)]
    async fn a_page_that_dies_or_keeps_too_much_is_replaced() {
        let test = Test::new();
        test.ready("a").await;
        for memory in [None, Some(900 * MB)] {
            let opened = test.opened();
            // Nobody is busy, so nobody is to blame.
            test.page.0.lock().unwrap().memory = memory;
            let answer = test.ask("a", "one");
            sleep(Duration::from_millis(50)).await;
            assert_eq!(test.opened(), opened + 1);
            test.answer("a", Ok("null")).await;
            test.answer("a", Ok("1")).await;
            assert_eq!(answer.await.unwrap(), Ok("1".into()));
        }
        // Whoever makes the page crash again when it runs alone is stopped.
        let answer = test.ask("a", "crash");
        for _ in 0..2 {
            test.told().await;
            test.page.0.lock().unwrap().memory = None;
            sleep(Duration::from_millis(100)).await;
        }
        assert_eq!(answer.await.unwrap(), Err(AppFailure::memory()));
    }

    #[tokio::test(start_paused = true)]
    async fn two_apps_work_at_once_and_a_stopped_one_counts_until_it_answers() {
        let test = Test::new();
        test.ready("a").await;
        test.ready("b").await;
        let (a, b) = (test.ask("a", "one"), test.ask("b", "one"));
        let _c = test.start("c");
        let _ = test.events.send(Event::Stop { app: "a".into() });
        assert_eq!(a.await.unwrap(), Err(AppFailure::stopped()));
        assert_eq!(test.told().await, ["+a", "+b", "a one", "b one"]);
        test.answer("a", Ok("1")).await;
        assert_eq!(test.told().await[4..], ["-a", "+c"]);
        assert_eq!(
            test.ask("a", "two").await.unwrap(),
            Err(AppFailure::stopped())
        );
        // One that is idle ends at once.
        test.answer("b", Ok("1")).await;
        b.await.unwrap().unwrap();
        let _ = test.events.send(Event::Stop { app: "b".into() });
        assert_eq!(test.told().await[6..], ["-b"]);
        assert_eq!(test.opened(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn a_stopped_app_that_never_answers_is_not_asked_again() {
        let test = Test::new();
        test.ready("a").await;
        let _a = test.ask("a", "one");
        let _ = test.events.send(Event::Stop { app: "a".into() });
        sleep(Duration::from_millis(1200)).await;
        assert_eq!(test.page.0.lock().unwrap().memory, None);
        assert_eq!(test.opened(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn the_app_unused_longest_makes_room_and_starts_again_when_needed() {
        let test = Test::new();
        for i in 0..MOST_READY {
            test.ready(&format!("{i}")).await;
        }
        let used = test.ask("0", "one");
        test.answer("0", Ok("1")).await;
        used.await.unwrap().unwrap();
        test.ready("new").await;
        assert_eq!(test.told().await[MOST_READY + 1..], ["-1", "+new"]);
        let _again = test.ask("1", "one");
        assert_eq!(test.told().await[MOST_READY + 3..], ["-2", "+1"]);
    }

    #[tokio::test(start_paused = true)]
    async fn no_app_runs_on_a_page_that_cannot_be_opened_or_measured() {
        let test = Test::new();
        test.page.0.lock().unwrap().refuses = true;
        let failed = test.start("a").await.unwrap().unwrap_err();
        assert_eq!(failed, AppFailure::unavailable(""));
        test.page.0.lock().unwrap().refuses = false;
        let _later = test.ask("a", "one");
        sleep(Duration::from_millis(50)).await;
        assert_eq!(test.told().await, ["+a"]);
    }

    #[tokio::test(start_paused = true)]
    async fn an_answer_from_a_page_that_has_ended_is_ignored() {
        let test = Test::new();
        test.ready("a").await;
        let _slow = test.ask("a", "one");
        let _ = test.events.send(Event::Answered {
            n: 1,
            answer: Ok("old".into()),
        });
        let _next = test.ask("a", "two");
        assert_eq!(test.told().await, ["+a", "a one"]);
    }
}
