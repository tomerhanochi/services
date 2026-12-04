use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("user_mount_access", |table| {
            table.string("path_prefix").default("");
        })
        .await
}
