use rocket::tokio::fs;
use std::{
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use serenity::all::{Context, EventHandler, GuildId, Message};

use crate::{DISCORD_GUILD_ID, PUBLIC_FILES_PATH, PUBLIC_UPLOADS_PATH};

const TARGET_GUILD_ID: GuildId = GuildId::new(DISCORD_GUILD_ID);

pub struct DcEventHandler;

#[serenity::async_trait]
impl EventHandler for DcEventHandler {
    async fn message(&self, ctx: Context, incoming: Message) {
        if incoming.author.bot {
            eprintln!("bot");
            return;
        }
        if incoming.guild_id.is_some() {
            eprintln!("in server");
            return;
        }
        let is_author_guild_member = TARGET_GUILD_ID
            .member(&ctx, incoming.author.id)
            .await
            .is_ok();
        if !is_author_guild_member {
            eprintln!("is not in dcs");
            return;
        }
        if incoming.attachments.is_empty() {
            eprintln!("no attachments");
            return;
        }
        let Some(attachment) = incoming.attachments.iter().next().cloned() else {
            eprintln!("no attachments 2");
            return;
        };
        if !(attachment
            .content_type
            .clone()
            .is_some_and(|mime| mime.starts_with("image/")))
        {
            eprintln!("wrong file type");
            return;
        }
        let Some(file_ext) = attachment.filename.rsplitn(2, '.').next() else {
            eprintln!("no file extension");
            let _ = incoming.react(&ctx, '❌').await;
            let _ = incoming
                .channel_id
                .say(&ctx, "Your attachment does not have a file extension ;(")
                .await;
            return;
        };

        // filepath
        let current_timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap() // nah this won't throw an error
            .as_secs();
        let filepath = Path::new(PUBLIC_FILES_PATH)
            .join(PUBLIC_UPLOADS_PATH)
            .join(incoming.author.id.get().to_string())
            .join(format!("{current_timestamp}.{file_ext}"));
        eprintln!("Filepath: {}", filepath.to_string_lossy());
        if filepath.exists() {
            eprintln!("file alr exists!");
            let _ = incoming.react(&ctx, '❌').await;
            let _ = incoming
                .channel_id
                .say(
                    &ctx,
                    "You've sent too many files at once! Please try again later. ;(",
                )
                .await;
            return;
        }
        if let Some(parent) = filepath.parent() {
            if let Err(why) = fs::create_dir_all(parent).await {
                eprintln!("error occured in creating file parent dirs! {why}");
                let _ = incoming.react(&ctx, '❌').await;
                let _ = incoming
                    .channel_id
                    .say(&ctx, "An error occured! Please try again later. ;(")
                    .await;
                return;
            };
        }

        // downloading
        let Ok(content) = attachment.download().await else {
            eprintln!("failed to download");
            let _ = incoming.react(&ctx, '❌').await;
            let _ = incoming
                .channel_id
                .say(
                    &ctx,
                    "Failed to download the file! Please try again later. ;(",
                )
                .await;
            return;
        };

        let result = fs::write(&filepath, content).await;

        if let Err(why) = result {
            eprintln!("error occured in saving file! {why}");
            let _ = incoming.react(&ctx, '❌').await;
            let _ = incoming
                .channel_id
                .say(&ctx, "Failed to save file! Please try again later. ;(")
                .await;
            return;
        }

        let _ = incoming.react(&ctx, '✅').await;

        let _ = incoming
            .channel_id
            .say(
                &ctx,
                format!(
                    "<https://bridgewel.serv.gs/public/{}>",
                    filepath
                        .strip_prefix(PUBLIC_FILES_PATH)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/")
                ),
            )
            .await;
    }
}
