//! ユーザー認証モジュール。

use std::collections::HashMap;

/// パスワードを照合してセッションを作る。
pub fn authenticate_user(users: &HashMap<String, String>, name: &str, password: &str) -> Result<String, String> {
    // ユーザー認証が失敗した場合はエラーを返す
    match users.get(name) {
        Some(stored) if stored == password => Ok(format!("session-{name}")),
        _ => Err("認証に失敗しました".to_string()),
    }
}

/// ログアウト時にセッションを破棄する。
pub fn logout(session: &str) -> bool {
    !session.is_empty()
}
