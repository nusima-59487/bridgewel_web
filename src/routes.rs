use std::{
    collections::VecDeque,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use crate::{
    DiscordCache, DiscordClientState,
    json_structures::NewsPost,
    utils::{self, image_url_to_html, map_forum_tags},
};
use futures::stream::{self, StreamExt};
use rocket::{
    self, State,
    fs::NamedFile,
    http::Status,
    response::{Redirect, content::RawJson, status::Custom},
    serde::json::Json,
};
use rocket_dyn_templates::{Template, context};
use serenity::all::{Channel, ChannelId, ChannelType, GetMessages, Message, MessageId, Timestamp};

const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

const DISCORD_NEWS_CHANNEL_ID: u64 = 1539115865252044911;
#[rocket::get("/")]
pub fn get_index_page() -> Template {
    Template::render(
        "index",
        context! {
            title: "Home | Bridgewel",
            page: "index",
            description: "Explore Bridgewel, a fictional Minecraft Nation Server! "
        },
    )
}

#[rocket::get("/index.html")]
pub fn get_index_html() -> Redirect {
    Redirect::permanent("/")
}

#[rocket::get("/about")]
pub fn get_about_page() -> Template {
    Template::render(
        "about",
        context! {
            title: "About | Bridgewel",
            page: "about",
            description: "Get to know Bridgewel, a fictional Minecraft Nation Server, to its full depth!"
        },
    )
}

#[rocket::get("/news")]
pub fn get_news_page() -> Template {
    Template::render(
        "news",
        context! {
            title: "News | Bridgewel",
            page: "news",
            description: "Read the (fictional) daily news in this fictional Minecraft Nation Server, Bridgewel!"
        },
    )
}

#[rocket::get("/resources")]
pub fn get_resources_page() -> Template {
    Template::render(
        "resources",
        context! {
            title: "Resources | Bridgewel",
            page: "resources",
            description: "List of resources for Bridgewel, including laws",
            // temp
            appver: APP_VERSION,
        },
    )
}

#[rocket::get("/news/<id>")]
pub async fn get_news_post(
    id: u64,
    discord_state: &DiscordClientState,
    cache_state: &State<DiscordCache>,
) -> Result<Template, Custom<&'static str>> {
    // if is cached and is not expired, let it do the job
    let cache = cache_state.inner();
    {
        if let Ok(oof) = cache.news_post.read() {
            let current_timestamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap() // nah this won't throw an error
                .as_secs() as i64;
            let filtered_posts = oof
                .iter()
                .filter(|(t, p)| *t > current_timestamp && p.id == id)
                .next();
            if let Some((_, matched_post)) = filtered_posts {
                let timestamp = Timestamp::from_unix_timestamp(matched_post.timestamp).unwrap();
                let timestamp_rfc3339 = timestamp.to_rfc3339();
                let timestamp_display = format!("{}", timestamp.format("%Y-%m-%d %H:%M:%S"));
                return Ok(Template::render(
                    "news_post",
                    context! {
                        post: matched_post,
                        title: format!("{} | News | Bridgewel", matched_post.title.clone()),
                        page: "news",
                        timestamp_rfc3339,
                        timestamp_display,
                    },
                ));
            }
        }
    }

    let Some(discord_http) = discord_state.inner() else {
        return Err(Custom(
            Status::ServiceUnavailable,
            "Discord bot is down: Missing DISCORD_TOKEN",
        ));
    };

    // tags
    let Ok(Channel::Guild(forum_channel)) = ChannelId::new(DISCORD_NEWS_CHANNEL_ID)
        .to_channel(discord_http)
        .await
    else {
        return Err(Custom(
            Status::InternalServerError,
            "Failed to fetch channel",
        ));
    };

    if forum_channel.kind != ChannelType::Forum {
        return Err(Custom(
            Status::InternalServerError,
            "Specified channel is not a forum!",
        ));
    };

    let available_tags = forum_channel.available_tags.clone();

    // actual post
    let Ok(Channel::Guild(target_post_ch)) = ChannelId::new(id).to_channel(discord_http).await
    else {
        return Err(Custom(
            Status::BadRequest,
            "Failed to fetch channel! Invalid post id? ",
        ));
    };

    if target_post_ch.kind != ChannelType::PublicThread {
        return Err(Custom(
            Status::BadRequest,
            "Specified post is not a public thread!",
        ));
    };

    let applied_tags = target_post_ch.applied_tags;
    let tags = map_forum_tags(applied_tags, &available_tags);

    let Ok(messages) = target_post_ch
        .id
        .messages(discord_http, GetMessages::new())
        .await
    else {
        return Err(Custom(
            Status::InternalServerError,
            "Failed to fetch messages in channel",
        ));
    };

    let mut full_msg_html_vec: Vec<String> = vec![];
    let mut initial_message: Option<Message> = None;
    let mut thumbnail_url: Option<String> = None;

    let mut message_iter = messages.into_iter().rev();
    while let Some(message) = message_iter.next() {
        if initial_message
            .as_ref()
            .is_some_and(|e| e.author.id.get() != message.author.id.get())
        {
            break;
        }
        if initial_message.is_none() {
            initial_message = Some(message.clone());
        }

        let message_html = utils::markdown_to_html(&message.content);
        full_msg_html_vec.push(message_html);

        // images
        let mut images = message
            .attachments
            .iter()
            .filter(|a| {
                a.content_type
                    .clone()
                    .is_some_and(|mime| mime.starts_with("image/"))
            })
            .map(|a| a.url.clone())
            .collect::<VecDeque<_>>();
        // put them as thumbnail if none
        if thumbnail_url.is_none()
            && let Some(first) = images.pop_front()
        {
            thumbnail_url = Some(first);
        }

        full_msg_html_vec.extend(images.into_iter().map(|a| image_url_to_html(a)));
    }

    let full_html = full_msg_html_vec.join("\n\n");

    let Some(initial_message) = initial_message else {
        return Err(Custom(
            Status::InternalServerError,
            "Thread exists but there are no messages inside???",
        ));
    };

    let Message {
        author,
        timestamp,
        content,
        ..
    } = initial_message;

    let desc: String = content.chars().take(200).chain("...".chars()).collect();
    let timestamp_rfc3339 = timestamp.to_rfc3339();
    let timestamp_display = format!("{}", timestamp.format("%Y-%m-%d %H:%M:%S"));
    let post = NewsPost {
        id: initial_message.id.get(),
        title: target_post_ch.name.clone(),
        description: desc,
        content_html: full_html,
        author: author.name,
        timestamp: timestamp.unix_timestamp(),
        thumbnail_url,
        archived: false,
        tags,
    };

    // caching in
    if cache.news_post.is_poisoned() {
        cache.news_post.clear_poison();
    }
    if let Ok(mut sm) = cache.news_post.write() {
        let current_timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap() // nah this won't throw an error
            .as_secs() as i64;
        let expiry_timestamp = current_timestamp + (5 * 60);
        let aoeta = (*sm).clone();
        // filter out non expired entries
        let mut f: Vec<_> = aoeta
            .into_iter()
            .filter(|(e, _)| *e > current_timestamp)
            .collect();
        f.push((expiry_timestamp, post.clone()));

        *sm = f;
    }

    return Ok(Template::render(
        "news_post",
        context! {
            post,
            title: format!("{} | News | Bridgewel", target_post_ch.name.clone()),
            page: "news",
            timestamp_rfc3339,
            timestamp_display,
        },
    ));
}

#[rocket::get("/favicon.ico")]
pub async fn get_favicon() -> Option<NamedFile> {
    NamedFile::open(Path::new("static/favicon.ico")).await.ok()
}

#[rocket::get("/robots.txt")]
pub async fn get_robots_txt() -> Option<NamedFile> {
    NamedFile::open(Path::new("static/robots.txt")).await.ok()
}

#[rocket::get("/sitemap.xml")]
pub async fn get_sitemap_xml() -> Option<NamedFile> {
    NamedFile::open(Path::new("static/sitemap.xml")).await.ok()
}

#[rocket::get("/api/news")]
pub async fn get_news_list(
    discord_state: &DiscordClientState,
    cache_state: &State<DiscordCache>,
) -> Result<Json<Vec<NewsPost>>, Custom<RawJson<&'static str>>> {
    // if is cached and is not expired, let it do the job
    let cache = cache_state.inner();
    {
        if let Ok(oof) = cache.news_list.read() {
            if let Some((expiry_timestamp, posts)) = oof.as_ref() {
                let current_timestamp = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap() // nah this won't throw an error
                    .as_secs() as i64;
                if *expiry_timestamp > current_timestamp {
                    return Ok(Json(posts.to_vec()));
                }
            }
        }
    }

    let Some(discord_http) = discord_state.inner() else {
        return Err(Custom(
            Status::ServiceUnavailable,
            RawJson("{\"error\": \"Discord bot is down: Missing DISCORD_TOKEN\"}"),
        ));
    };
    let Ok(Channel::Guild(target_channel)) = ChannelId::new(DISCORD_NEWS_CHANNEL_ID)
        .to_channel(discord_http)
        .await
    else {
        return Err(Custom(
            Status::InternalServerError,
            RawJson("{\"error\": \"Failed to fetch channel\"}"),
        ));
    };

    if target_channel.kind != ChannelType::Forum {
        return Err(Custom(
            Status::InternalServerError,
            RawJson("{\"error\": \"Specified channel is not a forum!\"}"),
        ));
    };

    let available_tags = target_channel.available_tags.clone();

    // active threads
    let guild_id = target_channel.guild_id;
    let Ok(active_threads) = guild_id.get_active_threads(discord_http).await else {
        return Err(Custom(
            Status::InternalServerError,
            RawJson("{\"error\": \"Failed to fetch active threads\"}"),
        ));
    };
    let filtered_active_threads = active_threads.threads.into_iter().filter(|e| {
        e.parent_id.is_some_and(|f| f == DISCORD_NEWS_CHANNEL_ID)
            && e.kind == ChannelType::PublicThread
    });
    let available_active_threads: Vec<_> = stream::iter(filtered_active_threads)
        .then(async |e| {
            let title = e.name.clone();
            let og_msg_id = MessageId::new(e.id.get());
            let applied_tags = e.applied_tags.clone();
            let Ok(og_message) = e.message(discord_http, og_msg_id).await else {
                return None;
            };
            let Message {
                author,
                attachments,
                content,
                timestamp,
                ..
            } = og_message;
            let author = author.name;
            let thumbnail_url = attachments
                .into_iter()
                .filter(|m| {
                    m.content_type
                        .as_ref()
                        .is_some_and(|mime| mime.starts_with("image/"))
                })
                .nth(0)
                .map(|a| a.url);
            let desc: String = content.chars().take(200).chain("...".chars()).collect();
            let timestamp = timestamp.unix_timestamp();
            Some(NewsPost {
                id: e.id.get(),
                title,
                description: desc,
                content_html: String::new(),
                author,
                timestamp,
                thumbnail_url,
                tags: map_forum_tags(applied_tags, &available_tags),
                archived: false,
            })
        })
        .filter_map(async |e| e)
        .collect()
        .await;

    // inactive (archived) threads
    let Ok(archived_threads) = target_channel
        .id
        .get_archived_public_threads(discord_http, None, None)
        .await
    else {
        return Ok(Json(available_active_threads));
    };
    let available_archived_threads: Vec<_> = stream::iter(archived_threads.threads)
        .then(async |e| {
            let title = e.name.clone();
            let og_msg_id = MessageId::new(e.id.get());
            let applied_tags = e.applied_tags.clone();
            let Ok(og_message) = e.message(discord_http, og_msg_id).await else {
                return None;
            };
            let Message {
                author,
                attachments,
                content,
                timestamp,
                ..
            } = og_message;
            let author = author.name;
            let thumbnail_url = attachments
                .into_iter()
                .filter(|m| {
                    m.content_type
                        .as_ref()
                        .is_some_and(|mime| mime.starts_with("image/"))
                })
                .nth(0)
                .map(|a| a.url);
            let desc: String = content.chars().take(200).chain("...".chars()).collect();
            let timestamp = timestamp.unix_timestamp();
            Some(NewsPost {
                id: e.id.get(),
                title,
                description: desc,
                content_html: String::new(),
                author,
                timestamp,
                thumbnail_url,
                tags: map_forum_tags(applied_tags, &available_tags),
                archived: true,
            })
        })
        .filter_map(async |e| e)
        .collect()
        .await;

    let to_return: Vec<NewsPost> = available_active_threads
        .into_iter()
        .chain(available_archived_threads)
        .collect();

    // caching
    if cache.news_list.is_poisoned() {
        cache.news_list.clear_poison();
    }
    if let Ok(mut sm) = cache.news_list.write() {
        let current_timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap() // nah this won't throw an error
            .as_secs() as i64;
        let expiry_timestamp = current_timestamp + (5 * 60);
        *sm = Some((expiry_timestamp, to_return.clone()));
    }
    return Ok(Json(to_return));
}
