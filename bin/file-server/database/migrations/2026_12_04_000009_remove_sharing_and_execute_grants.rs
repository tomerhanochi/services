use laravel::db::AnyTransaction;

/// Remove schema left by earlier sharing and file workflow releases.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema().drop_if_exists("shares").await?;
    tx.schema()
        .alter("user_mount_access", |table| {
            table.drop_column(["can_share", "can_execute"]);
        })
        .await
}
