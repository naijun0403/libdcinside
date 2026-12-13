use libdcinside::{
    AppIdentity, Client, Error, MemberSession, ReadRoute, Result, Session,
    http::{Body, Request, Response, Transport},
};
use serde_json::json;

pub const CASES: &[(&str, &str)] = &[
    ("single", "One text sticker"),
    ("pair", "Two text stickers with different colors"),
    ("left", "Image on the left, text on the right"),
    ("right", "Text on the left, image on the right"),
    ("reply", "Reply to comment 100"),
    ("edit", "Edit your own comment 101"),
    ("nickname", "Use a gallery nickname"),
    ("read", "Read colors and sticker order"),
    ("disabled", "Skip a post with text stickers disabled"),
    ("invalid", "Reject blank text locally"),
    ("denied", "Handle rejection by the service"),
];

pub fn client(case: &str) -> Result<Client> {
    let transport = Preview {
        enabled: case != "disabled",
        denied: case == "denied",
    };
    Client::builder(transport)
        .read_route(ReadRoute::Direct)
        .identity(AppIdentity::new("preview-app")?)
        .session(Session::Member(MemberSession::new("preview-member")?))
        .build()
}

struct Preview {
    enabled: bool,
    denied: bool,
}

#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
impl Transport for Preview {
    async fn send(&self, request: Request) -> Result<Response> {
        let reply = match request.url.path() {
            "/api/gall_view_new.php" => json!({
                "view_info": {"no":42, "subject":"Example post", "user_id":"author", "use_txtcon": self.enabled},
                "view_main": {"memo":"<p>Example body</p>"}
            }),
            "/api/comment_new.php" => json!({
                "total_comment": 2, "total_page": 1, "comment_list": [
                    {"comment_no":100, "user_id":"reader", "comment_memo":"Welcome!",
                     "txtcon":{"bg_color":"#FFFFFF","font_color":"#222222"}},
                    {"comment_no":101, "user_id":"me", "modify_scope":true, "double_con":[
                        {"type":"dccon","dccon":"https://example.invalid/22.png","dccon_detail_idx":22},
                        {"type":"txtcon","memo":"Agreed","bg_color":"#FFFFFF","font_color":"#222222"}
                    ]}
                ]
            }),
            "/api/comment_modify" => json!({"result":true,"memo":"Agreed","modify_remain":1}),
            "/api/dccon.php" => {
                json!({"result":true,"img_tag":"<img src='https://example.invalid/22.png'>"})
            }
            "/api/comment_ok.php" => {
                if !self.enabled {
                    return Err(Error::Protocol("unexpected write on disabled post"));
                }
                let Body::Form { fields } = request.body else {
                    return Err(Error::Protocol("expected comment form"));
                };
                for (key, value) in fields {
                    if key.starts_with("txtcon")
                        || matches!(key.as_str(), "mode" | "comment_no" | "comment_memo")
                        || (key == "use_gall_nickname" && value == "1")
                    {
                        println!("  {key} = {value}");
                    }
                }
                if self.denied {
                    json!({"result":false,"cause":"not_allowed","message":"Comments are disabled on this post."})
                } else {
                    json!({"result":true})
                }
            }
            _ => return Err(Error::Protocol("unexpected preview request")),
        };
        Ok(Response::json(serde_json::to_vec(&reply)?))
    }
}
