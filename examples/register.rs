#[cfg(not(target_arch = "wasm32"))]
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut client = libdcinside::Client::new()?;
    client.register_app().await?;
    println!("5.3.40 app registration succeeded");
    Ok(())
}

#[cfg(target_arch = "wasm32")]
fn main() {}
