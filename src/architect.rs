use futures_util::StreamExt;
use redis::{AsyncCommands, Client as RedisClient};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::json;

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

pub struct Architect {
    http: Client,
    redis: RedisClient,
}

impl Architect {
    pub async fn new(redis_url: &str) -> redis::RedisResult<Self> {
        Ok(Self {
            http: Client::new(),
            redis: RedisClient::open(redis_url)?,
        })
    }

    pub async fn run(&self, model: &str) -> anyhow::Result<()> {
        let mut conn = self.redis.get_multiplexed_async_connection().await?;

        // Получаем задание от пользователя
        let raw_task: Option<String> = conn.get("agent:task").await?;
        let task = match raw_task {
            Some(v) => v,
            None => {
                println!("⚠️ Нет задания (ключ agent:task)");
                return Ok(());
            }
        };

        let parsed: serde_json::Value = serde_json::from_str(&task)?;
        let user_task = parsed["task"].as_str().unwrap_or("Нет задачи");

        println!("🧠 Архитектор получил задание: {}", user_task);

        // В src/architect.rs, внутри метода run, замените строку:
        // let prompt = format!("Ты — системный архитектор. Разбей задачу на шаги (JSON список): {}", user_task);
        // на:

        let prompt = format!(
            r#"
        Ты — опытный системный архитектор и разработчик на языке Rust.
        Твоя задача — проанализировать следующее пользовательское требование и разработать детальный план реализации на Rust.
        Требование: {user_task}

        Пожалуйста, предоставь план в формате JSON со следующими полями:

        - `project_name` (string): Краткое имя проекта.
        - `description` (string): Краткое описание проекта.
        - `modules` (array of objects): Массив объектов, описывающих модули/компоненты проекта.
        Каждый объект в `modules` должен содержать:
            - `name` (string): Имя модуля (например, `wallet`, `network`, `config`).
            - `description` (string): Описание функциональности модуля.
            - `dependencies` (array of strings): Список имён других модулей, от которых зависит этот модуль (если нет зависимостей, используй пустой массив []).
            - `functions` (array of strings): Список основных функций (сигнатуры или краткие описания), которые будут реализованы в этом модуле.
            - `data_structures` (array of strings): Список основных структур данных (например, `struct Wallet`, `enum TransactionType`), определённых в этом модуле.
        - `external_dependencies` (array of strings): Список необходимых внешних crate'ов из crates.io (например, `reqwest`, `tokio`, `serde`).
        - `entry_point` (string): Описание точки входа в приложение (например, `fn main() -> Result<(), Box<dyn std::error::Error>>`).
        - `potential_issues` (array of strings): Возможные сложности или архитектурные вопросы, которые стоит учитывать (например, обработка ошибок, безопасность, производительность).

        Формат вывода строго JSON. НЕ добавляй поясняющего текста до или после JSON.
        "#
        );

        let body = OllamaRequest { model, prompt };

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

        // Сохраняем план в Redis
        conn.set::<_, _, ()>("agent:plan", json!({ "plan": full_text }).to_string())
            .await?;
        println!("📘 План сохранён в Redis.");

        Ok(())
    }
}
