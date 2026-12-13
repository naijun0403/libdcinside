mod preview;

use libdcinside::{Error, Result, prelude::*};

async fn example(case: &str) -> Result<()> {
    let client = preview::client(case)?;
    let gallery = client.gallery("programming")?;
    let post = gallery.post(PostId::new(42)?).await?;

    if case == "read" {
        show_comments(post.comments().send().await?);
        return Ok(());
    }

    if post.info.comments_disabled || post.info.text_con_enabled == Some(false) {
        println!("  Skipping this post because comments or text stickers are disabled.");
        return Ok(());
    }

    match case {
        "single" => {
            post.comment(TextCon::new("Welcome!")).await?;
        }
        "pair" => {
            let left = TextCon::new("Good")
                .background(Color::rgb(30, 58, 138))
                .foreground(Color::WHITE);
            let right = TextCon::new("luck!")
                .background(Color::rgb(253, 230, 138))
                .foreground(Color::rgb(17, 24, 39));
            post.comment((left, right)).await?;
        }
        "left" | "right" => {
            let image = client.insert_dccon(7, 22).await?;
            let text = TextCon::new("Agreed");
            if case == "left" {
                post.comment((image, text)).await?;
            } else {
                post.comment((text, image)).await?;
            }
        }
        "reply" | "edit" => {
            let id = CommentId::new(if case == "reply" { 100 } else { 101 })?;
            let page = post.comments().focus(id).send().await?;
            let Some(target) = page.iter().find(|comment| comment.id == id) else {
                println!("  Could not find the requested comment.");
                return Ok(());
            };
            if case == "reply" {
                target.reply(TextCon::new("Thanks!")).await?;
            } else if target.can_modify && target.edit_info().await?.modify_remain != Some(0) {
                target.edit(TextCon::new("Updated")).await?;
            } else {
                println!("  Editing is unavailable or the edit limit has been reached.");
            }
        }
        "nickname" => {
            let draft = NewComment::from(TextCon::new("Here!")).gallery_nickname(true);
            post.comment(draft).await?;
        }
        "invalid" => match post.comment(TextCon::new("  ")).await {
            Err(Error::InvalidInput { field, reason }) => {
                println!("  Invalid input ({field}) {reason}")
            }
            Err(error) => return Err(error),
            Ok(_) => return Err(Error::Protocol("empty text con was accepted")),
        },
        "denied" => match post.comment(TextCon::new("Hello")).await {
            Err(Error::Api { cause, message, .. }) => {
                println!(
                    "  Request rejected ({cause}) {}",
                    message.unwrap_or_default()
                )
            }
            Err(error) => return Err(error),
            Ok(_) => return Err(Error::Protocol("expected a simulated rejection")),
        },
        _ => return Err(Error::Protocol("unknown scenario")),
    }
    Ok(())
}

fn show_comments(page: Comments) {
    for comment in page {
        if let Some(style) = &comment.text_con {
            println!(
                "  Comment {}  {}  background {}  text {}",
                comment.id, comment.html, style.background, style.foreground
            );
        }
        for part in &comment.double_con {
            match part.kind.as_str() {
                "txtcon" => println!(
                    "  Comment {}  {}  background {}  text {}",
                    comment.id, part.memo, part.style.background, part.style.foreground
                ),
                "dccon" => println!(
                    "  Comment {}  sticker {}",
                    comment.id,
                    part.dccon.as_deref().unwrap_or_default()
                ),
                _ => {}
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[tokio::main]
async fn main() -> Result<()> {
    let selected = std::env::args().nth(1).unwrap_or_else(|| "all".into());
    println!("Offline preview. No real comments will be submitted.");
    let mut found = false;
    for &(case, description) in preview::CASES {
        if selected == "all" || case == selected {
            println!("\n[{case}] {description}");
            example(case).await?;
            found = true;
        }
    }
    if !found {
        for (case, description) in preview::CASES {
            println!("  {case:10} {description}");
        }
        if selected != "--help" {
            return Err(Error::InvalidInput {
                field: "scenario",
                reason: "choose a scenario above or all",
            });
        }
    }
    Ok(())
}

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[tokio::test]
async fn every_scenario_runs_without_network_access() {
    for &(case, _) in preview::CASES {
        example(case)
            .await
            .unwrap_or_else(|error| panic!("{case}: {error}"));
    }
}
