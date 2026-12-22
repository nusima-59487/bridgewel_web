use rocket::serde::Serialize;

fn serialize_u64_as_string<S>(value: &u64, serializer: S) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    serializer.serialize_str(&value.to_string())
}

#[derive(Serialize)]
#[serde(crate = "rocket::serde")]
#[derive(Clone, Debug)]
pub struct NewsPost {
    #[serde(serialize_with = "serialize_u64_as_string")]
    pub id: u64,
    pub title: String,
    pub description: String,
    pub content_html: String,
    pub author: String,
    pub timestamp: i64,
    pub thumbnail_url: Option<String>,
    pub archived: bool,
    pub tags: Vec<String>,
}
