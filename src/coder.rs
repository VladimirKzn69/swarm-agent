use futures_util::StreamExt;
use redis::{AsyncCommands, Client as RedisClient};
use reqwest::Client;
use serde::{Deserialize, Serialize};

#[derive(Serialize)]
struct OllamaRequest<'a> {
    model: &'a str,
    prompt: &'a str,
}

#[derive(Deserialize, Debug)]
struct OllamaResponse {
    response: Option<String>,
    done: bool,
}

pub struct Coder {
    http: Client,
    redis: RedisClient,
}

impl Coder {
    pub async fn new(redis_url: &str) -> redis::RedisResult<Self> {
        Ok(Self {
            http: Client::new(),
            redis: RedisClient::open(redis_url)?,
        })
    }

    pub async fn run(&self, model: &str) -> anyhow::Result<()> {
        let mut conn = self.redis.get_multiplexed_async_connection().await?;

        // Получаем план от архитектора
        let plan: Option<String> = conn.get("agent:plan").await?;
        let plan = match plan {
            Some(v) => v,
            None => {
                println!("⚠️ Нет данных в Redis (agent:plan)");
                return Ok(());
            }
        };

        let prompt = format!("Напиши код на Rust по следующему плану:\n{}", plan);

        let body = OllamaRequest {
            model,
            prompt: &prompt,
        };
        let url = "http://127.0.0.1:11434/api/generate";

        let mut stream = self.http.post(url).json(&body).send().await?.bytes_stream();
        let mut full_text = String::new();

        while let Some(chunk) = stream.next().await {
            let data = chunk?;
            if let Ok(txt) = std::str::from_utf8(&data) {
                for line in txt.lines() {
                    if let Ok(msg) = serde_json::from_str::<OllamaResponse>(line) {
                        if let Some(r) = msg.response {
                            full_text.push_str(&r);
                        }
                        if msg.done {
                            break;
                        }
                    }
                }
            }
        }

        conn.set::<_, _, ()>("agent:result", &full_text).await?;
        println!("💻 Код сохранён в Redis.");
        Ok(())
    }
}