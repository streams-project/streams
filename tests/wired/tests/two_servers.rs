//! Two real servers on one real database, with signed access tokens on. Whatever one of them
//! writes about a person holds on the other as soon as it is heard.

mod processes;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use processes::{Running, built, free_port, migrated, start, wait_for};
use serde_json::{Value, json};
use server_catalog::sample::special::ADULT_FLAG;
use uuid::Uuid;

/// Long enough for a loaded computer, and far under the minute a stale answer used to live.
const HEARD_WITHIN: Duration = Duration::from_secs(20);
const EMAIL: &str = "two@example.test";
const PASSWORD: &str = "a-password-for-this-run";

/// Two servers and what they stand on. Fields drop in the order written here.
struct Pair {
    one: At,
    two: At,
    servers: Vec<Running>,
    pool: sqlx::PgPool,
    settings: Vec<(&'static str, String)>,
    _database: launcher::postgres::Postgres,
    dir: PathBuf,
}

impl Drop for Pair {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// One server, as a device sees it.
#[derive(Clone)]
struct At {
    base: String,
    client: reqwest::Client,
}

impl At {
    async fn ask(&self, method: &str, path: &str, token: &str, body: Value) -> (u16, Value) {
        self.ask_for("", method, path, token, body).await
    }

    /// The same, meant for this profile.
    async fn ask_for(
        &self,
        profile: &str,
        method: &str,
        path: &str,
        token: &str,
        body: Value,
    ) -> (u16, Value) {
        let method = reqwest::Method::from_bytes(method.as_bytes()).expect("a method");
        let mut request = self
            .client
            .request(method.clone(), format!("{}{path}", self.base))
            .header("Api-Version", contract::version::WIRE_VERSION);
        if !profile.is_empty() {
            request = request.header(contract::api::PROFILE_HEADER, profile);
        }
        if !token.is_empty() {
            request = request.header("Authorization", format!("Bearer {token}"));
        }
        if method != reqwest::Method::GET {
            request = request
                .header("Content-Type", "application/json")
                .body(body.to_string());
        }
        let answer = request.send().await.expect("an answer");
        let status = answer.status().as_u16();
        let bytes = answer.bytes().await.expect("a body");
        (status, serde_json::from_slice(&bytes).unwrap_or_default())
    }

    async fn status(&self, path: &str, token: &str) -> u16 {
        self.ask("GET", path, token, Value::Null).await.0
    }

    /// Ask, and have it done.
    async fn done(&self, method: &str, path: &str, token: &str, body: Value) -> Value {
        let (status, answer) = self.ask(method, path, token, body).await;
        assert_eq!(status, 200, "{method} {path}: {answer}");
        answer
    }

    async fn sign_in(&self) -> (String, String) {
        let body = json!({"email": EMAIL, "password": PASSWORD});
        let answer = self.done("POST", "/v1/auth/password", "", body).await;
        let word = |name: &str| answer[name].as_str().expect("a token").to_owned();
        assert!(word("access_token").starts_with("ht1."));
        (word("access_token"), word("refresh_token"))
    }

    async fn enter(&self, token: &str, profile: &str) {
        let path = format!("/v1/profiles/{profile}/enter");
        self.done("POST", &path, token, json!({})).await;
    }

    async fn until(&self, path: &str, token: &str, wanted: u16) {
        let end = Instant::now() + HEARD_WITHIN;
        loop {
            let status = self.status(path, token).await;
            if status == wanted {
                return;
            }
            assert!(Instant::now() < end, "{path} still answers {status}");
            // One address may ask ten times a second, and more would only be told to wait.
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    }
}

impl Pair {
    async fn new(name: &str) -> Self {
        let binary = built("server");
        let dir = std::env::temp_dir().join(format!("wired_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let manifest = server_catalog::sample::write_sample(&dir);
        let keys = server_catalog::sample::write_sample_key(&dir);
        let database = migrated(&dir, &binary).await;
        let settings = vec![
            ("DATABASE_URL", database.url.clone()),
            ("DATA_MANIFEST", manifest.to_string_lossy().into_owned()),
            ("DATA_PUBLIC_KEYS", keys.to_string_lossy().into_owned()),
            ("BRAND_NAME", String::from("Wired")),
            ("DEV_JSON", String::from("true")),
            // Made for this run and known to nobody else.
            (
                "HYBRID_TOKEN_SECRET",
                format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple()),
            ),
        ];
        let pool = sqlx::PgPool::connect(&database.url).await.expect("a pool");
        let mut servers = Vec::new();
        let one = another(&mut servers, &settings).await;
        let two = another(&mut servers, &settings).await;
        let join = json!({
            "email": EMAIL, "password": PASSWORD, "first_name": "Ada", "last_name": "Viewer",
        });
        one.done("POST", "/v1/auth/signup", "", join).await;
        Self {
            one,
            two,
            servers,
            pool,
            settings,
            _database: database,
            dir,
        }
    }

    /// The grown up profile and the Kids profile every account starts with.
    async fn profiles(&self, token: &str) -> (String, String) {
        let list = self
            .one
            .done("GET", "/v1/profiles", token, Value::Null)
            .await;
        let id = |kids: bool| {
            let all = list["profiles"].as_array().expect("profiles");
            let found = all.iter().find(|row| row["kids"] == kids);
            found.expect("a profile")["id"]
                .as_str()
                .expect("an id")
                .to_owned()
        };
        (id(false), id(true))
    }
}

async fn another(servers: &mut Vec<Running>, settings: &[(&'static str, String)]) -> At {
    let port = free_port();
    let mut settings = settings.to_vec();
    settings.push(("SERVER_LISTEN", format!("127.0.0.1:{port}")));
    servers.push(start(&built("server"), &settings));
    let base = format!("http://127.0.0.1:{port}");
    wait_for(&format!("{base}/v1/ready")).await;
    At {
        base,
        client: reqwest::Client::new(),
    }
}

const ACCOUNT: &str = "/v1/profiles";
const SETTINGS: &str = "/v1/profiles/me/settings";

#[tokio::test]
async fn a_device_signed_out_on_one_server_is_refused_by_every_other() {
    let mut pair = Pair::new("signed_out").await;
    let (one, two) = (pair.one.clone(), pair.two.clone());
    let everywhere = [ACCOUNT, SETTINGS];

    // By itself, and by another device of the account.
    let (staying, _) = one.sign_in().await;
    let (main, _) = pair.profiles(&staying).await;
    for by_itself in [true, false] {
        let (token, _) = one.sign_in().await;
        one.enter(&token, &main).await;
        for path in everywhere {
            two.until(path, &token, 200).await;
        }
        if by_itself {
            let here = json!({"everywhere": false});
            one.done("POST", "/v1/auth/signout", &token, here).await;
        } else {
            let list = one.done("GET", "/v1/devices", &token, Value::Null).await;
            let devices = list["devices"].as_array().expect("devices").clone();
            let mine = devices.iter().find(|row| row["current"] == true);
            let id = mine.expect("this device")["id"].as_str().expect("an id");
            let path = format!("/v1/devices?id={id}");
            one.done("DELETE", &path, &staying, Value::Null).await;
        }
        for path in everywhere {
            two.until(path, &token, 401).await;
        }
        // One that starts afterwards never heard of it, and refuses all the same.
        let later = another(&mut pair.servers, &pair.settings).await;
        for path in everywhere {
            assert_eq!(later.status(path, &token).await, 401, "{path}");
        }
    }
    assert_eq!(two.status(ACCOUNT, &staying).await, 200);
}

#[tokio::test]
async fn a_stolen_refresh_token_ends_the_session_on_every_server() {
    let pair = Pair::new("stolen").await;
    let (token, first) = pair.one.sign_in().await;
    pair.two.until(ACCOUNT, &token, 200).await;
    // Two steps ahead of the first token, which is then dead.
    let mut refresh = first.clone();
    for _ in 0..3 {
        let body = json!({"refresh_token": refresh});
        let answer = pair.one.done("POST", "/v1/auth/refresh", "", body).await;
        refresh = answer["refresh_token"]
            .as_str()
            .expect("a token")
            .to_owned();
    }
    let dead = json!({"refresh_token": first});
    let (status, _) = pair.one.ask("POST", "/v1/auth/refresh", "", dead).await;
    assert_eq!(status, 401);
    pair.two.until(ACCOUNT, &token, 401).await;
}

#[tokio::test]
async fn a_profile_entered_on_one_server_is_the_one_every_other_answers_for() {
    let pair = Pair::new("entered").await;
    let (one, two) = (&pair.one, &pair.two);
    let (token, _) = one.sign_in().await;
    let (main, kids) = pair.profiles(&token).await;
    let grown_up = format!("/v1/titles/movie/{ADULT_FLAG}");
    one.enter(&token, &main).await;
    two.until(&grown_up, &token, 200).await;

    one.enter(&token, &kids).await;
    two.until(&grown_up, &token, 403).await;
}

#[tokio::test]
async fn consent_withdrawn_right_after_a_switch_forgets_the_profile_in_use() {
    let pair = Pair::new("consent").await;
    let (one, two) = (&pair.one, &pair.two);
    let (token, _) = one.sign_in().await;
    let (main, kids) = pair.profiles(&token).await;
    for profile in [&main, &kids] {
        sqlx::query(
            "insert into profile_taste (profile_id, genre_weights, taste_version) \
             values ($1::text::uuid, '{\"Drama\": 0.9}', 1)",
        )
        .bind(profile)
        .execute(&pair.pool)
        .await
        .expect("a taste");
    }
    one.enter(&token, &main).await;
    two.until(SETTINGS, &token, 200).await;

    // Nothing waits here for the other server to hear of the switch.
    one.enter(&token, &kids).await;
    let no = json!({"personal": false});
    two.done("PUT", "/v1/consent", &token, no).await;
    let left: Vec<String> = sqlx::query_scalar(
        "select profile_id::text from profile_taste where genre_weights <> '{}'::jsonb",
    )
    .fetch_all(&pair.pool)
    .await
    .expect("the tastes");
    assert_eq!(left, [main]);
}

#[tokio::test]
async fn a_deleted_account_is_gone_from_every_server() {
    let pair = Pair::new("deleted").await;
    let (one, two) = (&pair.one, &pair.two);
    let (token, _) = one.sign_in().await;
    let (main, _) = pair.profiles(&token).await;
    one.enter(&token, &main).await;
    two.until(SETTINGS, &token, 200).await;
    let sure = json!({"confirm": true});
    one.done("DELETE", "/v1/account", &token, sure).await;
    for path in [ACCOUNT, SETTINGS] {
        assert_eq!(one.status(path, &token).await, 401, "{path}");
        two.until(path, &token, 401).await;
    }
}

/// Nothing here waits for the second server to hear of the switch. A request that names the
/// profile it is meant for is answered for that one, however late the word is.
#[tokio::test]
async fn right_after_a_switch_every_server_answers_for_the_profile_that_was_meant() {
    let pair = Pair::new("meant").await;
    let (one, two) = (&pair.one, &pair.two);
    let (token, _) = one.sign_in().await;
    let (main, kids) = pair.profiles(&token).await;
    let grown_up = format!("/v1/titles/movie/{ADULT_FLAG}");
    for turn in 0..12 {
        // The second server knows the profile before, and keeps it in memory.
        one.enter(&token, &main).await;
        two.until(&grown_up, &token, 200).await;
        one.enter(&token, &kids).await;
        let read = two.ask_for(&kids, "GET", &grown_up, &token, Value::Null);
        assert_eq!(read.await.0, 403, "turn {turn}: shown to a child");

        one.enter(&token, &main).await;
        two.until(&grown_up, &token, 200).await;
        one.enter(&token, &kids).await;
        let op = json!({"ops": [{"op_id": format!("op-{turn}"), "command": "list",
            "title": "movie:106", "in_list": turn % 2 == 0}]});
        let write = two.ask_for(&kids, "POST", "/v1/commands", &token, op);
        let (status, answer) = write.await;
        assert_eq!(status, 200, "turn {turn}: {answer}");
        let wrong: i64 = sqlx::query_scalar(
            "select count(*) from title_state where profile_id = $1::text::uuid",
        )
        .bind(&main)
        .fetch_one(&pair.pool)
        .await
        .expect("a count");
        assert_eq!(wrong, 0, "turn {turn}: a child's list went to the grown up");
    }
}

/// The routes of the account ask for no profile and are shut inside a Kids one. That is asked of
/// the row itself, so a server that has not heard yet is no way around it.
#[tokio::test]
async fn right_after_entering_a_kids_profile_no_server_opens_the_account() {
    let pair = Pair::new("shut").await;
    let (one, two) = (&pair.one, &pair.two);
    let (token, _) = one.sign_in().await;
    let (main, kids) = pair.profiles(&token).await;
    for turn in 0..12 {
        one.enter(&token, &main).await;
        two.until("/v1/devices", &token, 200).await;
        one.enter(&token, &kids).await;
        assert_eq!(two.status("/v1/devices", &token).await, 403, "turn {turn}");

        // The limits of the profile that was left are the grown up's own only while they are in it.
        let limits = format!("/v1/profiles/{main}/limits");
        one.enter(&token, &main).await;
        two.until(SETTINGS, &token, 200).await;
        one.enter(&token, &kids).await;
        assert_eq!(two.status(&limits, &token).await, 403, "turn {turn}");
    }
}
