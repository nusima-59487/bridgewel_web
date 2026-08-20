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

pub type DiscordClientState = State<Arc<Http>>;

#[rocket::main]
async fn main() -> Result<(), rocket::Error> {
    let discord_token = std::env::var("DISCORD_TOKEN").expect("DISCORD_TOKEN env var missing");

    let intents =
        GatewayIntents::GUILDS | GatewayIntents::GUILD_MESSAGES | GatewayIntents::MESSAGE_CONTENT;
    let mut discord_client = Client::builder(&discord_token, intents)
        .await
        .expect("yo there's an error creating discord client");
    let discord_http = discord_client.http.clone();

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
                get_about_page,
                get_news_page,
                get_news_post,
                get_resources_page,
                get_news_list,
                get_favicon,
                get_robots_txt,
            ],
        )
        .mount("/public", FileServer::from("static"))
        .attach(Template::fairing())
        .launch();

    let discord_task = discord_client.start();

    tokio::select! {
        _ = discord_task => println!("Discord task stopped"),
        _ = rocket_task => println!("Rocket task stopped"),
    }
    return Ok(());
}
