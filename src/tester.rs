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

pub struct Tester {
    http: Client,
    redis: RedisClient,
}

impl Tester {
    pub async fn new(redis_url: &str) -> redis::RedisResult<Self> {
        Ok(Self {
            http: Client::new(),
            redis: RedisClient::open(redis_url)?,
        })
    }

    pub async fn run(&self, model: &str) -> anyhow::Result<()> {
        let mut conn = self.redis.get_multiplexed_async_connection().await?;

        // 1️⃣ Берём сгенерированный код
        let code: Option<String> = conn.get("agent:result").await?;
        let code = match code {
            Some(c) => c,
            None => {
                println!("⚠️ Нет сгенерированного кода (ключ agent:result)");
                return Ok(());
            }
        };

        // 2️⃣ Формируем запрос для Ollama
        let prompt = format!(
            "Ты — разработчик Rust. Сгенерируй unit-тесты для следующего кода:\n\n{}\
            \n\nВыведи код тестов и дополнительно текстовые пояснения.",
            code
        );

        let body = OllamaRequest { model, prompt };

        // 3️⃣ Отправляем запрос к Ollama
        let url = "http://127.0.0.1:11434/api/generate";
        let mut stream = self.http.post(url).json(&body).send().await?.bytes_stream();

        let mut tests = String::new();
        while let Some(chunk) = stream.next().await {
            let data = chunk?;
            if let Ok(txt) = std::str::from_utf8(&data) {
                for line in txt.lines() {
                    if let Ok(msg) = serde_json::from_str::<OllamaResponse>(line) {
                        if let Some(r) = msg.response {
                            tests.push_str(&r);
                        }
                        if msg.done {
                            break;
                        }
                    }
                }
            }
        }

        // 4️⃣ Сохраняем тесты в Redis
        conn.set::<_, _, ()>("agent:test", &tests).await?;
        println!("🧪 Unit-тесты сохранены в Redis.");

        Ok(())
    }
}