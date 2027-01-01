use std::sync::Arc;
use std::sync::RwLock;

use crate::dc_events::DcEventHandler;
use crate::json_structures::NewsPost;
use crate::routes::*;
use rocket::{self, State, fs::FileServer};
use rocket_dyn_templates::Template;
use serenity::{
    Client,
    all::{GatewayIntents, Http},
};
use tokio;

mod dc_events;
mod json_structures;
mod routes;
mod utils;

struct DiscordCache {
    news_list: RwLock<Option<(i64, Vec<NewsPost>)>>,
    news_post: RwLock<Vec<(i64, NewsPost)>>,
}

pub type DiscordClientState = State<Option<Arc<Http>>>;

pub const DISCORD_NEWS_CHANNEL_ID: u64 = 1539115865252044911;
pub const DISCORD_GUILD_ID: u64 = 1233144974963380297;
pub const PUBLIC_FILES_PATH: &'static str = "static";
pub const PUBLIC_UPLOADS_PATH: &'static str = "uploads";

#[rocket::main]
async fn main() -> Result<(), rocket::Error> {
    let discord_token = std::env::var("DISCORD_TOKEN").ok();

    let intents = GatewayIntents::GUILDS
        | GatewayIntents::GUILD_MESSAGES
        | GatewayIntents::MESSAGE_CONTENT
        | GatewayIntents::DIRECT_MESSAGES;
    let discord_client = if let Some(tkn) = discord_token {
        let shi = Client::builder(&tkn, intents)
            .event_handler(DcEventHandler)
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
        .mount("/public", FileServer::from(PUBLIC_FILES_PATH))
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
