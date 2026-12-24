use std::str::FromStr;

use sqlx::{
    AnyPool,
    any::{AnyConnectOptions, AnyPoolOptions},
};

use crate::error::AppError;

pub mod catalog;
pub mod dialogs;
pub mod groups;
pub mod managed_chats;
pub mod messages;
pub mod moderation;
pub mod saved;
pub mod users;

pub type Db = AnyPool;

pub async fn connect(database_url: &str) -> Result<Db, AppError> {
    sqlx::any::install_default_drivers();
    let options = AnyConnectOptions::from_str(database_url)
        .map_err(|error| AppError::Config(format!("invalid DATABASE_URL: {error}")))?;
    let is_sqlite = database_url.starts_with("sqlite:");
    let is_postgres =
        database_url.starts_with("postgres:") || database_url.starts_with("postgresql:");

    let pool = AnyPoolOptions::new()
        .max_connections(if database_url == "sqlite::memory:" {
            1
        } else {
            5
        })
        .after_connect(move |connection, _metadata| {
            Box::pin(async move {
                if is_sqlite {
                    sqlx::query("PRAGMA foreign_keys = ON")
                        .execute(&mut *connection)
                        .await?;
                    sqlx::query("PRAGMA journal_mode = WAL")
                        .execute(&mut *connection)
                        .await?;
                    sqlx::query("PRAGMA busy_timeout = 10000")
                        .execute(&mut *connection)
                        .await?;
                }
                Ok(())
            })
        })
        .connect_with(options)
        .await?;

    if is_postgres {
        sqlx::migrate!("./migrations/postgres").run(&pool).await?;
    } else {
        sqlx::migrate!("./migrations/sqlite").run(&pool).await?;
    }

    Ok(pool)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn sqlite_group_catalog_requests_work() {
        let pool = match connect("sqlite::memory:").await {
            Ok(pool) => pool,
            Err(error) => panic!("failed to connect: {error}"),
        };
        let alice = match users::ensure_user(&pool, 3001).await {
            Ok(user) => user,
            Err(error) => panic!("failed to create alice: {error}"),
        };
        let bob = match users::ensure_user(&pool, 3002).await {
            Ok(user) => user,
            Err(error) => panic!("failed to create bob: {error}"),
        };
        let group = match catalog::register(
            &pool,
            alice.id,
            -10003,
            "Test group",
            Some("Description"),
            Some("https://t.me/+example"),
        )
        .await
        {
            Ok(group) => group,
            Err(error) => panic!("failed to register group: {error}"),
        };
        let request = match catalog::create_request(&pool, group.id, bob.id).await {
            Ok(request) => request,
            Err(error) => panic!("failed to create request: {error}"),
        };
        assert_eq!(request.status, "pending");
        let approved =
            match catalog::set_request_status(&pool, request.id, "approved", alice.id).await {
                Ok(request) => request,
                Err(error) => panic!("failed to approve request: {error}"),
            };
        assert_eq!(approved.status, "approved");
        let is_approved = catalog::is_approved(&pool, group.id, bob.id).await;
        assert!(matches!(is_approved, Ok(true)));
        let members = catalog::approved_members(&pool, group.id).await;
        assert!(matches!(members, Ok(rows) if rows.len() == 1 && rows[0].id == bob.id));

        let post = match groups::create_catalog_group_post(
            &pool,
            bob.id,
            group.id,
            -10003,
            "anonymous",
            "hello",
        )
        .await
        {
            Ok(post) => post,
            Err(error) => panic!("failed to create catalog post: {error}"),
        };
        assert_eq!(post.catalog_group_id, Some(group.id));
    }

    #[tokio::test]
    async fn sqlite_dialog_message_and_group_mapping_work() {
        let pool = match connect("sqlite::memory:").await {
            Ok(pool) => pool,
            Err(error) => panic!("failed to connect: {error}"),
        };
        let alice = match users::ensure_user(&pool, 2001).await {
            Ok(user) => user,
            Err(error) => panic!("failed to create alice: {error}"),
        };
        let bob = match users::ensure_user(&pool, 2002).await {
            Ok(user) => user,
            Err(error) => panic!("failed to create bob: {error}"),
        };
        let session = match dialogs::create_session(&pool, alice.id, bob.id).await {
            Ok(session) => session,
            Err(error) => panic!("failed to create dialog: {error}"),
        };
        let inserted = messages::insert_message(
            &pool,
            session.id,
            alice.id,
            bob.id,
            100,
            1000,
            200,
            2000,
            None,
            Some("hello"),
        )
        .await;
        assert!(matches!(inserted, Ok(())));
        let mapped = messages::find_reply_map(&pool, 200, 2000).await;
        assert!(
            matches!(mapped, Ok(Some(row)) if row.dialog_id == session.id && row.sender_message_id == 1000)
        );

        let post = match groups::create_group_post(
            &pool,
            alice.id,
            -100,
            None,
            None,
            None,
            "anonymous",
            Some("hello"),
        )
        .await
        {
            Ok(post) => post,
            Err(error) => panic!("failed to create group post: {error}"),
        };
        let marked = groups::mark_sent(&pool, post.id, 5000).await;
        assert!(matches!(marked, Ok(())));
        let by_message = groups::get_by_message(&pool, -100, 5000).await;
        assert!(matches!(by_message, Ok(Some(row)) if row.public_id == post.public_id));
    }

    #[tokio::test]
    async fn sqlite_managed_chats_access_invites_and_posts_work() {
        let pool = match connect("sqlite::memory:").await {
            Ok(pool) => pool,
            Err(error) => panic!("failed to connect: {error}"),
        };
        let alice = match users::ensure_user(&pool, 4001).await {
            Ok(user) => user,
            Err(error) => panic!("failed to create alice: {error}"),
        };
        let bob = match users::ensure_user(&pool, 4002).await {
            Ok(user) => user,
            Err(error) => panic!("failed to create bob: {error}"),
        };
        let chat = match managed_chats::register_or_update(
            &pool,
            alice.id,
            -10004001,
            "supergroup",
            "Anonymous chat",
        )
        .await
        {
            Ok(chat) => chat,
            Err(error) => panic!("failed to register chat: {error}"),
        };
        assert_eq!(chat.allow_post_dm, 1);
        assert_eq!(chat.is_active, 1);
        let owner_role = managed_chats::role_for_user(&pool, chat.id, alice.id).await;
        assert!(matches!(owner_role, Ok(Some(role)) if role == "owner"));

        let invite = match managed_chats::create_invite(&pool, chat.id, alice.id).await {
            Ok(invite) => invite,
            Err(error) => panic!("failed to create invite: {error}"),
        };
        let joined = managed_chats::redeem_invite(&pool, &invite.token, bob.id).await;
        assert!(matches!(joined, Ok(row) if row.id == chat.id));
        let poster_role = managed_chats::role_for_user(&pool, chat.id, bob.id).await;
        assert!(matches!(poster_role, Ok(Some(role)) if role == "poster"));
        let denied = managed_chats::set_default_mode(&pool, chat.id, bob.id, "nick").await;
        assert!(matches!(denied, Err(AppError::Forbidden)));
        let listed = managed_chats::list_for_user(&pool, bob.id).await;
        assert!(
            matches!(listed, Ok(rows) if rows.len() == 1 && rows[0].role == "poster" && rows[0].chat.id == chat.id)
        );
        let active = managed_chats::active_for_user(&pool, bob.id).await;
        assert!(matches!(active, Ok(Some(row)) if row.id == chat.id));

        let settings = managed_chats::set_default_mode(&pool, chat.id, alice.id, "anon").await;
        assert!(matches!(settings, Ok(())));
        let settings = managed_chats::set_allow_post_dm(&pool, chat.id, alice.id, false).await;
        assert!(matches!(settings, Ok(())));
        let settings = managed_chats::set_default_thread(&pool, chat.id, alice.id, Some(42)).await;
        assert!(matches!(settings, Ok(())));
        let updated = managed_chats::get_by_id(&pool, chat.id).await;
        assert!(
            matches!(updated, Ok(Some(row)) if row.default_mode == "anon" && row.allow_post_dm == 0 && row.default_thread_id == Some(42))
        );

        let post = groups::insert_group_post(
            &pool,
            groups::NewGroupPost {
                author_id: bob.id,
                target_chat_id: chat.chat_id,
                managed_chat_id: Some(chat.id),
                catalog_group_id: None,
                source_chat_id: None,
                source_message_id: None,
                thread_id: Some(42),
                signature_mode: "anon",
                body: Some("hello"),
                show_alias: false,
                allow_dm: false,
            },
        )
        .await;
        let post = match post {
            Ok(post) => post,
            Err(error) => panic!("failed to create managed post: {error}"),
        };
        assert_eq!(post.signature_mode, "anonymous");
        assert_eq!(post.show_alias, 0);
        assert_eq!(post.allow_dm, 0);
        assert_eq!(post.author_user_id, Some(bob.id));
        let by_public = groups::get_by_post_public_id(&pool, &post.post_public_id).await;
        assert!(matches!(by_public, Ok(Some(row)) if row.id == post.id));

        let migrated = managed_chats::migrate_chat_id(&pool, chat.chat_id, -10009999).await;
        assert!(matches!(migrated, Ok(())));
        let old_chat = managed_chats::get_by_chat_id(&pool, chat.chat_id).await;
        assert!(matches!(old_chat, Ok(None)));
        let new_chat = managed_chats::get_by_chat_id(&pool, -10009999).await;
        assert!(matches!(new_chat, Ok(Some(row)) if row.id == chat.id));
        let moved_post = groups::get_by_post_public_id(&pool, &post.post_public_id).await;
        assert!(matches!(moved_post, Ok(Some(row)) if row.target_chat_id == -10009999));

        let unbound = managed_chats::unbind(&pool, chat.id, alice.id).await;
        assert!(matches!(unbound, Ok(())));
        let deleted = managed_chats::get_by_id(&pool, chat.id).await;
        assert!(matches!(deleted, Ok(None)));
        let bob_after_unbind = users::get_by_id(&pool, bob.id).await;
        assert!(matches!(bob_after_unbind, Ok(Some(row)) if row.active_managed_chat_id.is_none()));
        let preserved_post = groups::get_by_post_public_id(&pool, &post.post_public_id).await;
        assert!(matches!(preserved_post, Ok(Some(row)) if row.managed_chat_id.is_none()));
    }

    #[tokio::test]
    async fn sqlite_migrations_and_mutual_save_work() {
        let pool = match connect("sqlite::memory:").await {
            Ok(pool) => pool,
            Err(error) => panic!("failed to connect: {error}"),
        };
        let alice = match users::ensure_user(&pool, 1001).await {
            Ok(user) => user,
            Err(error) => panic!("failed to create alice: {error}"),
        };
        let bob = match users::ensure_user(&pool, 1002).await {
            Ok(user) => user,
            Err(error) => panic!("failed to create bob: {error}"),
        };
        let first = saved::request_save(&pool, alice.id, bob.id).await;
        assert!(matches!(first, Ok(false)));
        let second = saved::request_save(&pool, bob.id, alice.id).await;
        assert!(matches!(second, Ok(true)));
        let saved_peers = saved::list_mutual(&pool, alice.id).await;
        assert!(matches!(saved_peers, Ok(rows) if rows.len() == 1));
    }
}
