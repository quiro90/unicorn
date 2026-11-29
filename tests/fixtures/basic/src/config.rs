pub fn api_key() -> Option<String> {
    std::env::var("API_KEY").ok()
}
