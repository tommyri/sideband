//! The posting guide (`docs/apps/README.md`) and its examples against a real
//! server, so they can't drift apart.

use std::{
    path::PathBuf,
    process::{Command, Output},
};

use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::TcpListener,
    sync::mpsc,
};

use super::*;

const GUIDE: &str = include_str!("../../../../docs/apps/README.md");
const SCRIPT: &str = include_str!("../../../../examples/posting/sideband.py");
const SLACK: &str = include_str!("../../../../examples/posting/slack_and_sideband.py");
const JELLYFIN: &str = include_str!("../../../../examples/posting/jellyfin.handlebars");

/// The text to post, the environment to change and what the script says.
type Case<'a> = (&'a str, &'a [(&'a str, &'a str)], &'a str);

/// A server with one webhook, reachable over HTTPS as in real use.
struct Posting {
    world: World,
    _connection: ss_net::Connection,
    owner: common::Stream,
    webhook: v1::Webhook,
    hook: Hook,
    port: u16,
    fingerprint: String,
}

impl Posting {
    async fn new() -> Self {
        let world = World::new().await;
        let (connection, mut owner) = world.connect().await;
        let welcome = hello(&mut owner, register_owner(&world, "ada").await).await;
        let channel_id = text_named(welcome.snapshot.as_ref().unwrap(), "general");
        let create = Msg::CreateWebhook(v1::CreateWebhook {
            channel_id,
            name: "news".into(),
        });
        let webhook = ack_webhook(&command(&mut owner, 2, create).await);
        let hook = Hook {
            id: id_from_bytes(&webhook.id).unwrap().to_string(),
            token: webhook.token.clone().unwrap(),
        };
        let identity = tls::generate_self_signed(world.dir.path()).await.unwrap();
        let fingerprint = tls::fingerprint(identity.certificates[0].as_ref()).to_string();
        let (port, _task) = common::https(&world.server, world.dir.path()).await;
        Self {
            world,
            _connection: connection,
            owner,
            webhook,
            hook,
            port,
            fingerprint,
        }
    }

    fn path(&self) -> String {
        format!("/api/v1/webhooks/{}/{}", self.hook.id, self.hook.token)
    }

    fn address(&self) -> String {
        format!("https://127.0.0.1:{}{}", self.port, self.path())
    }

    /// Runs `python3` next to the examples, with this server's address.
    async fn python(&self, args: &[&str], env: &[(&str, &str)]) -> Output {
        let mut python = Command::new("python3");
        python
            .args(args)
            .current_dir(examples())
            .env("PYTHONDONTWRITEBYTECODE", "1")
            .env("SIDEBAND_WEBHOOK", self.address())
            .env("SIDEBAND_FINGERPRINT", &self.fingerprint)
            .envs(env.iter().copied());
        let output = run(python).await;
        let shown = said(&output);
        assert!(!shown.contains(&self.hook.token), "leaks the address");
        output
    }

    async fn next(&mut self) -> v1::Message {
        next_message(&mut self.owner).await
    }
}

async fn run(mut command: Command) -> Output {
    let task = tokio::task::spawn_blocking(move || command.output().unwrap());
    timeout(Duration::from_secs(30), task)
        .await
        .unwrap()
        .unwrap()
}

fn examples() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/posting")
}

fn said(output: &Output) -> String {
    let both = [output.stdout.as_slice(), output.stderr.as_slice()].concat();
    String::from_utf8(both).unwrap()
}

fn no_python() -> bool {
    let missing = Command::new("python3").arg("--version").output().is_err();
    if missing {
        eprintln!("python3 is not installed; skipping the Python examples");
    }
    missing
}

/// The guide's first code block in `language` that contains `part`.
fn block(language: &str, part: &str) -> String {
    let fence = format!("```{language}\n");
    let found = GUIDE.split(fence.as_str()).skip(1).find_map(|rest| {
        let code = rest.split("```").next()?;
        code.contains(part).then(|| code.to_owned())
    });
    found.unwrap_or_else(|| panic!("no {language} block with {part}"))
}

/// Accepts plain HTTP posts, answers `ok` and passes on each request.
async fn fake_slack() -> (String, mpsc::UnboundedReceiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}/secret-part", listener.local_addr().unwrap());
    let (sender, receiver) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let mut seen = Vec::new();
            while !seen.ends_with(b"}") && stream.read_buf(&mut seen).await.unwrap() > 0 {}
            let answer = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok";
            stream.write_all(answer).await.unwrap();
            let _ = sender.send(String::from_utf8(seen).unwrap());
        }
    });
    (address, receiver)
}

/// An address where nothing listens.
async fn nothing_there() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    listener.local_addr().unwrap().to_string()
}

#[tokio::test]
async fn the_script_posts_and_explains_what_went_wrong() {
    if no_python() {
        return;
    }
    let mut posting = Posting::new().await;
    let posted = posting.python(&["sideband.py", "Søndag 🎬"], &[]).await;
    assert!(said(&posted).starts_with("posted "), "{}", said(&posted));
    assert!(posted.status.success());
    let message = posting.next().await;
    assert_eq!(message.content, "Søndag 🎬");
    assert_eq!(message.webhook_name.as_deref(), Some("news"));

    let long = "x".repeat(2001);
    let wrong_pin = "0".repeat(64);
    let closed = format!("https://{}{}", nothing_there().await, posting.path());
    let cases: [Case<'_>; 6] = [
        (" ", &[], "content: is empty"),
        (&long, &[], "content: has 2001 characters"),
        ("hi", &[("SIDEBAND_WEBHOOK", "")], "set SIDEBAND_WEBHOOK"),
        ("hi", &[("SIDEBAND_FINGERPRINT", "")], "isn't trusted"),
        (
            "hi",
            &[("SIDEBAND_FINGERPRINT", &wrong_pin)],
            "doesn't match",
        ),
        ("hi", &[("SIDEBAND_WEBHOOK", &closed)], "can't reach"),
    ];
    for (text, env, expected) in cases {
        let output = posting.python(&["sideband.py", text], env).await;
        let shown = said(&output);
        assert!(!output.status.success());
        assert!(shown.starts_with("not posted: "), "{shown}");
        assert!(shown.contains(expected), "{shown}");
    }

    let revoke = Msg::DeleteWebhook(v1::DeleteWebhook {
        webhook_id: posting.webhook.id.clone(),
    });
    command(&mut posting.owner, 3, revoke).await;
    let revoked = posting.python(&["sideband.py", "hi"], &[]).await;
    assert!(said(&revoked).contains("revoked"), "{}", said(&revoked));
}

#[tokio::test]
async fn the_script_waits_when_there_are_too_many_posts() {
    if no_python() {
        return;
    }
    let mut posting = Posting::new().await;
    for _ in 0..30 {
        let (status, _) = post(&posting.world, &posting.hook, &json!({"content": "tick"})).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(posting.next().await.content, "tick");
    }
    let output = posting.python(&["sideband.py", "tock"], &[]).await;
    assert!(output.status.success(), "{}", said(&output));
    assert_eq!(posting.next().await.content, "tock");
}

trait Wire: AsyncRead + AsyncWrite + Send + Unpin {}
impl<T: AsyncRead + AsyncWrite + Send + Unpin> Wire for T {}

/// Passes posts on to the real server and hangs up instead of answering the
/// first `lost` of them. Returns its address and the posts it saw. `scheme`
/// is `http` for examples that need a trusted certificate in real use.
async fn losing_answers(
    posting: &Posting,
    scheme: &str,
    lost: usize,
) -> (String, mpsc::UnboundedReceiver<Value>) {
    let identity = tls::generate_self_signed(posting.world.dir.path())
        .await
        .unwrap();
    let config = rustls::ServerConfig::builder_with_provider(tls::crypto_provider())
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(identity.certificates, identity.private_key)
        .unwrap();
    let acceptor = (scheme == "https").then(|| tokio_rustls::TlsAcceptor::from(Arc::new(config)));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let host = listener.local_addr().unwrap();
    let address = format!("{scheme}://{host}{}", posting.path());
    let routes = posting.world.server.public_routes();
    let path = posting.path();
    let (sender, requests) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        let mut lost = lost;
        loop {
            let (stream, _) = listener.accept().await.unwrap();
            let mut stream: Box<dyn Wire> = match &acceptor {
                Some(acceptor) => Box::new(acceptor.accept(stream).await.unwrap()),
                None => Box::new(stream),
            };
            let mut seen = Vec::new();
            while !seen.ends_with(b"}") && stream.read_buf(&mut seen).await.unwrap() > 0 {}
            let start = seen.windows(4).position(|end| end == b"\r\n\r\n").unwrap();
            let body = seen.split_off(start + 4);
            let _ = sender.send(serde_json::from_slice(&body).unwrap());
            let post = Request::post(&path)
                .header("content-type", "application/json")
                .body(Body::from(body))
                .unwrap();
            let response = routes.clone().oneshot(post).await.unwrap();
            if lost > 0 {
                lost -= 1;
                continue;
            }
            let status = response.status().as_u16();
            let body = axum::body::to_bytes(response.into_body(), 64 * 1024)
                .await
                .unwrap();
            let head = format!(
                "HTTP/1.1 {status} Answer\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            stream.write_all(head.as_bytes()).await.unwrap();
            stream.write_all(&body).await.unwrap();
            stream.shutdown().await.unwrap();
        }
    });
    (address, requests)
}

#[tokio::test]
async fn the_script_tries_again_after_a_lost_answer_and_posts_once() {
    if no_python() {
        return;
    }
    let mut posting = Posting::new().await;
    let (address, mut requests) = losing_answers(&posting, "https", 1).await;
    let env = [("SIDEBAND_WEBHOOK", address.as_str())];
    let output = posting.python(&["sideband.py", "once"], &env).await;
    assert!(output.status.success(), "{}", said(&output));
    let message = posting.next().await;
    assert_eq!(message.content, "once");
    let id = id_from_bytes(&message.id).unwrap();
    assert_eq!(said(&output).trim(), format!("posted {id}"));

    // The same post twice, and a new ID for the next one.
    let first = requests.recv().await.unwrap();
    assert!(first["id"].is_string());
    assert_eq!(requests.recv().await.unwrap(), first);
    let output = posting.python(&["sideband.py", "once"], &env).await;
    assert!(output.status.success(), "{}", said(&output));
    // Another copy of the first post would come before this one.
    assert_ne!(posting.next().await.id, message.id);
    let next = requests.recv().await.unwrap();
    assert!(next["id"].is_string() && next["id"] != first["id"]);
}

#[tokio::test]
async fn the_script_says_when_it_never_got_an_answer() {
    if no_python() {
        return;
    }
    let mut posting = Posting::new().await;
    let (address, mut requests) = losing_answers(&posting, "https", usize::MAX).await;
    let env = [("SIDEBAND_WEBHOOK", address.as_str())];
    let output = posting.python(&["sideband.py", "once"], &env).await;
    assert!(!output.status.success());
    let shown = said(&output);
    assert!(shown.starts_with("may be posted: "), "{shown}");
    for _ in 0..3 {
        assert!(requests.try_recv().is_ok(), "it gave up early");
    }
    assert!(requests.try_recv().is_err(), "it kept trying");
    assert_eq!(posting.next().await.content, "once");
    assert!(
        timeout(Duration::from_millis(200), posting.owner.recv())
            .await
            .is_err(),
        "the post was repeated"
    );

    // A refusal on a later try doesn't mean the first one failed.
    let script = "import sideband\n\
        answers = iter([sideband.MaybePosted('lost'), sideband.NotPosted('down'), (404, 0, {})])\n\
        def send(url, body):\n\
        \x20   answer = next(answers)\n\
        \x20   if isinstance(answer, Exception): raise answer\n\
        \x20   return answer\n\
        sideband._send = send\n\
        sideband.try_post('once')";
    let output = posting.python(&["-c", script], &[]).await;
    assert_eq!(said(&output).trim(), "Sideband: may be posted: lost");
}

#[tokio::test]
async fn slack_and_sideband_do_not_stop_each_other() {
    if no_python() {
        return;
    }
    let mut posting = Posting::new().await;
    let (slack, mut requests) = fake_slack().await;
    let args = ["slack_and_sideband.py", "Giveaway in five minutes"];

    let both = posting.python(&args, &[("SLACK_WEBHOOK", &slack)]).await;
    assert!(both.status.success(), "{}", said(&both));
    assert!(requests.recv().await.unwrap().contains(args[1]));
    assert_eq!(posting.next().await.content, args[1]);

    let down = format!("https://{}{}", nothing_there().await, posting.path());
    let env = [
        ("SLACK_WEBHOOK", slack.as_str()),
        ("SIDEBAND_WEBHOOK", &down),
    ];
    let slack_only = posting.python(&args, &env).await;
    assert!(!slack_only.status.success());
    assert!(said(&slack_only).starts_with("Sideband: "));
    assert!(requests.recv().await.unwrap().contains(args[1]));

    // The snippet for a script that already posts to Slack.
    let snippet = block("python", "import sideband");
    let quiet = posting.python(&["-c", &snippet], &env).await;
    assert!(quiet.status.success(), "{}", said(&quiet));
    let sent = posting.python(&["-c", &snippet], &[]).await;
    assert!(sent.status.success(), "{}", said(&sent));
    assert_eq!(posting.next().await.content, args[1]);

    let slack_down = format!("http://{}/secret-part", nothing_there().await);
    for slack in [slack_down.as_str(), "secret-part"] {
        let sideband_only = posting.python(&args, &[("SLACK_WEBHOOK", slack)]).await;
        assert!(!sideband_only.status.success());
        let shown = said(&sideband_only);
        assert!(shown.starts_with("Slack: "), "{shown}");
        assert!(!shown.contains("secret-part"), "{shown}");
        assert_eq!(posting.next().await.content, args[1]);
    }
}

/// The public routes over plain HTTP, for examples that need a trusted
/// certificate in real use.
async fn plain(posting: &Posting) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let routes = posting.world.server.public_routes();
    tokio::spawn(async move { axum::serve(listener, routes).await });
    format!("http://{address}{}", posting.path())
}

#[cfg(unix)]
#[tokio::test]
async fn the_curl_example_posts() {
    let mut posting = Posting::new().await;
    let mut shell = Command::new("sh");
    shell
        .args(["-c", &block("sh", "curl")])
        .env("SIDEBAND_WEBHOOK", plain(&posting).await);
    let output = run(shell).await;
    assert!(said(&output).contains(r#"{"id":""#), "{}", said(&output));
    assert_eq!(posting.next().await.content, "The backup is done");
}

#[tokio::test]
async fn the_javascript_example_posts_and_never_stops_the_script() {
    if Command::new("node").arg("--version").output().is_err() {
        eprintln!("node is not installed; skipping the JavaScript example");
        return;
    }
    let mut posting = Posting::new().await;
    let good = plain(&posting).await;
    let wrong = format!("{good}x");
    let down = format!("http://{}{}", nothing_there().await, posting.path());
    let cases = [
        (good, ""),
        (wrong, "Sideband answered 404"),
        (down, "Sideband:"),
        (String::new(), "Sideband:"),
    ];
    for (address, expected) in cases {
        let mut node = Command::new("node");
        node.args(["--input-type=module", "-e", &block("js", "fetch")])
            .env("SIDEBAND_WEBHOOK", address);
        let output = run(node).await;
        let shown = said(&output);
        assert!(output.status.success(), "{shown}");
        assert!(shown.starts_with(expected), "{shown}");
        assert!(!shown.contains(&posting.hook.token), "leaks the address");
        assert_eq!(shown.is_empty(), expected.is_empty(), "{shown}");
    }
    assert_eq!(posting.next().await.content, "The backup is done");
}

#[tokio::test]
async fn the_other_examples_try_again_after_a_lost_answer_and_post_once() {
    let mut posting = Posting::new().await;
    let mut examples = Vec::new();
    if cfg!(unix) {
        let mut shell = Command::new("sh");
        shell.args(["-c", &block("sh", "--retry")]);
        examples.push(shell);
    }
    if Command::new("node").arg("--version").output().is_ok() {
        let mut node = Command::new("node");
        node.args(["--input-type=module", "-e", &block("js", "fetch")]);
        examples.push(node);
    }
    for mut example in examples {
        let (address, mut requests) = losing_answers(&posting, "http", 1).await;
        example.env("SIDEBAND_WEBHOOK", address);
        let output = run(example).await;
        assert!(output.status.success(), "{}", said(&output));
        let first = requests.try_recv().unwrap();
        assert!(first["id"].is_string(), "{first}");
        assert_eq!(requests.try_recv().unwrap(), first);
        assert!(requests.try_recv().is_err(), "it kept trying");
        assert_eq!(posting.next().await.content, first["content"]);
        // A second copy would come before this one.
        post(&posting.world, &posting.hook, &json!({"content": "next"})).await;
        assert_eq!(posting.next().await.content, "next");
    }
}

#[tokio::test]
async fn the_limits_in_the_guide_are_the_servers() {
    let posting = Posting::new().await;
    let send = |content: usize, name: usize| {
        let body = json!({"content": "x".repeat(content), "username": "n".repeat(name)});
        let posting = &posting;
        async move { post(&posting.world, &posting.hook, &body).await.0 }
    };
    assert!(GUIDE.contains("1 to 2,000 characters") && GUIDE.contains("up to 80 characters"));
    assert_eq!(send(2000, 80).await, StatusCode::OK);
    assert_eq!(send(2001, 80).await, StatusCode::BAD_REQUEST);
    assert_eq!(send(2000, 81).await, StatusCode::BAD_REQUEST);
    assert!(GUIDE.contains("over 64 KiB"));
    assert_eq!(send(65 * 1024, 1).await, StatusCode::PAYLOAD_TOO_LARGE);
}

#[tokio::test]
async fn the_jellyfin_template_makes_posts_the_server_accepts() {
    assert_eq!(
        block("handlebars", "content").trim(),
        JELLYFIN.trim(),
        "the guide and examples/posting/jellyfin.handlebars differ"
    );
    let film = |name| vec![("ItemType", "Movie"), ("Name", name)];
    let episode = |name| vec![("ItemType", "Episode"), ("Name", name)];
    let with = |mut item: Vec<_>, more: &[(&'static str, &'static str)]| {
        item.extend_from_slice(more);
        item
    };
    let numbers = [
        ("SeasonNumber", "1"),
        ("SeasonNumber00", "01"),
        ("EpisodeNumber", "3"),
        ("EpisodeNumber00", "03"),
    ];
    let series = [("SeriesName", "Night Ferry"), ("Year", "2024")];
    let cases = [
        (
            with(film("The Quiet Harbour"), &[("Year", "2024")]),
            "New film: **The Quiet Harbour** (2024)",
        ),
        (film("Tom & Ærlig <3"), "New film: **Tom & Ærlig <3**"),
        // The plugin puts a backslash before a quote, and changes nothing else.
        (
            film(r#"The \"Last\" Crossing"#),
            r#"New film: **The "Last" Crossing**"#,
        ),
        (
            with(with(episode("Fog"), &series), &numbers),
            "New episode: **Night Ferry** · S01E03 · Fog",
        ),
        (
            with(with(episode("Fog"), &series), &numbers[..2]),
            "New episode: **Night Ferry** · Fog",
        ),
        (episode("Fog"), "New episode: Fog"),
    ];
    let mut posting = Posting::new().await;
    for (item, expected) in cases {
        let body = serde_json::from_str(&render(JELLYFIN, &item))
            .unwrap_or_else(|error| panic!("{expected}: {error}"));
        let (status, _) = post(&posting.world, &posting.hook, &body).await;
        assert_eq!(status, StatusCode::OK, "{expected}");
        assert_eq!(posting.next().await.content, expected);
    }
}

#[test]
fn the_guide_and_examples_hold_no_address() {
    for text in [GUIDE, SCRIPT, SLACK, JELLYFIN] {
        for part in ["/api/v1/webhooks/", "hooks.slack.com", "/services/T"] {
            assert!(!text.contains(part), "contains {part}");
        }
    }
}

/// The parts of Handlebars the template uses, as Jellyfin's plugin fills them.
fn render(template: &str, item: &[(&str, &str)]) -> String {
    let (text, rest) = render_until(template, item, true);
    assert_eq!(rest, "", "unexpected end of a block");
    text
}

/// Renders up to the `{{else}}` or `{{/…}}` that ends this block, and returns
/// what follows it. The caller sees which one it was from the text before.
fn render_until<'a>(mut rest: &'a str, item: &[(&str, &str)], top: bool) -> (String, &'a str) {
    let value = |name: &str| item.iter().find(|(key, _)| *key == name).map(|(_, v)| *v);
    let mut text = String::new();
    while let Some(start) = rest.find("{{") {
        text.push_str(&rest[..start]);
        let raw = rest[start..].starts_with("{{{");
        let (open, close) = if raw { ("{{{", "}}}") } else { ("{{", "}}") };
        let (tag, after) = rest[start + open.len()..].split_once(close).unwrap();
        if tag == "else" || tag.starts_with('/') {
            assert!(!top, "a block ends that never began");
            return (text, &rest[start..]);
        }
        rest = after;
        let Some(block) = tag.strip_prefix('#') else {
            let found = value(tag).unwrap_or_default();
            assert!(
                raw || !found.contains(['"', '&', '<', '\'']),
                "{tag} would be escaped for HTML"
            );
            text.push_str(found);
            continue;
        };
        let words: Vec<_> = block.split(' ').collect();
        let holds = match words[..] {
            ["if_exist", name] => value(name).is_some_and(|found| !found.is_empty()),
            ["if_equals", name, other] => value(name) == Some(other.trim_matches('\'')),
            _ => panic!("unknown helper {block}"),
        };
        let (yes, after) = render_until(rest, item, false);
        let (no, after) = match after.strip_prefix("{{else}}") {
            Some(after) => render_until(after, item, false),
            None => (String::new(), after),
        };
        rest = after
            .strip_prefix(&format!("{{{{/{}}}}}", words[0]))
            .unwrap_or_else(|| panic!("{} isn't closed", words[0]));
        text.push_str(if holds { &yes } else { &no });
    }
    text.push_str(rest);
    (text, "")
}
