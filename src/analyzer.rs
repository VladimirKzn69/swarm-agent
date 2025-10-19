use futures_util::StreamExt;
use redis::{AsyncCommands, Client as RedisClient};
use reqwest::Client;
use serde::{Deserialize, Serialize};

#[derive(Serialize)]
struct OllamaRequest<'a> {
    model: &'a str,
    prompt: String,
}

#[derive(Deserialize, Debug)]
struct OllamaResponse {
    response: Option<String>,
    done: bool,
}

pub struct Analyzer {
    http: Client,
    redis: RedisClient,
}

impl Analyzer {
    pub async fn new(redis_url: &str) -> redis::RedisResult<Self> {
        Ok(Self {
            http: Client::new(),
            redis: RedisClient::open(redis_url)?,
        })
    }

    pub async fn run(&self, model: &str) -> anyhow::Result<()> {
        let mut conn = self.redis.get_multiplexed_async_connection().await?;

        // 1. Берём текст, созданный coder'ом
        let input: Option<String> = conn.get("agent:result").await?;
        let input = match input {
            Some(v) => v,
            None => {
                println!("⚠️ Нет данных в Redis (ключ agent:result)");
                return Ok(());
            }
        };

        // 2. Готовим prompt
        let prompt = format!("Сделай краткое резюме следующего текста:\n\n{}", input);
        let body = OllamaRequest { model, prompt };

        // 3. Отправляем запрос в Ollama
        let url = "http://127.0.0.1:11434/api/generate";
        let mut stream = self.http.post(url).json(&body).send().await?.bytes_stream();

        let mut summary = String::new();

        while let Some(chunk) = stream.next().await {
            let data = chunk?;
            if let Ok(txt) = std::str::from_utf8(&data) {
                for line in txt.lines() {
                    if let Ok(msg) = serde_json::from_str::<OllamaResponse>(line) {
                        if let Some(r) = msg.response {
                            summary.push_str(&r);
                        }
                        if msg.done {
                            break;
                        }
                    }
                }
            }
        }

        // 4. Сохраняем итог
        conn.set::<_, _, ()>("agent:summary", &summary).await?;
        println!("🧠 Анализатор сохранил итог в Redis: {}", summary);

        Ok(())
    }
}
