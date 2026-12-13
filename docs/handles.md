## Working with handles

A gallery handle can outlive its client. Use `send()` to fetch one page or `pages()` to iterate.

```no_run
# use libdcinside::{Client, Result};
# async fn list(client: &Client) -> Result<()> {
let gallery = client.gallery("programming")?;
let posts = gallery.posts().recommended().send().await?;
for post in posts {
    println!("{}", post.subject);
}
# Ok(())
# }
```

Pass a pair of stickers in display order. Replies and edits accept the same input.
Run `cargo run --example textcon` to try the examples offline.

```no_run
# use libdcinside::{prelude::*, Result};
# async fn write(post: &PostHandle) -> Result<()> {
let left = TextCon::new("Good").background(Color::BLACK).foreground(Color::WHITE);
post.comment((left, TextCon::new("luck!"))).await?;
# Ok(())
# }
```

### Compile-time checks

The following calls fail to compile. `save_post` requires an `EditPost`. Use `send` to publish a new draft.

```compile_fail,E0308
# use libdcinside::GalleryClient;
# async fn wrong(gallery: &GalleryClient) {
gallery.save_post(gallery.create_post("subject").text("body")).await.unwrap();
# }
```

Comments go through the post handle, which already identifies the gallery.

```compile_fail,E0599
# use libdcinside::{GalleryClient, post::PostHandle};
# async fn wrong(other: &GalleryClient, post: &PostHandle) {
other.comment(post, "wrong gallery").await.unwrap();
# }
```
