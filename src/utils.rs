use pulldown_cmark::{Options, Parser, html};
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

pub fn markdown_to_html(markdown: &str) -> String {
    let mut cmark_options = Options::empty();
    // cmark_options.insert(Options::ENABLE_TABLES);
    cmark_options.insert(Options::ENABLE_STRIKETHROUGH);
    cmark_options.insert(Options::ENABLE_SMART_PUNCTUATION);
    // cmark_options.insert(Options::ENABLE_MATH);
    cmark_options.insert(Options::ENABLE_SUPERSCRIPT);
    cmark_options.insert(Options::ENABLE_SUBSCRIPT);

    let parser = Parser::new_ext(markdown, cmark_options);

    let mut html_output = String::new();
    html::push_html(&mut html_output, parser);
    return ammonia::clean(&html_output);
}
pub fn image_url_to_html(img_url: String) -> String {
    format!("<img src=\"{img_url}\" class=\"w-full lg:w-200 h-auto\" />")
}
