use serenity::all::{ForumTag, ForumTagId};

pub fn map_forum_tags(
    applied_tags: Vec<ForumTagId>,
    available_tags: &Vec<ForumTag>,
) -> Vec<String> {
    let f: Vec<_> = available_tags
        .into_iter()
        .map(|e| (e.id.get(), e.name.clone()))
        .collect();
    let mut to_return = Vec::new();
    for applied_tag in applied_tags {
        let tag_id = applied_tag.get();
        let tag_name = f.iter().find(|(e, _)| *e == tag_id).map(|(_, f)| f.clone());
        if let Some(name) = tag_name {
            to_return.push(name)
        }
    }
    return to_return;
}
