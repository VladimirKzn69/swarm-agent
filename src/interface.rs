use redis::{AsyncCommands, Client as RedisClient};
use serde_json::json;
use std::io::{self, Write};

pub async fn ask_user() -> redis::RedisResult<()> {
    let redis = RedisClient::open("redis://127.0.0.1/")?;
    let mut conn = redis.get_multiplexed_async_connection().await?;

    print!("💬 Введите задание для Архитектора: ");
    io::stdout().flush().unwrap();

    let mut input = String::new();
    io::stdin().read_line(&mut input).unwrap();

    let payload = json!({
        "task": input.trim(),
        "timestamp": chrono::Utc::now().to_rfc3339()
    });

    conn.set::<_, _, ()>("agent:task", payload.to_string())
        .await?;
    println!("📨 Задание отправлено Архитектору в Redis.");
    Ok(())
}