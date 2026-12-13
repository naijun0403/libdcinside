#[cfg(not(target_arch = "wasm32"))]
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    use libdcinside::{AppIdentity, Client};
    let gallery = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "programming".into());
    let mut client = Client::new()?;
    if let Ok(id) = std::env::var("DCINSIDE_APP_ID") {
        client.set_identity(AppIdentity::new(id)?);
    } else {
        client.register_app().await?;
    }
    let page = client.gallery(gallery)?.posts().send().await?;
    for post in page {
        println!(
            "{} | {} | {} | Comment {}",
            post.id, post.subject, post.name, post.comment_count
        );
    }
    Ok(())
}

#[cfg(target_arch = "wasm32")]
fn main() {}
