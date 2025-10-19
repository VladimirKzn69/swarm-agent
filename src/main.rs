mod analyzer;
mod architect;
mod coder;
mod interface;
mod tester; // ✅ добавили новый агент

use analyzer::Analyzer;
use architect::Architect;
use coder::Coder;
use interface::ask_user;
use tester::Tester;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    println!("🚀 Swarm system started");

    // 1️⃣ Пользователь вводит задание
    ask_user().await?;

    // 2️⃣ Архитектор строит план
    let architect = Architect::new("redis://127.0.0.1/").await?;
    architect.run("mistral:7b-instruct").await?;

    // 3️⃣ Кодер пишет код
    let coder = Coder::new("redis://127.0.0.1/").await?;
    coder.run("codellama:13b").await?;

    // 4️⃣ Тестировщик создаёт unit-тесты
    let tester = Tester::new("redis://127.0.0.1/").await?;
    tester.run("mistral:7b-instruct").await?;

    // 5️⃣ Анализатор делает резюме
    let analyzer = Analyzer::new("redis://127.0.0.1/").await?;
    analyzer.run("mistral:7b-instruct").await?;

    println!("✅ Swarm session complete.");
    Ok(())
}
