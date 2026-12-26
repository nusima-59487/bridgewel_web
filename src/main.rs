use std::sync::Arc;
use std::sync::RwLock;

use crate::json_structures::NewsPost;
use crate::routes::*;
use rocket::{self, State, fs::FileServer};
use rocket_dyn_templates::Template;
use serenity::{
    Client,
    all::{GatewayIntents, Http},
};
use tokio;

mod json_structures;
mod routes;
mod utils;

struct DiscordCache {
    news_list: RwLock<Option<(i64, Vec<NewsPost>)>>,
    news_post: RwLock<Vec<(i64, NewsPost)>>,
}

pub type DiscordClientState = State<Option<Arc<Http>>>;

#[rocket::main]
async fn main() -> Result<(), rocket::Error> {
    let discord_token = std::env::var("DISCORD_TOKEN").ok();

    let intents =
        GatewayIntents::GUILDS | GatewayIntents::GUILD_MESSAGES | GatewayIntents::MESSAGE_CONTENT;
    let discord_client = if let Some(tkn) = discord_token {
        let shi = Client::builder(&tkn, intents)
            .await
            .inspect_err(|e| eprintln!("Failed to start discord client: {e}"))
            .ok();
        shi
    } else {
        eprintln!("Missing DISCORD_TOKEN! All discord functionalities will be unavailable");
        None
    };

    let discord_http = if let Some(ref client) = discord_client {
        Some(client.http.clone())
    } else {
        None
    };

    let rocket_task = rocket::build()
        .manage(discord_http)
        .manage(DiscordCache {
            news_list: RwLock::new(None),
            news_post: RwLock::new(Vec::new()),
        })
        .mount(
            "/",
            rocket::routes![
                get_index_page,
                get_index_html,
                get_about_page,
                get_news_page,
                get_news_post,
                get_resources_page,
                get_news_list,
                get_favicon,
                get_robots_txt,
                get_sitemap_xml,
            ],
        )
        .mount("/public", FileServer::from("static"))
        .attach(Template::fairing())
        .launch();

    if let Some(mut discord_client) = discord_client {
        let discord_task = discord_client.start();
        tokio::select! {
            _ = discord_task => println!("Discord task stopped"),
            _ = rocket_task => println!("Rocket task stopped"),
        }
    } else {
        let _ = rocket_task.await;
    }

    return Ok(());
}
