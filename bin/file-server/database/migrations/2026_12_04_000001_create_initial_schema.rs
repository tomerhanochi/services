use laravel::db::AnyTransaction;

mod sessions {
    laravel::session::table!();
}

mod cache {
    laravel::cache::tables!();
}

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("users", |table| {
            table.id();
            table.string("issuer");
            table.string("subject");
            table.string("name");
            table.string("email").nullable();
            table.timestamps();
            table.unique(["issuer", "subject"]);
        })
        .await?;

    tx.schema()
        .create("file_server_user_roles", |table| {
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("role_claim");
            table.string("role");
            table.unique(["user_id", "role_claim", "role"]);
        })
        .await?;

    sessions::migrate(tx).await?;
    cache::migrate(tx).await
}
